import { Channel, invoke } from "@tauri-apps/api/core";
import type {
  AccountTokenActivity,
  AppServerAccountReadResult,
  AppSettings,
  CollectionRunRecord,
  CodexThreadDetail,
  CodexThreadListResult,
  CodexThreadSummary,
  CodexThreadTimelinePage,
  CodexStatisticsRequest,
  CodexStatisticsReport,
  CodexScanProgress,
  DataSourceDiagnostics,
  DailyUsageHistoryBounds,
  DashboardResult,
  EndpointSampleRecord,
  HistoryBackfillResult,
  HistorySyncStatus,
  MiniUsageSummary,
  MiniWindowDisplayMode,
  MiniWindowSettings,
  NotificationStatus,
  QuotaResetEvent,
  ReprojectBatchResult,
  ReprojectSnapshotResult,
  ReportUsageWindow,
  SavedUsageReportExport,
  SchedulerRunResult,
  SchedulerStatus,
  SettingsState,
  SnapshotDetail,
  SnapshotSummary,
  StorageMaintenanceStatus,
  SubscriptionImportPreview,
  UsageReport,
  UsageReportExportFormat,
  UsageTrends
} from "./types";

export const COLLECTION_RUN_FINISHED_EVENT = "codex-usage://collection-run-finished";

type UsageWindowHistoryArgs = {
  limit: number;
  fromMs?: number;
  toMs?: number;
};

type UsageReportArgs = {
  fromDate: string | null;
  toDate: string | null;
  topN: number | null;
};

export function refreshDashboard(): Promise<DashboardResult> {
  return invoke<DashboardResult>("refresh_dashboard");
}

export function getUsageWindowHistory(args: UsageWindowHistoryArgs): Promise<ReportUsageWindow[]> {
  return invoke<ReportUsageWindow[]>("get_usage_window_history", args);
}

export function getQuotaResetEvents(limit = 100): Promise<QuotaResetEvent[]> {
  return invoke<QuotaResetEvent[]>("get_quota_reset_events", { limit });
}

export function getMiniUsage(): Promise<MiniUsageSummary> {
  return invoke<MiniUsageSummary>("get_mini_usage");
}

export function showMiniWindow(): Promise<void> {
  return invoke<void>("show_mini_window");
}

export function hideMiniWindow(): Promise<void> {
  return invoke<void>("hide_mini_window");
}

export function toggleMiniWindow(): Promise<boolean> {
  return invoke<boolean>("toggle_mini_window");
}

export function saveMiniWindowMode(displayMode: MiniWindowDisplayMode): Promise<MiniWindowSettings> {
  return invoke<MiniWindowSettings>("save_mini_window_mode", { displayMode });
}

export function saveOverviewResetCreditListCollapsed(collapsed: boolean): Promise<AppSettings> {
  return invoke<AppSettings>("save_overview_reset_credit_list_collapsed", { collapsed });
}

export function recenterMiniWindow(): Promise<MiniWindowSettings> {
  return invoke<MiniWindowSettings>("recenter_mini_window");
}

export function openMainWindow(): Promise<void> {
  return invoke<void>("open_main_window");
}

export function listSnapshots(limit: number): Promise<SnapshotSummary[]> {
  return invoke<SnapshotSummary[]>("list_snapshots", { limit });
}

export function listCollectionRuns(limit: number): Promise<CollectionRunRecord[]> {
  return invoke<CollectionRunRecord[]>("list_collection_runs", { limit });
}

export function listEndpointSamples(limit: number): Promise<EndpointSampleRecord[]> {
  return invoke<EndpointSampleRecord[]>("list_endpoint_samples", { limit });
}

export function getHistorySyncStatus(): Promise<HistorySyncStatus> {
  return invoke<HistorySyncStatus>("get_history_sync_status");
}

export function runHistoryBackfill(maxWindows: number): Promise<HistoryBackfillResult> {
  return invoke<HistoryBackfillResult>("run_history_backfill", { maxWindows });
}

export function getSnapshotDetail(snapshotId: string): Promise<SnapshotDetail | null> {
  return invoke<SnapshotDetail | null>("get_snapshot_detail", { snapshotId });
}

export function reprojectSnapshot(snapshotId: string): Promise<ReprojectSnapshotResult | null> {
  return invoke<ReprojectSnapshotResult | null>("reproject_snapshot", { snapshotId });
}

export function reprojectAllSnapshots(limit: number): Promise<ReprojectBatchResult> {
  return invoke<ReprojectBatchResult>("reproject_all_snapshots", { limit });
}

export function getUsageReport(args: UsageReportArgs): Promise<UsageReport> {
  return invoke<UsageReport>("get_usage_report", args);
}

export function getDailyUsageHistoryBounds(): Promise<DailyUsageHistoryBounds> {
  return invoke<DailyUsageHistoryBounds>("get_daily_usage_history_bounds");
}

export function getUsageTrends(args: Omit<UsageReportArgs, "topN">): Promise<UsageTrends> {
  return invoke<UsageTrends>("get_usage_trends", args);
}

export function saveUsageReportExport(
  args: UsageReportArgs & { format: UsageReportExportFormat }
): Promise<SavedUsageReportExport> {
  return invoke<SavedUsageReportExport>("save_usage_report_export", args);
}

export function getSettings(): Promise<SettingsState> {
  return invoke<SettingsState>("get_settings");
}

export function saveSettings(appSettings: AppSettings): Promise<SettingsState> {
  return invoke<SettingsState>("save_settings", { appSettings });
}

export function resetSettings(): Promise<SettingsState> {
  return invoke<SettingsState>("reset_settings");
}

export function parseSubscriptionImport(rawText: string): Promise<SubscriptionImportPreview> {
  return invoke<SubscriptionImportPreview>("parse_subscription_import", { rawText });
}

export function getSchedulerStatus(): Promise<SchedulerStatus> {
  return invoke<SchedulerStatus>("scheduler_status");
}

export function startScheduler(): Promise<SchedulerStatus> {
  return invoke<SchedulerStatus>("start_scheduler");
}

export function stopScheduler(): Promise<SchedulerStatus> {
  return invoke<SchedulerStatus>("stop_scheduler");
}

export function runSchedulerNow(): Promise<SchedulerRunResult> {
  return invoke<SchedulerRunResult>("run_scheduler_now");
}

export function getStorageMaintenanceStatus(): Promise<StorageMaintenanceStatus> {
  return invoke<StorageMaintenanceStatus>("storage_maintenance_status");
}

export function getNotificationStatus(): Promise<NotificationStatus> {
  return invoke<NotificationStatus>("notification_status");
}

export function getDataSourceDiagnostics(): Promise<DataSourceDiagnostics> {
  return invoke<DataSourceDiagnostics>("get_data_source_diagnostics");
}

export function getAppServerAccount(): Promise<AppServerAccountReadResult> {
  return invoke<AppServerAccountReadResult>("get_app_server_account");
}

export function getAccountTokenActivity(): Promise<AccountTokenActivity> {
  return invoke<AccountTokenActivity>("get_account_token_activity");
}

export function listCodexThreads(
  limit: number,
  includeArchived: boolean
): Promise<CodexThreadListResult> {
  return invoke<CodexThreadListResult>("list_codex_threads", { limit, includeArchived });
}

export function enrichCodexThreads(threadIds: string[]): Promise<CodexThreadSummary[]> {
  return invoke<CodexThreadSummary[]>("enrich_codex_threads", { threadIds });
}

export function getCodexThreadDetail(
  threadId: string,
  maxMessages: number,
  maxCalls: number
): Promise<CodexThreadDetail> {
  return invoke<CodexThreadDetail>("get_codex_thread_detail", {
    threadId,
    maxMessages,
    maxCalls
  });
}

export function getCodexThreadTimeline(
  threadId: string,
  offset: number,
  limit: number
): Promise<CodexThreadTimelinePage> {
  return invoke<CodexThreadTimelinePage>("get_codex_thread_timeline", {
    threadId,
    offset,
    limit
  });
}

export function getCodexStatistics(
  request: CodexStatisticsRequest,
  onProgress: (progress: CodexScanProgress) => void
): Promise<CodexStatisticsReport> {
  const channel = new Channel<CodexScanProgress>();
  channel.onmessage = onProgress;
  return invoke<CodexStatisticsReport>("get_codex_statistics", { request, onProgress: channel });
}

export function cancelCodexStatistics(): Promise<void> {
  return invoke<void>("cancel_codex_statistics");
}
