use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Serialize;
use std::{
    env, fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use tauri::Manager;

pub const STORAGE_SCHEMA_VERSION: u16 = 1;
pub const RAW_RESPONSE_FORMAT_VERSION: u16 = 1;
pub const DEFAULT_DATABASE_FILE_NAME: &str = "codex-usage-monitor.sqlite3";
const DATABASE_PATH_ENV: &str = "CODEX_USAGE_MONITOR_DB_PATH";

static ID_SEQUENCE: AtomicU64 = AtomicU64::new(1);

const PLANNED_TABLES: [&str; 8] = [
    "snapshots",
    "endpoint_samples",
    "usage_windows",
    "daily_usage_rows",
    "daily_client_rows",
    "daily_model_rows",
    "parser_warnings",
    "derived_metric_snapshots",
];

const SCHEMA_SQL: &str = r#"
PRAGMA foreign_keys = ON;
PRAGMA user_version = 1;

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
"#;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageFoundationStatus {
    pub schema_version: u16,
    pub raw_response_format_version: u16,
    pub database_file_name: &'static str,
    pub planned_tables: Vec<&'static str>,
}

#[derive(Debug)]
pub struct NewSnapshot {
    pub id: String,
    pub collected_at_ms: i64,
    pub account_id: Option<String>,
    pub credential_status: String,
    pub overall_status: String,
    pub created_at_ms: i64,
}

#[derive(Debug)]
pub struct NewEndpointSample {
    pub id: String,
    pub snapshot_id: String,
    pub endpoint_key: String,
    pub method: String,
    pub url: String,
    pub status_code: Option<u16>,
    pub duration_ms: i64,
    pub ok: bool,
    pub raw_json: Option<String>,
    pub error: Option<String>,
    pub parser_name: String,
    pub parser_version: u16,
    pub schema_hash: Option<String>,
    pub collected_at_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredSnapshotInfo {
    pub id: String,
    pub database_path: String,
    pub endpoint_sample_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotSummary {
    pub id: String,
    pub collected_at_ms: i64,
    pub account_id: Option<String>,
    pub credential_status: String,
    pub overall_status: String,
    pub created_at_ms: i64,
    pub endpoint_sample_count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EndpointSampleRecord {
    pub id: String,
    pub snapshot_id: String,
    pub endpoint_key: String,
    pub method: String,
    pub url: String,
    pub status_code: Option<u16>,
    pub duration_ms: i64,
    pub ok: bool,
    pub raw_json: Option<String>,
    pub error: Option<String>,
    pub parser_name: String,
    pub parser_version: u16,
    pub schema_hash: Option<String>,
    pub collected_at_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotDetail {
    pub snapshot: SnapshotSummary,
    pub endpoint_samples: Vec<EndpointSampleRecord>,
}

pub fn foundation_status() -> StorageFoundationStatus {
    StorageFoundationStatus {
        schema_version: STORAGE_SCHEMA_VERSION,
        raw_response_format_version: RAW_RESPONSE_FORMAT_VERSION,
        database_file_name: DEFAULT_DATABASE_FILE_NAME,
        planned_tables: PLANNED_TABLES.to_vec(),
    }
}

pub fn database_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    if let Some(path) = env::var_os(DATABASE_PATH_ENV) {
        return Ok(PathBuf::from(path));
    }

    app.path()
        .app_data_dir()
        .map(|path| path.join(DEFAULT_DATABASE_FILE_NAME))
        .map_err(|error| format!("Failed to resolve app data directory: {error}"))
}

pub fn next_id(prefix: &str, timestamp_ms: i64) -> String {
    let sequence = ID_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{timestamp_ms}-{sequence}")
}

pub fn write_snapshot(
    db_path: &Path,
    snapshot: &NewSnapshot,
    endpoint_samples: &[NewEndpointSample],
) -> Result<StoredSnapshotInfo, String> {
    let mut connection = open_database(db_path)?;
    initialize_schema(&connection)?;
    let transaction = connection
        .transaction()
        .map_err(|error| format!("Failed to start snapshot transaction: {error}"))?;

    transaction
        .execute(
            r#"
            INSERT INTO snapshots (
              id,
              collected_at_ms,
              account_id,
              credential_status,
              overall_status,
              created_at_ms
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            "#,
            params![
                &snapshot.id,
                snapshot.collected_at_ms,
                &snapshot.account_id,
                &snapshot.credential_status,
                &snapshot.overall_status,
                snapshot.created_at_ms
            ],
        )
        .map_err(|error| format!("Failed to insert snapshot: {error}"))?;

    for sample in endpoint_samples {
        transaction
            .execute(
                r#"
                INSERT INTO endpoint_samples (
                  id,
                  snapshot_id,
                  endpoint_key,
                  method,
                  url,
                  status_code,
                  duration_ms,
                  ok,
                  raw_json,
                  error,
                  parser_name,
                  parser_version,
                  schema_hash,
                  collected_at_ms
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                "#,
                params![
                    &sample.id,
                    &sample.snapshot_id,
                    &sample.endpoint_key,
                    &sample.method,
                    &sample.url,
                    sample.status_code.map(i64::from),
                    sample.duration_ms,
                    sample.ok,
                    &sample.raw_json,
                    &sample.error,
                    &sample.parser_name,
                    i64::from(sample.parser_version),
                    &sample.schema_hash,
                    sample.collected_at_ms
                ],
            )
            .map_err(|error| {
                format!(
                    "Failed to insert endpoint sample '{}': {error}",
                    sample.endpoint_key
                )
            })?;
    }

    transaction
        .commit()
        .map_err(|error| format!("Failed to commit snapshot transaction: {error}"))?;

    Ok(StoredSnapshotInfo {
        id: snapshot.id.clone(),
        database_path: db_path.display().to_string(),
        endpoint_sample_count: endpoint_samples.len(),
    })
}

pub fn list_snapshots(db_path: &Path, limit: u32) -> Result<Vec<SnapshotSummary>, String> {
    let connection = open_database(db_path)?;
    initialize_schema(&connection)?;
    let limit = i64::from(limit.clamp(1, 500));
    let mut statement = connection
        .prepare(
            r#"
            SELECT
              s.id,
              s.collected_at_ms,
              s.account_id,
              s.credential_status,
              s.overall_status,
              s.created_at_ms,
              COUNT(e.id) AS endpoint_sample_count
            FROM snapshots s
            LEFT JOIN endpoint_samples e ON e.snapshot_id = s.id
            GROUP BY s.id
            ORDER BY s.collected_at_ms DESC
            LIMIT ?1
            "#,
        )
        .map_err(|error| format!("Failed to prepare snapshot list query: {error}"))?;

    let rows = statement
        .query_map(params![limit], snapshot_summary_from_row)
        .map_err(|error| format!("Failed to query snapshots: {error}"))?;

    collect_rows(rows, "snapshot list")
}

pub fn get_snapshot_detail(
    db_path: &Path,
    snapshot_id: &str,
) -> Result<Option<SnapshotDetail>, String> {
    let connection = open_database(db_path)?;
    initialize_schema(&connection)?;

    let snapshot = connection
        .query_row(
            r#"
            SELECT
              s.id,
              s.collected_at_ms,
              s.account_id,
              s.credential_status,
              s.overall_status,
              s.created_at_ms,
              COUNT(e.id) AS endpoint_sample_count
            FROM snapshots s
            LEFT JOIN endpoint_samples e ON e.snapshot_id = s.id
            WHERE s.id = ?1
            GROUP BY s.id
            "#,
            params![snapshot_id],
            snapshot_summary_from_row,
        )
        .optional()
        .map_err(|error| format!("Failed to query snapshot detail: {error}"))?;

    let Some(snapshot) = snapshot else {
        return Ok(None);
    };

    let mut statement = connection
        .prepare(
            r#"
            SELECT
              id,
              snapshot_id,
              endpoint_key,
              method,
              url,
              status_code,
              duration_ms,
              ok,
              raw_json,
              error,
              parser_name,
              parser_version,
              schema_hash,
              collected_at_ms
            FROM endpoint_samples
            WHERE snapshot_id = ?1
            ORDER BY endpoint_key ASC
            "#,
        )
        .map_err(|error| format!("Failed to prepare endpoint sample query: {error}"))?;

    let rows = statement
        .query_map(params![snapshot_id], endpoint_sample_from_row)
        .map_err(|error| format!("Failed to query endpoint samples: {error}"))?;

    Ok(Some(SnapshotDetail {
        snapshot,
        endpoint_samples: collect_rows(rows, "endpoint samples")?,
    }))
}

fn open_database(db_path: &Path) -> Result<Connection, String> {
    if let Some(parent) = db_path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            format!(
                "Failed to create database directory '{}': {error}",
                parent.display()
            )
        })?;
    }

    Connection::open(db_path)
        .map_err(|error| format!("Failed to open database '{}': {error}", db_path.display()))
}

fn initialize_schema(connection: &Connection) -> Result<(), String> {
    connection
        .execute_batch(SCHEMA_SQL)
        .map_err(|error| format!("Failed to initialize storage schema: {error}"))
}

fn snapshot_summary_from_row(row: &Row<'_>) -> rusqlite::Result<SnapshotSummary> {
    Ok(SnapshotSummary {
        id: row.get(0)?,
        collected_at_ms: row.get(1)?,
        account_id: row.get(2)?,
        credential_status: row.get(3)?,
        overall_status: row.get(4)?,
        created_at_ms: row.get(5)?,
        endpoint_sample_count: row.get(6)?,
    })
}

fn endpoint_sample_from_row(row: &Row<'_>) -> rusqlite::Result<EndpointSampleRecord> {
    let status_code: Option<i64> = row.get(5)?;
    let parser_version: i64 = row.get(11)?;

    Ok(EndpointSampleRecord {
        id: row.get(0)?,
        snapshot_id: row.get(1)?,
        endpoint_key: row.get(2)?,
        method: row.get(3)?,
        url: row.get(4)?,
        status_code: status_code.map(|value| value as u16),
        duration_ms: row.get(6)?,
        ok: row.get(7)?,
        raw_json: row.get(8)?,
        error: row.get(9)?,
        parser_name: row.get(10)?,
        parser_version: parser_version as u16,
        schema_hash: row.get(12)?,
        collected_at_ms: row.get(13)?,
    })
}

fn collect_rows<T>(
    rows: rusqlite::MappedRows<'_, impl FnMut(&Row<'_>) -> rusqlite::Result<T>>,
    context: &str,
) -> Result<Vec<T>, String> {
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| format!("Failed to collect {context}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foundation_status_tracks_raw_response_storage_tables() {
        let status = foundation_status();

        assert_eq!(status.schema_version, 1);
        assert_eq!(status.raw_response_format_version, 1);
        assert!(status.planned_tables.contains(&"snapshots"));
        assert!(status.planned_tables.contains(&"endpoint_samples"));
        assert!(status.planned_tables.contains(&"parser_warnings"));
    }

    #[test]
    fn writes_and_reads_raw_snapshot_samples() {
        let connection = Connection::open_in_memory().expect("in-memory database");
        initialize_schema(&connection).expect("schema");
        let db_path = temp_database_path("snapshot-store-test.sqlite3");
        let _ = fs::remove_file(&db_path);

        let snapshot = NewSnapshot {
            id: "snapshot-test".to_string(),
            collected_at_ms: 1_800_000_000_000,
            account_id: Some("acct_123".to_string()),
            credential_status: "valid".to_string(),
            overall_status: "success".to_string(),
            created_at_ms: 1_800_000_000_001,
        };
        let samples = vec![NewEndpointSample {
            id: "sample-test".to_string(),
            snapshot_id: snapshot.id.clone(),
            endpoint_key: "wham_usage".to_string(),
            method: "GET".to_string(),
            url: "https://example.test/usage".to_string(),
            status_code: Some(200),
            duration_ms: 123,
            ok: true,
            raw_json: Some(r#"{"ok":true}"#.to_string()),
            error: None,
            parser_name: "wham_usage".to_string(),
            parser_version: 1,
            schema_hash: None,
            collected_at_ms: snapshot.collected_at_ms,
        }];

        let stored = write_snapshot(&db_path, &snapshot, &samples).expect("write snapshot");
        assert_eq!(stored.endpoint_sample_count, 1);

        let summaries = list_snapshots(&db_path, 20).expect("list snapshots");
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].id, "snapshot-test");
        assert_eq!(summaries[0].endpoint_sample_count, 1);

        let detail = get_snapshot_detail(&db_path, "snapshot-test")
            .expect("snapshot detail")
            .expect("snapshot exists");
        assert_eq!(detail.endpoint_samples.len(), 1);
        assert_eq!(
            detail.endpoint_samples[0].raw_json.as_deref(),
            Some(r#"{"ok":true}"#)
        );

        let _ = fs::remove_file(db_path);
    }

    fn temp_database_path(file_name: &str) -> PathBuf {
        env::temp_dir().join(file_name)
    }
}
