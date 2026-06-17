use serde::Serialize;
use std::{fs, path::Path};

use crate::storage::{UsageReport, UsageReportRange};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageReportExport {
    pub file_name: String,
    pub mime_type: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedUsageReportExport {
    pub file_name: String,
    pub file_path: String,
    pub mime_type: String,
    pub byte_count: u64,
}

pub fn export_usage_report(
    report: &UsageReport,
    format: &str,
) -> Result<UsageReportExport, String> {
    match format {
        "markdown" => Ok(UsageReportExport {
            file_name: export_file_name(&report.range, "md"),
            mime_type: "text/markdown;charset=utf-8".to_string(),
            content: export_markdown(report),
        }),
        "csv" => Ok(UsageReportExport {
            file_name: export_file_name(&report.range, "csv"),
            mime_type: "text/csv;charset=utf-8".to_string(),
            content: export_csv(report),
        }),
        other => Err(format!(
            "Unsupported report export format '{other}'. Expected 'markdown' or 'csv'."
        )),
    }
}

pub fn save_usage_report_export(
    report: &UsageReport,
    format: &str,
    export_dir: &Path,
) -> Result<SavedUsageReportExport, String> {
    let export = export_usage_report(report, format)?;
    fs::create_dir_all(export_dir).map_err(|error| {
        format!(
            "Failed to create report export directory '{}': {error}",
            export_dir.display()
        )
    })?;

    let file_path = export_dir.join(&export.file_name);
    fs::write(&file_path, export.content.as_bytes()).map_err(|error| {
        format!(
            "Failed to write report export '{}': {error}",
            file_path.display()
        )
    })?;
    let byte_count = fs::metadata(&file_path)
        .map(|metadata| metadata.len())
        .unwrap_or(export.content.len() as u64);

    Ok(SavedUsageReportExport {
        file_name: export.file_name,
        file_path: display_path(&file_path),
        mime_type: export.mime_type,
        byte_count,
    })
}

fn export_markdown(report: &UsageReport) -> String {
    let mut output = String::new();
    let success_percent = percent_ratio(
        report.snapshot_stats.success_snapshots,
        report.snapshot_stats.total_snapshots,
    );

    output.push_str("# Codex Usage Report\n\n");
    output.push_str(&format!("Range: {}\n\n", range_label(&report.range)));
    output.push_str("## Summary\n\n");
    output.push_str("| Metric | Value |\n");
    output.push_str("| --- | ---: |\n");
    output.push_str(&format!(
        "| Snapshots | {} |\n",
        report.snapshot_stats.total_snapshots
    ));
    output.push_str(&format!(
        "| Successful snapshots | {} ({}) |\n",
        report.snapshot_stats.success_snapshots, success_percent
    ));
    output.push_str(&format!(
        "| Partial failure snapshots | {} |\n",
        report.snapshot_stats.partial_failure_snapshots
    ));
    output.push_str(&format!(
        "| Failed snapshots | {} |\n",
        report.snapshot_stats.failed_snapshots
    ));
    output.push_str(&format!("| Daily rows | {} |\n", report.daily_totals.len()));
    output.push_str(&format!(
        "| Client rows | {} |\n",
        report.client_totals.len()
    ));
    output.push_str(&format!(
        "| Model rows | {} |\n\n",
        report.model_totals.len()
    ));

    output.push_str("## Latest Quota Windows\n\n");
    if report.latest_usage_windows.is_empty() {
        output.push_str("_No cached quota windows._\n\n");
    } else {
        output.push_str(
            "| Window | Used Percent | Limit Seconds | Reset At Ms | Source Snapshot |\n",
        );
        output.push_str("| --- | ---: | ---: | ---: | --- |\n");
        for window in &report.latest_usage_windows {
            output.push_str(&format!(
                "| {} | {} | {} | {} | {} |\n",
                markdown_cell(&window.window_key),
                optional_percent(window.used_percent),
                optional_i64(window.limit_window_seconds),
                optional_i64(window.reset_at_ms),
                markdown_cell(&window.source_snapshot_id)
            ));
        }
        output.push('\n');
    }

    output.push_str("## Daily Totals\n\n");
    if report.daily_totals.is_empty() {
        output.push_str("_No daily usage rows._\n\n");
    } else {
        output.push_str("| Date | Tokens | Uncached Input | Cached Input | Output | Turns | Credits | Source Snapshot |\n");
        output.push_str("| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |\n");
        for row in &report.daily_totals {
            output.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} | {} | {} |\n",
                markdown_cell(&row.usage_date),
                row.text_total_tokens,
                row.uncached_text_input_tokens,
                row.cached_text_input_tokens,
                row.text_output_tokens,
                row.turns,
                decimal(row.credits),
                markdown_cell(&row.source_snapshot_id)
            ));
        }
        output.push('\n');
    }

    output.push_str("## Client Totals\n\n");
    if report.client_totals.is_empty() {
        output.push_str("_No client usage rows._\n\n");
    } else {
        output.push_str("| Client | Days | First Date | Last Date | Tokens | Turns | Credits |\n");
        output.push_str("| --- | ---: | --- | --- | ---: | ---: | ---: |\n");
        for row in &report.client_totals {
            output.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} | {} |\n",
                markdown_cell(&row.client_id),
                row.days,
                markdown_cell(&row.first_date),
                markdown_cell(&row.last_date),
                row.text_total_tokens,
                row.turns,
                decimal(row.credits)
            ));
        }
        output.push('\n');
    }

    output.push_str("## Model Totals\n\n");
    if report.model_totals.is_empty() {
        output.push_str("_No model usage rows._\n");
    } else {
        output.push_str("| Model | Days | First Date | Last Date | Turns | Credits |\n");
        output.push_str("| --- | ---: | --- | --- | ---: | ---: |\n");
        for row in &report.model_totals {
            output.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} |\n",
                markdown_cell(&row.model),
                row.days,
                markdown_cell(&row.first_date),
                markdown_cell(&row.last_date),
                row.turns,
                decimal(row.credits)
            ));
        }
    }

    output
}

fn display_path(path: &Path) -> String {
    path.display().to_string()
}

fn export_csv(report: &UsageReport) -> String {
    let mut output = String::new();
    push_csv_row(
        &mut output,
        &[
            "section",
            "usage_date",
            "client_id",
            "model",
            "window_key",
            "source_snapshot_id",
            "source_collected_at_ms",
            "days",
            "first_date",
            "last_date",
            "used_percent",
            "limit_window_seconds",
            "reset_at_ms",
            "users",
            "threads",
            "turns",
            "credits",
            "uncached_text_input_tokens",
            "cached_text_input_tokens",
            "text_output_tokens",
            "text_total_tokens",
            "parser_version",
        ],
    );

    for row in &report.daily_totals {
        push_csv_row(
            &mut output,
            &[
                "daily",
                &row.usage_date,
                "",
                "",
                "",
                &row.source_snapshot_id,
                &row.source_collected_at_ms.to_string(),
                "",
                "",
                "",
                "",
                "",
                "",
                &row.users.to_string(),
                &row.threads.to_string(),
                &row.turns.to_string(),
                &decimal(row.credits),
                &row.uncached_text_input_tokens.to_string(),
                &row.cached_text_input_tokens.to_string(),
                &row.text_output_tokens.to_string(),
                &row.text_total_tokens.to_string(),
                "",
            ],
        );
    }

    for row in &report.client_totals {
        push_csv_row(
            &mut output,
            &[
                "client",
                "",
                &row.client_id,
                "",
                "",
                "",
                "",
                &row.days.to_string(),
                &row.first_date,
                &row.last_date,
                "",
                "",
                "",
                &row.users.to_string(),
                &row.threads.to_string(),
                &row.turns.to_string(),
                &decimal(row.credits),
                &row.uncached_text_input_tokens.to_string(),
                &row.cached_text_input_tokens.to_string(),
                &row.text_output_tokens.to_string(),
                &row.text_total_tokens.to_string(),
                "",
            ],
        );
    }

    for row in &report.model_totals {
        push_csv_row(
            &mut output,
            &[
                "model",
                "",
                "",
                &row.model,
                "",
                "",
                "",
                &row.days.to_string(),
                &row.first_date,
                &row.last_date,
                "",
                "",
                "",
                &row.users.to_string(),
                &row.threads.to_string(),
                &row.turns.to_string(),
                &decimal(row.credits),
                "",
                "",
                "",
                "",
                "",
            ],
        );
    }

    for row in &report.latest_usage_windows {
        push_csv_row(
            &mut output,
            &[
                "usage_window",
                "",
                "",
                "",
                &row.window_key,
                &row.source_snapshot_id,
                &row.source_collected_at_ms.to_string(),
                "",
                "",
                "",
                &optional_f64(row.used_percent),
                &optional_i64(row.limit_window_seconds),
                &optional_i64(row.reset_at_ms),
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                &row.parser_version.to_string(),
            ],
        );
    }

    output
}

fn push_csv_row(output: &mut String, fields: &[&str]) {
    let row = fields
        .iter()
        .map(|field| csv_cell(field))
        .collect::<Vec<_>>()
        .join(",");
    output.push_str(&row);
    output.push('\n');
}

fn csv_cell(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn markdown_cell(value: &str) -> String {
    value.replace('|', "\\|").replace('\n', " ")
}

fn export_file_name(range: &UsageReportRange, extension: &str) -> String {
    format!("codex-usage-report-{}.{}", range_slug(range), extension)
}

fn range_label(range: &UsageReportRange) -> String {
    match (&range.from_date, &range.to_date) {
        (Some(from), Some(to)) => format!("{from} to {to}"),
        (Some(from), None) => format!("from {from}"),
        (None, Some(to)) => format!("to {to}"),
        (None, None) => "all dates".to_string(),
    }
}

fn range_slug(range: &UsageReportRange) -> String {
    match (&range.from_date, &range.to_date) {
        (Some(from), Some(to)) => format!("{from}_to_{to}"),
        (Some(from), None) => format!("from_{from}"),
        (None, Some(to)) => format!("to_{to}"),
        (None, None) => "all".to_string(),
    }
}

fn optional_i64(value: Option<i64>) -> String {
    value.map(|value| value.to_string()).unwrap_or_default()
}

fn optional_f64(value: Option<f64>) -> String {
    value.map(decimal).unwrap_or_default()
}

fn optional_percent(value: Option<f64>) -> String {
    value
        .map(|value| format!("{}%", decimal(value)))
        .unwrap_or_else(|| "-".to_string())
}

fn percent_ratio(part: i64, total: i64) -> String {
    if total <= 0 {
        return "-".to_string();
    }

    format!("{}%", decimal(part as f64 / total as f64 * 100.0))
}

fn decimal(value: f64) -> String {
    let rounded = format!("{value:.4}");
    rounded
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{
        ReportClientUsageTotal, ReportDailyUsageTotal, ReportModelUsageTotal, ReportSnapshotStats,
        ReportUsageWindow, UsageReport, UsageReportRange,
    };
    use std::{env, fs};

    #[test]
    fn exports_markdown_report_sections() {
        let report = fixture_report();
        let exported = export_usage_report(&report, "markdown").expect("markdown export");

        assert_eq!(
            exported.file_name,
            "codex-usage-report-2026-06-01_to_2026-06-17.md"
        );
        assert!(exported.content.contains("# Codex Usage Report"));
        assert!(exported.content.contains("## Daily Totals"));
        assert!(exported.content.contains("| 2026-06-17 | 300 |"));
        assert!(exported.content.contains("gpt-5"));
    }

    #[test]
    fn exports_csv_with_quoted_cells() {
        let mut report = fixture_report();
        report.client_totals[0].client_id = "codex,cli".to_string();
        let exported = export_usage_report(&report, "csv").expect("csv export");

        assert_eq!(
            exported.file_name,
            "codex-usage-report-2026-06-01_to_2026-06-17.csv"
        );
        assert!(exported.content.starts_with("section,usage_date"));
        assert!(exported.content.contains("daily,2026-06-17"));
        assert!(exported.content.contains("\"codex,cli\""));
        assert!(exported.content.contains("usage_window"));
    }

    #[test]
    fn rejects_unknown_export_format() {
        let error = export_usage_report(&fixture_report(), "pdf").expect_err("unsupported format");

        assert!(error.contains("Unsupported report export format"));
    }

    #[test]
    fn save_report_export_writes_file() {
        let export_dir = env::temp_dir().join("codex-usage-monitor-report-export-test");
        let _ = fs::remove_dir_all(&export_dir);

        let saved = save_usage_report_export(&fixture_report(), "markdown", &export_dir)
            .expect("save export");
        let content = fs::read_to_string(export_dir.join(&saved.file_name)).expect("read export");

        assert_eq!(
            saved.file_name,
            "codex-usage-report-2026-06-01_to_2026-06-17.md"
        );
        assert!(saved.file_path.ends_with(&saved.file_name));
        assert!(saved.byte_count > 0);
        assert!(content.contains("# Codex Usage Report"));

        let _ = fs::remove_dir_all(export_dir);
    }

    fn fixture_report() -> UsageReport {
        UsageReport {
            range: UsageReportRange {
                from_date: Some("2026-06-01".to_string()),
                to_date: Some("2026-06-17".to_string()),
                top_n: 10,
            },
            snapshot_stats: ReportSnapshotStats {
                total_snapshots: 2,
                success_snapshots: 2,
                partial_failure_snapshots: 0,
                failed_snapshots: 0,
                first_collected_at_ms: Some(1_800_000_000_000),
                last_collected_at_ms: Some(1_800_086_400_000),
            },
            latest_snapshot: None,
            latest_usage_windows: vec![ReportUsageWindow {
                source_snapshot_id: "snapshot-2".to_string(),
                source_collected_at_ms: 1_800_086_400_000,
                window_key: "primary".to_string(),
                used_percent: Some(42.5),
                limit_window_seconds: Some(18_000),
                reset_at: None,
                reset_at_ms: Some(1_800_087_000_000),
                reset_after_seconds: None,
                parser_version: 1,
            }],
            daily_totals: vec![ReportDailyUsageTotal {
                usage_date: "2026-06-17".to_string(),
                source_snapshot_id: "snapshot-2".to_string(),
                source_collected_at_ms: 1_800_086_400_000,
                users: 1,
                threads: 2,
                turns: 3,
                credits: 4.5,
                uncached_text_input_tokens: 100,
                cached_text_input_tokens: 50,
                text_output_tokens: 150,
                text_total_tokens: 300,
            }],
            client_totals: vec![ReportClientUsageTotal {
                client_id: "codex".to_string(),
                days: 1,
                first_date: "2026-06-17".to_string(),
                last_date: "2026-06-17".to_string(),
                users: 1,
                threads: 2,
                turns: 3,
                credits: 4.5,
                uncached_text_input_tokens: 100,
                cached_text_input_tokens: 50,
                text_output_tokens: 150,
                text_total_tokens: 300,
            }],
            model_totals: vec![ReportModelUsageTotal {
                model: "gpt-5".to_string(),
                days: 1,
                first_date: "2026-06-17".to_string(),
                last_date: "2026-06-17".to_string(),
                users: 1,
                threads: 2,
                turns: 3,
                credits: 4.5,
            }],
        }
    }
}
