# Local JSONL Statistics

This module measures observed token usage in local Codex rollout files and computes
an API-equivalent USD estimate. It does not calculate subscription charges, quota
depletion, or usage from other machines. It does not modify source logs.

## Data flow and ownership

`codex_usage.rs` streams JSONL into a versioned metadata/usage ledger. Conversation
text, instructions and tool arguments are not retained in this cache.
`codex_statistics.rs` discovers both `sessions` and `archived_sessions`, supplements
paths and titles from the entire Codex state index, resolves task relationships,
filters events, and computes model, daily and thread summaries. Discovery is not
limited to the conversation browser's 1,000 rows. If the state index is unavailable,
logs are still usable and the report carries a warning.

`get_codex_statistics` runs on a blocking worker, reports progress through a Tauri
channel, and supports cancellation between files and periodically while reading
large files. Concurrent scans are rejected.
`CodexStatisticsPanel.vue` only formats these results. Filter edits remain drafts
until the user updates the report. Daily buckets use the supplied fixed UTC offset.

## Accounting rules, parser version 2

- Prefer the difference between successive valid cumulative counters. An unchanged
  cumulative value is a duplicate, even if `last_token_usage` is positive.
- When the difference matches last usage, attribute it to the current
  `turn_context.model` and reasoning effort. A difference spanning an unknown gap
  remains counted but is unallocated to a model and not priced.
- For an initial cumulative record, count only last usage. Expose the remaining
  historical baseline separately. Do not assign it to the current model or day.
- On counter regression, use valid last usage and report the reset. Never add the
  new cumulative total as a new request. A last-only record breaks the cumulative
  baseline to prevent counting that request again in a future delta.
- Deduplicate last-only records only with matching timestamp, turn and usage.
  Equal usage values from different requests or unrelated tasks are not duplicates.
- Fork prefixes before a new context, and contexts/events timestamped before fork
  creation, are inherited. They advance the baseline but are not charged. For
  explicit fork ancestors present locally, matching cumulative/last snapshots are
  additionally removed even when replay rewrites timestamps.
- Sum each task's own ledger once. Task-tree views add recursive subagent
  descendants; user-created forks are independent tasks. Cycles terminate with a
  warning. Missing parents do not discard independently observed child usage.
- Input comprises ordinary input, cache reads and cache writes. Reasoning is a
  subset of output. Neither caching nor reasoning is added again to total tokens.
- Date filtering is `[start, end)`. Undated events are included only for an
  unrestricted time range. Quality counters cover the complete selected logs and
  are not restricted to the event date range.

## Pricing

The catalog uses exact model IDs and the [OpenAI API Standard price table](https://developers.openai.com/api/docs/pricing)
checked on 2026-09-22 for GPT-6 Astra and GPT-5.6 Sol/Terra/Luna. For these models,
requests with more than 272,000 input tokens use 2× input/cache rates and 1.5× output
rates. Cache-write prices are separate. See the model pages for
[Astra](https://developers.openai.com/api/docs/models/gpt-6-astra),
[Sol](https://developers.openai.com/api/docs/models/gpt-5.6-sol),
[Terra](https://developers.openai.com/api/docs/models/gpt-5.6-terra), and
[Luna](https://developers.openai.com/api/docs/models/gpt-5.6-luna).

Other models can match an existing local price profile by exact profile ID. These
profiles have no cache-write price or long-context rules; events with cache writes
remain unpriced. Never apply the globally active profile to every model. Missing
model/rate/request-size information preserves usage as unpriced, distinct from a
zero-dollar request. Prices are current equivalents, not historical invoices;
service-tier discounts/premiums, residency charges and separately billed tools are
outside the estimate. The legacy conversation browser retains its uniform-price
comparison; the statistics tab owns the model-aware estimate.

## Current quota and subscription periods

`codex_periods.rs` captures an immutable boundary snapshot before scanning. Quota
starts are derived from reset time minus the reported 5h/7d duration, not a moving
lookback from now. Historical quota snapshots are filtered by the current account;
without an account ID only the live tray snapshot is used. This scopes the boundary
source, not the local JSONL events: logs still cover all accounts on this computer.
The 5h card is hidden in weekly-only mode. Missing, future or expired boundaries
produce an unavailable state instead of a misleading zero-current-usage total.

Early resets matched to the current reset time yield two ranges: confirmed usage
from the later observation, and uncertain usage between the two observations.
Uncertain usage and its known-price estimate are shown separately and never added
silently. A scheduled reset does not override the duration-derived start, which may
follow an idle gap. Stale observations remain labeled; the statistics command does
not refresh quota boundaries over the network.

Subscription boundaries reuse the effective period matching the current configured
renewal timestamp, including existing buffer calibration. If no saved period exists,
the start is derived from the configured billing cadence. Date-only input, pending
renewal calibration and an expired effective period are disclosed. Reading these
boundaries does not sync or extend the subscription record.

All three summaries use the same deduplicated in-memory ledgers from one file scan.
They always include all local tasks, archived tasks and subagents, independently of
the custom report filters. Ranges are half-open and capped at the captured scan start
time. Each summary includes model/day/task breakdowns; switching cards performs no
new scan. Selecting a task from a period preserves its precise timestamp range.

## Account token comparisons

The statistics command reads `account/usage/read` concurrently with the local scan.
Account-read failure does not discard the local results. The current credential
account is checked again after scanning; a change invalidates the comparison.
Only comparison summaries reach the report; no account activity is written to SQLite.

`codex_account_share.rs` compares account daily buckets with the local period's
daily totals only for complete days strictly within the confirmed period boundaries
and before both the local cutoff and the account query day. Today and partial
boundary dates are excluded. Date-only subscription starts conservatively exclude
their first date. The account API does not document a timezone or an identical
counting contract, so matching date labels use the local scan offset and all shares
are explicitly references, never exact quota-window shares. The UI shows the actual
comparison dates, timezone, numerator, denominator and query time (not settlement time).
5h has no comparable full-day denominator and remains unavailable.

Missing days are not treated as zero. Conflicting repeated daily rows, zero totals,
and any day where local usage exceeds account usage suppress the percentage rather
than clamping to 100%. The aggregate cannot hide an inconsistent individual day.
Existing local quality diagnostics still apply; historical baselines and deleted
logs are not invented to improve coverage. A separate lifetime ratio uses all local
deduplicated logs independently of filters; it only represents a share if all historical
logs belong to the currently signed-in account. No money or quota-percentage share is
inferred from these token activity ratios.

## Cache and migrations

Schema v8 adds `codex_usage_ledger_cache`, keyed by full source path, size, nanosecond
mtime, and parser version. Only stable files are cached after rechecking their
fingerprint. Prices and task-tree totals are recomputed on each report, so price
changes do not require JSONL reparsing. Deleted logs are not included merely because
cached rows still exist. Duplicate files for the same task select the ledger with
the most token events and are disclosed in quality counters.

`codex_thread_rollup_cache_v2` separates corrected conversation totals (including
cache writes) from the old last-usage-summing cache. The original cache is retained
for nondestructive migration but no longer read. Bump the ledger parser version
when accounting changes; never reuse a cache produced by different rules.

## Verification

Rust tests cover repeated events, missing counters, reset handling, historical
baselines, model changes, replay deduplication, recursive/archived task scope,
half-open dates, cache invalidation, input partitioning, unknown prices and
per-request long-context pricing. Period tests cover account-scoped boundaries,
early resets, expiry, disabled 5h windows, subscription precision and overlapping
period totals. Account comparison tests cover complete-day cutoffs, missing or
conflicting daily buckets, per-day inconsistencies and invalid denominators.
Frontend validation uses `npm run check`.
