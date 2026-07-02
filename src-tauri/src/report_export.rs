use serde::Serialize;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{
    storage::{UsageReport, UsageReportRange},
    trends::UsageTrends,
};

const TREND_CSV_FIELD_COUNT: usize = 16;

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

#[allow(dead_code)]
pub fn export_usage_report(
    report: &UsageReport,
    format: &str,
) -> Result<UsageReportExport, String> {
    export_usage_report_with_trends(report, None, format)
}

pub fn export_usage_report_with_trends(
    report: &UsageReport,
    trends: Option<&UsageTrends>,
    format: &str,
) -> Result<UsageReportExport, String> {
    match format {
        "markdown" => Ok(UsageReportExport {
            file_name: export_file_name(&report.range, "md"),
            mime_type: "text/markdown;charset=utf-8".to_string(),
            content: export_markdown(report, trends),
        }),
        "csv" => Ok(UsageReportExport {
            file_name: export_file_name(&report.range, "csv"),
            mime_type: "text/csv;charset=utf-8".to_string(),
            content: export_csv(report, trends),
        }),
        other => Err(format!(
            "Unsupported report export format '{other}'. Expected 'markdown' or 'csv'."
        )),
    }
}

#[allow(dead_code)]
pub fn save_usage_report_export(
    report: &UsageReport,
    format: &str,
    export_dir: &Path,
) -> Result<SavedUsageReportExport, String> {
    let export = export_usage_report(report, format)?;
    save_export_file(export, export_dir)
}

pub fn save_usage_report_export_with_trends(
    report: &UsageReport,
    trends: Option<&UsageTrends>,
    format: &str,
    export_dir: &Path,
) -> Result<SavedUsageReportExport, String> {
    let export = export_usage_report_with_trends(report, trends, format)?;
    save_export_file(export, export_dir)
}

fn save_export_file(
    export: UsageReportExport,
    export_dir: &Path,
) -> Result<SavedUsageReportExport, String> {
    validate_export_file_name(&export.file_name)?;
    fs::create_dir_all(export_dir).map_err(|error| {
        format!(
            "Failed to create report export directory '{}': {error}",
            export_dir.display()
        )
    })?;

    let file_path = export_dir.join(&export.file_name);
    atomic_write_export_file(&file_path, export.content.as_bytes())?;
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

fn atomic_write_export_file(path: &Path, content: &[u8]) -> Result<(), String> {
    let temp_path = temporary_export_path(path);
    let write_result = (|| -> Result<(), String> {
        let mut file = fs::File::create(&temp_path).map_err(|error| {
            format!(
                "Failed to create temporary report export '{}': {error}",
                temp_path.display()
            )
        })?;
        file.write_all(content).map_err(|error| {
            format!(
                "Failed to write temporary report export '{}': {error}",
                temp_path.display()
            )
        })?;
        file.sync_all().map_err(|error| {
            format!(
                "Failed to flush temporary report export '{}': {error}",
                temp_path.display()
            )
        })?;
        drop(file);

        fs::rename(&temp_path, path).map_err(|error| {
            format!(
                "Failed to replace report export '{}' with temporary file '{}': {error}",
                path.display(),
                temp_path.display()
            )
        })
    })();

    if write_result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }

    write_result
}

fn temporary_export_path(path: &Path) -> PathBuf {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("report-export");
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();

    path.with_file_name(format!(".{file_name}.{}.{}.tmp", std::process::id(), nonce))
}

fn validate_export_file_name(file_name: &str) -> Result<(), String> {
    if file_name.trim().is_empty()
        || file_name.contains(['/', '\\', ':'])
        || file_name == "."
        || file_name == ".."
        || file_name.contains("..")
    {
        return Err(format!("Unsafe report export file name '{file_name}'."));
    }

    Ok(())
}

fn export_markdown(report: &UsageReport, trends: Option<&UsageTrends>) -> String {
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

    if let Some(trends) = trends {
        push_trends_markdown(&mut output, trends);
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

fn push_trends_markdown(output: &mut String, trends: &UsageTrends) {
    output.push_str("## Usage Trends\n\n");
    output.push_str("| Metric | Value |\n");
    output.push_str("| --- | ---: |\n");
    output.push_str(&format!("| Sample days | {} |\n", trends.sample_day_count));
    output.push_str(&format!("| Total tokens | {} |\n", trends.total_tokens));
    output.push_str(&format!("| Total turns | {} |\n", trends.total_turns));
    output.push_str(&format!(
        "| Active daily burn tokens | {} |\n\n",
        optional_f64(trends.active_daily_burn_tokens)
    ));

    output.push_str("### Recent Windows\n\n");
    if trends.recent_windows.is_empty() {
        output.push_str("_No trend windows._\n\n");
    } else {
        output.push_str("| Window | Days | First Date | Last Date | Tokens | Avg Tokens/Day | Avg Turns/Day |\n");
        output.push_str("| --- | ---: | --- | --- | ---: | ---: | ---: |\n");
        for window in &trends.recent_windows {
            output.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} | {} |\n",
                markdown_cell(&window.window_key),
                window.days,
                optional_str(window.first_date.as_deref()),
                optional_str(window.last_date.as_deref()),
                window.total_tokens,
                optional_f64(window.avg_tokens_per_day),
                optional_f64(window.avg_turns_per_day)
            ));
        }
        output.push('\n');
    }

    output.push_str("### Quota Depletion Projections\n\n");
    if trends.quota_projections.is_empty() {
        output.push_str("_No quota projections._\n\n");
    } else {
        output.push_str("| Window | Remaining Percent | Remaining Tokens | Daily Burn | Empty In Days | Reset In Days | Status | Confidence | Source |\n");
        output.push_str("| --- | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |\n");
        for projection in &trends.quota_projections {
            output.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
                markdown_cell(&projection.window_key),
                optional_percent(projection.remaining_percent),
                optional_f64(projection.remaining_tokens),
                optional_f64(projection.daily_burn_tokens),
                optional_f64(projection.days_until_empty),
                optional_f64(projection.days_until_reset),
                markdown_cell(&projection.status),
                markdown_cell(&projection.confidence),
                markdown_cell(&projection.source)
            ));
        }
        output.push('\n');
    }

    if !trends.warnings.is_empty() {
        output.push_str("### Trend Warnings\n\n");
        for warning in &trends.warnings {
            output.push_str(&format!(
                "- **{}**: {}\n",
                markdown_cell(&warning.warning_key),
                markdown_cell(&warning.message)
            ));
        }
        output.push('\n');
    }
}

fn display_path(path: &Path) -> String {
    path.display().to_string()
}

fn export_csv(report: &UsageReport, trends: Option<&UsageTrends>) -> String {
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
            "trend_key",
            "trend_label",
            "avg_tokens_per_day",
            "avg_turns_per_day",
            "remaining_percent",
            "remaining_tokens",
            "total_quota_tokens",
            "daily_burn_tokens",
            "days_until_empty",
            "projected_empty_at_ms",
            "days_until_reset",
            "projected_tokens_until_reset",
            "status",
            "confidence",
            "source",
            "warning",
        ],
    );

    for row in &report.daily_totals {
        push_csv_base_row(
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
        push_csv_base_row(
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
        push_csv_base_row(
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
        push_csv_base_row(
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

    if let Some(trends) = trends {
        push_trends_csv(&mut output, trends);
    }

    output
}

fn push_csv_base_row(output: &mut String, fields: &[&str]) {
    let mut row = fields.to_vec();
    row.extend([""; TREND_CSV_FIELD_COUNT]);
    push_csv_row(output, &row);
}

fn push_trends_csv(output: &mut String, trends: &UsageTrends) {
    for row in &trends.recent_windows {
        push_csv_row(
            output,
            &[
                "trend_window",
                "",
                "",
                "",
                "",
                "",
                "",
                &row.days.to_string(),
                optional_str(row.first_date.as_deref()),
                optional_str(row.last_date.as_deref()),
                "",
                "",
                "",
                "",
                "",
                &row.total_turns.to_string(),
                "",
                "",
                "",
                "",
                &row.total_tokens.to_string(),
                "",
                &row.window_key,
                &row.label,
                &optional_f64(row.avg_tokens_per_day),
                &optional_f64(row.avg_turns_per_day),
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
            ],
        );
    }

    for projection in &trends.quota_projections {
        push_csv_row(
            output,
            &[
                "quota_projection",
                "",
                "",
                "",
                &projection.window_key,
                "",
                "",
                "",
                "",
                "",
                &optional_f64(projection.used_percent),
                &optional_i64(projection.limit_window_seconds),
                &optional_i64(projection.reset_at_ms),
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                &projection.window_key,
                "",
                "",
                "",
                &optional_f64(projection.remaining_percent),
                &optional_f64(projection.remaining_tokens),
                &optional_f64(projection.total_quota_tokens),
                &optional_f64(projection.daily_burn_tokens),
                &optional_f64(projection.days_until_empty),
                &optional_i64(projection.projected_empty_at_ms),
                &optional_f64(projection.days_until_reset),
                &optional_f64(projection.projected_tokens_until_reset),
                &projection.status,
                &projection.confidence,
                &projection.source,
                optional_str(projection.warning.as_deref()),
            ],
        );
    }

    for warning in &trends.warnings {
        push_csv_row(
            output,
            &[
                "trend_warning",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                &warning.warning_key,
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                &warning.message,
            ],
        );
    }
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
    let value = csv_formula_safe_value(value);
    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value
    }
}

fn csv_formula_safe_value(value: &str) -> String {
    if needs_csv_formula_guard(value) {
        format!("'{value}")
    } else {
        value.to_string()
    }
}

fn needs_csv_formula_guard(value: &str) -> bool {
    if matches!(value.chars().next(), Some('\t' | '\r' | '\n')) {
        return true;
    }

    let trimmed = value.trim_start_matches([' ', '\t', '\r', '\n']);
    match trimmed.chars().next() {
        Some('=' | '@') => true,
        Some('+' | '-') => !is_signed_number(trimmed),
        _ => false,
    }
}

fn is_signed_number(value: &str) -> bool {
    let Some(rest) = value.strip_prefix('+').or_else(|| value.strip_prefix('-')) else {
        return false;
    };

    rest.chars().any(|character| character.is_ascii_digit()) && value.parse::<f64>().is_ok()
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

fn optional_str(value: Option<&str>) -> &str {
    value.unwrap_or("-")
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
    use crate::{
        storage::{
            ReportClientUsageTotal, ReportDailyUsageTotal, ReportModelUsageTotal,
            ReportSnapshotStats, ReportUsageWindow, UsageReport, UsageReportRange,
        },
        trends::{QuotaDepletionProjection, TrendWindowSummary, UsageTrendWarning, UsageTrends},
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
    fn exports_csv_prefixes_spreadsheet_formula_text_fields() {
        let mut report = fixture_report();
        report.client_totals[0].client_id = "=cmd".to_string();
        report.model_totals[0].model = "-HYPERLINK".to_string();
        report.latest_usage_windows[0].window_key = "+window".to_string();
        let mut trends = fixture_trends();
        trends.warnings[0].warning_key = "@warning".to_string();
        trends.warnings[0].message = "\t=HYPERLINK".to_string();

        let exported =
            export_usage_report_with_trends(&report, Some(&trends), "csv").expect("csv export");

        let client_row = exported
            .content
            .lines()
            .find(|line| line.starts_with("client,"))
            .expect("client row");
        let model_row = exported
            .content
            .lines()
            .find(|line| line.starts_with("model,"))
            .expect("model row");
        let usage_window_row = exported
            .content
            .lines()
            .find(|line| line.starts_with("usage_window,"))
            .expect("usage window row");
        let warning_row = exported
            .content
            .lines()
            .find(|line| line.starts_with("trend_warning,"))
            .expect("trend warning row");

        assert!(client_row.contains("'=cmd"));
        assert!(model_row.contains("'-HYPERLINK"));
        assert!(usage_window_row.contains("'+window"));
        assert!(warning_row.contains("'@warning"));
        assert!(warning_row.contains("'\t=HYPERLINK"));
    }

    #[test]
    fn csv_cell_preserves_signed_numbers() {
        assert_eq!(csv_cell("-42"), "-42");
        assert_eq!(csv_cell("+42.5"), "+42.5");
        assert_eq!(csv_cell("-.5"), "-.5");
        assert_eq!(csv_cell("-HYPERLINK"), "'-HYPERLINK");
        assert_eq!(csv_cell("+SUM(A1:A2)"), "'+SUM(A1:A2)");
        assert_eq!(csv_cell("=1+1"), "'=1+1");
        assert_eq!(csv_cell("@cmd"), "'@cmd");
    }

    #[test]
    fn exports_trend_sections_when_provided() {
        let report = fixture_report();
        let trends = fixture_trends();
        let markdown =
            export_usage_report_with_trends(&report, Some(&trends), "markdown").expect("markdown");
        let csv = export_usage_report_with_trends(&report, Some(&trends), "csv").expect("csv");

        assert!(markdown.content.contains("## Usage Trends"));
        assert!(markdown.content.contains("recent_7_days"));
        assert!(markdown.content.contains("may_deplete_before_reset"));
        assert!(csv.content.contains("trend_window"));
        assert!(csv.content.contains("quota_projection"));
        assert!(csv.content.contains("days_until_empty"));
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

    #[test]
    fn save_report_export_replaces_existing_file_atomically() {
        let export_dir = env::temp_dir().join("codex-usage-monitor-report-export-atomic-test");
        let _ = fs::remove_dir_all(&export_dir);
        fs::create_dir_all(&export_dir).expect("create export dir");
        let file_name = "codex-usage-report-2026-06-01_to_2026-06-17.md";
        fs::write(export_dir.join(file_name), "old export").expect("write existing export");

        let saved = save_usage_report_export(&fixture_report(), "markdown", &export_dir)
            .expect("replace export");
        let content = fs::read_to_string(export_dir.join(file_name)).expect("read export");
        let leftover_temp_files = fs::read_dir(&export_dir)
            .expect("read export dir")
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".codex-usage-report-2026-06-01_to_2026-06-17.md.")
            })
            .count();

        assert_eq!(saved.file_name, file_name);
        assert!(content.contains("# Codex Usage Report"));
        assert!(!content.contains("old export"));
        assert_eq!(leftover_temp_files, 0);

        let _ = fs::remove_dir_all(export_dir);
    }

    #[test]
    fn save_report_export_rejects_unsafe_file_name() {
        let export_dir = env::temp_dir().join("codex-usage-monitor-report-export-unsafe-test");
        let _ = fs::remove_dir_all(&export_dir);
        let mut report = fixture_report();
        report.range.from_date = Some("..\\escape".to_string());

        let error = save_usage_report_export(&report, "markdown", &export_dir)
            .expect_err("unsafe file name should fail");

        assert!(error.contains("Unsafe report export file name"));
        assert!(!export_dir.exists());
    }

    fn fixture_report() -> UsageReport {
        UsageReport {
            range: UsageReportRange {
                from_date: Some("2026-06-01".to_string()),
                to_date: Some("2026-06-17".to_string()),
                top_n: Some(10),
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
            daily_client_totals: Vec::new(),
            daily_model_totals: Vec::new(),
        }
    }

    fn fixture_trends() -> UsageTrends {
        UsageTrends {
            generated_at_ms: 1_800_086_400_000,
            sample_day_count: 1,
            first_date: Some("2026-06-17".to_string()),
            last_date: Some("2026-06-17".to_string()),
            total_tokens: 300,
            total_turns: 3,
            active_daily_burn_tokens: Some(300.0),
            active_daily_burn_sample_days: 1,
            recent_windows: vec![TrendWindowSummary {
                window_key: "recent_7_days".to_string(),
                label: "最近 7 天".to_string(),
                days: 1,
                first_date: Some("2026-06-17".to_string()),
                last_date: Some("2026-06-17".to_string()),
                total_tokens: 300,
                total_turns: 3,
                avg_tokens_per_day: Some(300.0),
                avg_turns_per_day: Some(3.0),
            }],
            quota_projections: vec![QuotaDepletionProjection {
                window_key: "secondary".to_string(),
                used_percent: Some(50.0),
                remaining_percent: Some(50.0),
                reset_at_ms: Some(1_800_604_800_000),
                limit_window_seconds: Some(604_800),
                used_tokens: Some(300),
                total_quota_tokens: Some(600.0),
                remaining_tokens: Some(300.0),
                daily_burn_tokens: Some(300.0),
                days_until_empty: Some(1.0),
                projected_empty_at_ms: Some(1_800_172_800_000),
                days_until_reset: Some(6.0),
                projected_tokens_until_reset: Some(1_800.0),
                status: "may_deplete_before_reset".to_string(),
                confidence: "low".to_string(),
                source: "api_percent_and_daily_rows".to_string(),
                warning: None,
            }],
            warnings: vec![UsageTrendWarning {
                warning_key: "low_sample".to_string(),
                message: "Only one day of sample data.".to_string(),
            }],
        }
    }
}
