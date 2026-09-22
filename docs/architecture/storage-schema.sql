-- Codex Usage Monitor storage schema draft v7.
-- Target database: SQLite.
-- Raw JSON is intentionally stored next to normalized fields so historical data
-- can be reprocessed when upstream response shapes or local parsers change.
-- Runtime SnapshotStore v7 also creates local thread-rollup cache,
-- subscription-period calibration, and per-capability source provenance.
-- Runtime migrations live in src-tauri/src/migrations.rs.

PRAGMA foreign_keys = ON;
PRAGMA user_version = 7;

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

CREATE TABLE IF NOT EXISTS codex_thread_rollup_cache (
  thread_id TEXT PRIMARY KEY,
  rollout_path TEXT NOT NULL,
  file_size_bytes INTEGER NOT NULL,
  modified_at_ms INTEGER NOT NULL,
  input_tokens INTEGER NOT NULL DEFAULT 0,
  cached_input_tokens INTEGER NOT NULL DEFAULT 0,
  output_tokens INTEGER NOT NULL DEFAULT 0,
  reasoning_output_tokens INTEGER NOT NULL DEFAULT 0,
  total_tokens INTEGER NOT NULL DEFAULT 0,
  token_event_count INTEGER NOT NULL DEFAULT 0,
  parsed_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_codex_thread_rollup_cache_rollout
  ON codex_thread_rollup_cache (rollout_path, file_size_bytes, modified_at_ms);

CREATE TABLE IF NOT EXISTS subscription_periods (
  id TEXT PRIMARY KEY,
  chatgpt_plan TEXT NOT NULL,
  billing_period TEXT NOT NULL,
  renewal_status TEXT NOT NULL,
  source TEXT NOT NULL,
  api_period_start_at_ms INTEGER NOT NULL,
  api_period_end_at_ms INTEGER NOT NULL UNIQUE,
  effective_period_start_at_ms INTEGER NOT NULL,
  effective_period_end_at_ms INTEGER NOT NULL,
  first_observed_at_ms INTEGER NOT NULL,
  last_observed_at_ms INTEGER NOT NULL,
  last_available_at_ms INTEGER,
  calibration_status TEXT NOT NULL,
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_subscription_periods_api_start
  ON subscription_periods (api_period_start_at_ms);

CREATE INDEX IF NOT EXISTS idx_subscription_periods_effective_range
  ON subscription_periods (effective_period_start_at_ms, effective_period_end_at_ms);

CREATE TABLE IF NOT EXISTS snapshot_capability_provenance (
  snapshot_id TEXT NOT NULL,
  capability_key TEXT NOT NULL,
  provider TEXT,
  supplemental_providers_json TEXT NOT NULL DEFAULT '[]',
  transport_source TEXT NOT NULL,
  fallback_used INTEGER NOT NULL CHECK (fallback_used IN (0, 1)),
  route_status TEXT NOT NULL,
  adapter_version TEXT,
  detail TEXT,
  shadow_summary_json TEXT,
  PRIMARY KEY (snapshot_id, capability_key),
  FOREIGN KEY (snapshot_id) REFERENCES snapshots(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_snapshot_capability_provenance_capability
  ON snapshot_capability_provenance (capability_key, snapshot_id);
