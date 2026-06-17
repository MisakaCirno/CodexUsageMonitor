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

## Future Work

- Implement SQLite-backed snapshot list query.
- Implement endpoint sample detail query.
- Add export path for report generation.

