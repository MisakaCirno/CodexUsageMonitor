# Data Sources and Automatic Routing

This module owns the semantic capability registry, provider identity, and
automatic provider resolution. It keeps provider identity separate from the
existing endpoint transport source (`live`, `cache`, or `empty`).

## Routing Rule

The application does not expose a manual source selector. For data with the
same semantic contract, the resolver prefers `app_server` and falls back to the
existing `backend_api` or `local_codex_data` provider. Data with different
semantics remains in separate capabilities and is never merged merely because
its fields look similar.

For overlapping quota fields, provider preference is applied field by field:
the app-server value remains canonical when present, while backend-only fields
or windows are retained as supplements. The backend request also acts as a
shadow read so common normalized fields can be compared without persisting raw
app-server protocol messages.

The critical example is token history:

- `account_token_activity` is the account-level activity returned by
  `account/usage/read`.
- `workspace_daily_usage` is workspace analytics returned by the WHAM backend.

These datasets can have similar dates and token counts, but they do not share a
semantic contract and must be stored, displayed, and versioned separately.

## Capability Matrix

| Capability | Preferred path | Fallback or complementary path | Policy |
| --- | --- | --- | --- |
| Account and plan | app-server | None | Keep separate |
| Quota windows and reset credits | app-server | backend API | Prefer app-server |
| Account token activity | app-server | None | Keep separate |
| Workspace daily usage | backend API | None | Keep separate |
| Supplementary workspace analytics | backend API | None | Keep separate |
| Session rollups and timeline | local Codex data | None | Keep separate |

The runtime registry in `src-tauri/src/data_sources.rs` is canonical. UI
diagnostics should render that registry and runtime health as read-only state;
it must not create per-user routing preferences.

## App-server Runtime Boundary

`src-tauri/src/app_server/` owns a lazy, single-process stdio client. It:

- starts `codex app-server` only when a consumer requests app-server data;
- performs `initialize`, waits for its response, and then sends `initialized`;
- correlates concurrent JSONL responses by request id;
- applies per-request timeouts and performs one restart after a timeout, invalid
  protocol input, or broken stdio connection;
- ignores notification payloads and never persists raw protocol messages;
- exposes sanitized aggregate probe diagnostics plus narrow typed reads for
  `account/read` and `account/usage/read`;
- never exposes an arbitrary method/params bridge or an untyped JSON-RPC `result`
  to the frontend;
- receives the same resolved auth path used by Backend API credential loading,
  maps its parent directory to the officially supported child
  [`CODEX_HOME`](https://learn.chatgpt.com/docs/config-file/environment-variables),
  and replaces the managed connection if that path changes;
- refuses a nonstandard credential filename instead of risking app-server and
  Backend API reading different accounts (`auth.json` is required);
- stops the child process when the managed state is dropped.

The app-server command is still documented as experimental and unsupported for
production workloads. That maturity level is why backend/local fallback and
runtime capability checks are mandatory even for overlapping fields.

`CODEX_USAGE_MONITOR_CODEX_EXECUTABLE` can point to a specific Codex executable.
Without an override, the runtime first checks `PATH` and then, on Windows,
checks both `%LOCALAPPDATA%\OpenAI\Codex\bin\codex.exe` and one-level version
directories below that root. The newest candidate by modification time is used.
Only the executable file name is exposed in diagnostics.

The Overview page reads `account/read` and `account/usage/read` through separate
typed commands. The account response, including email when returned, is used only
to identify the active account;
the account-activity response preserves the documented summary and daily-bucket
fields without merging them into workspace analytics. Both responses stay in the
frontend query cache and are not written to snapshot history or SQLite.

The local-statistics command also reads account token activity, concurrently with
its JSONL scan, to return clearly labeled comparison summaries. It does not persist
account daily buckets. Only complete dates are compared; the daily API cannot
provide an exact 5h, 7d or subscription-window Token denominator. See
[Local JSONL Statistics](local-jsonl-statistics.md#account-token-comparisons).

`model/list` remains available only to the shape-only developer probe. It is not a
runtime capability shown in Settings and is not exposed through a user-facing
raw-response page. Thread-index and workspace-message probes are no longer run.

This boundary follows the official
[Codex App Server documentation](https://learn.chatgpt.com/docs/app-server): a
long-lived `codex app-server` process communicates over JSONL/JSON-RPC on stdio,
and account state is read through the server rather than reconstructed in the
frontend.

## Versioning

App-server schema artifacts are specific to the installed Codex version. The
client therefore deserializes a narrow set of fields needed by the application
and ignores unknown fields. HTTP 2xx or a syntactically valid JSON-RPC response
is not sufficient by itself: a missing required semantic field makes that
provider result unusable and allows the resolver to fall back. Raw Backend JSON
and parser warnings remain available for diagnostics; invalid parsed data is not
projected or used as a supplement.

The diagnostics response has its own schema version. SQLite schema v7 records
provider, supplemental providers, transport source, fallback state, semantic
capability, adapter version, and a normalized shadow-comparison summary for
each routed snapshot. Existing snapshots are not assigned invented provenance.
Account activity still must not reuse the workspace-daily tables.

## Rollout State

The dashboard now routes `quota_and_reset_credits` in production:

1. app-server and backend requests run concurrently;
2. a usable app-server result supplies the canonical quota/reset-credit data;
3. app-server `ordinaryUsageAllowed` supplies the canonical access flag when
   present, while backend-only access fields, totals, or quota windows supplement
   missing values;
4. reset-credit availability may be null without invalidating otherwise usable
   app-server quota data; the backend fills that field when available;
5. common normalized fields, including the access flag, are shadow-compared with
   explicit tolerances;
6. an unavailable or semantically ambiguous app-server result falls back to
   the backend path;
7. canonical, supplemental, fallback, and comparison state is written with the
   snapshot and exposed in the settings diagnostics matrix.

The Overview page also reads `account_and_plan` and `account_token_activity`
directly from app-server. Account identity is app-server-only because the backend
does not provide the same email/auth-provider contract. These typed reads are
live, independent of the persisted dashboard snapshot, and fail independently so
they cannot hide otherwise usable quota data.

The backend shadow endpoint samples are retained separately from the canonical
app-server samples. Raw app-server JSONL is never stored. A privacy-filtered
reset-credit summary may be stored for History display; it contains only counts,
status, title, and grant/expiry timestamps. Workspace daily usage remains a
backend-only capability because `account/usage/read` is account-level token
activity rather than the same dataset.

The workspace-daily cache is keyed by endpoint URL and snapshot account id. If
the current credential has no stable account id, the cache is bypassed so a
previous account's rows cannot be reused.

Other registry entries currently document confirmed support and probe health;
they do not claim that every capability has already been migrated into the
dashboard collection path. A missing runtime record is shown as such in the UI.
