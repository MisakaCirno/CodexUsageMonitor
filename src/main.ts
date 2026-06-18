import { invoke } from "@tauri-apps/api/core";
import { BarChart, LineChart, ScatterChart } from "echarts/charts";
import {
  AriaComponent,
  DataZoomComponent,
  GridComponent,
  LegendComponent,
  MarkLineComponent,
  TooltipComponent
} from "echarts/components";
import * as echarts from "echarts/core";
import type { EChartsType } from "echarts/core";
import { CanvasRenderer } from "echarts/renderers";
import type { EChartsOption } from "echarts/types/dist/shared";
import "./styles.css";

echarts.use([
  AriaComponent,
  BarChart,
  CanvasRenderer,
  DataZoomComponent,
  GridComponent,
  LegendComponent,
  LineChart,
  MarkLineComponent,
  ScatterChart,
  TooltipComponent
]);

type CredentialStatus = "valid" | "expired" | "not_found" | "parse_error" | "unsupported";

type EndpointResult = {
  key: string;
  endpoint: string;
  method: string;
  parserName: string;
  parserVersion: number;
  purpose: string;
  ok: boolean;
  status: number | null;
  durationMs: number;
  rawResponse: unknown | null;
  parsedResponse: ParsedEndpointData | null;
  parserWarnings: ParserWarning[];
  error: string | null;
};

type ParserWarning = {
  parserName: string;
  parserVersion: number;
  warningKey: string;
  message: string;
  jsonPath: string | null;
};

type ParsedEndpointData =
  | { kind: "wham_usage"; windows: ParsedUsageWindow[] }
  | { kind: "daily_workspace_usage"; rows: ParsedDailyUsageRow[] };

type ParsedUsageWindow = {
  windowKey: string;
  usedPercent: number | null;
  limitWindowSeconds: number | null;
  resetAt: number | null;
  resetAtMs: number | null;
  resetAfterSeconds: number | null;
};

type ParsedDailyUsageRow = {
  date: string;
  totals: ParsedDailyUsageTotals;
  clients: ParsedDailyClientUsage[];
  models: ParsedDailyModelUsage[];
};

type ParsedDailyUsageTotals = {
  users: number;
  threads: number;
  turns: number;
  credits: number;
  uncachedTextInputTokens: number;
  cachedTextInputTokens: number;
  textOutputTokens: number;
  textTotalTokens: number;
};

type ParsedDailyClientUsage = {
  clientId: string;
  totals: ParsedDailyUsageTotals;
};

type ParsedDailyModelUsage = {
  model: string;
  totals: ParsedDailyModelTotals;
};

type ParsedDailyModelTotals = {
  users: number;
  threads: number;
  turns: number;
  credits: number;
};

type DashboardResult = {
  success: boolean;
  queriedAt: number;
  credentialStatus: CredentialStatus;
  credentialMessage: string | null;
  authPath: string;
  authMode: string | null;
  accountId: string | null;
  lastRefresh: string | null;
  usage: EndpointResult;
  dailyWorkspace: EndpointResult;
  derivedMetrics: DerivedDashboardMetrics;
  snapshot: StoredSnapshotInfo | null;
  storageError: string | null;
  error: string | null;
};

type StoredSnapshotInfo = {
  id: string;
  databasePath: string;
  endpointSampleCount: number;
};

type SnapshotSummary = {
  id: string;
  collectedAtMs: number;
  accountId: string | null;
  credentialStatus: string;
  overallStatus: string;
  createdAtMs: number;
  endpointSampleCount: number;
};

type CollectionRunRecord = {
  id: string;
  trigger: string;
  startedAtMs: number;
  finishedAtMs: number | null;
  success: boolean | null;
  snapshotId: string | null;
  error: string | null;
  createdAtMs: number;
};

type HistoryDateRange = {
  startDate: string;
  endDate: string;
  dayCount: number;
};

type HistorySyncStatus = {
  databasePath: string;
  rowCount: number;
  observedDayCount: number;
  firstUsageDate: string | null;
  latestUsageDate: string | null;
  latestCompletedUsageDate: string;
  calendarSpanDays: number | null;
  calendarGapCount: number;
  calendarGapRanges: HistoryDateRange[];
  nextBackfillRange: HistoryDateRange | null;
  incrementalRefreshDays: number;
  maxRequestRangeDays: number;
};

type HistoryBackfillWindowResult = {
  startDate: string;
  endDate: string;
  ok: boolean;
  status: number | null;
  durationMs: number;
  rowCount: number;
  firstUsageDate: string | null;
  latestUsageDate: string | null;
  snapshotId: string | null;
  error: string | null;
};

type HistoryBackfillResult = {
  startedAtMs: number;
  finishedAtMs: number;
  success: boolean;
  requestedWindowCount: number;
  storedSnapshotCount: number;
  emptyWindowCount: number;
  runId: string | null;
  latestSnapshotId: string | null;
  error: string | null;
  windows: HistoryBackfillWindowResult[];
  status: HistorySyncStatus;
};

type EndpointSampleRecord = {
  id: string;
  snapshotId: string;
  endpointKey: string;
  method: string;
  url: string;
  statusCode: number | null;
  durationMs: number;
  ok: boolean;
  rawJson: string | null;
  error: string | null;
  parserName: string;
  parserVersion: number;
  schemaHash: string | null;
  collectedAtMs: number;
};

type UsageWindowRecord = {
  snapshotId: string;
  endpointSampleId: string;
  endpointKey: string;
  windowKey: string;
  usedPercent: number | null;
  limitWindowSeconds: number | null;
  resetAt: number | null;
  resetAtMs: number | null;
  resetAfterSeconds: number | null;
  parserVersion: number;
};

type DailyUsageRowRecord = {
  snapshotId: string;
  endpointSampleId: string;
  endpointKey: string;
  usageDate: string;
  users: number;
  threads: number;
  turns: number;
  credits: number;
  uncachedTextInputTokens: number;
  cachedTextInputTokens: number;
  textOutputTokens: number;
  textTotalTokens: number;
  parserVersion: number;
};

type DailyClientRowRecord = DailyUsageRowRecord & {
  clientId: string;
};

type DailyModelRowRecord = {
  snapshotId: string;
  endpointSampleId: string;
  endpointKey: string;
  usageDate: string;
  model: string;
  users: number;
  threads: number;
  turns: number;
  credits: number;
  parserVersion: number;
};

type ParserWarningRecord = {
  id: string;
  endpointSampleId: string;
  endpointKey: string;
  parserName: string;
  parserVersion: number;
  warningKey: string;
  message: string;
  jsonPath: string | null;
  createdAtMs: number;
};

type DerivedMetricSnapshotRecord = {
  snapshotId: string;
  metricKey: string;
  metricValueJson: string;
  formulaName: string;
  formulaVersion: number;
  createdAtMs: number;
};

type SkippedSample = {
  endpointSampleId: string;
  endpointKey: string;
  reason: string;
};

type ReprojectSnapshotResult = {
  snapshotId: string;
  endpointSampleCount: number;
  parsedEndpointCount: number;
  skippedSamples: SkippedSample[];
  parserWarningCount: number;
  usageWindowCount: number;
  dailyUsageRowCount: number;
  dailyClientRowCount: number;
  dailyModelRowCount: number;
  derivedMetricSnapshotCount: number;
};

type ReprojectBatchResult = {
  requestedLimit: number;
  foundSnapshotCount: number;
  reprojectedSnapshotCount: number;
  missingSnapshotCount: number;
  skippedSampleCount: number;
  results: ReprojectSnapshotResult[];
};

type SnapshotDetail = {
  snapshot: SnapshotSummary;
  endpointSamples: EndpointSampleRecord[];
  usageWindows: UsageWindowRecord[];
  dailyUsageRows: DailyUsageRowRecord[];
  dailyClientRows: DailyClientRowRecord[];
  dailyModelRows: DailyModelRowRecord[];
  parserWarnings: ParserWarningRecord[];
  derivedMetricSnapshots: DerivedMetricSnapshotRecord[];
};

type DerivedDashboardMetrics = {
  formulaSetVersion: number;
  recentWindowDays: number;
  formulaVersions: FormulaVersion[];
  recentTotals: Totals;
  allTotals: Totals;
  outputSharePercent: number | null;
  cachedInputSharePercent: number | null;
  clients: ClientRow[];
  models: ModelRow[];
  remaining: RemainingMetrics;
  costs: ApiEquivalentCostEstimate[];
  usageEstimate: UsageEstimate;
};

type FormulaVersion = {
  name: string;
  version: number;
};

type RemainingMetrics = {
  primaryRemainingPercent: number | null;
  secondaryRemainingPercent: number | null;
  weeklyEstimate: WeeklyEstimate | null;
};

type WeeklyEstimate = {
  usedTokens: number;
  usedPercent: number;
  totalQuotaTokens: number;
  remainingTokens: number;
  source: string;
  confidence: string;
};

type ApiEquivalentCostEstimate = {
  profileId: string;
  label: string;
  inputPerMillion: number;
  cachedInputPerMillion: number;
  outputPerMillion: number;
  total: number;
  active: boolean;
};

type UsageEstimate = {
  confidence: string;
  activePriceProfileId: string | null;
  windowEstimates: QuotaWindowEstimate[];
  weeklyTokenQuota: WeeklyEstimate | null;
  activeApiEquivalentCost: ApiEquivalentCostEstimate | null;
  alerts: UsageAlert[];
  warnings: UsageEstimateWarning[];
};

type QuotaWindowEstimate = {
  windowKey: string;
  usedPercent: number | null;
  remainingPercent: number | null;
  resetAtMs: number | null;
  resetAfterSeconds: number | null;
  limitWindowSeconds: number | null;
  confidence: string;
};

type UsageEstimateWarning = {
  warningKey: string;
  message: string;
};

type UsageAlert = {
  alertKey: string;
  severity: string;
  message: string;
  source: string;
  value: number | null;
  threshold: number | null;
};

type QuotaWindow = {
  key: string;
  label: string;
  usedPercent: number | null;
  resetAtMs: number | null;
  resetAfterSeconds: number | null;
  windowSeconds: number | null;
};

type DailyRow = {
  date: string;
  users: number;
  threads: number;
  turns: number;
  credits: number;
  uncachedInputTokens: number;
  cachedInputTokens: number;
  outputTokens: number;
  totalTokens: number;
  clients: ClientRow[];
  models: ModelRow[];
};

type ClientRow = {
  clientId: string;
  users: number;
  threads: number;
  turns: number;
  credits: number;
  uncachedInputTokens: number;
  cachedInputTokens: number;
  outputTokens: number;
  totalTokens: number;
};

type ModelRow = {
  model: string;
  credits: number;
  users: number;
  threads: number;
  turns: number;
};

type Totals = {
  users: number;
  threads: number;
  turns: number;
  credits: number;
  uncachedInputTokens: number;
  cachedInputTokens: number;
  outputTokens: number;
  totalTokens: number;
};

type UsageReport = {
  range: UsageReportRange;
  snapshotStats: ReportSnapshotStats;
  latestSnapshot: SnapshotSummary | null;
  latestUsageWindows: ReportUsageWindow[];
  dailyTotals: ReportDailyUsageTotal[];
  clientTotals: ReportClientUsageTotal[];
  modelTotals: ReportModelUsageTotal[];
};

type UsageTrends = {
  generatedAtMs: number;
  sampleDayCount: number;
  firstDate: string | null;
  lastDate: string | null;
  totalTokens: number;
  totalTurns: number;
  activeDailyBurnTokens: number | null;
  activeDailyBurnSampleDays: number;
  recentWindows: TrendWindowSummary[];
  quotaProjections: QuotaDepletionProjection[];
  warnings: UsageTrendWarning[];
};

type TrendWindowSummary = {
  windowKey: string;
  label: string;
  days: number;
  firstDate: string | null;
  lastDate: string | null;
  totalTokens: number;
  totalTurns: number;
  avgTokensPerDay: number | null;
  avgTurnsPerDay: number | null;
};

type QuotaDepletionProjection = {
  windowKey: string;
  usedPercent: number | null;
  remainingPercent: number | null;
  resetAtMs: number | null;
  limitWindowSeconds: number | null;
  usedTokens: number | null;
  totalQuotaTokens: number | null;
  remainingTokens: number | null;
  dailyBurnTokens: number | null;
  daysUntilEmpty: number | null;
  projectedEmptyAtMs: number | null;
  daysUntilReset: number | null;
  projectedTokensUntilReset: number | null;
  status: string;
  confidence: string;
  source: string;
  warning: string | null;
};

type UsageTrendWarning = {
  warningKey: string;
  message: string;
};

type SavedUsageReportExport = {
  fileName: string;
  filePath: string;
  mimeType: string;
  byteCount: number;
};

type UsageReportExportFormat = "markdown" | "csv";

type UsageReportRange = {
  fromDate: string | null;
  toDate: string | null;
  topN: number;
};

type ReportSnapshotStats = {
  totalSnapshots: number;
  successSnapshots: number;
  partialFailureSnapshots: number;
  failedSnapshots: number;
  firstCollectedAtMs: number | null;
  lastCollectedAtMs: number | null;
};

type ReportUsageWindow = {
  sourceSnapshotId: string;
  sourceCollectedAtMs: number;
  windowKey: string;
  usedPercent: number | null;
  limitWindowSeconds: number | null;
  resetAt: number | null;
  resetAtMs: number | null;
  resetAfterSeconds: number | null;
  parserVersion: number;
};

type ReportDailyUsageTotal = {
  usageDate: string;
  sourceSnapshotId: string;
  sourceCollectedAtMs: number;
  users: number;
  threads: number;
  turns: number;
  credits: number;
  uncachedTextInputTokens: number;
  cachedTextInputTokens: number;
  textOutputTokens: number;
  textTotalTokens: number;
};

type ReportClientUsageTotal = {
  clientId: string;
  days: number;
  firstDate: string;
  lastDate: string;
  users: number;
  threads: number;
  turns: number;
  credits: number;
  uncachedTextInputTokens: number;
  cachedTextInputTokens: number;
  textOutputTokens: number;
  textTotalTokens: number;
};

type ReportModelUsageTotal = {
  model: string;
  days: number;
  firstDate: string;
  lastDate: string;
  users: number;
  threads: number;
  turns: number;
  credits: number;
};

type SettingsState = {
  settings: AppSettings;
  settingsPath: string;
  effectiveCodexAuthPath: string;
  effectiveDatabasePath: string;
};

type AppSettings = {
  schemaVersion: number;
  locale: string;
  codexAuthPathOverride: string | null;
  databasePathOverride: string | null;
  launchOnStartup: boolean;
  startMinimizedToTray: boolean;
  autoRefreshEnabled: boolean;
  collectOnStartup: boolean;
  autoRefreshIntervalMinutes: number;
  historyRetentionDays: number | null;
  saveRawResponses: boolean;
  activePriceProfileId: string;
  priceProfiles: PriceProfileSetting[];
  weeklyQuota: WeeklyQuotaSettings;
  usageAlerts: UsageAlertSettings;
};

type PriceProfileSetting = {
  id: string;
  label: string;
  inputPerMillion: number;
  cachedInputPerMillion: number;
  outputPerMillion: number;
};

type WeeklyQuotaSettings = {
  enabled: boolean;
  minObservedTokens: number;
  fallbackTotalTokens: number | null;
};

type UsageAlertSettings = {
  enabled: boolean;
  primaryRemainingPercentWarning: number;
  secondaryRemainingPercentWarning: number;
  estimateUnavailableWarning: boolean;
};

type SchedulerStatus = {
  enabled: boolean;
  running: boolean;
  generation: number;
  intervalMinutes: number;
  runCount: number;
  lastStartedAtMs: number | null;
  lastFinishedAtMs: number | null;
  nextRunAtMs: number | null;
  lastSuccess: boolean | null;
  lastSnapshotId: string | null;
  lastError: string | null;
  consecutiveFailureCount: number;
  recoveredUnfinishedRunCount: number;
  lastRecoveryError: string | null;
};

type SchedulerRunResult = {
  startedAtMs: number;
  finishedAtMs: number;
  success: boolean;
  snapshotId: string | null;
  error: string | null;
};

type NotificationStatus = {
  cooldownMs: number;
  recentNotifications: NotificationRecord[];
  suppressedByCooldownCount: number;
};

type NotificationRecord = {
  id: string;
  key: string;
  severity: string;
  title: string;
  body: string;
  source: string;
  createdAtMs: number;
};

type StorageTableCount = {
  tableName: string;
  rowCount: number;
};

type StorageMaintenanceStatus = {
  databasePath: string;
  existedBeforeOpen: boolean;
  fileSizeBytes: number;
  schemaVersion: number;
  latestSchemaVersion: number;
  tableCounts: StorageTableCount[];
  rawResponseCount: number;
  rawResponseChars: number;
  latestSnapshotCollectedAtMs: number | null;
  latestCollectionRunStartedAtMs: number | null;
};

type ViewKey = "overview" | "api" | "report" | "history" | "settings";

type ViewDefinition = {
  key: ViewKey;
  labelKey: TranslationKey;
  panelId: string;
};

type LocaleCode = "zh-CN" | "en-US";

type TranslationKey =
  | "view.overview"
  | "view.api"
  | "view.report"
  | "view.history"
  | "view.settings";

type GuidanceAction = {
  label: string;
  view: ViewKey;
};

type TimeDomain = {
  min: number;
  max: number;
  startValue: number;
  endValue: number;
};

type QuotaWindowCombinedChartRows = {
  domain: TimeDomain;
  primaryRows: ReportUsageWindow[];
  secondaryRows: ReportUsageWindow[];
};

type QuotaWindowPointValue = [number, number, string, number | null, number | null];

type DailyChartOptions = {
  visibleWindowDays?: number;
  emptyText?: string;
};

const DEFAULT_VIEW: ViewKey = "overview";
const DEFAULT_LOCALE: LocaleCode = "zh-CN";
const MINUTE_MS = 60 * 1000;
const HOUR_MS = 60 * MINUTE_MS;
const FIVE_HOUR_WINDOW_MS = 5 * HOUR_MS;
const SEVEN_DAY_WINDOW_MS = 7 * 24 * HOUR_MS;
const API_DAILY_CHART_ID = "api-daily-token-chart";
const REPORT_DAILY_CHART_ID = "report-daily-token-chart";
const OVERVIEW_QUOTA_WINDOW_CHART_ID = "overview-quota-window-combined-chart";
const CHART_COLORS = {
  uncached: "#0f62fe",
  cached: "#007d79",
  output: "#6929c4",
  primaryWindow: "#0f62fe",
  secondaryWindow: "#007d79",
  accent: "#ff832b",
  text: "#1f2937",
  muted: "#667085",
  axis: "#98a2b3",
  grid: "#d9e2ec",
  tooltipBg: "#111827"
} as const;
const FIVE_HOUR_POINT_COLORS = [
  "#0f62fe",
  "#007d79",
  "#6929c4",
  "#fa4d56",
  "#ff832b",
  "#8a3ffc",
  "#1192e8",
  "#198038"
] as const;
const VIEW_DEFINITIONS: ViewDefinition[] = [
  { key: "overview", labelKey: "view.overview", panelId: "overview-view" },
  { key: "api", labelKey: "view.api", panelId: "api-view" },
  { key: "report", labelKey: "view.report", panelId: "report-view" },
  { key: "history", labelKey: "view.history", panelId: "history-view" },
  { key: "settings", labelKey: "view.settings", panelId: "settings-view" }
];

const TRANSLATIONS: Record<LocaleCode, Record<TranslationKey, string>> = {
  "zh-CN": {
    "view.overview": "用量概览",
    "view.api": "API 数据",
    "view.report": "报表",
    "view.history": "采集历史",
    "view.settings": "设置"
  },
  "en-US": {
    "view.overview": "Overview",
    "view.api": "API Data",
    "view.report": "Reports",
    "view.history": "History",
    "view.settings": "Settings"
  }
};

const SETTING_TOOLTIPS = {
  locale: "界面语言。当前先用于顶层导航和后续多语言迁移的基础配置；未迁移的文案会继续显示中文。",
  codexAuthPathOverride: "Codex OAuth auth.json 的自定义路径。留空时按 CODEX_AUTH_PATH、CODEX_HOME/auth.json、~/.codex/auth.json 的顺序自动解析。",
  databasePathOverride: "SQLite 历史数据库的自定义路径。留空时使用 Tauri app data 目录；长期监测建议放在稳定且可写的位置。",
  launchOnStartup: "登录 Windows 后自动启动本工具。保存设置时会同步系统自启动项。",
  startMinimizedToTray: "应用启动后不显示主窗口，直接常驻托盘，适合长期后台监测。",
  autoRefreshEnabled: "启用自动定时采集。开启后调度器会按刷新间隔请求 Codex usage 接口并写入本地历史数据库。",
  collectOnStartup: "调度器启动时立即采集一次。适合开机后马上刷新额度状态；关闭后会等到下一个定时间隔。",
  saveRawResponses: "是否保存完整 raw response。开启便于以后重新解析和排查接口变化；关闭会减少数据库体积但丢失原始响应。",
  weeklyQuotaEnabled: "启用本地周额度 token 推测。它会用每周窗口 used_percent 与 daily workspace rows 估算总额度和剩余额度。",
  usageAlertsEnabled: "启用本地阈值提醒。提醒来自本工具计算，不代表 Codex 服务端发送了通知。",
  estimateUnavailableAlert: "当周额度估算因样本不足或字段缺失而不可用时，生成一条本地提醒。",
  refreshIntervalMinutes: "自动定时采集的间隔，单位分钟。调度器会在后台按这个间隔刷新两个核心接口。",
  historyRetentionDays: "历史 snapshot 保留天数。超过该天数的快照、raw response 和关联采集日志会在采集成功后被清理。",
  activePriceProfile: "当前用于 API 等价费用换算的价格 profile。它只是本地报表假设，不代表 Codex plan 真实扣费。",
  priceProfileLabel: "当前价格 profile 的显示名称，用于成本面板和报表展示。",
  priceInputPerMillion: "每百万非缓存输入 token 的 API 等价价格，用于本地成本估算。",
  priceCachedInputPerMillion: "每百万缓存输入 token 的 API 等价价格，用于本地成本估算。",
  priceOutputPerMillion: "每百万输出 token 的 API 等价价格，用于本地成本估算。",
  weeklyMinObservedTokens: "周额度估算所需的最小观测 token 数。样本太小时估算容易跳动，因此低于该值会优先使用 fallback。",
  weeklyFallbackTotalTokens: "当接口百分比或观测样本不足时使用的周总额度假设。留空表示不使用 fallback。",
  primaryAlertThreshold: "5 小时窗口剩余百分比低于或等于此阈值时生成本地提醒。",
  secondaryAlertThreshold: "每周窗口剩余百分比低于或等于此阈值时生成本地提醒。"
} as const;

let currentLocale: LocaleCode = DEFAULT_LOCALE;

const app = document.querySelector<HTMLDivElement>("#app");
if (!app) throw new Error("App mount node not found.");

window.addEventListener("error", (event) => {
  renderBootError(event.error ?? event.message);
});
window.addEventListener("unhandledrejection", (event) => {
  renderBootError(event.reason);
});

app.innerHTML = `
  <section class="app-shell">
    <header class="app-header">
      <div>
        <p class="eyebrow">Codex Usage Monitor</p>
        <h1>用量仪表盘</h1>
      </div>
      <div class="header-actions">
        <span id="refresh-status" class="refresh-status">等待刷新</span>
        <button id="refresh" type="button">刷新</button>
      </div>
    </header>

    <nav class="view-tabs" aria-label="主视图">
      ${renderViewTabs(DEFAULT_VIEW)}
    </nav>

    <section id="overview-view" class="view-panel active">
      <section id="overview-guidance" class="guidance-stack"></section>
      <section id="mvp-summary" class="mvp-summary-grid"></section>

      <section class="data-group">
        <div class="group-title">
          <div>
            ${sourceBadge("api", "wham_usage")}
            <h2>当前额度</h2>
            <p>5h 与 7d 是最需要随时看的额度窗口，首页只保留这组当前状态与趋势。</p>
          </div>
        </div>

        <section id="quota-section" class="quota-grid"></section>
        <article class="panel panel-wide">
          <div class="panel-title">
            <div>
              <h2>5h / 7d 额度窗口趋势</h2>
              <p id="overview-window-subtitle">等待 wham_usage 历史</p>
            </div>
            <div class="panel-meta">
              ${sourceBadge("api", "wham_usage")}
              <span id="overview-window-range"></span>
            </div>
          </div>
          <div id="overview-window-history-chart" class="chart-wrap"></div>
        </article>
      </section>
    </section>

    <section id="api-view" class="view-panel">
      <section class="data-group">
        <div class="group-title">
          <div>
            ${sourceBadge("api", "API 返回范围")}
            <h2>API 原生数据</h2>
            <p>接口返回后自带固定时间范围的数据，不受报表日期筛选影响。</p>
          </div>
        </div>

        <section id="endpoint-health" class="endpoint-health"></section>
        <section id="api-range-scope" class="range-scope"></section>
        <section id="api-daily-section" class="api-daily-grid"></section>

        <section class="layout-grid">
          <article class="panel panel-wide">
            <div class="panel-title">
              <div>
                <h2>Daily Workspace Usage</h2>
                <p id="daily-subtitle"></p>
              </div>
              <div class="panel-meta">
                ${sourceBadge("api", "daily_workspace_usage")}
                <span id="daily-range"></span>
              </div>
            </div>
            <div id="daily-chart" class="chart-wrap"></div>
          </article>
        </section>
      </section>

      <section class="data-group">
        <div class="group-title">
          <div>
            ${sourceBadge("computed", "即时派生")}
            <h2>基于 API 返回范围的派生指标</h2>
            <p>这些卡片由当前 API 响应计算得出，跟随 API 原生返回范围，而不是报表筛选条件。</p>
          </div>
        </div>

        <section id="metrics-section" class="metric-grid"></section>

        <section class="layout-grid">

          <article class="panel">
            <div class="panel-title">
              <div>
                <h2>API 等价成本</h2>
                <p>按当前 API 公开价格估算</p>
              </div>
              ${sourceBadge("estimate", "估算")}
            </div>
            <div id="cost-panel"></div>
          </article>

          <article class="panel">
            <div class="panel-title">
              <div>
                <h2>使用来源</h2>
                <p>按 client 聚合最近数据</p>
              </div>
              ${sourceBadge("computed", "本地聚合")}
            </div>
            <div id="client-panel"></div>
          </article>

          <article class="panel">
            <div class="panel-title">
              <div>
                <h2>模型活动</h2>
                <p>按 turns 聚合</p>
              </div>
              ${sourceBadge("computed", "本地聚合")}
            </div>
            <div id="model-panel"></div>
          </article>

          <article class="panel">
            <div class="panel-title">
              <div>
                <h2>余量推测</h2>
                <p>百分比来自额度接口，token 为估算</p>
              </div>
              ${sourceBadge("estimate", "估算")}
            </div>
            <div id="remaining-panel"></div>
          </article>
        </section>
      </section>
    </section>

    <section id="report-view" class="view-panel">
      <section class="data-group">
        <div class="group-title">
          <div>
            ${sourceBadge("computed", "SQLite 汇总")}
            <h2>自定义范围报表</h2>
            <p>这里的数据由用户筛选日期范围决定，从结构化缓存表读取并按日期去重聚合。</p>
          </div>
          <div class="report-actions">
            <label>
              <span>from</span>
              <input id="report-from" type="date" />
            </label>
            <label>
              <span>to</span>
              <input id="report-to" type="date" />
            </label>
            <label>
              <span>top</span>
              <input id="report-top" type="number" min="1" max="100" value="10" />
            </label>
            <button id="report-refresh" type="button">刷新报表</button>
            <button id="report-export-md" type="button" class="secondary-button">导出 Markdown</button>
            <button id="report-export-csv" type="button" class="secondary-button">导出 CSV</button>
          </div>
        </div>

        <section id="report-summary" class="metric-grid"></section>
        <section id="report-range-scope" class="range-scope"></section>

        <section class="layout-grid">
          <article class="panel panel-wide">
            <div class="panel-title">
              <div>
                <h2>历史 Token 趋势</h2>
                <p id="report-daily-subtitle"></p>
              </div>
              <div class="panel-meta">
                ${sourceBadge("computed", "DB-backed")}
                <span id="report-status">未加载</span>
              </div>
            </div>
            <div id="report-daily-chart" class="chart-wrap"></div>
          </article>

          <article class="panel panel-wide">
            <div class="panel-title">
              <div>
                <h2>耗尽时间估算</h2>
                <p>基于去重后的历史 daily rows 与最新额度窗口</p>
              </div>
              ${sourceBadge("estimate", "本地推测")}
            </div>
            <div id="report-trend-panel"></div>
          </article>

          <article class="panel">
            <div class="panel-title">
              <div>
                <h2>额度窗口</h2>
                <p>最近一次已缓存额度样本</p>
              </div>
              ${sourceBadge("api", "wham_usage")}
            </div>
            <div id="report-window-panel"></div>
          </article>

          <article class="panel">
            <div class="panel-title">
              <div>
                <h2>Client Top</h2>
                <p>按去重后的 text_total_tokens 排序</p>
              </div>
              ${sourceBadge("computed", "SQLite")}
            </div>
            <div id="report-client-panel"></div>
          </article>

          <article class="panel">
            <div class="panel-title">
              <div>
                <h2>Model Top</h2>
                <p>按去重后的 turns 排序</p>
              </div>
              ${sourceBadge("computed", "SQLite")}
            </div>
            <div id="report-model-panel"></div>
          </article>
        </section>
      </section>
    </section>

    <section id="history-view" class="view-panel">
      <section class="data-group">
        <div class="group-title">
          <div>
            ${sourceBadge("meta", "本地缓存")}
            <h2>采集历史</h2>
            <p>每次刷新写入的 snapshot 与 endpoint raw response。</p>
          </div>
          <div class="history-actions">
            <span id="history-status" class="refresh-status">未加载</span>
            <button id="history-refresh" type="button">刷新列表</button>
            <button id="history-backfill" type="button" class="secondary-button">向前回填</button>
            <button id="history-reproject-all" type="button" class="secondary-button">重解析最近</button>
          </div>
        </div>

        <article class="panel history-sync-panel">
          <div class="panel-title">
            <div>
              <h2>History Sync</h2>
              <p>daily_workspace_usage 本地覆盖范围与回填计划</p>
            </div>
            ${sourceBadge("computed", "SQLite")}
          </div>
          <div id="history-sync-panel"></div>
        </article>

        <article class="panel run-log-panel">
          <div class="panel-title">
            <div>
              <h2>Collection Runs</h2>
              <p>采集任务状态与关联 snapshot</p>
            </div>
            ${sourceBadge("meta", "Run Log")}
          </div>
          <div id="collection-run-list" class="run-log-list"></div>
        </article>

        <section class="history-grid">
          <article class="panel history-list-panel">
            <div class="panel-title">
              <div>
                <h2>Snapshot</h2>
                <p>最近 50 次采集</p>
              </div>
              ${sourceBadge("meta", "SQLite")}
            </div>
            <div id="history-list" class="snapshot-list"></div>
          </article>

          <article class="panel history-detail-panel">
            <div class="panel-title">
              <div>
                <h2>Snapshot Detail</h2>
                <p>结构化投影与 raw response</p>
              </div>
              <div class="panel-meta">
                ${sourceBadge("meta", "Detail")}
                <button id="history-reproject-current" type="button" class="secondary-button" disabled>重解析当前</button>
              </div>
            </div>
            <div id="history-detail" class="snapshot-detail"></div>
          </article>
        </section>
      </section>
    </section>

    <section id="settings-view" class="view-panel">
      <section class="settings-grid">
        <article class="panel settings-panel">
          <div class="panel-title">
            <div>
              <h2>设置</h2>
              <p>保存到 Tauri app config 目录</p>
            </div>
            ${sourceBadge("meta", "SettingsStore")}
          </div>
          <form id="settings-form" class="settings-form">
            <label class="field-row" ${settingTooltipAttr("locale")}>
              <span>界面语言</span>
              <select id="setting-locale">
                <option value="zh-CN">简体中文</option>
                <option value="en-US">English</option>
              </select>
            </label>
            <label class="field-row" ${settingTooltipAttr("codexAuthPathOverride")}>
              <span>Codex auth path override</span>
              <input id="setting-auth-path" type="text" placeholder="留空使用默认 auth.json" />
            </label>
            <label class="field-row" ${settingTooltipAttr("databasePathOverride")}>
              <span>Database path override</span>
              <input id="setting-db-path" type="text" placeholder="留空使用默认 SQLite 路径" />
            </label>
            <section class="toggle-grid">
              <label class="toggle-row" ${settingTooltipAttr("launchOnStartup")}>
                <input id="setting-launch-startup" type="checkbox" />
                <span>开机自启</span>
              </label>
              <label class="toggle-row" ${settingTooltipAttr("startMinimizedToTray")}>
                <input id="setting-start-minimized" type="checkbox" />
                <span>启动时隐藏到托盘</span>
              </label>
              <label class="toggle-row" ${settingTooltipAttr("autoRefreshEnabled")}>
                <input id="setting-auto-refresh" type="checkbox" />
                <span>自动定时采集</span>
              </label>
              <label class="toggle-row" ${settingTooltipAttr("collectOnStartup")}>
                <input id="setting-collect-startup" type="checkbox" />
                <span>启动时采集一次</span>
              </label>
              <label class="toggle-row" ${settingTooltipAttr("saveRawResponses")}>
                <input id="setting-save-raw" type="checkbox" />
                <span>保存 raw response</span>
              </label>
              <label class="toggle-row" ${settingTooltipAttr("weeklyQuotaEnabled")}>
                <input id="setting-weekly-quota-enabled" type="checkbox" />
                <span>周额度估算</span>
              </label>
              <label class="toggle-row" ${settingTooltipAttr("usageAlertsEnabled")}>
                <input id="setting-alerts-enabled" type="checkbox" />
                <span>阈值提醒</span>
              </label>
              <label class="toggle-row" ${settingTooltipAttr("estimateUnavailableAlert")}>
                <input id="setting-estimate-alert" type="checkbox" />
                <span>估算不可用提醒</span>
              </label>
            </section>
            <section class="settings-number-grid">
              <label class="field-row" ${settingTooltipAttr("refreshIntervalMinutes")}>
                <span>刷新间隔（分钟）</span>
                <input id="setting-refresh-interval" type="number" min="1" max="1440" />
              </label>
              <label class="field-row" ${settingTooltipAttr("historyRetentionDays")}>
                <span>历史保留天数</span>
                <input id="setting-retention-days" type="number" min="1" max="3650" />
              </label>
              <label class="field-row" ${settingTooltipAttr("activePriceProfile")}>
                <span>价格 profile</span>
                <select id="setting-active-price"></select>
              </label>
              <label class="field-row" ${settingTooltipAttr("priceProfileLabel")}>
                <span>profile 名称</span>
                <input id="setting-price-label" type="text" />
              </label>
              <label class="field-row" ${settingTooltipAttr("priceInputPerMillion")}>
                <span>input $/M</span>
                <input id="setting-price-input" type="number" min="0" step="0.0001" />
              </label>
              <label class="field-row" ${settingTooltipAttr("priceCachedInputPerMillion")}>
                <span>cached input $/M</span>
                <input id="setting-price-cached" type="number" min="0" step="0.0001" />
              </label>
              <label class="field-row" ${settingTooltipAttr("priceOutputPerMillion")}>
                <span>output $/M</span>
                <input id="setting-price-output" type="number" min="0" step="0.0001" />
              </label>
              <label class="field-row" ${settingTooltipAttr("weeklyMinObservedTokens")}>
                <span>周额度最小观测 tokens</span>
                <input id="setting-weekly-min-tokens" type="number" min="1" />
              </label>
              <label class="field-row" ${settingTooltipAttr("weeklyFallbackTotalTokens")}>
                <span>周额度 fallback tokens</span>
                <input id="setting-weekly-fallback-total" type="number" min="1" placeholder="留空不使用 fallback" />
              </label>
              <label class="field-row" ${settingTooltipAttr("primaryAlertThreshold")}>
                <span>5 小时低余量阈值 %</span>
                <input id="setting-primary-alert-threshold" type="number" min="0" max="100" step="0.1" />
              </label>
              <label class="field-row" ${settingTooltipAttr("secondaryAlertThreshold")}>
                <span>每周低余量阈值 %</span>
                <input id="setting-secondary-alert-threshold" type="number" min="0" max="100" step="0.1" />
              </label>
            </section>
            <div class="settings-actions">
              <span id="settings-status" class="refresh-status">未加载</span>
              <button id="settings-save" type="submit">保存设置</button>
              <button id="settings-reset" type="button" class="secondary-button">重置</button>
            </div>
          </form>
        </article>

        <article class="panel settings-side-panel">
          <div class="panel-title">
            <div>
              <h2>调度器</h2>
              <p>当前进程内后台定时采集状态</p>
            </div>
            ${sourceBadge("meta", "Runtime")}
          </div>
          <div id="scheduler-panel" class="scheduler-panel"></div>
          <div class="scheduler-actions">
            <button id="scheduler-start" type="button">启动</button>
            <button id="scheduler-stop" type="button" class="secondary-button">停止</button>
            <button id="scheduler-run-now" type="button" class="secondary-button">立即采集</button>
          </div>
        </article>

        <article class="panel settings-side-panel">
          <div class="panel-title">
            <div>
              <h2>通知中心</h2>
              <p>本地提醒冷却与最近记录</p>
            </div>
            ${sourceBadge("meta", "Local")}
          </div>
          <div id="notification-panel" class="scheduler-panel"></div>
        </article>

        <article class="panel settings-side-panel">
          <div class="panel-title">
            <div>
              <h2>路径与价格</h2>
              <p>当前生效路径和 API 等价价格配置</p>
            </div>
            ${sourceBadge("meta", "Resolved")}
          </div>
          <div id="settings-detail" class="settings-detail"></div>
        </article>
      </section>
    </section>
  </section>
`;

const viewTabNodes = document.querySelectorAll<HTMLButtonElement>(".view-tab");
const viewPanelNodes = new Map<ViewKey, HTMLElement>(
  VIEW_DEFINITIONS.map((view) => [
    view.key,
    document.querySelector<HTMLElement>(`#${view.panelId}`)!
  ])
);
const refreshButton = document.querySelector<HTMLButtonElement>("#refresh")!;
const refreshStatusNode = document.querySelector<HTMLElement>("#refresh-status")!;
const overviewGuidanceNode = document.querySelector<HTMLElement>("#overview-guidance")!;
const mvpSummaryNode = document.querySelector<HTMLElement>("#mvp-summary")!;
const endpointHealthNode = document.querySelector<HTMLElement>("#endpoint-health")!;
const quotaSectionNode = document.querySelector<HTMLElement>("#quota-section")!;
const overviewWindowSubtitleNode = document.querySelector<HTMLElement>("#overview-window-subtitle")!;
const overviewWindowRangeNode = document.querySelector<HTMLElement>("#overview-window-range")!;
const overviewWindowHistoryChartNode = document.querySelector<HTMLElement>("#overview-window-history-chart")!;
const apiRangeScopeNode = document.querySelector<HTMLElement>("#api-range-scope")!;
const apiDailySectionNode = document.querySelector<HTMLElement>("#api-daily-section")!;
const metricsSectionNode = document.querySelector<HTMLElement>("#metrics-section")!;
const dailySubtitleNode = document.querySelector<HTMLElement>("#daily-subtitle")!;
const dailyRangeNode = document.querySelector<HTMLElement>("#daily-range")!;
const dailyChartNode = document.querySelector<HTMLElement>("#daily-chart")!;
const costPanelNode = document.querySelector<HTMLElement>("#cost-panel")!;
const clientPanelNode = document.querySelector<HTMLElement>("#client-panel")!;
const modelPanelNode = document.querySelector<HTMLElement>("#model-panel")!;
const remainingPanelNode = document.querySelector<HTMLElement>("#remaining-panel")!;
const historyRefreshButton = document.querySelector<HTMLButtonElement>("#history-refresh")!;
const historyBackfillButton = document.querySelector<HTMLButtonElement>("#history-backfill")!;
const historyReprojectAllButton = document.querySelector<HTMLButtonElement>("#history-reproject-all")!;
const historyReprojectCurrentButton = document.querySelector<HTMLButtonElement>("#history-reproject-current")!;
const historyStatusNode = document.querySelector<HTMLElement>("#history-status")!;
const historyListNode = document.querySelector<HTMLElement>("#history-list")!;
const historyDetailNode = document.querySelector<HTMLElement>("#history-detail")!;
const collectionRunListNode = document.querySelector<HTMLElement>("#collection-run-list")!;
const historySyncPanelNode = document.querySelector<HTMLElement>("#history-sync-panel")!;
const reportFromInput = document.querySelector<HTMLInputElement>("#report-from")!;
const reportToInput = document.querySelector<HTMLInputElement>("#report-to")!;
const reportTopInput = document.querySelector<HTMLInputElement>("#report-top")!;
const reportRefreshButton = document.querySelector<HTMLButtonElement>("#report-refresh")!;
const reportExportMarkdownButton = document.querySelector<HTMLButtonElement>("#report-export-md")!;
const reportExportCsvButton = document.querySelector<HTMLButtonElement>("#report-export-csv")!;
const reportStatusNode = document.querySelector<HTMLElement>("#report-status")!;
const reportSummaryNode = document.querySelector<HTMLElement>("#report-summary")!;
const reportRangeScopeNode = document.querySelector<HTMLElement>("#report-range-scope")!;
const reportDailySubtitleNode = document.querySelector<HTMLElement>("#report-daily-subtitle")!;
const reportDailyChartNode = document.querySelector<HTMLElement>("#report-daily-chart")!;
const reportTrendPanelNode = document.querySelector<HTMLElement>("#report-trend-panel")!;
const reportWindowPanelNode = document.querySelector<HTMLElement>("#report-window-panel")!;
const reportClientPanelNode = document.querySelector<HTMLElement>("#report-client-panel")!;
const reportModelPanelNode = document.querySelector<HTMLElement>("#report-model-panel")!;
const settingsFormNode = document.querySelector<HTMLFormElement>("#settings-form")!;
const settingsLocaleSelect = document.querySelector<HTMLSelectElement>("#setting-locale")!;
const settingsAuthPathInput = document.querySelector<HTMLInputElement>("#setting-auth-path")!;
const settingsDbPathInput = document.querySelector<HTMLInputElement>("#setting-db-path")!;
const settingsLaunchStartupInput = document.querySelector<HTMLInputElement>("#setting-launch-startup")!;
const settingsStartMinimizedInput = document.querySelector<HTMLInputElement>("#setting-start-minimized")!;
const settingsAutoRefreshInput = document.querySelector<HTMLInputElement>("#setting-auto-refresh")!;
const settingsCollectStartupInput = document.querySelector<HTMLInputElement>("#setting-collect-startup")!;
const settingsSaveRawInput = document.querySelector<HTMLInputElement>("#setting-save-raw")!;
const settingsWeeklyQuotaEnabledInput = document.querySelector<HTMLInputElement>("#setting-weekly-quota-enabled")!;
const settingsAlertsEnabledInput = document.querySelector<HTMLInputElement>("#setting-alerts-enabled")!;
const settingsEstimateAlertInput = document.querySelector<HTMLInputElement>("#setting-estimate-alert")!;
const settingsRefreshIntervalInput = document.querySelector<HTMLInputElement>("#setting-refresh-interval")!;
const settingsRetentionDaysInput = document.querySelector<HTMLInputElement>("#setting-retention-days")!;
const settingsActivePriceSelect = document.querySelector<HTMLSelectElement>("#setting-active-price")!;
const settingsPriceLabelInput = document.querySelector<HTMLInputElement>("#setting-price-label")!;
const settingsPriceInputInput = document.querySelector<HTMLInputElement>("#setting-price-input")!;
const settingsPriceCachedInput = document.querySelector<HTMLInputElement>("#setting-price-cached")!;
const settingsPriceOutputInput = document.querySelector<HTMLInputElement>("#setting-price-output")!;
const settingsWeeklyMinTokensInput = document.querySelector<HTMLInputElement>("#setting-weekly-min-tokens")!;
const settingsWeeklyFallbackTotalInput = document.querySelector<HTMLInputElement>("#setting-weekly-fallback-total")!;
const settingsPrimaryAlertThresholdInput = document.querySelector<HTMLInputElement>("#setting-primary-alert-threshold")!;
const settingsSecondaryAlertThresholdInput = document.querySelector<HTMLInputElement>("#setting-secondary-alert-threshold")!;
const settingsStatusNode = document.querySelector<HTMLElement>("#settings-status")!;
const settingsSaveButton = document.querySelector<HTMLButtonElement>("#settings-save")!;
const settingsResetButton = document.querySelector<HTMLButtonElement>("#settings-reset")!;
const schedulerPanelNode = document.querySelector<HTMLElement>("#scheduler-panel")!;
const schedulerStartButton = document.querySelector<HTMLButtonElement>("#scheduler-start")!;
const schedulerStopButton = document.querySelector<HTMLButtonElement>("#scheduler-stop")!;
const schedulerRunNowButton = document.querySelector<HTMLButtonElement>("#scheduler-run-now")!;
const notificationPanelNode = document.querySelector<HTMLElement>("#notification-panel")!;
const settingsDetailNode = document.querySelector<HTMLElement>("#settings-detail")!;

let activeView: ViewKey = DEFAULT_VIEW;
let historyLoaded = false;
let reportLoaded = false;
let settingsLoaded = false;
let latestSnapshots: SnapshotSummary[] = [];
let selectedSnapshotId: string | null = null;
let currentSettingsState: SettingsState | null = null;
let editingPriceProfileId: string | null = null;
const chartInstances = new Map<string, EChartsType>();

window.addEventListener("resize", () => {
  resizeCharts();
});

viewTabNodes.forEach((node) => {
  node.addEventListener("click", () => {
    const view = node.dataset.view as ViewKey | undefined;
    if (view) switchView(view);
  });
});

app.addEventListener("click", (event) => {
  const target = event.target instanceof HTMLElement
    ? event.target.closest("[data-switch-view]")
    : null;
  const view = target?.getAttribute("data-switch-view") as ViewKey | null;

  if (view) {
    switchView(view);
  }
});

refreshButton.addEventListener("click", () => {
  void refreshDashboard();
});

historyRefreshButton.addEventListener("click", () => {
  void refreshHistory(selectedSnapshotId ?? undefined);
});

historyBackfillButton.addEventListener("click", () => {
  void runHistoryBackfill();
});

historyReprojectCurrentButton.addEventListener("click", () => {
  if (selectedSnapshotId) void reprojectCurrentSnapshot(selectedSnapshotId);
});

historyReprojectAllButton.addEventListener("click", () => {
  void reprojectRecentSnapshots();
});

reportRefreshButton.addEventListener("click", () => {
  void refreshReport();
});

reportExportMarkdownButton.addEventListener("click", () => {
  void exportReport("markdown");
});

reportExportCsvButton.addEventListener("click", () => {
  void exportReport("csv");
});

settingsFormNode.addEventListener("submit", (event) => {
  event.preventDefault();
  void saveSettings();
});

settingsLocaleSelect.addEventListener("change", () => {
  applyLocale(settingsLocaleSelect.value);
});

settingsActivePriceSelect.addEventListener("change", () => {
  if (currentSettingsState) {
    persistCurrentPriceProfileDraft();
    currentSettingsState.settings.activePriceProfileId = settingsActivePriceSelect.value
      || currentSettingsState.settings.activePriceProfileId;
    populatePriceProfileForm(currentSettingsState.settings);
  }
});

settingsResetButton.addEventListener("click", () => {
  void resetSettings();
});

schedulerStartButton.addEventListener("click", () => {
  void startScheduler();
});

schedulerStopButton.addEventListener("click", () => {
  void stopScheduler();
});

schedulerRunNowButton.addEventListener("click", () => {
  void runSchedulerNow();
});

switchView(DEFAULT_VIEW);
void refreshDashboard();

function switchView(view: ViewKey): void {
  activeView = view;

  viewTabNodes.forEach((node) => {
    const isActive = node.dataset.view === view;
    node.classList.toggle("active", isActive);
    node.setAttribute("aria-pressed", String(isActive));
  });

  viewPanelNodes.forEach((node, key) => {
    node.classList.toggle("active", key === view);
  });

  if (view === "report" && !reportLoaded) {
    void refreshReport();
  }
  if (view === "history" && !historyLoaded) {
    void refreshHistory(selectedSnapshotId ?? undefined);
  }
  if (view === "settings" && !settingsLoaded) {
    void refreshSettings();
  }

  requestAnimationFrame(resizeCharts);
}

async function refreshDashboard(): Promise<void> {
  setLoading(true);

  try {
    const result = await invoke<DashboardResult>("refresh_dashboard");
    renderDashboard(result);
    await refreshOverviewWindowHistory();
    if (activeView === "history") {
      void refreshHistory(result.snapshot?.id ?? undefined);
    } else if (result.snapshot) {
      historyLoaded = false;
    }
    if (result.snapshot) {
      reportLoaded = false;
    }
  } catch (error) {
    renderFatalError(error);
    if (activeView === "history") {
      void refreshHistory(selectedSnapshotId ?? undefined);
    }
  } finally {
    setLoading(false);
  }
}

async function refreshOverviewWindowHistory(): Promise<void> {
  overviewWindowSubtitleNode.textContent = "正在读取 wham_usage 历史";
  overviewWindowRangeNode.textContent = "";
  clearChart(
    OVERVIEW_QUOTA_WINDOW_CHART_ID,
    overviewWindowHistoryChartNode,
    renderEmpty("正在读取额度窗口历史。")
  );

  try {
    const recentRows = await invoke<ReportUsageWindow[]>("get_usage_window_history", {
      limit: 200
    });
    const recentChartRows = usageWindowChartRows(recentRows);
    if (!recentChartRows) {
      overviewWindowSubtitleNode.textContent = "还没有 wham_usage 历史";
      overviewWindowRangeNode.textContent = "";
      clearChart(
        OVERVIEW_QUOTA_WINDOW_CHART_ID,
        overviewWindowHistoryChartNode,
        renderEmpty("还没有缓存 wham_usage 额度窗口历史。开启自动定时采集后，这里会逐步形成 5h / 7d 曲线。")
      );
      return;
    }

    const scopedRows = await invoke<ReportUsageWindow[]>("get_usage_window_history", {
      limit: 50_000,
      fromMs: recentChartRows.domain.min,
      toMs: recentChartRows.domain.max
    });
    renderOverviewWindowHistoryChart(scopedRows);
  } catch (error) {
    overviewWindowSubtitleNode.textContent = "窗口历史读取失败";
    overviewWindowRangeNode.textContent = "";
    clearChart(
      OVERVIEW_QUOTA_WINDOW_CHART_ID,
      overviewWindowHistoryChartNode,
      renderGuidancePanel(
        "额度窗口历史读取失败",
        formatError(error),
        ["这不会影响当前额度卡片；历史趋势依赖本地 SQLite usage_windows 缓存。"],
        "warning",
        [{ label: "打开历史", view: "history" }]
      )
    );
  }
}

async function refreshHistory(preferredSnapshotId?: string): Promise<void> {
  historyRefreshButton.disabled = true;
  historyStatusNode.textContent = "正在读取";

  try {
    const [snapshots, collectionRuns, syncStatus] = await Promise.all([
      invoke<SnapshotSummary[]>("list_snapshots", { limit: 50 }),
      invoke<CollectionRunRecord[]>("list_collection_runs", { limit: 50 }),
      invoke<HistorySyncStatus>("get_history_sync_status")
    ]);
    latestSnapshots = snapshots;
    historyLoaded = true;

    const preferred = preferredSnapshotId && snapshots.some((snapshot) => snapshot.id === preferredSnapshotId)
      ? preferredSnapshotId
      : null;
    const existing = selectedSnapshotId && snapshots.some((snapshot) => snapshot.id === selectedSnapshotId)
      ? selectedSnapshotId
      : null;
    selectedSnapshotId = preferred ?? existing ?? snapshots[0]?.id ?? null;

    historySyncPanelNode.innerHTML = renderHistorySyncStatus(syncStatus);
    renderCollectionRuns(collectionRuns);
    renderHistoryList(snapshots, selectedSnapshotId);

    if (selectedSnapshotId) {
      historyReprojectCurrentButton.disabled = false;
      await loadSnapshotDetail(selectedSnapshotId);
    } else {
      historyStatusNode.textContent = "无历史";
      historyReprojectCurrentButton.disabled = true;
      historyDetailNode.innerHTML = renderGuidancePanel(
        "还没有缓存快照",
        "刷新一次用量概览会写入第一份 snapshot；也可以在设置里开启启动采集或自动后台刷新。",
        ["点击顶部刷新按钮会立即请求两个核心接口。", "采集成功后，这里会显示 snapshot 和 raw response 详情。"],
        "info",
        [{ label: "打开设置", view: "settings" }]
      );
    }
  } catch (error) {
    historyLoaded = false;
    historyStatusNode.textContent = "历史读取失败";
    historyReprojectCurrentButton.disabled = true;
    historyListNode.innerHTML = renderGuidancePanel(
      "历史读取失败",
      formatError(error),
      ["检查设置页里的 effective_database_path。", "如果使用了 database_path_override，确认目录存在且可写。"],
      "error",
      [{ label: "打开设置", view: "settings" }]
    );
    collectionRunListNode.innerHTML = "";
    historySyncPanelNode.innerHTML = "";
    historyDetailNode.innerHTML = "";
  } finally {
    historyRefreshButton.disabled = false;
  }
}

async function runHistoryBackfill(): Promise<void> {
  setHistoryMaintenanceBusy(true, "正在向前回填历史");

  try {
    const result = await invoke<HistoryBackfillResult>("run_history_backfill", { maxWindows: 4 });
    historyLoaded = false;
    reportLoaded = false;
    await refreshHistory(result.latestSnapshotId ?? selectedSnapshotId ?? undefined);
    historyStatusNode.textContent = result.success
      ? `回填完成 · ${result.requestedWindowCount} windows`
      : "回填部分失败";
    historySyncPanelNode.insertAdjacentHTML("afterbegin", renderHistoryBackfillResult(result));
  } catch (error) {
    historyStatusNode.textContent = "回填失败";
    historySyncPanelNode.insertAdjacentHTML("afterbegin", renderGuidancePanel(
      "历史回填失败",
      formatError(error),
      ["历史回填需要可用的 Codex OAuth，并会按 364 天窗口请求 daily_workspace_usage。", "如果 OAuth 过期，请先打开 Codex 或重新登录。"],
      "error",
      [{ label: "打开设置", view: "settings" }]
    ));
  } finally {
    setHistoryMaintenanceBusy(false);
  }
}

async function loadSnapshotDetail(snapshotId: string): Promise<void> {
  selectedSnapshotId = snapshotId;
  historyReprojectCurrentButton.disabled = false;
  renderHistoryList(latestSnapshots, selectedSnapshotId);
  historyStatusNode.textContent = "正在读取详情";
  historyDetailNode.innerHTML = renderEmpty("正在读取快照详情。");

  try {
    const detail = await invoke<SnapshotDetail | null>("get_snapshot_detail", { snapshotId });

    if (!detail) {
      historyStatusNode.textContent = "快照不存在";
      historyReprojectCurrentButton.disabled = true;
      historyDetailNode.innerHTML = renderEmpty("没有找到这个 snapshot。");
      return;
    }

    selectedSnapshotId = detail.snapshot.id;
    historyStatusNode.textContent = `${formatFullDateTime(detail.snapshot.collectedAtMs)} · ${detail.endpointSamples.length} samples`;
    historyDetailNode.innerHTML = renderSnapshotDetail(detail);
  } catch (error) {
    historyStatusNode.textContent = "详情读取失败";
    historyDetailNode.innerHTML = renderEmpty(formatError(error));
  }
}

async function reprojectCurrentSnapshot(snapshotId: string): Promise<void> {
  setHistoryMaintenanceBusy(true, "正在重解析当前 snapshot");

  try {
    const result = await invoke<ReprojectSnapshotResult | null>("reproject_snapshot", { snapshotId });
    reportLoaded = false;

    if (!result) {
      historyStatusNode.textContent = "snapshot 不存在";
      historyDetailNode.innerHTML = renderGuidancePanel(
        "无法重解析当前 snapshot",
        `没有找到 snapshot: ${snapshotId}`,
        ["请先同步历史列表，再选择仍然存在的 snapshot。"],
        "warning"
      );
      return;
    }

    await loadSnapshotDetail(result.snapshotId);
    historyStatusNode.textContent = `已重解析 ${result.snapshotId}`;
    historyDetailNode.insertAdjacentHTML("afterbegin", renderReprojectSnapshotResult(result));
  } catch (error) {
    historyStatusNode.textContent = "重解析失败";
    historyDetailNode.insertAdjacentHTML("afterbegin", renderGuidancePanel(
      "重解析失败",
      formatError(error),
      ["Replay/Reproject 依赖保存的 raw_json。", "如果关闭了保存 raw response，旧样本只能保留采集时生成的结构化投影。"],
      "error"
    ));
  } finally {
    setHistoryMaintenanceBusy(false);
  }
}

async function reprojectRecentSnapshots(): Promise<void> {
  setHistoryMaintenanceBusy(true, "正在批量重解析");

  try {
    const result = await invoke<ReprojectBatchResult>("reproject_all_snapshots", { limit: 500 });
    reportLoaded = false;
    historyLoaded = false;
    await refreshHistory(selectedSnapshotId ?? undefined);
    historyStatusNode.textContent = `已重解析 ${result.reprojectedSnapshotCount}/${result.foundSnapshotCount} snapshots`;
    historyDetailNode.insertAdjacentHTML("afterbegin", renderReprojectBatchResult(result));
  } catch (error) {
    historyStatusNode.textContent = "批量重解析失败";
    historyDetailNode.insertAdjacentHTML("afterbegin", renderGuidancePanel(
      "批量重解析失败",
      formatError(error),
      ["批量重解析会逐个读取最近 snapshots 的 raw_json 并替换结构化投影。", "如果数据库路径不可写或 raw_json 不存在，请先检查设置与存储诊断。"],
      "error",
      [{ label: "打开设置", view: "settings" }]
    ));
  } finally {
    setHistoryMaintenanceBusy(false);
  }
}

async function refreshReport(): Promise<void> {
  setReportBusy(true, "正在读取");

  try {
    const fromDate = normalizedInputValue(reportFromInput.value);
    const toDate = normalizedInputValue(reportToInput.value);
    const topN = Number(reportTopInput.value) || 10;
    const [report, trends] = await Promise.all([
      invoke<UsageReport>("get_usage_report", { fromDate, toDate, topN }),
      invoke<UsageTrends>("get_usage_trends", { fromDate, toDate })
    ]);
    reportLoaded = true;
    renderReport(report, trends);
  } catch (error) {
    reportLoaded = false;
    reportStatusNode.textContent = "读取失败";
    reportSummaryNode.innerHTML = "";
    reportRangeScopeNode.innerHTML = "";
    reportDailySubtitleNode.textContent = "";
    clearChart(REPORT_DAILY_CHART_ID, reportDailyChartNode, renderGuidancePanel(
      "报表读取失败",
      formatError(error),
      ["报表依赖 SQLite 结构化缓存表。", "先确认历史页可以读取 snapshot，再回到报表页刷新。"],
      "error",
      [{ label: "打开历史", view: "history" }]
    ));
    reportTrendPanelNode.innerHTML = "";
    reportWindowPanelNode.innerHTML = "";
    reportClientPanelNode.innerHTML = "";
    reportModelPanelNode.innerHTML = "";
  } finally {
    setReportBusy(false);
  }
}

async function exportReport(format: UsageReportExportFormat): Promise<void> {
  const label = format === "markdown" ? "Markdown" : "CSV";
  setReportBusy(true, `正在导出 ${label}`);

  try {
    const exported = await invoke<SavedUsageReportExport>("save_usage_report_export", {
      format,
      fromDate: normalizedInputValue(reportFromInput.value),
      toDate: normalizedInputValue(reportToInput.value),
      topN: Number(reportTopInput.value) || 10
    });
    reportStatusNode.textContent = `已保存 ${exported.fileName} · ${formatBytes(exported.byteCount)} · ${exported.filePath}`;
  } catch (error) {
    reportStatusNode.textContent = `导出失败：${formatError(error)}`;
  } finally {
    setReportBusy(false);
  }
}

async function refreshSettings(): Promise<void> {
  setSettingsBusy(true, "正在读取");

  try {
    const [settingsState, schedulerStatus, storageStatus, notificationStatus] = await Promise.all([
      invoke<SettingsState>("get_settings"),
      invoke<SchedulerStatus>("scheduler_status"),
      invoke<StorageMaintenanceStatus>("storage_maintenance_status"),
      invoke<NotificationStatus>("notification_status")
    ]);
    settingsLoaded = true;
    currentSettingsState = settingsState;
    renderSettings(settingsState, storageStatus);
    renderSchedulerStatus(schedulerStatus);
    renderNotificationStatus(notificationStatus);
    settingsStatusNode.textContent = "已加载";
  } catch (error) {
    settingsLoaded = false;
    settingsStatusNode.textContent = "读取失败";
    settingsDetailNode.innerHTML = renderGuidancePanel(
      "设置读取失败",
      formatError(error),
      ["应用无法读取设置文件时，会回退到默认路径尝试采集。", "如果是权限问题，请检查 Tauri app config 目录。"],
      "error"
    );
    schedulerPanelNode.innerHTML = "";
    notificationPanelNode.innerHTML = "";
  } finally {
    setSettingsBusy(false);
  }
}

async function saveSettings(): Promise<void> {
  if (!currentSettingsState) {
    await refreshSettings();
    if (!currentSettingsState) return;
  }

  setSettingsBusy(true, "正在保存");
  try {
    const state = await invoke<SettingsState>("save_settings", {
      appSettings: settingsFromForm(currentSettingsState.settings)
    });
    currentSettingsState = state;
    const [schedulerStatus, storageStatus, notificationStatus] = await Promise.all([
      invoke<SchedulerStatus>("scheduler_status"),
      invoke<StorageMaintenanceStatus>("storage_maintenance_status"),
      invoke<NotificationStatus>("notification_status")
    ]);
    renderSettings(state, storageStatus);
    renderSchedulerStatus(schedulerStatus);
    renderNotificationStatus(notificationStatus);
    settingsStatusNode.textContent = "已保存";
  } catch (error) {
    settingsStatusNode.textContent = `保存失败：${formatError(error)}`;
  } finally {
    setSettingsBusy(false);
  }
}

async function resetSettings(): Promise<void> {
  setSettingsBusy(true, "正在重置");
  try {
    const state = await invoke<SettingsState>("reset_settings");
    currentSettingsState = state;
    const [schedulerStatus, storageStatus, notificationStatus] = await Promise.all([
      invoke<SchedulerStatus>("scheduler_status"),
      invoke<StorageMaintenanceStatus>("storage_maintenance_status"),
      invoke<NotificationStatus>("notification_status")
    ]);
    renderSettings(state, storageStatus);
    renderSchedulerStatus(schedulerStatus);
    renderNotificationStatus(notificationStatus);
    settingsStatusNode.textContent = "已重置";
  } catch (error) {
    settingsStatusNode.textContent = `重置失败：${formatError(error)}`;
  } finally {
    setSettingsBusy(false);
  }
}

async function startScheduler(): Promise<void> {
  setSchedulerBusy(true);
  try {
    const status = await invoke<SchedulerStatus>("start_scheduler");
    renderSchedulerStatus(status);
  } catch (error) {
    schedulerPanelNode.innerHTML = renderEmpty(formatError(error));
  } finally {
    setSchedulerBusy(false);
  }
}

async function stopScheduler(): Promise<void> {
  setSchedulerBusy(true);
  try {
    const status = await invoke<SchedulerStatus>("stop_scheduler");
    renderSchedulerStatus(status);
  } catch (error) {
    schedulerPanelNode.innerHTML = renderEmpty(formatError(error));
  } finally {
    setSchedulerBusy(false);
  }
}

async function runSchedulerNow(): Promise<void> {
  setSchedulerBusy(true);
  try {
    const result = await invoke<SchedulerRunResult>("run_scheduler_now");
    const status = await invoke<SchedulerStatus>("scheduler_status");
    renderSchedulerStatus(status, result);
    if (result.snapshotId) {
      historyLoaded = false;
      reportLoaded = false;
    }
  } catch (error) {
    schedulerPanelNode.innerHTML = renderEmpty(formatError(error));
  } finally {
    setSchedulerBusy(false);
  }
}

function setLoading(loading: boolean): void {
  refreshButton.disabled = loading;
  refreshButton.textContent = loading ? "刷新中..." : "刷新";
  refreshStatusNode.textContent = loading ? "正在请求两个接口" : "就绪";
}

function setReportBusy(busy: boolean, status?: string): void {
  reportRefreshButton.disabled = busy;
  reportExportMarkdownButton.disabled = busy;
  reportExportCsvButton.disabled = busy;
  if (status) reportStatusNode.textContent = status;
}

function renderDashboard(result: DashboardResult): void {
  const quotaWindows = quotaWindowsFromParsed(result.usage.parsedResponse);
  const dailyRows = dailyRowsFromParsed(result.dailyWorkspace.parsedResponse);
  const derived = result.derivedMetrics;

  const storageStatus = result.storageError
    ? "存储失败"
    : result.snapshot
      ? `已缓存 ${result.snapshot.endpointSampleCount} 条`
      : "未缓存";
  refreshStatusNode.textContent = `${formatDateTime(result.queriedAt)} · ${result.success ? "请求成功" : "部分失败"} · ${storageStatus}`;
  overviewGuidanceNode.innerHTML = renderDashboardGuidance(result);
  mvpSummaryNode.innerHTML = renderMvpSummary(result, quotaWindows);
  endpointHealthNode.innerHTML = renderEndpointHealth(result);
  quotaSectionNode.innerHTML = quotaWindows.length
    ? quotaWindows.map((window) => renderQuotaCard(window)).join("")
    : renderEmpty("没有解析到额度窗口。");
  apiRangeScopeNode.innerHTML = renderApiRangeScope(result, dailyRows);
  apiDailySectionNode.innerHTML = renderApiDailyMetrics(dailyRows[dailyRows.length - 1]);
  metricsSectionNode.innerHTML = renderMetrics(derived, dailyRows);

  dailySubtitleNode.textContent = dailyRows.length
    ? `${dailyRows.length} 天 API 返回数据 · 区间合计 ${formatCompact(derived.allTotals.totalTokens)} tokens`
    : "没有 daily workspace 数据";
  dailyRangeNode.textContent = formatDateRange(dailyRows);
  renderDailyChart(dailyChartNode, dailyRows, API_DAILY_CHART_ID);
  costPanelNode.innerHTML = renderCostPanel(derived.costs);
  clientPanelNode.innerHTML = renderRankList(derived.clients, "totalTokens", (row) => row.clientId, renderClientDetail);
  modelPanelNode.innerHTML = renderRankList(derived.models, "turns", (row) => row.model, renderModelDetail);
  remainingPanelNode.innerHTML = renderRemainingPanel(derived.remaining, derived.usageEstimate);
}

function renderReport(report: UsageReport, trends: UsageTrends): void {
  const dailyRows = report.dailyTotals.map(reportDailyToChartRow);
  const totals = sumReportDailyRows(report.dailyTotals);
  const successRate = report.snapshotStats.totalSnapshots > 0
    ? report.snapshotStats.successSnapshots / report.snapshotStats.totalSnapshots * 100
    : null;

  reportStatusNode.textContent = `${formatReportRange(report.range)} · ${report.dailyTotals.length} days`;
  reportDailySubtitleNode.textContent = report.dailyTotals.length
    ? `${formatCompact(totals.totalTokens)} tokens · ${formatCompact(totals.turns)} turns`
    : "没有可聚合的 daily usage rows";
  reportSummaryNode.innerHTML = [
    metricCard("Snapshots", formatNumber(report.snapshotStats.totalSnapshots), `${formatNullablePercent(successRate)} success`),
    metricCard("Date Range", report.dailyTotals.length ? formatDateRange(dailyRows) : "-", "usage_date"),
    metricCard("Total Tokens", formatCompact(totals.totalTokens), `${formatCompact(totals.outputTokens)} output`),
    metricCard("Turns", formatCompact(totals.turns), `${formatCompact(totals.threads)} threads`),
    metricCard("Credits", formatCompact(totals.credits), `${formatNumber(report.dailyTotals.length)} days`),
    metricCard("Latest Snapshot", report.latestSnapshot ? formatDateTime(report.latestSnapshot.collectedAtMs) : "-", report.latestSnapshot?.overallStatus ?? "none")
  ].join("");
  reportRangeScopeNode.innerHTML = renderReportRangeScope(report, trends);
  renderDailyChart(reportDailyChartNode, dailyRows, REPORT_DAILY_CHART_ID, {
    visibleWindowDays: 30,
    emptyText: "这个报表范围内没有 daily workspace usage。"
  });
  reportTrendPanelNode.innerHTML = renderUsageTrends(trends);
  reportWindowPanelNode.innerHTML = renderReportWindows(report.latestUsageWindows);
  reportClientPanelNode.innerHTML = renderReportClients(report.clientTotals);
  reportModelPanelNode.innerHTML = renderReportModels(report.modelTotals);
}

function renderUsageTrends(trends: UsageTrends): string {
  const fastWindow = trends.recentWindows.find((window) => window.windowKey === "recent_7_days");
  const stableWindow = trends.recentWindows.find((window) => window.windowKey === "recent_30_days");

  return `
    <section class="projection-grid">
      ${projectionMetric("sample_days", trends.sampleDayCount, formatNullableDateRange(trends.firstDate, trends.lastDate))}
      ${projectionMetric("daily_burn", formatNullableCompact(trends.activeDailyBurnTokens), `${trends.activeDailyBurnSampleDays} day sample`)}
      ${projectionMetric("7d_avg", formatNullableCompact(fastWindow?.avgTokensPerDay ?? null), `${formatCompact(fastWindow?.totalTokens ?? 0)} tokens`)}
      ${projectionMetric("30d_avg", formatNullableCompact(stableWindow?.avgTokensPerDay ?? null), `${formatCompact(stableWindow?.totalTokens ?? 0)} tokens`)}
      ${projectionMetric("total_tokens", formatCompact(trends.totalTokens), `${formatCompact(trends.totalTurns)} turns`)}
      ${projectionMetric("generated", formatDateTime(trends.generatedAtMs), "projection time")}
    </section>
    ${trends.quotaProjections.length ? `
      <div class="remaining-list">
        ${trends.quotaProjections.map(renderQuotaProjection).join("")}
      </div>
    ` : renderEmpty("还没有可用于耗尽估算的额度窗口。")}
    ${trends.warnings.length ? `
      <div class="warning-list">
        ${trends.warnings.map((warning) => `
          <article class="warning-card">
            <div>
              <strong>${escapeHtml(warning.warningKey)}</strong>
              <span>trend projection</span>
            </div>
            <p>${escapeHtml(warning.message)}</p>
          </article>
        `).join("")}
      </div>
    ` : ""}
  `;
}

function renderApiRangeScope(result: DashboardResult, dailyRows: DailyRow[]): string {
  const okCount = [result.usage, result.dailyWorkspace].filter((endpoint) => endpoint.ok).length;
  const latestDaily = lastItem(dailyRows);

  return `
    <article>
      <span>Daily API 范围</span>
      <strong>${escapeHtml(formatDateRange(dailyRows))}</strong>
      <em>${escapeHtml(`${formatNumber(dailyRows.length)} daily rows`)}</em>
    </article>
    <article>
      <span>最新日报</span>
      <strong>${escapeHtml(latestDaily?.date ?? "-")}</strong>
      <em>${escapeHtml(latestDaily ? `${formatCompact(latestDaily.totalTokens)} tokens` : "waiting daily_workspace_usage")}</em>
    </article>
    <article>
      <span>本次请求</span>
      <strong>${escapeHtml(formatDateTime(result.queriedAt))}</strong>
      <em>${escapeHtml(`${okCount}/2 endpoints · ${result.success ? "success" : "partial"}`)}</em>
    </article>
  `;
}

function renderReportRangeScope(report: UsageReport, trends: UsageTrends): string {
  return `
    <article>
      <span>报表范围</span>
      <strong>${escapeHtml(formatReportRange(report.range))}</strong>
      <em>${escapeHtml(`${formatNumber(report.dailyTotals.length)} daily rows`)}</em>
    </article>
    <article>
      <span>趋势样本</span>
      <strong>${escapeHtml(formatNullableDateRange(trends.firstDate, trends.lastDate))}</strong>
      <em>${escapeHtml(`${formatNumber(trends.sampleDayCount)} sample days`)}</em>
    </article>
    <article>
      <span>Top N</span>
      <strong>${escapeHtml(formatNumber(report.range.topN))}</strong>
      <em>client / model</em>
    </article>
  `;
}

function renderOverviewWindowHistoryChart(rows: ReportUsageWindow[]): void {
  const chartRows = usageWindowChartRows(rows);
  if (!chartRows) {
    overviewWindowSubtitleNode.textContent = "当前窗口内没有可绘制样本";
    overviewWindowRangeNode.textContent = "";
    clearChart(
      OVERVIEW_QUOTA_WINDOW_CHART_ID,
      overviewWindowHistoryChartNode,
      renderEmpty("当前 7d 额度窗口内还没有可绘制的 wham_usage 样本。")
    );
    return;
  }

  overviewWindowSubtitleNode.textContent = `${chartRows.primaryRows.length} 5h samples · ${chartRows.secondaryRows.length} 7d samples`;
  overviewWindowRangeNode.textContent = quotaWindowRangeLabel(chartRows);
  overviewWindowHistoryChartNode.innerHTML = chartHost(
    OVERVIEW_QUOTA_WINDOW_CHART_ID,
    "当前 7d 额度窗口内的 5h 与 7d used_percent 共享时间轴图",
    "quota-window-combined-chart"
  );

  mountQuotaWindowCombinedChart(overviewWindowHistoryChartNode, OVERVIEW_QUOTA_WINDOW_CHART_ID, chartRows);
}

function usageWindowChartRows(rows: ReportUsageWindow[]): QuotaWindowCombinedChartRows | null {
  const primaryRows = filterUsageWindowHistory(rows, "primary", 18_000);
  const secondaryRows = filterUsageWindowHistory(rows, "secondary", 604_800);

  if (!primaryRows.length && !secondaryRows.length) {
    return null;
  }

  const chartRows = quotaWindowCombinedChartRows(primaryRows, secondaryRows);
  if (!chartRows.primaryRows.length && !chartRows.secondaryRows.length) {
    return null;
  }

  return chartRows;
}

function quotaWindowRangeLabel(chartRows: QuotaWindowCombinedChartRows): string {
  return `${formatDateTime(chartRows.domain.min)} - ${formatDateTime(chartRows.domain.max)}`;
}

function filterUsageWindowHistory(
  rows: ReportUsageWindow[],
  windowKey: string,
  limitWindowSeconds: number
): ReportUsageWindow[] {
  return rows
    .filter((row) => row.windowKey === windowKey || row.limitWindowSeconds === limitWindowSeconds)
    .sort((a, b) => a.sourceCollectedAtMs - b.sourceCollectedAtMs || a.sourceSnapshotId.localeCompare(b.sourceSnapshotId));
}

function renderQuotaProjection(projection: QuotaDepletionProjection): string {
  const windowLabel = formatWindowLabel(projection.limitWindowSeconds, projection.windowKey);
  const depletionText = projection.daysUntilEmpty === null
    ? "无法估算耗尽时间"
    : `${formatDays(projection.daysUntilEmpty)} 后耗尽`;
  const resetText = projection.daysUntilReset === null
    ? "reset -"
    : `${formatDays(projection.daysUntilReset)} 后 reset`;
  const warning = projection.warning
    ? `<em>${escapeHtml(projection.warning)}</em>`
    : `<em>${escapeHtml(`${resetText} · ${formatTrendStatus(projection.status)} · ${projection.confidence}`)}</em>`;

  return `
    <article class="remaining-row">
      <span>${escapeHtml(windowLabel)} · ${escapeHtml(projection.windowKey)}</span>
      <strong>${escapeHtml(depletionText)}</strong>
      <em>剩余 ${escapeHtml(formatNullableCompact(projection.remainingTokens))} tokens · ${escapeHtml(formatNullablePercent(projection.remainingPercent))} · 日均 ${escapeHtml(formatNullableCompact(projection.dailyBurnTokens))}</em>
      ${warning}
      <em>quota ${escapeHtml(formatNullableCompact(projection.totalQuotaTokens))} · used ${escapeHtml(formatNullableCompact(projection.usedTokens))} · reset ${escapeHtml(formatDateTime(projection.resetAtMs))} · ${escapeHtml(projection.source)}</em>
    </article>
  `;
}

function renderReportWindows(windows: ReportUsageWindow[]): string {
  if (!windows.length) return renderEmpty("还没有缓存额度窗口。");

  return `
    <div class="remaining-list">
      ${windows.map((window) => `
        <article class="remaining-row">
          <span>${escapeHtml(formatWindowLabel(window.limitWindowSeconds, window.windowKey))}</span>
          <strong>${formatNullablePercent(window.usedPercent)}</strong>
          <em>${escapeHtml(`reset ${formatDateTime(window.resetAtMs)} · ${formatWindowSeconds(window.limitWindowSeconds)}`)}</em>
        </article>
      `).join("")}
      <article class="estimate-box">
        <span>source snapshot</span>
        <strong>${escapeHtml(formatDateTime(windows[0].sourceCollectedAtMs))}</strong>
        <em>${escapeHtml(windows[0].sourceSnapshotId)}</em>
      </article>
    </div>
  `;
}

function renderReportClients(rows: ReportClientUsageTotal[]): string {
  const clients = rows.map((row): ClientRow => ({
    clientId: row.clientId,
    users: row.users,
    threads: row.threads,
    turns: row.turns,
    credits: row.credits,
    uncachedInputTokens: row.uncachedTextInputTokens,
    cachedInputTokens: row.cachedTextInputTokens,
    outputTokens: row.textOutputTokens,
    totalTokens: row.textTotalTokens
  }));

  return renderRankList(clients, "totalTokens", (row) => row.clientId, (row) => {
    const source = rows.find((candidate) => candidate.clientId === row.clientId);
    return `${formatCompact(row.turns)} turns · ${source?.firstDate ?? "-"} - ${source?.lastDate ?? "-"}`;
  });
}

function renderReportModels(rows: ReportModelUsageTotal[]): string {
  const models = rows.map((row): ModelRow => ({
    model: row.model,
    credits: row.credits,
    users: row.users,
    threads: row.threads,
    turns: row.turns
  }));

  return renderRankList(models, "turns", (row) => row.model, (row) => {
    const source = rows.find((candidate) => candidate.model === row.model);
    return `${formatCompact(row.credits)} credits · ${source?.firstDate ?? "-"} - ${source?.lastDate ?? "-"}`;
  });
}

function renderSettings(state: SettingsState, storageStatus: StorageMaintenanceStatus): void {
  const settings = state.settings;
  settingsLocaleSelect.value = normalizeLocale(settings.locale);
  applyLocale(settings.locale);
  settingsAuthPathInput.value = settings.codexAuthPathOverride ?? "";
  settingsDbPathInput.value = settings.databasePathOverride ?? "";
  settingsLaunchStartupInput.checked = settings.launchOnStartup;
  settingsStartMinimizedInput.checked = settings.startMinimizedToTray;
  settingsAutoRefreshInput.checked = settings.autoRefreshEnabled;
  settingsCollectStartupInput.checked = settings.collectOnStartup;
  settingsSaveRawInput.checked = settings.saveRawResponses;
  settingsWeeklyQuotaEnabledInput.checked = settings.weeklyQuota.enabled;
  settingsAlertsEnabledInput.checked = settings.usageAlerts.enabled;
  settingsEstimateAlertInput.checked = settings.usageAlerts.estimateUnavailableWarning;
  settingsRefreshIntervalInput.value = String(settings.autoRefreshIntervalMinutes);
  settingsRetentionDaysInput.value = settings.historyRetentionDays === null ? "" : String(settings.historyRetentionDays);
  settingsWeeklyMinTokensInput.value = String(settings.weeklyQuota.minObservedTokens);
  settingsWeeklyFallbackTotalInput.value = settings.weeklyQuota.fallbackTotalTokens === null ? "" : String(settings.weeklyQuota.fallbackTotalTokens);
  settingsPrimaryAlertThresholdInput.value = String(settings.usageAlerts.primaryRemainingPercentWarning);
  settingsSecondaryAlertThresholdInput.value = String(settings.usageAlerts.secondaryRemainingPercentWarning);
  settingsActivePriceSelect.innerHTML = settings.priceProfiles.map((profile) => `
    <option value="${escapeHtml(profile.id)}" ${profile.id === settings.activePriceProfileId ? "selected" : ""}>
      ${escapeHtml(profile.label)}
    </option>
  `).join("");
  populatePriceProfileForm(settings);
  settingsDetailNode.innerHTML = renderSettingsDetail(state, storageStatus);
}

function populatePriceProfileForm(settings: AppSettings): void {
  const profile = findPriceProfile(settings, settingsActivePriceSelect.value || settings.activePriceProfileId);
  editingPriceProfileId = profile?.id ?? null;
  settingsPriceLabelInput.value = profile?.label ?? "";
  settingsPriceInputInput.value = profile ? String(profile.inputPerMillion) : "";
  settingsPriceCachedInput.value = profile ? String(profile.cachedInputPerMillion) : "";
  settingsPriceOutputInput.value = profile ? String(profile.outputPerMillion) : "";
}

function persistCurrentPriceProfileDraft(): void {
  if (!currentSettingsState || !editingPriceProfileId) return;
  currentSettingsState.settings.priceProfiles = priceProfilesFromForm(
    currentSettingsState.settings.priceProfiles,
    editingPriceProfileId
  );
}

function findPriceProfile(settings: AppSettings, profileId: string): PriceProfileSetting | undefined {
  return settings.priceProfiles.find((profile) => profile.id === profileId)
    ?? settings.priceProfiles.find((profile) => profile.id === settings.activePriceProfileId)
    ?? settings.priceProfiles[0];
}

function renderSettingsDetail(state: SettingsState, storageStatus: StorageMaintenanceStatus): string {
  return `
    <dl class="settings-detail-list">
      <div>
        <dt>settings_path</dt>
        <dd>${escapeHtml(state.settingsPath)}</dd>
      </div>
      <div>
        <dt>effective_codex_auth_path</dt>
        <dd>${escapeHtml(state.effectiveCodexAuthPath)}</dd>
      </div>
      <div>
        <dt>effective_database_path</dt>
        <dd>${escapeHtml(state.effectiveDatabasePath)}</dd>
      </div>
      <div>
        <dt>weekly_quota</dt>
        <dd>${state.settings.weeklyQuota.enabled ? "enabled" : "disabled"} · min ${formatCompact(state.settings.weeklyQuota.minObservedTokens)} · fallback ${state.settings.weeklyQuota.fallbackTotalTokens === null ? "-" : formatCompact(state.settings.weeklyQuota.fallbackTotalTokens)}</dd>
      </div>
      <div>
        <dt>usage_alerts</dt>
        <dd>${state.settings.usageAlerts.enabled ? "enabled" : "disabled"} · primary ${formatNullablePercent(state.settings.usageAlerts.primaryRemainingPercentWarning)} · secondary ${formatNullablePercent(state.settings.usageAlerts.secondaryRemainingPercentWarning)}</dd>
      </div>
    </dl>
    <div class="history-table-wrap">
      <table class="history-table compact">
        <thead>
          <tr>
            <th>profile</th>
            <th>id</th>
            <th>input/M</th>
            <th>cached/M</th>
            <th>output/M</th>
          </tr>
        </thead>
        <tbody>
          ${state.settings.priceProfiles.map((profile) => `
            <tr>
              <td>${escapeHtml(profile.label)}${profile.id === state.settings.activePriceProfileId ? " · active" : ""}</td>
              <td class="mono-cell">${escapeHtml(profile.id)}</td>
              <td>${formatCurrency(profile.inputPerMillion)}</td>
              <td>${formatCurrency(profile.cachedInputPerMillion)}</td>
              <td>${formatCurrency(profile.outputPerMillion)}</td>
            </tr>
          `).join("")}
        </tbody>
      </table>
    </div>
    ${renderStorageDiagnostics(storageStatus)}
  `;
}

function renderStorageDiagnostics(status: StorageMaintenanceStatus): string {
  return historySubsection("storage_diagnostics", `${formatNumber(status.tableCounts.length)} tables`, `
    <section class="projection-grid storage-diagnostics-grid">
      ${projectionMetric("file_size", formatBytes(status.fileSizeBytes), status.existedBeforeOpen ? "existing database" : "created on inspection")}
      ${projectionMetric("schema", status.schemaVersion, `latest ${status.latestSchemaVersion}`)}
      ${projectionMetric("raw_responses", status.rawResponseCount, `${formatNumber(status.rawResponseChars)} chars`)}
      ${projectionMetric("latest_snapshot", formatDateTime(status.latestSnapshotCollectedAtMs), "collected_at")}
      ${projectionMetric("latest_run", formatDateTime(status.latestCollectionRunStartedAtMs), "started_at")}
    </section>
    <dl class="settings-detail-list compact-detail">
      <div>
        <dt>database_path</dt>
        <dd>${escapeHtml(status.databasePath)}</dd>
      </div>
    </dl>
    <div class="history-table-wrap">
      <table class="history-table compact">
        <thead>
          <tr>
            <th>table</th>
            <th>rows</th>
          </tr>
        </thead>
        <tbody>
          ${status.tableCounts.map((count) => `
            <tr>
              <td>${escapeHtml(count.tableName)}</td>
              <td>${formatNumber(count.rowCount)}</td>
            </tr>
          `).join("")}
        </tbody>
      </table>
    </div>
  `);
}

function renderSchedulerStatus(status: SchedulerStatus, runResult?: SchedulerRunResult): void {
  schedulerPanelNode.innerHTML = `
    <section class="scheduler-status-grid">
      ${projectionMetric("enabled", status.enabled ? "1" : "0", status.enabled ? "running interval" : "stopped")}
      ${projectionMetric("running", status.running ? "1" : "0", status.running ? "collection in progress" : "idle")}
      ${projectionMetric("interval", status.intervalMinutes || 0, "minutes")}
      ${projectionMetric("run_count", status.runCount, `generation ${status.generation}`)}
    </section>
    <dl class="settings-detail-list compact-detail">
      <div>
        <dt>next_run_at</dt>
        <dd>${escapeHtml(formatFullDateTime(status.nextRunAtMs))}</dd>
      </div>
      <div>
        <dt>last_started_at</dt>
        <dd>${escapeHtml(formatFullDateTime(status.lastStartedAtMs))}</dd>
      </div>
      <div>
        <dt>last_finished_at</dt>
        <dd>${escapeHtml(formatFullDateTime(status.lastFinishedAtMs))}</dd>
      </div>
      <div>
        <dt>last_snapshot_id</dt>
        <dd>${escapeHtml(status.lastSnapshotId ?? "-")}</dd>
      </div>
      <div>
        <dt>last_success</dt>
        <dd>${escapeHtml(status.lastSuccess === null ? "-" : String(status.lastSuccess))}</dd>
      </div>
      <div>
        <dt>last_error</dt>
        <dd>${escapeHtml(status.lastError ?? "-")}</dd>
      </div>
      <div>
        <dt>consecutive_failures</dt>
        <dd>${formatNumber(status.consecutiveFailureCount)}</dd>
      </div>
      <div>
        <dt>recovered_unfinished_runs</dt>
        <dd>${formatNumber(status.recoveredUnfinishedRunCount)}</dd>
      </div>
      <div>
        <dt>last_recovery_error</dt>
        <dd>${escapeHtml(status.lastRecoveryError ?? "-")}</dd>
      </div>
    </dl>
    ${runResult ? `
      <div class="history-note ${runResult.success ? "ok" : ""}">
        run_now: ${runResult.success ? "success" : "failed"} · ${escapeHtml(runResult.snapshotId ?? runResult.error ?? "-")}
      </div>
    ` : ""}
  `;
}

function renderNotificationStatus(status: NotificationStatus): void {
  notificationPanelNode.innerHTML = `
    <section class="scheduler-status-grid">
      ${projectionMetric("recent", status.recentNotifications.length, "notifications")}
      ${projectionMetric("cooldown", formatDurationSeconds(status.cooldownMs / 1000), "per key")}
      ${projectionMetric("suppressed", status.suppressedByCooldownCount, "cooldown hits")}
    </section>
    ${status.recentNotifications.length ? `
      <div class="run-log-list">
        ${status.recentNotifications.slice(0, 6).map((record) => `
          <article class="warning-card">
            <header>
              <strong>${escapeHtml(record.title)}</strong>
              <span>${escapeHtml(record.severity)} · ${escapeHtml(record.source)} · ${escapeHtml(formatFullDateTime(record.createdAtMs))}</span>
            </header>
            <p>${escapeHtml(record.body)}</p>
            <code>${escapeHtml(record.key)}</code>
          </article>
        `).join("")}
      </div>
    ` : renderEmpty("还没有本地通知记录。")}
  `;
}

function renderMvpSummary(result: DashboardResult, quotaWindows: QuotaWindow[]): string {
  const primaryWindow = quotaWindows.find((window) => window.key === "primary") ?? quotaWindows[0];
  const secondaryWindow = quotaWindows.find((window) => window.key === "secondary") ?? quotaWindows[1];
  const nextResetWindow = quotaWindows
    .filter((window) => window.resetAtMs !== null)
    .sort((left, right) => (left.resetAtMs ?? 0) - (right.resetAtMs ?? 0))[0];
  const storageValue = result.storageError
    ? "缓存失败"
    : result.snapshot
      ? "已缓存"
      : "未缓存";
  const storageDetail = result.storageError
    ? result.storageError
    : result.snapshot
      ? `${result.snapshot.endpointSampleCount} samples · ${result.snapshot.id}`
      : "本次没有写入 snapshot";

  return [
    summaryCard(
      "meta",
      "采集状态",
      result.success ? "正常" : "需处理",
      `${result.credentialStatus} · ${result.usage.ok && result.dailyWorkspace.ok ? "2/2 endpoints" : "接口异常"}`,
      result.success ? "ok" : "warning"
    ),
    summaryCard(
      "estimate",
      primaryWindow?.label ?? "5h 余量",
      formatNullablePercent(quotaRemainingPercent(primaryWindow)),
      primaryWindow
        ? `${primaryWindow.label} · 已用 ${formatNullablePercent(primaryWindow.usedPercent)}`
        : "等待 wham_usage",
      quotaRemainingPercent(primaryWindow) === null ? "neutral" : "ok"
    ),
    summaryCard(
      "estimate",
      secondaryWindow?.label ?? "7d 余量",
      formatNullablePercent(quotaRemainingPercent(secondaryWindow)),
      secondaryWindow
        ? `${secondaryWindow.label} · 已用 ${formatNullablePercent(secondaryWindow.usedPercent)}`
        : "等待 wham_usage",
      quotaRemainingPercent(secondaryWindow) === null ? "neutral" : "ok"
    ),
    summaryCard(
      "api",
      "下次重置",
      nextResetWindow ? formatDurationSeconds(nextResetWindow.resetAfterSeconds) : "-",
      nextResetWindow
        ? `${nextResetWindow.label} · ${formatDateTime(nextResetWindow.resetAtMs)}`
        : "等待 reset_at",
      nextResetWindow ? "ok" : "neutral"
    ),
    summaryCard(
      "meta",
      "本地缓存",
      storageValue,
      storageDetail,
      result.storageError ? "error" : result.snapshot ? "ok" : "neutral"
    )
  ].join("");
}

function quotaRemainingPercent(window: QuotaWindow | undefined): number | null {
  if (!window || window.usedPercent === null) return null;
  return Math.max(0, 100 - window.usedPercent);
}

function summaryCard(
  kind: "api" | "computed" | "estimate" | "meta",
  label: string,
  value: string,
  detail: string,
  tone: "ok" | "warning" | "error" | "neutral"
): string {
  return `
    <article class="summary-card ${tone}">
      <div class="card-title-row">
        ${sourceBadge(kind, kind === "api" ? "API" : kind === "computed" ? "本地计算" : kind === "estimate" ? "估算" : "状态")}
        <span>${escapeHtml(label)}</span>
      </div>
      <strong>${escapeHtml(value)}</strong>
      <em>${escapeHtml(detail)}</em>
    </article>
  `;
}

function renderDashboardGuidance(result: DashboardResult): string {
  const panels: string[] = [];

  if (result.credentialStatus !== "valid") {
    panels.push(renderCredentialGuidance(result));
  } else {
    const failedEndpoints = [result.usage, result.dailyWorkspace].filter((endpoint) => !endpoint.ok);
    if (failedEndpoints.length) {
      panels.push(renderGuidancePanel(
        "有接口请求失败",
        failedEndpoints.map((endpoint) => `${endpoint.key}: ${endpoint.error ?? "请求失败"}`).join("；"),
        ["如果是 401/403，通常需要重新登录 Codex ChatGPT OAuth。", "如果是网络错误，可以稍后重试或检查代理设置。"],
        "warning"
      ));
    }
  }

  if (result.storageError) {
    panels.push(renderGuidancePanel(
      "实时数据已返回，但本地缓存失败",
      result.storageError,
      ["历史页和报表依赖 SQLite 缓存；缓存失败时当前页面仍会显示实时数据。", "检查 database_path_override 指向的目录是否存在且可写。"],
      "warning",
      [{ label: "打开设置", view: "settings" }]
    ));
  }

  return panels.join("");
}

function renderCredentialGuidance(result: DashboardResult): string {
  const message = result.credentialMessage ?? "当前 Codex OAuth 凭据不可用。";
  const authPath = `auth path: ${result.authPath}`;

  switch (result.credentialStatus) {
    case "not_found":
      return renderGuidancePanel(
        "没有找到 Codex OAuth 凭据",
        message,
        ["先在命令行完成 Codex ChatGPT OAuth 登录。", authPath, "如果 auth.json 在自定义位置，可以到设置里填写 Codex auth path override。"],
        "error",
        [{ label: "打开设置", view: "settings" }]
      );
    case "unsupported":
      return renderGuidancePanel(
        "当前 auth_mode 不受支持",
        message,
        ["这个工具需要 `auth_mode: \"chatgpt\"` 的 Codex OAuth 凭据。", authPath, "重新用 ChatGPT OAuth 登录后再刷新。"],
        "error",
        [{ label: "打开设置", view: "settings" }]
      );
    case "expired":
      return renderGuidancePanel(
        "Codex OAuth 已失效",
        message,
        ["重新登录 Codex ChatGPT OAuth 后再刷新。", authPath],
        "error"
      );
    case "parse_error":
      return renderGuidancePanel(
        "无法解析 Codex auth.json",
        message,
        ["确认 auth.json 是完整 JSON，且包含 tokens.access_token。", authPath],
        "error",
        [{ label: "打开设置", view: "settings" }]
      );
    default:
      return renderGuidancePanel(
        "Codex OAuth 凭据不可用",
        message,
        [authPath],
        "error",
        [{ label: "打开设置", view: "settings" }]
      );
  }
}

function renderEndpointHealth(result: DashboardResult): string {
  return [result.usage, result.dailyWorkspace].map((endpoint) => `
    <article class="endpoint-card ${endpoint.ok ? "ok" : "error"}">
      <div class="endpoint-copy">
        ${sourceBadge("meta", "请求状态")}
        <span>${escapeHtml(endpoint.key)}</span>
      </div>
      <strong>${endpoint.status ?? "ERR"}</strong>
      <em>${escapeHtml(renderEndpointMeta(endpoint))}</em>
    </article>
  `).join("");
}

function renderEndpointMeta(endpoint: EndpointResult): string {
  if (!endpoint.ok) return endpoint.error ?? "请求失败";
  const warnings = endpoint.parserWarnings.length ? ` · ${endpoint.parserWarnings.length} warnings` : "";
  return `${endpoint.durationMs} ms · ${endpoint.parserName}@${endpoint.parserVersion}${warnings}`;
}

function renderQuotaCard(window: QuotaWindow): string {
  const used = clampPercent(window.usedPercent);

  return `
    <article class="quota-card">
      <div class="quota-copy">
        <div class="card-title-row">
          ${sourceBadge("api", "API")}
          <span>${escapeHtml(window.label)}</span>
        </div>
        <strong>${formatNullablePercent(used)}</strong>
        <p>字段 used_percent · ${escapeHtml(formatWindowSeconds(window.windowSeconds))}</p>
      </div>
      <div class="gauge" style="--value: ${used ?? 0}">
        <div>
          <strong>${formatNullablePercent(used)}</strong>
          <span>已用</span>
        </div>
      </div>
      <dl class="quota-meta">
        <div>
          <dt>limit_window_seconds</dt>
          <dd>${escapeHtml(formatWindowSeconds(window.windowSeconds))}</dd>
        </div>
        <div>
          <dt>reset_at</dt>
          <dd>${escapeHtml(formatDateTime(window.resetAtMs))}</dd>
        </div>
        <div>
          <dt>reset_after_seconds</dt>
          <dd>${escapeHtml(formatDurationSeconds(window.resetAfterSeconds))}</dd>
        </div>
      </dl>
    </article>
  `;
}

function renderApiDailyMetrics(latest: DailyRow | undefined): string {
  if (!latest) return renderEmpty("没有 latest daily workspace usage 字段。");

  return [
    apiMetricCard("date", latest.date, "data[].date"),
    apiMetricCard("users", formatNumber(latest.users), "data[].totals.users"),
    apiMetricCard("threads", formatNumber(latest.threads), "data[].totals.threads"),
    apiMetricCard("turns", formatNumber(latest.turns), "data[].totals.turns"),
    apiMetricCard("credits", formatNumber(latest.credits), "data[].totals.credits"),
    apiMetricCard("text_total_tokens", formatNumber(latest.totalTokens), "data[].totals.text_total_tokens"),
    apiMetricCard("uncached_text_input_tokens", formatNumber(latest.uncachedInputTokens), "data[].totals.uncached_text_input_tokens"),
    apiMetricCard("cached_text_input_tokens", formatNumber(latest.cachedInputTokens), "data[].totals.cached_text_input_tokens"),
    apiMetricCard("text_output_tokens", formatNumber(latest.outputTokens), "data[].totals.text_output_tokens")
  ].join("");
}

function apiMetricCard(label: string, value: string, detail: string): string {
  return `
    <article class="metric-card api-metric-card">
      <div class="card-title-row">
        ${sourceBadge("api", "API")}
        <span>${escapeHtml(label)}</span>
      </div>
      <strong>${escapeHtml(value)}</strong>
      <em>${escapeHtml(detail)}</em>
    </article>
  `;
}

function renderMetrics(metrics: DerivedDashboardMetrics, dailyRows: DailyRow[]): string {
  const totals = metrics.recentTotals;
  const allTotals = metrics.allTotals;

  return [
    metricCard(`${metrics.recentWindowDays} 天 Token 合计`, formatCompact(totals.totalTokens), `${formatCompact(totals.uncachedInputTokens)} 非缓存输入`),
    metricCard("输出占比", formatNullablePercent(metrics.outputSharePercent), `${formatCompact(totals.outputTokens)} output tokens`),
    metricCard("缓存输入占比", formatNullablePercent(metrics.cachedInputSharePercent), `${formatCompact(totals.cachedInputTokens)} cached input`),
    metricCard(`${metrics.recentWindowDays} 天轮次合计`, formatCompact(totals.turns), `${formatCompact(totals.threads)} threads`),
    metricCard("返回区间累计", formatCompact(allTotals.totalTokens), `${dailyRows.length} 天样本`),
    metricCard(`${metrics.recentWindowDays} 天 credits`, formatCompact(totals.credits), `formula set v${metrics.formulaSetVersion}`)
  ].join("");
}

function metricCard(label: string, value: string, detail: string): string {
  return `
    <article class="metric-card">
      <div class="card-title-row">
        ${sourceBadge("computed", "本地计算")}
        <span>${escapeHtml(label)}</span>
      </div>
      <strong>${escapeHtml(value)}</strong>
      <em>${escapeHtml(detail)}</em>
    </article>
  `;
}

function renderDailyChart(
  container: HTMLElement,
  rows: DailyRow[],
  chartId: string,
  options: DailyChartOptions = {}
): void {
  const emptyText = options.emptyText ?? "等待 daily workspace usage。";

  if (!rows.length) {
    clearChart(chartId, container, renderEmpty(emptyText));
    return;
  }

  container.innerHTML = chartHost(chartId, "每日 Token 使用堆叠柱状图", "daily-token-chart");

  const host = chartHostElement(container, chartId);
  if (!host) return;

  mountChart(chartId, host, dailyTokenChartOption(rows, options.visibleWindowDays));
}

function mountQuotaWindowCombinedChart(
  container: HTMLElement,
  chartId: string,
  rows: QuotaWindowCombinedChartRows
): void {
  disposeChart(chartId);

  const host = chartHostElement(container, chartId);
  if (!host) return;

  mountChart(chartId, host, quotaWindowCombinedChartOption(rows));
}

function chartHost(chartId: string, ariaLabel: string, className = ""): string {
  return `
    <div class="echart-shell">
      <div
        id="${escapeHtml(chartId)}"
        class="echart-host ${escapeHtml(className)}"
        role="img"
        aria-label="${escapeHtml(ariaLabel)}"
      ></div>
    </div>
  `;
}

function chartHostElement(container: HTMLElement, chartId: string): HTMLElement | null {
  return container.querySelector<HTMLElement>(`#${cssEscape(chartId)}`);
}

function clearChart(chartId: string, container: HTMLElement, content = ""): void {
  disposeChart(chartId);
  container.innerHTML = content;
}

function mountChart(chartId: string, host: HTMLElement, option: EChartsOption): void {
  disposeChart(chartId);
  const chart = echarts.init(host, undefined, { renderer: "canvas" });
  chart.setOption(option, true);
  chartInstances.set(chartId, chart);

  requestAnimationFrame(() => {
    chart.resize();
  });
}

function disposeChart(chartId: string): void {
  const chart = chartInstances.get(chartId);
  if (!chart) return;

  chart.dispose();
  chartInstances.delete(chartId);
}

function resizeCharts(): void {
  chartInstances.forEach((chart) => {
    chart.resize();
  });
}

function dailyTokenChartOption(rows: DailyRow[], visibleWindowDays?: number): EChartsOption {
  const visibleDays = Math.max(1, visibleWindowDays ?? rows.length);
  const needsZoom = rows.length > visibleDays;
  const visibleStart = rows[Math.max(0, rows.length - visibleDays)]?.date;
  const visibleEnd = lastItem(rows)?.date;

  return {
    aria: { enabled: true },
    color: [CHART_COLORS.uncached, CHART_COLORS.cached, CHART_COLORS.output],
    animationDuration: 220,
    grid: {
      top: 42,
      right: 18,
      bottom: needsZoom ? 58 : 30,
      left: 58,
      containLabel: true
    },
    legend: {
      top: 0,
      left: 0,
      itemWidth: 10,
      itemHeight: 10,
      textStyle: chartTextStyle()
    },
    tooltip: {
      trigger: "axis",
      confine: true,
      backgroundColor: CHART_COLORS.tooltipBg,
      borderWidth: 0,
      textStyle: { color: "#f9fafb" },
      axisPointer: {
        type: "shadow",
        shadowStyle: { color: "rgba(15, 98, 254, 0.08)" }
      },
      formatter: (params: unknown) => dailyTokenTooltip(params, rows)
    },
    xAxis: {
      type: "category",
      data: rows.map((row) => row.date),
      axisLabel: {
        color: CHART_COLORS.muted,
        formatter: (value: string) => value.slice(5)
      },
      axisLine: { lineStyle: { color: CHART_COLORS.axis } },
      axisTick: { show: false }
    },
    yAxis: {
      type: "value",
      axisLabel: {
        color: CHART_COLORS.muted,
        formatter: (value: number) => formatCompact(value)
      },
      splitLine: { lineStyle: { color: CHART_COLORS.grid, type: "dashed" } }
    },
    dataZoom: needsZoom
      ? [
          {
            type: "inside",
            xAxisIndex: 0,
            filterMode: "none",
            startValue: visibleStart,
            endValue: visibleEnd
          },
          {
            type: "slider",
            xAxisIndex: 0,
            height: 18,
            bottom: 10,
            borderColor: "transparent",
            fillerColor: "rgba(15, 98, 254, 0.12)",
            handleStyle: { color: CHART_COLORS.uncached },
            startValue: visibleStart,
            endValue: visibleEnd,
            textStyle: chartTextStyle(11)
          }
        ]
      : undefined,
    series: [
      dailyBarSeries("非缓存输入", rows.map((row) => row.uncachedInputTokens)),
      dailyBarSeries("缓存输入", rows.map((row) => row.cachedInputTokens)),
      dailyBarSeries("输出", rows.map((row) => row.outputTokens))
    ]
  };
}

function dailyBarSeries(name: string, data: number[]): Record<string, unknown> {
  return {
    name,
    type: "bar",
    stack: "tokens",
    data,
    barMaxWidth: 28,
    emphasis: {
      focus: "series",
      itemStyle: {
        shadowBlur: 10,
        shadowColor: "rgba(15, 23, 42, 0.18)"
      }
    }
  };
}

function quotaWindowCombinedChartOption(rows: QuotaWindowCombinedChartRows): EChartsOption {
  const denseSecondary = rows.secondaryRows.length > 240;
  const densePrimary = rows.primaryRows.length > 720;
  const resetBoundaries = fiveHourResetBoundaries(rows.primaryRows, rows.domain);

  return {
    aria: { enabled: true },
    color: [CHART_COLORS.secondaryWindow, CHART_COLORS.primaryWindow],
    animationDuration: 220,
    grid: {
      top: 42,
      right: 18,
      bottom: 58,
      left: 52,
      containLabel: true
    },
    legend: {
      top: 0,
      left: 0,
      itemWidth: 10,
      itemHeight: 10,
      textStyle: chartTextStyle()
    },
    tooltip: {
      trigger: "axis",
      confine: true,
      backgroundColor: CHART_COLORS.tooltipBg,
      borderWidth: 0,
      textStyle: { color: "#f9fafb" },
      axisPointer: {
        type: "line",
        lineStyle: { color: CHART_COLORS.accent, width: 1.5 }
      },
      formatter: (params: unknown) => quotaWindowTooltip(params)
    },
    xAxis: {
      type: "time",
      min: rows.domain.min,
      max: rows.domain.max,
      minInterval: MINUTE_MS,
      boundaryGap: [0, 0],
      axisLabel: {
        color: CHART_COLORS.muted,
        formatter: (value: number) => formatChartAxisTick(value, "hour")
      },
      axisLine: { lineStyle: { color: CHART_COLORS.axis } },
      axisTick: { show: false }
    },
    yAxis: {
      type: "value",
      min: 0,
      max: 100,
      axisLabel: {
        color: CHART_COLORS.muted,
        formatter: "{value}%"
      },
      splitLine: { lineStyle: { color: CHART_COLORS.grid, type: "dashed" } }
    },
    dataZoom: [
      {
        type: "inside",
        xAxisIndex: 0,
        filterMode: "none",
        minValueSpan: MINUTE_MS,
        startValue: rows.domain.startValue,
        endValue: rows.domain.endValue
      },
      {
        type: "slider",
        xAxisIndex: 0,
        height: 16,
        bottom: 8,
        borderColor: "transparent",
        fillerColor: `${CHART_COLORS.secondaryWindow}22`,
        handleStyle: { color: CHART_COLORS.secondaryWindow },
        minValueSpan: MINUTE_MS,
        startValue: rows.domain.startValue,
        endValue: rows.domain.endValue,
        textStyle: chartTextStyle(11)
      }
    ],
    series: [
      {
        name: "7d used_percent",
        type: "line",
        smooth: false,
        showSymbol: !denseSecondary,
        symbol: "circle",
        symbolSize: denseSecondary ? 3 : 7,
        lineStyle: { width: 3 },
        itemStyle: { color: CHART_COLORS.secondaryWindow },
        areaStyle: { color: `${CHART_COLORS.secondaryWindow}18` },
        emphasis: {
          focus: "series",
          scale: 1.35,
          itemStyle: {
            borderColor: "#ffffff",
            borderWidth: 2,
            shadowBlur: 10,
            shadowColor: `${CHART_COLORS.secondaryWindow}55`
          }
        },
        markLine: resetBoundaries.length > 0
          ? {
              silent: true,
              symbol: "none",
              label: { show: false },
              lineStyle: {
                color: "rgba(102, 112, 133, 0.24)",
                type: "dashed",
                width: 1
              },
              data: resetBoundaries.map((value) => ({ xAxis: value }))
            }
          : undefined,
        data: rows.secondaryRows.map((row) => quotaWindowPointValue(row))
      },
      {
        name: "5h samples",
        type: "scatter",
        symbol: "circle",
        symbolSize: densePrimary ? 6 : 9,
        large: densePrimary,
        itemStyle: {
          borderColor: "#ffffff",
          borderWidth: 1
        },
        emphasis: {
          focus: "series",
          scale: 1.45,
          itemStyle: {
            borderColor: "#ffffff",
            borderWidth: 2,
            shadowBlur: 10,
            shadowColor: "rgba(15, 23, 42, 0.18)"
          }
        },
        data: rows.primaryRows.map((row) => ({
          value: quotaWindowPointValue(row),
          itemStyle: { color: fiveHourPointColor(row, rows.domain) }
        }))
      }
    ]
  };
}

function quotaWindowCombinedChartRows(
  primaryRows: ReportUsageWindow[],
  secondaryRows: ReportUsageWindow[]
): QuotaWindowCombinedChartRows {
  const secondaryDrawable = drawableUsageWindowRows(secondaryRows);
  const primaryDrawable = drawableUsageWindowRows(primaryRows);
  const domain = currentSevenDayWindowDomain(secondaryDrawable, primaryDrawable);

  return {
    domain,
    primaryRows: rowsInsideDomain(primaryDrawable, domain),
    secondaryRows: rowsInsideDomain(secondaryDrawable, domain)
  };
}

function drawableUsageWindowRows(rows: ReportUsageWindow[]): ReportUsageWindow[] {
  return rows.filter((row) => row.usedPercent !== null && Number.isFinite(row.usedPercent));
}

function rowsInsideDomain(rows: ReportUsageWindow[], domain: TimeDomain): ReportUsageWindow[] {
  return rows.filter((row) => row.sourceCollectedAtMs >= domain.min && row.sourceCollectedAtMs <= domain.max);
}

function fiveHourResetBoundaries(rows: ReportUsageWindow[], domain: TimeDomain): number[] {
  const boundaries = new Set<number>();

  rows.forEach((row) => {
    if (row.resetAtMs === null || !Number.isFinite(row.resetAtMs)) return;
    if (row.resetAtMs <= domain.min || row.resetAtMs >= domain.max) return;
    boundaries.add(row.resetAtMs);
  });

  return [...boundaries].sort((left, right) => left - right);
}

function currentSevenDayWindowDomain(
  secondaryRows: ReportUsageWindow[],
  fallbackRows: ReportUsageWindow[]
): TimeDomain {
  const latestSecondary = latestUsageWindowRow(secondaryRows);
  const fallbackLatest = latestUsageWindowRow(fallbackRows);
  const latest = latestSecondary ?? fallbackLatest;

  if (!latest) {
    const max = ceilTime(Date.now(), HOUR_MS);
    const min = max - SEVEN_DAY_WINDOW_MS;
    return {
      min,
      max,
      startValue: min,
      endValue: max
    };
  }

  const windowMs = latestSecondary
    ? windowDurationMs(latestSecondary, SEVEN_DAY_WINDOW_MS)
    : SEVEN_DAY_WINDOW_MS;
  const resetAtMs = latest.resetAtMs && latest.resetAtMs > latest.sourceCollectedAtMs
    ? latest.resetAtMs
    : latest.sourceCollectedAtMs + windowMs;
  const max = ceilTime(resetAtMs, HOUR_MS);
  const min = max - windowMs;

  return {
    min,
    max,
    startValue: min,
    endValue: max
  };
}

function ceilTime(value: number, unitMs: number): number {
  return Math.ceil(value / unitMs) * unitMs;
}

function latestUsageWindowRow(rows: ReportUsageWindow[]): ReportUsageWindow | undefined {
  return rows.reduce<ReportUsageWindow | undefined>((latest, row) => {
    if (!latest || row.sourceCollectedAtMs > latest.sourceCollectedAtMs) return row;
    return latest;
  }, undefined);
}

function windowDurationMs(row: ReportUsageWindow, fallbackMs: number): number {
  if (row.limitWindowSeconds && row.limitWindowSeconds > 0) {
    return row.limitWindowSeconds * 1000;
  }

  return fallbackMs;
}

function quotaWindowPointValue(row: ReportUsageWindow): QuotaWindowPointValue {
  return [
    row.sourceCollectedAtMs,
    clampPercent(row.usedPercent) ?? 0,
    row.sourceSnapshotId,
    row.resetAtMs,
    row.limitWindowSeconds
  ];
}

function fiveHourPointColor(row: ReportUsageWindow, domain: TimeDomain): string {
  const windowEnd = row.resetAtMs && Number.isFinite(row.resetAtMs)
    ? row.resetAtMs
    : row.sourceCollectedAtMs;
  const bucket = Math.max(0, Math.floor((windowEnd - domain.min) / FIVE_HOUR_WINDOW_MS));
  return FIVE_HOUR_POINT_COLORS[bucket % FIVE_HOUR_POINT_COLORS.length];
}

function chartTextStyle(fontSize = 12): { color: string; fontSize: number; fontFamily: string } {
  return {
    color: CHART_COLORS.muted,
    fontSize,
    fontFamily: "Inter, Segoe UI, Microsoft YaHei, sans-serif"
  };
}

type EChartTooltipParam = {
  axisValue?: string | number;
  axisValueLabel?: string;
  marker?: string;
  name?: string;
  seriesName?: string;
  value?: unknown;
  data?: unknown;
};

function dailyTokenTooltip(params: unknown, rows: DailyRow[]): string {
  const items = tooltipItems(params);
  const first = items[0];
  const date = String(first?.axisValue ?? first?.name ?? "");
  const row = rows.find((candidate) => candidate.date === date);
  const lines = items
    .map((item) => `${item.marker ?? ""}${escapeHtml(item.seriesName ?? "-")}: <strong>${escapeHtml(formatNumber(tooltipNumber(item.value)))}</strong>`)
    .join("<br/>");
  const total = row ? `<br/><span>总量: <strong>${escapeHtml(formatNumber(row.totalTokens))}</strong></span>` : "";

  return `<strong>${escapeHtml(date || "-")}</strong><br/>${lines}${total}`;
}

function quotaWindowTooltip(params: unknown): string {
  const items = tooltipItems(params);
  const lines = items.map((item) => {
    const data = tooltipDataValue(item.data);
    const collectedAt = Number(data[0] ?? item.axisValue ?? 0);
    const used = Number(data[1] ?? 0);
    const resetAtMs = data[3] === null || data[3] === undefined ? null : Number(data[3]);
    const limitSeconds = data[4] === null || data[4] === undefined ? null : Number(data[4]);

    return [
      `${item.marker ?? ""}<strong>${escapeHtml(item.seriesName ?? "-")}</strong>`,
      `used_percent: <strong>${escapeHtml(formatNullablePercent(used))}</strong>`,
      `采集: <strong>${escapeHtml(formatFullDateTime(collectedAt))}</strong>`,
      `reset: <strong>${escapeHtml(formatDateTime(resetAtMs))}</strong>`,
      `窗口: <strong>${escapeHtml(formatWindowSeconds(limitSeconds))}</strong>`
    ].join("<br/>");
  });
  const first = items[0];
  const axisValue = Number(first?.axisValue ?? 0);

  return [
    `<strong>${escapeHtml(formatFullDateTime(axisValue))}</strong>`,
    ...lines
  ].join("<br/><br/>");
}

function tooltipDataValue(data: unknown): unknown[] {
  if (Array.isArray(data)) return data;
  if (data && typeof data === "object" && "value" in data) {
    const value = (data as { value?: unknown }).value;
    if (Array.isArray(value)) return value;
  }

  return [];
}

function tooltipItems(params: unknown): EChartTooltipParam[] {
  return (Array.isArray(params) ? params : [params]).filter(Boolean) as EChartTooltipParam[];
}

function tooltipNumber(value: unknown): number {
  if (Array.isArray(value)) {
    return Number(value[1]) || 0;
  }

  return Number(value) || 0;
}

function renderCostPanel(costs: ApiEquivalentCostEstimate[]): string {
  if (!costs.length) return renderEmpty("没有可换算的 token 数据。");

  return `
    <div class="cost-list">
      ${costs.map((cost) => `
          <article class="cost-row">
            <div>
              <strong>${escapeHtml(cost.label)}${cost.active ? " · 当前" : ""}</strong>
              <span>输入 $${cost.inputPerMillion}/M · 缓存 $${cost.cachedInputPerMillion}/M · 输出 $${cost.outputPerMillion}/M</span>
            </div>
            <em>${formatCurrency(cost.total)}</em>
          </article>
        `).join("")}
    </div>
    <p class="muted">这是把 Codex token 用量按 API 价格表折算的估算，不代表 Codex plan 真实扣费。</p>
  `;
}

function renderRankList<T extends Record<string, unknown>>(
  rows: T[],
  valueKey: keyof T,
  labelOf: (row: T) => string,
  detailOf: (row: T) => string
): string {
  if (!rows.length) return renderEmpty("没有可展示的数据。");

  const max = Math.max(...rows.map((row) => Number(row[valueKey]) || 0), 1);
  return `
    <div class="rank-list">
      ${rows.slice(0, 7).map((row) => {
        const value = Number(row[valueKey]) || 0;
        return `
          <article class="rank-row">
            <div class="rank-head">
              <strong>${escapeHtml(labelOf(row))}</strong>
              <span>${escapeHtml(formatCompact(value))}</span>
            </div>
            <div class="rank-bar"><span style="width:${(value / max) * 100}%"></span></div>
            <em>${escapeHtml(detailOf(row))}</em>
          </article>
        `;
      }).join("")}
    </div>
  `;
}

function renderClientDetail(row: ClientRow): string {
  return `${formatCompact(row.turns)} turns · ${formatCompact(row.outputTokens)} output`;
}

function renderModelDetail(row: ModelRow): string {
  return `${formatCompact(row.credits)} credits · ${formatCompact(row.threads)} threads`;
}

function renderRemainingPanel(remaining: RemainingMetrics, usageEstimate: UsageEstimate): string {
  return `
    <div class="remaining-list">
      <article class="remaining-row">
        <span>5 小时窗口</span>
        <strong>${formatNullablePercent(remaining.primaryRemainingPercent)}</strong>
        <em>百分比可靠；token 余量需要后续积累 5 小时快照后推测。</em>
      </article>
      <article class="remaining-row">
        <span>每周窗口</span>
        <strong>${formatNullablePercent(remaining.secondaryRemainingPercent)}</strong>
        <em>${remaining.weeklyEstimate ? `估算剩余 ${formatCompact(remaining.weeklyEstimate.remainingTokens)} tokens` : "当前样本不足以估算 token 余量。"}</em>
      </article>
      ${remaining.weeklyEstimate ? `
        <article class="estimate-box">
          <span>周额度推测</span>
          <strong>${formatCompact(remaining.weeklyEstimate.totalQuotaTokens)} tokens</strong>
          <em>基于本周已用 ${formatCompact(remaining.weeklyEstimate.usedTokens)} tokens / ${formatNullablePercent(remaining.weeklyEstimate.usedPercent)} · ${escapeHtml(remaining.weeklyEstimate.source)} · ${escapeHtml(remaining.weeklyEstimate.confidence)}</em>
        </article>
      ` : ""}
      <article class="estimate-box">
        <span>提醒</span>
        <strong>${usageEstimate.alerts.length ? `${usageEstimate.alerts.length} 条` : "无"}</strong>
        <em>${usageEstimate.alerts.length ? usageEstimate.alerts.map(renderUsageAlertText).join(" · ") : "当前没有触发提醒阈值。"}</em>
      </article>
      <article class="estimate-box">
        <span>可信度</span>
        <strong>${escapeHtml(usageEstimate.confidence)}</strong>
        <em>${usageEstimate.warnings.length ? usageEstimate.warnings.map(renderUsageEstimateWarningText).join(" · ") : "当前没有估算警告。"}</em>
      </article>
    </div>
  `;
}

function renderUsageAlertText(alert: UsageAlert): string {
  const value = alert.value === null ? "-" : formatNullablePercent(alert.value);
  const threshold = alert.threshold === null ? "-" : formatNullablePercent(alert.threshold);
  return `${escapeHtml(alert.alertKey)} ${escapeHtml(alert.severity)} ${value}/${threshold}`;
}

function renderUsageEstimateWarningText(warning: UsageEstimateWarning): string {
  return `${escapeHtml(warning.warningKey)}: ${escapeHtml(warning.message)}`;
}

function renderHistoryList(snapshots: SnapshotSummary[], activeSnapshotId: string | null): void {
  if (!snapshots.length) {
    historyListNode.innerHTML = renderEmpty("还没有缓存快照。");
    return;
  }

  historyListNode.innerHTML = snapshots.map((snapshot) => `
    <button
      type="button"
      class="snapshot-row ${snapshot.id === activeSnapshotId ? "active" : ""}"
      data-snapshot-id="${escapeHtml(snapshot.id)}"
    >
      <span class="snapshot-row-main">
        <strong>${escapeHtml(formatFullDateTime(snapshot.collectedAtMs))}</strong>
        <em>${escapeHtml(snapshot.id)}</em>
      </span>
      <span class="snapshot-row-meta">
        ${renderStatusPill(snapshot.overallStatus, snapshot.overallStatus === "success")}
        <small>${formatNumber(snapshot.endpointSampleCount)} samples</small>
      </span>
    </button>
  `).join("");

  historyListNode.querySelectorAll<HTMLButtonElement>("[data-snapshot-id]").forEach((node) => {
    node.addEventListener("click", () => {
      const snapshotId = node.dataset.snapshotId;
      if (snapshotId) void loadSnapshotDetail(snapshotId);
    });
  });
}

function renderCollectionRuns(runs: CollectionRunRecord[]): void {
  if (!runs.length) {
    collectionRunListNode.innerHTML = renderEmpty("还没有采集运行记录。");
    return;
  }

  collectionRunListNode.innerHTML = `
    <div class="history-table-wrap">
      <table class="history-table run-log-table">
        <thead>
          <tr>
            <th>run_id</th>
            <th>started_at</th>
            <th>finished_at</th>
            <th>trigger</th>
            <th>status</th>
            <th>duration</th>
            <th>snapshot_id</th>
            <th>error</th>
          </tr>
        </thead>
        <tbody>
          ${runs.map((run) => `
            <tr>
              <td class="mono-cell">${escapeHtml(run.id)}</td>
              <td>${escapeHtml(formatFullDateTime(run.startedAtMs))}</td>
              <td>${escapeHtml(formatFullDateTime(run.finishedAtMs))}</td>
              <td>${escapeHtml(run.trigger)}</td>
              <td>${renderRunStatus(run)}</td>
              <td>${escapeHtml(formatDurationMs(run.startedAtMs, run.finishedAtMs))}</td>
              <td>${renderRunSnapshotLink(run.snapshotId)}</td>
              <td>${renderRunErrorCell(run)}</td>
            </tr>
          `).join("")}
        </tbody>
      </table>
    </div>
  `;

  collectionRunListNode.querySelectorAll<HTMLButtonElement>("[data-run-snapshot-id]").forEach((node) => {
    node.addEventListener("click", () => {
      const snapshotId = node.dataset.runSnapshotId;
      if (snapshotId) void loadSnapshotDetail(snapshotId);
    });
  });
}

function renderHistorySyncStatus(status: HistorySyncStatus): string {
  const latestLag = dateDiffDays(status.latestUsageDate, status.latestCompletedUsageDate);
  const nextRange = status.nextBackfillRange
    ? `${status.nextBackfillRange.startDate} - ${status.nextBackfillRange.endDate}`
    : "-";
  const gapPreview = status.calendarGapRanges.slice(0, 5);

  return `
    <section class="projection-grid">
      ${projectionMetric("daily_rows", status.rowCount, `${formatNumber(status.observedDayCount)} observed days`)}
      ${projectionMetric("date_range", formatNullableDateRange(status.firstUsageDate, status.latestUsageDate), `${formatDays(status.calendarSpanDays)} span`)}
      ${projectionMetric("latest_lag", latestLag === null ? "-" : `${formatNumber(latestLag)}d`, `latest completed ${status.latestCompletedUsageDate}`)}
      ${projectionMetric("next_backfill", nextRange, `${formatNumber(status.maxRequestRangeDays)}d window`)}
      ${projectionMetric("recent_refresh", `${formatNumber(status.incrementalRefreshDays)}d`, "normal collection overlap")}
      ${projectionMetric("calendar_gaps", status.calendarGapCount, "empty days or possible cache gaps")}
    </section>
    <div class="history-note">
      日接口通常不会返回 0 用量日期，所以 calendar_gaps 只能表示“日历空缺或可能断档”，不能直接视为采集失败。
    </div>
    ${gapPreview.length ? `
      <div class="history-table-wrap">
        <table class="history-table compact">
          <thead>
            <tr>
              <th>gap_start</th>
              <th>gap_end</th>
              <th>days</th>
            </tr>
          </thead>
          <tbody>
            ${gapPreview.map((range) => `
              <tr>
                <td>${escapeHtml(range.startDate)}</td>
                <td>${escapeHtml(range.endDate)}</td>
                <td>${formatNumber(range.dayCount)}</td>
              </tr>
            `).join("")}
          </tbody>
        </table>
      </div>
    ` : `<div class="history-note ok">当前 observed dates 内没有日历空缺。</div>`}
  `;
}

function renderHistoryBackfillResult(result: HistoryBackfillResult): string {
  return historySubsection("history_backfill", result.success ? "success" : "partial failure", `
    <section class="projection-grid">
      ${projectionMetric("requested_windows", result.requestedWindowCount, `${formatDurationMs(result.startedAtMs, result.finishedAtMs)}`)}
      ${projectionMetric("stored_snapshots", result.storedSnapshotCount, result.latestSnapshotId ?? "-")}
      ${projectionMetric("empty_windows", result.emptyWindowCount, "stop condition")}
      ${projectionMetric("run_id", result.runId ?? "-", result.success ? "success" : "failed")}
    </section>
    ${result.error ? `<div class="history-note warning">${escapeHtml(result.error)}</div>` : ""}
    <div class="history-table-wrap">
      <table class="history-table compact">
        <thead>
          <tr>
            <th>range</th>
            <th>http</th>
            <th>rows</th>
            <th>returned_dates</th>
            <th>snapshot</th>
            <th>error</th>
          </tr>
        </thead>
        <tbody>
          ${result.windows.map((window) => `
            <tr>
              <td>${escapeHtml(window.startDate)} - ${escapeHtml(window.endDate)}</td>
              <td>${window.status ?? "-"}</td>
              <td>${formatNumber(window.rowCount)}</td>
              <td>${escapeHtml(formatNullableDateRange(window.firstUsageDate, window.latestUsageDate))}</td>
              <td>${window.snapshotId ? escapeHtml(window.snapshotId) : "-"}</td>
              <td>${window.error ? escapeHtml(window.error) : renderStatusPill(window.ok ? "ok" : "failed", window.ok)}</td>
            </tr>
          `).join("")}
        </tbody>
      </table>
    </div>
  `);
}

function renderRunStatus(run: CollectionRunRecord): string {
  if (run.success === null) return `<span class="status-pill neutral">running</span>`;
  return renderStatusPill(run.success ? "success" : "failed", run.success);
}

function renderRunSnapshotLink(snapshotId: string | null): string {
  if (!snapshotId) return "-";

  return `
    <button type="button" class="inline-link-button" data-run-snapshot-id="${escapeHtml(snapshotId)}">
      ${escapeHtml(snapshotId)}
    </button>
  `;
}

function renderRunErrorCell(run: CollectionRunRecord): string {
  if (!run.error) return "-";

  return `
    <details class="inline-error-details">
      <summary>${escapeHtml(run.success === false ? "查看错误" : "查看信息")}</summary>
      <pre>${escapeHtml(run.error)}</pre>
    </details>
  `;
}

function renderReprojectSnapshotResult(result: ReprojectSnapshotResult): string {
  return historySubsection("reproject_result", result.snapshotId, `
    <section class="projection-grid">
      ${projectionMetric("endpoint_samples", result.endpointSampleCount, `${result.parsedEndpointCount} parsed`)}
      ${projectionMetric("skipped_samples", result.skippedSamples.length, "raw replay skips")}
      ${projectionMetric("usage_windows", result.usageWindowCount, "rows")}
      ${projectionMetric("daily_usage_rows", result.dailyUsageRowCount, "rows")}
      ${projectionMetric("parser_warnings", result.parserWarningCount, "warnings")}
      ${projectionMetric("derived_metrics", result.derivedMetricSnapshotCount, "metric snapshots")}
    </section>
    ${renderSkippedSamples(result.skippedSamples)}
  `);
}

function renderReprojectBatchResult(result: ReprojectBatchResult): string {
  const recentResults = result.results.slice(0, 12);

  return historySubsection("reproject_batch", `${result.reprojectedSnapshotCount}/${result.foundSnapshotCount} snapshots`, `
    <section class="projection-grid">
      ${projectionMetric("requested_limit", result.requestedLimit, "snapshots")}
      ${projectionMetric("found", result.foundSnapshotCount, "snapshots")}
      ${projectionMetric("reprojected", result.reprojectedSnapshotCount, "snapshots")}
      ${projectionMetric("missing", result.missingSnapshotCount, "snapshots")}
      ${projectionMetric("skipped_samples", result.skippedSampleCount, "samples")}
    </section>
    ${recentResults.length ? `
      <div class="history-table-wrap">
        <table class="history-table compact">
          <thead>
            <tr>
              <th>snapshot_id</th>
              <th>parsed</th>
              <th>skipped</th>
              <th>warnings</th>
              <th>daily_rows</th>
            </tr>
          </thead>
          <tbody>
            ${recentResults.map((row) => `
              <tr>
                <td>${escapeHtml(row.snapshotId)}</td>
                <td>${formatNumber(row.parsedEndpointCount)}</td>
                <td>${formatNumber(row.skippedSamples.length)}</td>
                <td>${formatNumber(row.parserWarningCount)}</td>
                <td>${formatNumber(row.dailyUsageRowCount)}</td>
              </tr>
            `).join("")}
          </tbody>
        </table>
      </div>
    ` : renderEmpty("没有 snapshot 被重解析。")}
  `);
}

function renderSkippedSamples(samples: SkippedSample[]): string {
  if (!samples.length) return `<div class="history-note ok">0 skipped samples</div>`;

  return `
    <div class="history-table-wrap">
      <table class="history-table compact">
        <thead>
          <tr>
            <th>endpoint_sample_id</th>
            <th>endpoint_key</th>
            <th>reason</th>
          </tr>
        </thead>
        <tbody>
          ${samples.map((sample) => `
            <tr>
              <td>${escapeHtml(sample.endpointSampleId)}</td>
              <td>${escapeHtml(sample.endpointKey)}</td>
              <td>${escapeHtml(sample.reason)}</td>
            </tr>
          `).join("")}
        </tbody>
      </table>
    </div>
  `;
}

function renderSnapshotDetail(detail: SnapshotDetail): string {
  return `
    <section class="snapshot-summary">
      <dl>
        <div>
          <dt>collected_at_ms</dt>
          <dd>${escapeHtml(String(detail.snapshot.collectedAtMs))}</dd>
        </div>
        <div>
          <dt>collected_at</dt>
          <dd>${escapeHtml(formatFullDateTime(detail.snapshot.collectedAtMs))}</dd>
        </div>
        <div>
          <dt>account_id</dt>
          <dd>${escapeHtml(detail.snapshot.accountId ?? "-")}</dd>
        </div>
        <div>
          <dt>credential_status</dt>
          <dd>${escapeHtml(detail.snapshot.credentialStatus)}</dd>
        </div>
        <div>
          <dt>overall_status</dt>
          <dd>${escapeHtml(detail.snapshot.overallStatus)}</dd>
        </div>
        <div>
          <dt>endpoint_samples</dt>
          <dd>${formatNumber(detail.snapshot.endpointSampleCount)}</dd>
        </div>
      </dl>
    </section>

    ${renderStructuredProjection(detail)}

    <section class="history-section">
      <div class="history-section-title">
        <div>
          <h3>Endpoint Samples</h3>
          <p>raw response 与请求元数据</p>
        </div>
        ${sourceBadge("api", "Raw")}
      </div>

      <div class="sample-list">
      ${detail.endpointSamples.length
        ? detail.endpointSamples.map((sample) => renderEndpointSample(sample)).join("")
        : renderEmpty("这个 snapshot 没有 endpoint sample。")}
      </div>
    </section>
  `;
}

function renderStructuredProjection(detail: SnapshotDetail): string {
  const latestDaily = lastItem(detail.dailyUsageRows);

  return `
    <section class="history-section">
      <div class="history-section-title">
        <div>
          <h3>结构化解析</h3>
          <p>来自 SQLite 投影表</p>
        </div>
        ${sourceBadge("computed", "Parsed")}
      </div>

      <section class="projection-grid">
        ${projectionMetric("usage_windows", detail.usageWindows.length, "quota rows")}
        ${projectionMetric("daily_usage_rows", detail.dailyUsageRows.length, latestDaily ? latestDaily.usageDate : "no rows")}
        ${projectionMetric("daily_client_rows", detail.dailyClientRows.length, "client rows")}
        ${projectionMetric("daily_model_rows", detail.dailyModelRows.length, "model rows")}
        ${projectionMetric("parser_warnings", detail.parserWarnings.length, "warnings")}
        ${projectionMetric("derived_metrics", detail.derivedMetricSnapshots.length, "metric snapshots")}
      </section>

      ${renderUsageWindowRecords(detail.usageWindows)}
      ${renderDailyUsageRecords(detail.dailyUsageRows)}
      <div class="history-two-col">
        ${renderDailyClientRecords(detail.dailyClientRows)}
        ${renderDailyModelRecords(detail.dailyModelRows)}
      </div>
      ${renderParserWarningRecords(detail.parserWarnings)}
      ${renderDerivedMetricRecords(detail.derivedMetricSnapshots)}
    </section>
  `;
}

function projectionMetric(label: string, value: number | string, detail: string): string {
  return `
    <article class="projection-card">
      <span>${escapeHtml(label)}</span>
      <strong>${escapeHtml(typeof value === "number" ? formatNumber(value) : value)}</strong>
      <em>${escapeHtml(detail)}</em>
    </article>
  `;
}

function renderUsageWindowRecords(rows: UsageWindowRecord[]): string {
  return historySubsection("usage_windows", `${rows.length} rows`, rows.length ? `
    <div class="history-table-wrap">
      <table class="history-table">
        <thead>
          <tr>
            <th>window_key</th>
            <th>used_percent</th>
            <th>limit_window_seconds</th>
            <th>reset_at</th>
            <th>reset_after_seconds</th>
            <th>parser</th>
          </tr>
        </thead>
        <tbody>
          ${rows.map((row) => `
            <tr>
              <td>${escapeHtml(row.windowKey)}</td>
              <td>${escapeHtml(formatNullablePercent(row.usedPercent))}</td>
              <td>${escapeHtml(formatWindowSeconds(row.limitWindowSeconds))}</td>
              <td>${escapeHtml(formatDateTime(row.resetAtMs))}</td>
              <td>${escapeHtml(formatDurationSeconds(row.resetAfterSeconds))}</td>
              <td>${escapeHtml(`${row.endpointKey}@${row.parserVersion}`)}</td>
            </tr>
          `).join("")}
        </tbody>
      </table>
    </div>
  ` : renderEmpty("没有 usage window 投影。"));
}

function renderDailyUsageRecords(rows: DailyUsageRowRecord[]): string {
  const visibleRows = rows.slice(-14);

  return historySubsection("daily_usage_rows", `${rows.length} rows`, rows.length ? `
    <div class="history-table-wrap">
      <table class="history-table">
        <thead>
          <tr>
            <th>date</th>
            <th>total_tokens</th>
            <th>uncached_input</th>
            <th>cached_input</th>
            <th>output</th>
            <th>turns</th>
            <th>credits</th>
          </tr>
        </thead>
        <tbody>
          ${visibleRows.map((row) => `
            <tr>
              <td>${escapeHtml(row.usageDate)}</td>
              <td>${formatNumber(row.textTotalTokens)}</td>
              <td>${formatNumber(row.uncachedTextInputTokens)}</td>
              <td>${formatNumber(row.cachedTextInputTokens)}</td>
              <td>${formatNumber(row.textOutputTokens)}</td>
              <td>${formatNumber(row.turns)}</td>
              <td>${formatDecimal(row.credits)}</td>
            </tr>
          `).join("")}
        </tbody>
      </table>
    </div>
  ` : renderEmpty("没有 daily usage 投影。"));
}

function renderDailyClientRecords(rows: DailyClientRowRecord[]): string {
  const visibleRows = [...rows]
    .sort((a, b) => b.textTotalTokens - a.textTotalTokens)
    .slice(0, 8);

  return historySubsection("daily_client_rows", `${rows.length} rows`, rows.length ? `
    <div class="history-table-wrap">
      <table class="history-table compact">
        <thead>
          <tr>
            <th>client_id</th>
            <th>date</th>
            <th>tokens</th>
            <th>turns</th>
          </tr>
        </thead>
        <tbody>
          ${visibleRows.map((row) => `
            <tr>
              <td>${escapeHtml(row.clientId)}</td>
              <td>${escapeHtml(row.usageDate)}</td>
              <td>${formatNumber(row.textTotalTokens)}</td>
              <td>${formatNumber(row.turns)}</td>
            </tr>
          `).join("")}
        </tbody>
      </table>
    </div>
  ` : renderEmpty("没有 client row 投影。"));
}

function renderDailyModelRecords(rows: DailyModelRowRecord[]): string {
  const visibleRows = [...rows]
    .sort((a, b) => b.turns - a.turns)
    .slice(0, 8);

  return historySubsection("daily_model_rows", `${rows.length} rows`, rows.length ? `
    <div class="history-table-wrap">
      <table class="history-table compact">
        <thead>
          <tr>
            <th>model</th>
            <th>date</th>
            <th>turns</th>
            <th>credits</th>
          </tr>
        </thead>
        <tbody>
          ${visibleRows.map((row) => `
            <tr>
              <td>${escapeHtml(row.model)}</td>
              <td>${escapeHtml(row.usageDate)}</td>
              <td>${formatNumber(row.turns)}</td>
              <td>${formatDecimal(row.credits)}</td>
            </tr>
          `).join("")}
        </tbody>
      </table>
    </div>
  ` : renderEmpty("没有 model row 投影。"));
}

function renderParserWarningRecords(rows: ParserWarningRecord[]): string {
  return historySubsection("parser_warnings", `${rows.length} warnings`, rows.length ? `
    <div class="warning-list">
      ${rows.map((row) => `
        <article class="warning-card">
          <div>
            <strong>${escapeHtml(row.warningKey)}</strong>
            <span>${escapeHtml(`${row.endpointKey} · ${row.parserName}@${row.parserVersion}`)}</span>
          </div>
          <p>${escapeHtml(row.message)}</p>
          <em>${escapeHtml(row.jsonPath ?? "-")}</em>
        </article>
      `).join("")}
    </div>
  ` : `<div class="history-note ok">0 parser warnings</div>`);
}

function renderDerivedMetricRecords(rows: DerivedMetricSnapshotRecord[]): string {
  return historySubsection("derived_metric_snapshots", `${rows.length} metrics`, rows.length ? `
    <div class="metric-snapshot-list">
      ${rows.map((row) => `
        <article class="metric-snapshot-card">
          <details>
            <summary>
              <strong>${escapeHtml(row.metricKey)}</strong>
              <span>${escapeHtml(`${row.formulaName}@${row.formulaVersion}`)}</span>
            </summary>
            <pre>${escapeHtml(formatRawJson(row.metricValueJson))}</pre>
          </details>
        </article>
      `).join("")}
    </div>
  ` : renderEmpty("没有 derived metric snapshot。"));
}

function historySubsection(title: string, meta: string, content: string): string {
  return `
    <details class="history-subsection" open>
      <summary>
        <strong>${escapeHtml(title)}</strong>
        <span>${escapeHtml(meta)}</span>
      </summary>
      ${content}
    </details>
  `;
}

function renderEndpointSample(sample: EndpointSampleRecord): string {
  return `
    <article class="sample-card ${sample.ok ? "ok" : "error"}">
      <div class="sample-header">
        <div>
          <div class="card-title-row">
            ${sourceBadge("api", "Endpoint")}
            <strong>${escapeHtml(sample.endpointKey)}</strong>
          </div>
          <em>${escapeHtml(sample.method)} ${escapeHtml(sample.url)}</em>
        </div>
        ${renderStatusPill(sample.statusCode === null ? "ERR" : String(sample.statusCode), sample.ok)}
      </div>

      <dl class="sample-meta">
        <div>
          <dt>duration_ms</dt>
          <dd>${formatNumber(sample.durationMs)}</dd>
        </div>
        <div>
          <dt>parser</dt>
          <dd>${escapeHtml(`${sample.parserName}@${sample.parserVersion}`)}</dd>
        </div>
        <div>
          <dt>schema_hash</dt>
          <dd>${escapeHtml(sample.schemaHash ?? "-")}</dd>
        </div>
        <div>
          <dt>raw_size</dt>
          <dd>${escapeHtml(formatRawSize(sample.rawJson))}</dd>
        </div>
      </dl>

      ${sample.error ? `<div class="sample-error">${escapeHtml(sample.error)}</div>` : ""}

      <details class="raw-json-block">
        <summary>raw_json</summary>
        <pre>${escapeHtml(formatRawJson(sample.rawJson))}</pre>
      </details>
    </article>
  `;
}

function renderStatusPill(label: string, ok: boolean): string {
  return `<span class="status-pill ${ok ? "ok" : "error"}">${escapeHtml(label)}</span>`;
}

function renderEmpty(text: string): string {
  return `<div class="empty">${escapeHtml(text)}</div>`;
}

function renderGuidancePanel(
  title: string,
  message: string,
  items: string[],
  variant: "info" | "warning" | "error" = "info",
  actions: GuidanceAction[] = []
): string {
  return `
    <article class="guidance-panel ${variant}">
      <div>
        <strong>${escapeHtml(title)}</strong>
        <p>${escapeHtml(message)}</p>
        ${items.length ? `
          <ul>
            ${items.map((item) => `<li>${escapeHtml(item)}</li>`).join("")}
          </ul>
        ` : ""}
      </div>
      ${actions.length ? `
        <div class="guidance-actions">
          ${actions.map((action) => `
            <button type="button" class="secondary-button" data-switch-view="${escapeHtml(action.view)}">
              ${escapeHtml(action.label)}
            </button>
          `).join("")}
        </div>
      ` : ""}
    </article>
  `;
}

function sourceBadge(kind: "api" | "computed" | "estimate" | "meta", label: string): string {
  return `<span class="source-badge ${kind}">${escapeHtml(label)}</span>`;
}

function normalizeLocale(value: string | null | undefined): LocaleCode {
  return value === "en-US" ? "en-US" : DEFAULT_LOCALE;
}

function applyLocale(value: string | null | undefined): void {
  currentLocale = normalizeLocale(value);
  settingsLocaleSelect.value = currentLocale;
  viewTabNodes.forEach((node) => {
    const view = VIEW_DEFINITIONS.find((definition) => definition.key === node.dataset.view);
    if (view) node.textContent = t(view.labelKey);
  });
}

function t(key: TranslationKey): string {
  return TRANSLATIONS[currentLocale][key] ?? TRANSLATIONS[DEFAULT_LOCALE][key] ?? key;
}

function settingTooltipAttr(key: keyof typeof SETTING_TOOLTIPS): string {
  const tip = SETTING_TOOLTIPS[key];
  return `title="${escapeHtml(tip)}" aria-label="${escapeHtml(tip)}"`;
}

function renderViewTabs(active: ViewKey): string {
  return VIEW_DEFINITIONS.map((view) => `
    <button
      class="view-tab ${view.key === active ? "active" : ""}"
      type="button"
      data-view="${escapeHtml(view.key)}"
      aria-pressed="${view.key === active ? "true" : "false"}"
    >
      ${escapeHtml(t(view.labelKey))}
    </button>
  `).join("");
}

function renderFatalError(error: unknown): void {
  refreshStatusNode.textContent = "刷新失败";
  overviewGuidanceNode.innerHTML = renderGuidancePanel(
    "刷新失败",
    error instanceof Error ? error.message : String(error),
    ["这通常发生在 Tauri 命令调用失败或本地运行时异常时。", "如果问题持续出现，先检查设置路径和本地日志。"],
    "error",
    [{ label: "打开设置", view: "settings" }]
  );
  mvpSummaryNode.innerHTML = "";
  endpointHealthNode.innerHTML = "";
  quotaSectionNode.innerHTML = "";
  apiRangeScopeNode.innerHTML = "";
  apiDailySectionNode.innerHTML = "";
  metricsSectionNode.innerHTML = "";
  overviewWindowSubtitleNode.textContent = "";
  overviewWindowRangeNode.textContent = "";
  clearChart(API_DAILY_CHART_ID, dailyChartNode);
  clearChart(OVERVIEW_QUOTA_WINDOW_CHART_ID, overviewWindowHistoryChartNode);
  costPanelNode.innerHTML = "";
  clientPanelNode.innerHTML = "";
  modelPanelNode.innerHTML = "";
  remainingPanelNode.innerHTML = "";
}

function reportDailyToChartRow(row: ReportDailyUsageTotal): DailyRow {
  return {
    date: row.usageDate,
    users: row.users,
    threads: row.threads,
    turns: row.turns,
    credits: row.credits,
    uncachedInputTokens: row.uncachedTextInputTokens,
    cachedInputTokens: row.cachedTextInputTokens,
    outputTokens: row.textOutputTokens,
    totalTokens: row.textTotalTokens,
    clients: [],
    models: []
  };
}

function sumReportDailyRows(rows: ReportDailyUsageTotal[]): Totals {
  return rows.reduce((totals, row) => {
    totals.users += row.users;
    totals.threads += row.threads;
    totals.turns += row.turns;
    totals.credits += row.credits;
    totals.uncachedInputTokens += row.uncachedTextInputTokens;
    totals.cachedInputTokens += row.cachedTextInputTokens;
    totals.outputTokens += row.textOutputTokens;
    totals.totalTokens += row.textTotalTokens;
    return totals;
  }, {
    users: 0,
    threads: 0,
    turns: 0,
    credits: 0,
    uncachedInputTokens: 0,
    cachedInputTokens: 0,
    outputTokens: 0,
    totalTokens: 0
  });
}

function settingsFromForm(previous: AppSettings): AppSettings {
  const activePriceProfileId = settingsActivePriceSelect.value || previous.activePriceProfileId;
  return {
    ...previous,
    locale: normalizeLocale(settingsLocaleSelect.value),
    codexAuthPathOverride: normalizedInputValue(settingsAuthPathInput.value),
    databasePathOverride: normalizedInputValue(settingsDbPathInput.value),
    launchOnStartup: settingsLaunchStartupInput.checked,
    startMinimizedToTray: settingsStartMinimizedInput.checked,
    autoRefreshEnabled: settingsAutoRefreshInput.checked,
    collectOnStartup: settingsCollectStartupInput.checked,
    autoRefreshIntervalMinutes: readNumberInput(settingsRefreshIntervalInput, previous.autoRefreshIntervalMinutes),
    historyRetentionDays: normalizedInputValue(settingsRetentionDaysInput.value) === null
      ? null
      : readNumberInput(settingsRetentionDaysInput, previous.historyRetentionDays ?? 180),
    saveRawResponses: settingsSaveRawInput.checked,
    activePriceProfileId,
    priceProfiles: priceProfilesFromForm(previous.priceProfiles, activePriceProfileId),
    weeklyQuota: {
      ...previous.weeklyQuota,
      enabled: settingsWeeklyQuotaEnabledInput.checked,
      minObservedTokens: readNumberInput(settingsWeeklyMinTokensInput, previous.weeklyQuota.minObservedTokens),
      fallbackTotalTokens: readOptionalNumberInput(settingsWeeklyFallbackTotalInput)
    },
    usageAlerts: {
      ...previous.usageAlerts,
      enabled: settingsAlertsEnabledInput.checked,
      primaryRemainingPercentWarning: readNumberInput(settingsPrimaryAlertThresholdInput, previous.usageAlerts.primaryRemainingPercentWarning),
      secondaryRemainingPercentWarning: readNumberInput(settingsSecondaryAlertThresholdInput, previous.usageAlerts.secondaryRemainingPercentWarning),
      estimateUnavailableWarning: settingsEstimateAlertInput.checked
    }
  };
}

function priceProfilesFromForm(
  previousProfiles: PriceProfileSetting[],
  activePriceProfileId: string
): PriceProfileSetting[] {
  const label = normalizedInputValue(settingsPriceLabelInput.value);
  return previousProfiles.map((profile) => {
    if (profile.id !== activePriceProfileId) return profile;

    return {
      ...profile,
      label: label ?? profile.label,
      inputPerMillion: readNonNegativeNumberInput(settingsPriceInputInput, profile.inputPerMillion),
      cachedInputPerMillion: readNonNegativeNumberInput(settingsPriceCachedInput, profile.cachedInputPerMillion),
      outputPerMillion: readNonNegativeNumberInput(settingsPriceOutputInput, profile.outputPerMillion)
    };
  });
}

function readNumberInput(input: HTMLInputElement, fallback: number): number {
  const value = Number(input.value);
  return Number.isFinite(value) ? value : fallback;
}

function readNonNegativeNumberInput(input: HTMLInputElement, fallback: number): number {
  return Math.max(0, readNumberInput(input, fallback));
}

function readOptionalNumberInput(input: HTMLInputElement): number | null {
  const raw = normalizedInputValue(input.value);
  if (raw === null) return null;

  const value = Number(raw);
  return Number.isFinite(value) ? value : null;
}

function normalizedInputValue(value: string): string | null {
  const trimmed = value.trim();
  return trimmed.length ? trimmed : null;
}

function renderBootError(error: unknown): void {
  const mount = document.querySelector<HTMLElement>("#app");
  if (!mount) return;
  const message = formatError(error);
  mount.innerHTML = `
    <main class="app-shell">
      <section class="guidance-card error">
        <strong>启动失败</strong>
        <p>${escapeHtml(message)}</p>
        <ul>
          <li>这通常是前端运行时异常或 Tauri 命令注册失败。</li>
          <li>如果你是从终端启动，请把终端里的错误日志也一起看。</li>
        </ul>
      </section>
    </main>
  `;
}

function setSettingsBusy(busy: boolean, status?: string): void {
  settingsSaveButton.disabled = busy;
  settingsResetButton.disabled = busy;
  if (status) settingsStatusNode.textContent = status;
}

function setHistoryMaintenanceBusy(busy: boolean, status?: string): void {
  historyRefreshButton.disabled = busy;
  historyBackfillButton.disabled = busy;
  historyReprojectAllButton.disabled = busy;
  historyReprojectCurrentButton.disabled = busy || !selectedSnapshotId;
  if (status) historyStatusNode.textContent = status;
}

function setSchedulerBusy(busy: boolean): void {
  schedulerStartButton.disabled = busy;
  schedulerStopButton.disabled = busy;
  schedulerRunNowButton.disabled = busy;
}

function quotaWindowsFromParsed(parsed: ParsedEndpointData | null): QuotaWindow[] {
  if (!parsed || parsed.kind !== "wham_usage") return [];

  return parsed.windows.map((window) => {
    const usedPercent = clampPercent(window.usedPercent);
    const fallbackLabel = window.windowKey === "primary"
      ? "主窗口"
      : window.windowKey === "secondary"
        ? "次窗口"
        : window.windowKey;

    return {
      key: window.windowKey,
      label: formatWindowLabel(window.limitWindowSeconds, fallbackLabel),
      usedPercent,
      resetAtMs: window.resetAtMs,
      resetAfterSeconds: window.resetAfterSeconds,
      windowSeconds: window.limitWindowSeconds
    };
  });
}

function dailyRowsFromParsed(parsed: ParsedEndpointData | null): DailyRow[] {
  if (!parsed || parsed.kind !== "daily_workspace_usage") return [];

  return parsed.rows.map((row) => ({
    date: row.date,
    ...dailyTotalsToRowFields(row.totals),
    clients: row.clients.map((client) => ({
      clientId: client.clientId,
      ...dailyTotalsToRowFields(client.totals)
    })),
    models: row.models.map((model) => ({
      model: model.model,
      credits: model.totals.credits,
      users: model.totals.users,
      threads: model.totals.threads,
      turns: model.totals.turns
    }))
  }));
}

function dailyTotalsToRowFields(totals: ParsedDailyUsageTotals): Omit<DailyRow, "date" | "clients" | "models"> {
  return {
    users: totals.users,
    threads: totals.threads,
    turns: totals.turns,
    credits: totals.credits,
    uncachedInputTokens: totals.uncachedTextInputTokens,
    cachedInputTokens: totals.cachedTextInputTokens,
    outputTokens: totals.textOutputTokens,
    totalTokens: totals.textTotalTokens
  };
}

function clampPercent(value: number | null | undefined): number | null {
  if (value === null || value === undefined || !Number.isFinite(value)) return null;
  return Math.max(0, Math.min(100, value));
}

function formatWindowLabel(seconds: number | null, fallback: string): string {
  if (seconds === 18_000) return "5 小时窗口";
  if (seconds === 604_800) return "每周窗口";
  return fallback;
}

function formatWindowSeconds(seconds: number | null): string {
  if (!seconds) return "-";
  if (seconds % 86400 === 0) return `${seconds / 86400} 天`;
  if (seconds % 3600 === 0) return `${seconds / 3600} 小时`;
  return `${seconds} 秒`;
}

function formatDurationSeconds(seconds: number | null): string {
  if (!seconds) return "-";
  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  if (days > 0) return `${days} 天 ${hours} 小时`;
  if (hours > 0) return `${hours} 小时 ${minutes} 分钟`;
  return `${minutes} 分钟`;
}

function formatDurationMs(startedAtMs: number, finishedAtMs: number | null): string {
  if (!finishedAtMs) return "running";
  const durationMs = Math.max(0, finishedAtMs - startedAtMs);
  if (durationMs < 1000) return `${durationMs} ms`;
  const seconds = Math.floor(durationMs / 1000);
  if (seconds < 60) return `${seconds} 秒`;
  return formatDurationSeconds(seconds);
}

function formatDateTime(value: number | null): string {
  if (!value) return "-";
  return new Intl.DateTimeFormat("zh-CN", {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit"
  }).format(new Date(value));
}

function formatChartAxisTick(value: number, granularity: "minute" | "hour"): string {
  if (granularity === "minute") {
    return new Intl.DateTimeFormat("zh-CN", {
      hour: "2-digit",
      minute: "2-digit",
      hour12: false
    }).format(new Date(value));
  }

  return new Intl.DateTimeFormat("zh-CN", {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false
  }).format(new Date(value));
}

function formatFullDateTime(value: number | null): string {
  if (!value) return "-";
  return new Intl.DateTimeFormat("zh-CN", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hour12: false
  }).format(new Date(value));
}

function formatDateRange(rows: DailyRow[]): string {
  if (!rows.length) return "-";
  return `${rows[0].date} - ${rows[rows.length - 1].date}`;
}

function formatNullableDateRange(firstDate: string | null, lastDate: string | null): string {
  if (!firstDate || !lastDate) return "-";
  return `${firstDate} - ${lastDate}`;
}

function formatReportRange(range: UsageReportRange): string {
  const from = range.fromDate ?? "begin";
  const to = range.toDate ?? "latest";
  return `${from} - ${to} · top ${range.topN}`;
}

function formatNullablePercent(value: number | null): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return "-";
  return `${value.toLocaleString("zh-CN", { maximumFractionDigits: 1 })}%`;
}

function formatCompact(value: number): string {
  return Intl.NumberFormat("zh-CN", {
    notation: "compact",
    maximumFractionDigits: 1
  }).format(value);
}

function formatNullableCompact(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return "-";
  return formatCompact(value);
}

function formatDays(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return "-";
  if (value < 1) {
    return `${Math.max(0, value * 24).toLocaleString("zh-CN", { maximumFractionDigits: 1 })} 小时`;
  }
  return `${value.toLocaleString("zh-CN", { maximumFractionDigits: 1 })} 天`;
}

function dateDiffDays(fromDate: string | null, toDate: string | null): number | null {
  if (!fromDate || !toDate) return null;
  const from = new Date(`${fromDate}T00:00:00`);
  const to = new Date(`${toDate}T00:00:00`);
  if (Number.isNaN(from.getTime()) || Number.isNaN(to.getTime())) return null;
  return Math.max(0, Math.round((to.getTime() - from.getTime()) / (24 * HOUR_MS)));
}

function lastItem<T>(items: T[]): T | undefined {
  return items.length ? items[items.length - 1] : undefined;
}

function cssEscape(value: string): string {
  const css = globalThis.CSS as { escape?: (value: string) => string } | undefined;
  if (typeof css?.escape === "function") return css.escape(value);
  return value.replace(/[^a-zA-Z0-9_-]/g, (char) => `\\${char}`);
}

function formatTrendStatus(status: string): string {
  switch (status) {
    case "depleted":
      return "可能已耗尽";
    case "may_deplete_before_reset":
      return "可能早于 reset 耗尽";
    case "likely_safe_until_reset":
      return "预计可撑到 reset";
    case "projected":
      return "已估算";
    default:
      return status;
  }
}

function formatNumber(value: number): string {
  return Intl.NumberFormat("zh-CN").format(Math.round(value));
}

function formatDecimal(value: number): string {
  return Intl.NumberFormat("zh-CN", {
    maximumFractionDigits: 2
  }).format(value);
}

function formatCurrency(value: number): string {
  return Intl.NumberFormat("en-US", {
    style: "currency",
    currency: "USD",
    minimumFractionDigits: value < 1 ? 4 : 2,
    maximumFractionDigits: value < 1 ? 4 : 2
  }).format(value);
}

function formatRawJson(rawJson: string | null): string {
  if (!rawJson) return "(empty)";

  try {
    return JSON.stringify(JSON.parse(rawJson), null, 2);
  } catch {
    return rawJson;
  }
}

function formatRawSize(rawJson: string | null): string {
  if (!rawJson) return "0 chars";
  return `${formatNumber(rawJson.length)} chars`;
}

function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let value = bytes;
  let unitIndex = 0;

  while (value >= 1024 && unitIndex < units.length - 1) {
    value /= 1024;
    unitIndex += 1;
  }

  return `${value.toLocaleString("zh-CN", {
    maximumFractionDigits: unitIndex === 0 ? 0 : 1
  })} ${units[unitIndex]}`;
}

function formatError(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}

function escapeHtml(value: string): string {
  return value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}
