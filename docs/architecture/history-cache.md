# History Cache

The History Cache is the product surface built on top of `SnapshotStore`. It lets
users inspect past collection batches and raw endpoint samples.

## Responsibilities

- List collection snapshots.
- Show per-endpoint status for each snapshot.
- Show parsed values and parser warnings for each endpoint sample.
- Allow drilling into raw JSON for debugging and future audits.
- Feed long-term charts and reports.

## Non-Responsibilities

- Sending new requests.
- Parsing raw JSON.
- Defining formulas.
- Replacing the raw storage layer.

## Recommended UI Shape

Use a table plus detail panel:

- Table for scanning snapshots:
  - collected time
  - overall status
  - endpoint status
  - primary/secondary used percent
  - latest daily date
  - latest daily tokens
  - parser warning count
- Detail panel for:
  - endpoint raw JSON
  - parsed fields
  - warnings
  - derived metrics

## Current Implementation

Current history commands:

- `list_snapshots`
- `get_snapshot_detail`

`get_snapshot_detail` returns:

- snapshot metadata
- raw endpoint samples
- projected usage windows
- projected daily usage rows
- projected daily client rows
- projected daily model rows
- parser warnings
- derived metric snapshots

The frontend history page displays structured projection data before raw JSON so
normal inspection does not require expanding full endpoint responses.

Trend and report summaries are provided by
[Report Queries](./report-queries.md), which deduplicate repeated historical API
rows before aggregation.

## Future Work

- Add export path for report generation.
