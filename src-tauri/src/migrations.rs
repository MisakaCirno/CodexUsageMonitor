use rusqlite::Connection;

pub const LATEST_SCHEMA_VERSION: u16 = 8;

struct Migration {
    version: u16,
    sql: &'static str,
}

const MIGRATIONS: [Migration; 8] = [
    Migration {
        version: 1,
        sql: r#"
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
"#,
    },
    Migration {
        version: 2,
        sql: r#"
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
"#,
    },
    Migration {
        version: 3,
        sql: r#"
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
"#,
    },
    Migration {
        version: 4,
        sql: r#"
-- Compatibility marker for pre-release builds that briefly stored manual
-- subscription fields on snapshots. The current app keeps that data in
-- settings only, but it still accepts databases already stamped as v4.
"#,
    },
    Migration {
        version: 5,
        sql: r#"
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
"#,
    },
    Migration {
        version: 6,
        sql: r#"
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
"#,
    },
    Migration {
        version: 7,
        sql: r#"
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
"#,
    },
    Migration {
        version: 8,
        sql: r#"
CREATE TABLE IF NOT EXISTS codex_usage_ledger_cache (
  path TEXT PRIMARY KEY,
  file_size INTEGER NOT NULL,
  modified_ns TEXT NOT NULL,
  parser_version INTEGER NOT NULL,
  ledger_json TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS codex_thread_rollup_cache_v2 (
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
  parsed_at_ms INTEGER NOT NULL,
  cache_write_input_tokens INTEGER NOT NULL DEFAULT 0
);
"#,
    },
];

pub fn migrate(connection: &Connection) -> Result<(), String> {
    connection
        .execute_batch("PRAGMA foreign_keys = ON;")
        .map_err(|error| format!("Failed to enable SQLite foreign keys: {error}"))?;

    let mut current_version = user_version(connection)?;
    if current_version > LATEST_SCHEMA_VERSION {
        return Err(format!(
            "Database schema version {current_version} is newer than supported version {LATEST_SCHEMA_VERSION}."
        ));
    }

    for migration in MIGRATIONS {
        connection.execute_batch(migration.sql).map_err(|error| {
            format!(
                "Failed to apply schema migration v{}: {error}",
                migration.version
            )
        })?;

        if current_version < migration.version {
            set_user_version(connection, migration.version)?;
            current_version = migration.version;
        }
    }

    Ok(())
}

pub fn user_version(connection: &Connection) -> Result<u16, String> {
    let version = connection
        .query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
        .map_err(|error| format!("Failed to read SQLite user_version: {error}"))?;

    Ok(version as u16)
}

fn set_user_version(connection: &Connection, version: u16) -> Result<(), String> {
    connection
        .execute_batch(&format!("PRAGMA user_version = {version};"))
        .map_err(|error| format!("Failed to set SQLite user_version to {version}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_empty_database_to_latest_schema() {
        let connection = Connection::open_in_memory().expect("in-memory database");

        migrate(&connection).expect("migrate");

        assert_eq!(user_version(&connection), Ok(LATEST_SCHEMA_VERSION));
        assert!(table_exists(&connection, "snapshots"));
        assert!(table_exists(&connection, "endpoint_samples"));
        assert!(table_exists(&connection, "usage_windows"));
        assert!(table_exists(&connection, "derived_metric_snapshots"));
        assert!(table_exists(&connection, "collection_runs"));
        assert!(table_exists(&connection, "codex_thread_rollup_cache"));
        assert!(table_exists(&connection, "subscription_periods"));
        assert!(table_exists(&connection, "snapshot_capability_provenance"));
    }

    #[test]
    fn migrates_v1_database_to_latest_schema() {
        let connection = Connection::open_in_memory().expect("in-memory database");
        connection
            .execute_batch(MIGRATIONS[0].sql)
            .expect("v1 schema");
        set_user_version(&connection, 1).expect("set v1");

        migrate(&connection).expect("migrate");

        assert_eq!(user_version(&connection), Ok(LATEST_SCHEMA_VERSION));
        assert!(table_exists(&connection, "snapshots"));
        assert!(table_exists(&connection, "usage_windows"));
        assert!(table_exists(&connection, "parser_warnings"));
        assert!(table_exists(&connection, "collection_runs"));
        assert!(table_exists(&connection, "codex_thread_rollup_cache"));
        assert!(table_exists(&connection, "subscription_periods"));
        assert!(table_exists(&connection, "snapshot_capability_provenance"));
    }

    #[test]
    fn rejects_newer_database_schema() {
        let connection = Connection::open_in_memory().expect("in-memory database");
        set_user_version(&connection, LATEST_SCHEMA_VERSION + 1).expect("set newer version");

        let error = migrate(&connection).expect_err("newer schema should fail");

        assert!(error.contains("newer than supported"));
    }

    #[test]
    fn accepts_existing_v4_database() {
        let connection = Connection::open_in_memory().expect("in-memory database");
        connection
            .execute_batch(MIGRATIONS[0].sql)
            .expect("v1 schema");
        set_user_version(&connection, 4).expect("set v4");

        migrate(&connection).expect("migrate existing v4");

        assert_eq!(user_version(&connection), Ok(LATEST_SCHEMA_VERSION));
        assert!(table_exists(&connection, "snapshots"));
        assert!(table_exists(&connection, "codex_thread_rollup_cache"));
        assert!(table_exists(&connection, "subscription_periods"));
        assert!(table_exists(&connection, "snapshot_capability_provenance"));
    }

    #[test]
    fn v7_does_not_invent_provenance_for_existing_snapshots() {
        let connection = Connection::open_in_memory().expect("in-memory database");
        for migration in MIGRATIONS.iter().take(6) {
            connection
                .execute_batch(migration.sql)
                .expect("pre-v7 migration");
        }
        connection
            .execute(
                r#"
                INSERT INTO snapshots (
                  id, collected_at_ms, account_id, credential_status, overall_status, created_at_ms
                ) VALUES ('old-snapshot', 1, NULL, 'valid', 'success', 1)
                "#,
                [],
            )
            .expect("legacy snapshot");
        set_user_version(&connection, 6).expect("set v6");

        migrate(&connection).expect("migrate existing v6");

        let provenance_count = connection
            .query_row(
                "SELECT COUNT(*) FROM snapshot_capability_provenance",
                [],
                |row| row.get::<_, i64>(0),
            )
            .expect("provenance count");
        assert_eq!(provenance_count, 0);
    }

    fn table_exists(connection: &Connection, table_name: &str) -> bool {
        connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
                [table_name],
                |row| row.get::<_, i64>(0),
            )
            .map(|value| value == 1)
            .unwrap_or(false)
    }
}
