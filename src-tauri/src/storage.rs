use serde::Serialize;

pub const STORAGE_SCHEMA_VERSION: u16 = 1;
pub const RAW_RESPONSE_FORMAT_VERSION: u16 = 1;
pub const DEFAULT_DATABASE_FILE_NAME: &str = "codex-usage-monitor.sqlite3";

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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageFoundationStatus {
    pub schema_version: u16,
    pub raw_response_format_version: u16,
    pub database_file_name: &'static str,
    pub planned_tables: Vec<&'static str>,
}

pub fn foundation_status() -> StorageFoundationStatus {
    StorageFoundationStatus {
        schema_version: STORAGE_SCHEMA_VERSION,
        raw_response_format_version: RAW_RESPONSE_FORMAT_VERSION,
        database_file_name: DEFAULT_DATABASE_FILE_NAME,
        planned_tables: PLANNED_TABLES.to_vec(),
    }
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
}
