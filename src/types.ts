export type CredentialStatus = "valid" | "expired" | "not_found" | "parse_error" | "unsupported";

export type EndpointResult = {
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

export type ParserWarning = {
  parserName: string;
  parserVersion: number;
  warningKey: string;
  message: string;
  jsonPath: string | null;
};

export type ParsedEndpointData =
  | { kind: "wham_usage"; windows: ParsedUsageWindow[] }
  | { kind: "daily_workspace_usage"; rows: ParsedDailyUsageRow[] }
  | {
      kind: "rate_limit_reset_credits";
      availableCount: number;
      totalEarnedCount: number;
      credits: ParsedResetCredit[];
    };

export type ParsedUsageWindow = {
  windowKey: string;
  usedPercent: number | null;
  limitWindowSeconds: number | null;
  resetAt: number | null;
  resetAtMs: number | null;
  resetAfterSeconds: number | null;
};

export type ParsedDailyUsageRow = {
  date: string;
  totals: ParsedDailyUsageTotals;
  clients: ParsedDailyClientUsage[];
  models: ParsedDailyModelUsage[];
};

export type ParsedDailyUsageTotals = {
  users: number;
  threads: number;
  turns: number;
  credits: number;
  uncachedTextInputTokens: number;
  cachedTextInputTokens: number;
  textOutputTokens: number;
  textTotalTokens: number;
};

export type ParsedDailyClientUsage = {
  clientId: string;
  totals: ParsedDailyUsageTotals;
};

export type ParsedDailyModelUsage = {
  model: string;
  totals: ParsedDailyModelTotals;
};

export type ParsedDailyModelTotals = {
  users: number;
  threads: number;
  turns: number;
  credits: number;
};

export type ParsedResetCredit = {
  status: string;
  title: string;
  grantedAt: string | null;
  grantedAtMs: number | null;
  expiresAt: string | null;
  expiresAtMs: number | null;
};

export type DashboardResult = {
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
  resetCredits: EndpointResult;
  manualSubscription: ManualSubscriptionInfo | null;
  derivedMetrics: DerivedDashboardMetrics;
  snapshot: StoredSnapshotInfo | null;
  storageError: string | null;
  error: string | null;
};

export type StoredSnapshotInfo = {
  id: string;
  databasePath: string;
  endpointSampleCount: number;
};

export type SnapshotSummary = {
  id: string;
  collectedAtMs: number;
  accountId: string | null;
  credentialStatus: string;
  overallStatus: string;
  createdAtMs: number;
  endpointSampleCount: number;
};

export type CollectionRunRecord = {
  id: string;
  trigger: string;
  startedAtMs: number;
  finishedAtMs: number | null;
  success: boolean | null;
  snapshotId: string | null;
  error: string | null;
  createdAtMs: number;
};

export type HistoryDateRange = {
  startDate: string;
  endDate: string;
  dayCount: number;
};

export type HistorySyncStatus = {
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

export type HistoryBackfillWindowResult = {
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

export type HistoryBackfillResult = {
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

export type EndpointSampleRecord = {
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

export type UsageWindowRecord = {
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

export type DailyUsageRowRecord = {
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

export type DailyClientRowRecord = DailyUsageRowRecord & {
  clientId: string;
};

export type DailyModelRowRecord = {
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

export type ParserWarningRecord = {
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

export type DerivedMetricSnapshotRecord = {
  snapshotId: string;
  metricKey: string;
  metricValueJson: string;
  formulaName: string;
  formulaVersion: number;
  createdAtMs: number;
};

export type SkippedSample = {
  endpointSampleId: string;
  endpointKey: string;
  reason: string;
};

export type ReprojectSnapshotResult = {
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

export type ReprojectBatchResult = {
  requestedLimit: number;
  foundSnapshotCount: number;
  reprojectedSnapshotCount: number;
  missingSnapshotCount: number;
  skippedSampleCount: number;
  results: ReprojectSnapshotResult[];
};

export type SnapshotDetail = {
  snapshot: SnapshotSummary;
  endpointSamples: EndpointSampleRecord[];
  usageWindows: UsageWindowRecord[];
  dailyUsageRows: DailyUsageRowRecord[];
  dailyClientRows: DailyClientRowRecord[];
  dailyModelRows: DailyModelRowRecord[];
  parserWarnings: ParserWarningRecord[];
  derivedMetricSnapshots: DerivedMetricSnapshotRecord[];
};

export type DerivedDashboardMetrics = {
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

export type FormulaVersion = {
  name: string;
  version: number;
};

export type RemainingMetrics = {
  primaryRemainingPercent: number | null;
  secondaryRemainingPercent: number | null;
  weeklyEstimate: WeeklyEstimate | null;
};

export type WeeklyEstimate = {
  usedTokens: number;
  usedPercent: number;
  totalQuotaTokens: number;
  remainingTokens: number;
  source: string;
  confidence: string;
};

export type ApiEquivalentCostEstimate = {
  profileId: string;
  label: string;
  inputPerMillion: number;
  cachedInputPerMillion: number;
  outputPerMillion: number;
  total: number;
  active: boolean;
};

export type UsageEstimate = {
  confidence: string;
  activePriceProfileId: string | null;
  windowEstimates: QuotaWindowEstimate[];
  weeklyTokenQuota: WeeklyEstimate | null;
  activeApiEquivalentCost: ApiEquivalentCostEstimate | null;
  alerts: UsageAlert[];
  warnings: UsageEstimateWarning[];
};

export type QuotaWindowEstimate = {
  windowKey: string;
  usedPercent: number | null;
  remainingPercent: number | null;
  resetAtMs: number | null;
  resetAfterSeconds: number | null;
  limitWindowSeconds: number | null;
  confidence: string;
};

export type UsageEstimateWarning = {
  warningKey: string;
  message: string;
};

export type UsageAlert = {
  alertKey: string;
  severity: string;
  message: string;
  source: string;
  value: number | null;
  threshold: number | null;
};

export type QuotaWindow = {
  key: string;
  label: string;
  usedPercent: number | null;
  resetAtMs: number | null;
  resetAfterSeconds: number | null;
  windowSeconds: number | null;
};

export type DailyRow = {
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

export type ClientRow = {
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

export type ModelRow = {
  model: string;
  credits: number;
  users: number;
  threads: number;
  turns: number;
};

export type Totals = {
  users: number;
  threads: number;
  turns: number;
  credits: number;
  uncachedInputTokens: number;
  cachedInputTokens: number;
  outputTokens: number;
  totalTokens: number;
};

export type UsageReport = {
  range: UsageReportRange;
  snapshotStats: ReportSnapshotStats;
  latestSnapshot: SnapshotSummary | null;
  latestUsageWindows: ReportUsageWindow[];
  dailyTotals: ReportDailyUsageTotal[];
  clientTotals: ReportClientUsageTotal[];
  modelTotals: ReportModelUsageTotal[];
  dailyClientTotals: ReportDailyClientUsageTotal[];
  dailyModelTotals: ReportDailyModelUsageTotal[];
};

export type UsageTrends = {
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

export type TrendWindowSummary = {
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

export type QuotaDepletionProjection = {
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

export type UsageTrendWarning = {
  warningKey: string;
  message: string;
};

export type SavedUsageReportExport = {
  fileName: string;
  filePath: string;
  mimeType: string;
  byteCount: number;
};

export type UsageReportExportFormat = "markdown" | "csv";

export type UsageReportRange = {
  fromDate: string | null;
  toDate: string | null;
  topN: number | null;
};

export type ReportSnapshotStats = {
  totalSnapshots: number;
  successSnapshots: number;
  partialFailureSnapshots: number;
  failedSnapshots: number;
  firstCollectedAtMs: number | null;
  lastCollectedAtMs: number | null;
};

export type ReportUsageWindow = {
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

export type ReportDailyUsageTotal = {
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

export type ReportClientUsageTotal = {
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

export type ReportModelUsageTotal = {
  model: string;
  days: number;
  firstDate: string;
  lastDate: string;
  users: number;
  threads: number;
  turns: number;
  credits: number;
};

export type ReportDailyClientUsageTotal = {
  usageDate: string;
  clientId: string;
  users: number;
  threads: number;
  turns: number;
  credits: number;
  uncachedTextInputTokens: number;
  cachedTextInputTokens: number;
  textOutputTokens: number;
  textTotalTokens: number;
};

export type ReportDailyModelUsageTotal = {
  usageDate: string;
  model: string;
  users: number;
  threads: number;
  turns: number;
  credits: number;
};

export type SettingsState = {
  settings: AppSettings;
  settingsPath: string;
  effectiveCodexAuthPath: string;
  effectiveDatabasePath: string;
  portableMode: boolean;
  portableDataDir: string | null;
  manualSubscription: ManualSubscriptionInfo | null;
};

export type AppSettings = {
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
  manualSubscription: ManualSubscriptionSettings;
};

export type ManualSubscriptionSettings = {
  rawText: string;
  chatgptPlan: string;
  renewalOrExpirationDate: string;
};

export type ManualSubscriptionInfo = {
  chatgptPlan: string;
  renewalOrExpirationDate: string;
  renewalOrExpirationDateMs: number | null;
  status: string;
  statusLabel: string;
  source: string;
};

export type PriceProfileSetting = {
  id: string;
  label: string;
  inputPerMillion: number;
  cachedInputPerMillion: number;
  outputPerMillion: number;
};

export type WeeklyQuotaSettings = {
  enabled: boolean;
  minObservedTokens: number;
  fallbackTotalTokens: number | null;
};

export type UsageAlertSettings = {
  enabled: boolean;
  primaryRemainingPercentWarning: number;
  secondaryRemainingPercentWarning: number;
  estimateUnavailableWarning: boolean;
};

export type SchedulerStatus = {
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

export type SchedulerRunResult = {
  startedAtMs: number;
  finishedAtMs: number;
  success: boolean;
  snapshotId: string | null;
  error: string | null;
};

export type NotificationStatus = {
  cooldownMs: number;
  recentNotifications: NotificationRecord[];
  suppressedByCooldownCount: number;
};

export type NotificationRecord = {
  id: string;
  key: string;
  severity: string;
  title: string;
  body: string;
  source: string;
  createdAtMs: number;
};

export type StorageTableCount = {
  tableName: string;
  rowCount: number;
};

export type StorageMaintenanceStatus = {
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

export type LocaleCode = "zh-CN" | "en-US";
