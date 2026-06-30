# MVP Readiness Review

Review date: 2026-06-17

## MVP Target

Codex Usage Monitor should be a long-running Windows tray utility that reads
local Codex ChatGPT OAuth credentials, collects usage data, stores historical
snapshots locally, and helps users answer three questions:

- How much Codex usage have I consumed?
- Roughly how much quota remains?
- What would this coding workload cost if translated into API-equivalent usage?

The MVP does not need broad endpoint coverage, cloud sync, team accounts, or a
polished visual identity. It does need predictable collection, trustworthy local
storage, clear error states, and a first screen that surfaces the values users
care about.

## Current Readiness

| Area | Status | Notes |
| --- | --- | --- |
| OAuth credential discovery | Ready | Reads Codex `auth.json`, supports path overrides, rejects unsupported auth modes, and keeps tokens out of frontend responses. |
| Endpoint collection | Ready | Core dashboard path requests `wham_usage` and `daily_workspace_usage` through registered endpoint definitions. |
| Response parsing | Ready | Parsers produce stable typed models and warnings for shape drift. |
| Snapshot storage | Ready | SQLite snapshots store endpoint samples, raw JSON when enabled, structured projections, parser warnings, and derived metric snapshots. |
| Schema migration | Ready | Empty, v1, and newer-than-supported schema cases are covered by tests. |
| Parser evolution path | Ready | Replay/Reproject exists and the History view exposes current-snapshot and recent-snapshot maintenance actions. |
| Derived metrics | Ready | Recent totals, token shares, remaining estimates, weekly estimate, and API-equivalent costs are backend-derived. |
| History cache | Ready | History page shows collection runs, snapshots, structured tables, parser warnings, derived metrics, and raw JSON detail. |
| Report queries | Ready | Reports deduplicate historical daily rows and provide chart-ready daily/client/model/window summaries. |
| Scheduler and tray runtime | Ready | Manual run, periodic run, startup run, close-to-tray, single instance, and tray status are implemented. |
| Settings | Ready | Paths, scheduler options, retention, raw response storage, startup behavior, and price profiles are persisted. |
| Storage maintenance visibility | Ready | Settings page exposes DB path, file size, schema version, table counts, raw response volume, and latest times. |
| Release build | Ready for local packaging | `portable:package` builds the release exe and stages the portable zip. |
| Dashboard UX | Mostly ready | The first screen now has MVP summary cards for status, quota, recent token usage, remaining estimate, cost, and cache state. |
| First-run UX | Mostly ready | Overview, history, report, and settings surfaces show actionable guidance for common empty/error states. |
| Portable app QA | Automated smoke ready | `smoke:portable` verifies portable settings, startup hiding, close-to-tray, and single instance behavior. |
| Documentation entry point | Ready | README now describes the current MVP state and links architecture and review docs. |

## Release Blockers

1. First-run and error states are too bare for a normal user.

   Missing auth, unsupported auth mode, expired OAuth, API failure, and database
   write failure are represented technically, but the UI should clearly say what
   happened and what the user can do next.

2. The dashboard is not yet shaped like the product.

   The backend already separates API-direct values, visualized values, derived
   local metrics, and estimates. The first screen should make that separation
   obvious while prioritizing current quota, recent token totals, remaining
   estimate, and API-equivalent cost.

3. Portable package behavior needs one manual extraction pass.

   Automated smoke covers the copied release executable, portable settings,
   hidden startup, close-to-tray, and single instance behavior. MVP readiness
   still benefits from a manual zip extraction pass in a normal user folder:
   launch, tray behavior, settings path, database path, report export path, and
   moving the folder.

4. README is stale.

   It still frames the app as Stage 1 and omits most current modules. This is
   not a runtime blocker, but it is a handoff and release blocker.

## Important Non-Blockers

- Additional researched endpoints are not required for the current MVP. The two
  core endpoints are enough for quota, token trends, client/model breakdowns,
  remaining estimates, and cost estimates.
- A polished UI skin is not required before the dashboard information hierarchy
  is corrected.
- Export, printable reports, backup, and replay maintenance UI can follow the
  first MVP if core monitoring is reliable.
- Deep pricing customization can stay basic as long as the default profile is
  visible and editable.

## Recommended Next Steps

1. Documentation alignment

   Update README from early prototype status to current MVP architecture and
   commands. Also remove stale Future Work entries from module docs where the
   work is already implemented.

2. First-run and error UX

   Add clear empty/error panels for:

   - no Codex auth file
   - unsupported `auth_mode`
   - expired or rejected OAuth
   - no snapshots yet
   - database path/write failure

3. Dashboard MVP pass

   Rebuild the overview hierarchy around:

   - current quota windows
   - latest collection status
   - today / 7-day / 30-day token totals
   - remaining estimate
   - API-equivalent cost
   - client/model summaries

4. Portable app QA

   Follow [Portable Release QA](./portable-release-qa.md) to verify startup,
   tray, scheduler, settings, data paths, and folder movement behavior.

5. Report and history refinements

   After the first screen is useful, improve report filtering, export, snapshot
   comparison, and failed run detail.

## MVP Done Definition

The MVP is ready when:

- A user with valid Codex ChatGPT OAuth can extract the portable zip, launch the
  app, collect usage, close it to tray, and keep periodic collection running.
- The overview answers usage, remaining quota, and API-equivalent cost without
  opening raw JSON.
- History can explain where the numbers came from.
- Settings can recover from path and scheduler mistakes.
- Portable smoke and portable release QA both pass.
- README and architecture docs describe the current product accurately.
