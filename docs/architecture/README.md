# Architecture Map

This directory is the architecture entry point for Codex Usage Monitor. The
Mermaid map gives a quick shape of the project; the linked map below it is the
canonical navigation because Markdown links are stable on GitHub.

## Visual Map

```mermaid
mindmap
  root((Codex Usage Monitor))
    Foundation
      App Identity
      Product Goals
      Data Flow
      Versioning
      Settings Store
      Background Scheduler
      Notification Center
      Tray Runtime
      Startup Runtime
      Usage Trends
      Localization
    Collection
      Credential Provider
      Endpoint Registry
      API Client
      Data Sources And Automatic Routing
      Collection Plan
      History Sync
    Data Processing
      Parser Contract
      Snapshot Projector
      Replay And Reproject
      Derived Metric Engine
    Storage
      Schema Migrations
      Snapshot Store
      Collection Run Log
      Storage Diagnostics
      Raw Endpoint Samples
      Structured Parsed Rows
      Parser Warnings
    Product Surfaces
      Dashboard Boundary
      History Cache
      Report Queries
      Reports
    Research
      Request Analysis
```

## Linked Map

- [Foundation](./foundation.md)
  - Product goals
  - End-to-end data flow
  - Versioning strategy
  - Initial build order
- [App Identity](./app-identity.md)
  - Tauri product name, bundle identifier, and release identity policy
- [Settings Store](./settings-store.md)
  - User-controlled paths, refresh options, retention, and price profiles
- [Background Scheduler](./scheduler.md)
  - Periodic collection state, startup behavior, and scheduler commands
- [Notification Center](./notification-center.md)
  - Local notification records, cooldown, and runtime inspection
- [Tray Runtime](./tray-runtime.md)
  - System tray menu, close-to-tray behavior, and runtime entry points
- [Startup Runtime](./startup-runtime.md)
  - Autostart synchronization and start-minimized behavior
- [Usage Trends](./usage-trends.md)
  - Daily burn summaries and quota depletion estimates from cached history
- [Localization](./localization.md)
  - UI locale settings and translation key migration policy
- Collection
  - [Credential Provider](./credential-provider.md)
  - [Endpoint Registry](./endpoint-registry.md)
  - [API Client](./api-client.md)
  - [Data Sources And Automatic Routing](./data-sources.md)
  - [Collection Plan](./collection-plan.md)
  - [History Sync](./history-sync.md)
- Data Processing
  - [Parser Contract](./parser-contract.md)
  - [Snapshot Projector](./snapshot-projector.md)
  - [Replay And Reproject](./replay-reproject.md)
  - [Derived Metric Engine](./derived-metric-engine.md)
- Storage
  - [Schema Migrations](./schema-migrations.md)
  - [Snapshot Store](./snapshot-store.md)
  - [Collection Run Log](./collection-run-log.md)
  - [Storage Diagnostics](./storage-diagnostics.md)
  - [SQLite Schema Draft](./storage-schema.sql)
- Product Surfaces
  - [Frontend Boundary](./frontend-boundary.md)
  - [History Cache](./history-cache.md)
  - [Report Queries](./report-queries.md)
  - [Local JSONL Statistics](./local-jsonl-statistics.md)
- Research
  - [Request Analysis](../request-analysis/README.md)

## Module Rule

Each major module should have a Markdown document that answers:

- What does this module own?
- What does it explicitly not own?
- What are its inputs and outputs?
- What versioning or migration rules apply?
- Which source files currently implement it?

If a module grows enough to need sub-pages, keep the top-level module document as
the index and link sub-pages from there.
