-- Codex Usage Monitor storage schema draft v4.
-- Target database: SQLite.
-- Raw JSON is intentionally stored next to normalized fields so historical data
-- can be reprocessed when upstream response shapes or local parsers change.
-- Runtime SnapshotStore v4 creates raw, normalized, warning, derived metric,
-- and collection run log tables.
-- v4 is a compatibility marker only; it has no table changes beyond this v3
-- schema shape.
-- Runtime migrations live in src-tauri/src/migrations.rs.

PRAGMA foreign_keys = ON;
PRAGMA user_version = 4;

CREATE TABLE IF NOT EXISTS snapshots (
  id TEXT PRIMARY KEY,
  collected_at_ms INTEGER NOT NULL,
  account_id TEXT,
  credential_status TEXT NOT NULL,
  overall_status TEXT NOT NULL,
  created_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_snapshots_collected_at
  ON snapshots (collected_at_ms);

CREATE TABLE IF NOT EXISTS endpoint_samples (
  id TEXT PRIMARY KEY,
  snapshot_id TEXT NOT NULL,
  endpoint_key TEXT NOT NULL,
  method TEXT NOT NULL,
  url TEXT NOT NULL,
  status_code INTEGER,
  duration_ms INTEGER NOT NULL,
  ok INTEGER NOT NULL,
  raw_json TEXT,
  error TEXT,
  parser_name TEXT NOT NULL,
  parser_version INTEGER NOT NULL,
  schema_hash TEXT,
  collected_at_ms INTEGER NOT NULL,
  FOREIGN KEY (snapshot_id) REFERENCES snapshots(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_endpoint_samples_snapshot
  ON endpoint_samples (snapshot_id);

CREATE INDEX IF NOT EXISTS idx_endpoint_samples_key_time
  ON endpoint_samples (endpoint_key, collected_at_ms);

CREATE TABLE IF NOT EXISTS collection_runs (
  id TEXT PRIMARY KEY,
  trigger TEXT NOT NULL,
  started_at_ms INTEGER NOT NULL,
  finished_at_ms INTEGER,
  success INTEGER,
  snapshot_id TEXT,
  error TEXT,
  created_at_ms INTEGER NOT NULL,
  FOREIGN KEY (snapshot_id) REFERENCES snapshots(id) ON DELETE SET NULL
);

CREATE INDEX IF NOT EXISTS idx_collection_runs_started_at
  ON collection_runs (started_at_ms);

CREATE INDEX IF NOT EXISTS idx_collection_runs_trigger_started_at
  ON collection_runs (trigger, started_at_ms);

CREATE TABLE IF NOT EXISTS usage_windows (
  snapshot_id TEXT NOT NULL,
  endpoint_sample_id TEXT NOT NULL,
  window_key TEXT NOT NULL,
  used_percent REAL,
  limit_window_seconds INTEGER,
  reset_at INTEGER,
  reset_at_ms INTEGER,
  reset_after_seconds INTEGER,
  parser_version INTEGER NOT NULL,
  PRIMARY KEY (snapshot_id, window_key),
  FOREIGN KEY (snapshot_id) REFERENCES snapshots(id) ON DELETE CASCADE,
  FOREIGN KEY (endpoint_sample_id) REFERENCES endpoint_samples(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS daily_usage_rows (
  snapshot_id TEXT NOT NULL,
  endpoint_sample_id TEXT NOT NULL,
  usage_date TEXT NOT NULL,
  users INTEGER NOT NULL DEFAULT 0,
  threads INTEGER NOT NULL DEFAULT 0,
  turns INTEGER NOT NULL DEFAULT 0,
  credits REAL NOT NULL DEFAULT 0,
  uncached_text_input_tokens INTEGER NOT NULL DEFAULT 0,
  cached_text_input_tokens INTEGER NOT NULL DEFAULT 0,
  text_output_tokens INTEGER NOT NULL DEFAULT 0,
  text_total_tokens INTEGER NOT NULL DEFAULT 0,
  parser_version INTEGER NOT NULL,
  PRIMARY KEY (snapshot_id, usage_date),
  FOREIGN KEY (snapshot_id) REFERENCES snapshots(id) ON DELETE CASCADE,
  FOREIGN KEY (endpoint_sample_id) REFERENCES endpoint_samples(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_daily_usage_rows_date
  ON daily_usage_rows (usage_date);

CREATE TABLE IF NOT EXISTS daily_client_rows (
  snapshot_id TEXT NOT NULL,
  endpoint_sample_id TEXT NOT NULL,
  usage_date TEXT NOT NULL,
  client_id TEXT NOT NULL,
  users INTEGER NOT NULL DEFAULT 0,
  threads INTEGER NOT NULL DEFAULT 0,
  turns INTEGER NOT NULL DEFAULT 0,
  credits REAL NOT NULL DEFAULT 0,
  uncached_text_input_tokens INTEGER NOT NULL DEFAULT 0,
  cached_text_input_tokens INTEGER NOT NULL DEFAULT 0,
  text_output_tokens INTEGER NOT NULL DEFAULT 0,
  text_total_tokens INTEGER NOT NULL DEFAULT 0,
  parser_version INTEGER NOT NULL,
  PRIMARY KEY (snapshot_id, usage_date, client_id),
  FOREIGN KEY (snapshot_id) REFERENCES snapshots(id) ON DELETE CASCADE,
  FOREIGN KEY (endpoint_sample_id) REFERENCES endpoint_samples(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS daily_model_rows (
  snapshot_id TEXT NOT NULL,
  endpoint_sample_id TEXT NOT NULL,
  usage_date TEXT NOT NULL,
  model TEXT NOT NULL,
  users INTEGER NOT NULL DEFAULT 0,
  threads INTEGER NOT NULL DEFAULT 0,
  turns INTEGER NOT NULL DEFAULT 0,
  credits REAL NOT NULL DEFAULT 0,
  parser_version INTEGER NOT NULL,
  PRIMARY KEY (snapshot_id, usage_date, model),
  FOREIGN KEY (snapshot_id) REFERENCES snapshots(id) ON DELETE CASCADE,
  FOREIGN KEY (endpoint_sample_id) REFERENCES endpoint_samples(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS parser_warnings (
  id TEXT PRIMARY KEY,
  endpoint_sample_id TEXT NOT NULL,
  parser_name TEXT NOT NULL,
  parser_version INTEGER NOT NULL,
  warning_key TEXT NOT NULL,
  message TEXT NOT NULL,
  json_path TEXT,
  created_at_ms INTEGER NOT NULL,
  FOREIGN KEY (endpoint_sample_id) REFERENCES endpoint_samples(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_parser_warnings_sample
  ON parser_warnings (endpoint_sample_id);

CREATE TABLE IF NOT EXISTS derived_metric_snapshots (
  snapshot_id TEXT NOT NULL,
  metric_key TEXT NOT NULL,
  metric_value_json TEXT NOT NULL,
  formula_name TEXT NOT NULL,
  formula_version INTEGER NOT NULL,
  created_at_ms INTEGER NOT NULL,
  PRIMARY KEY (snapshot_id, metric_key, formula_name, formula_version),
  FOREIGN KEY (snapshot_id) REFERENCES snapshots(id) ON DELETE CASCADE
);
