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
  source: "live" | "cache" | "empty";
  cachedAtMs: number | null;
};

export type ParserWarning = {
  parserName: string;
  parserVersion: number;
  warningKey: string;
  message: string;
  jsonPath: string | null;
};

export type ParsedEndpointData =
  | { kind: "wham_usage"; windows: ParsedUsageWindow[]; access: ParsedUsageAccess }
  | { kind: "daily_workspace_usage"; rows: ParsedDailyUsageRow[] }
  | {
      kind: "rate_limit_reset_credits";
      availableCount: number | null;
      totalEarnedCount: number | null;
      credits: ParsedResetCredit[];
    };

export type ParsedUsageAccess = {
  planType: string | null;
  allowed: boolean | null;
  limitReached: boolean | null;
  rateLimitReachedType: string | null;
  rateLimitReachedDetails: string | null;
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
  dataSources: DashboardDataSources;
  manualSubscription: ManualSubscriptionInfo | null;
  subscriptionPeriod: SubscriptionPeriod | null;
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
  projectionReplaced: boolean;
  replacementReason: string | null;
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
  preservedSnapshotCount: number;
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
  capabilityProvenance: CapabilityProvenanceRecord[];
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

export type QuotaResetEvent = {
  windowKey: "5h" | "7d";
  kind: "scheduled" | "manual_or_compensation" | "early_unknown";
  confidence: "high" | "medium" | "low";
  detectedAtMs: number;
  effectiveAtMs: number | null;
  occurredAfterMs: number;
  occurredBeforeMs: number;
  previousResetAtMs: number;
  nextResetAtMs: number;
  previousUsedPercent: number | null;
  currentUsedPercent: number | null;
  explanation: string;
};

export type MiniQuotaWindow = {
  windowKey: "5h" | "7d";
  label: string;
  usedPercent: number | null;
  remainingPercent: number | null;
  resetAtMs: number | null;
  collectedAtMs: number | null;
  availability: "available" | "temporarily_unavailable" | "unknown";
  lastReset: QuotaResetEvent | null;
};

export type MiniUsageSummary = {
  queriedAtMs: number | null;
  success: boolean;
  stale: boolean;
  quotaMode: "standard" | "weekly_only" | "unknown";
  windows: MiniQuotaWindow[];
  error: string | null;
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

export type DailyUsageHistoryBounds = {
  rowCount: number;
  firstUsageDate: string | null;
  latestUsageDate: string | null;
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
  subscriptionPeriod: SubscriptionPeriod | null;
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
  mainWindow: MainWindowSettings;
  miniWindow: MiniWindowSettings;
  overviewUi: OverviewUiSettings;
};

export type MiniWindowDisplayMode = "ring" | "horizontal" | "vertical";

export type MainWindowSettings = {
  positionX: number | null;
  positionY: number | null;
  width: number | null;
  height: number | null;
  maximized: boolean;
};

export type MiniWindowSettings = {
  enabled: boolean;
  displayMode: MiniWindowDisplayMode;
  contentPaddingPx: number;
  borderRadiusPx: number;
  positionX: number | null;
  positionY: number | null;
  width: number | null;
  height: number | null;
};

export type OverviewUiSettings = {
  resetCreditListCollapsed: boolean;
};

export type ManualSubscriptionSettings = {
  rawText: string;
  chatgptPlan: string;
  billingPeriod: string;
  renewalOrExpirationDate: string;
  renewalOrExpirationAtMs: number | null;
};

export type ManualSubscriptionInfo = {
  chatgptPlan: string;
  billingPeriod: string | null;
  billingPeriodLabel: string | null;
  renewalOrExpirationDate: string;
  renewalOrExpirationDateMs: number | null;
  renewalOrExpirationAtMs: number | null;
  status: string;
  statusLabel: string;
  source: string;
};

export type SubscriptionPeriod = {
  id: string;
  chatgptPlan: string;
  billingPeriod: string;
  renewalStatus: string;
  source: string;
  apiPeriodStartAtMs: number;
  apiPeriodEndAtMs: number;
  effectivePeriodStartAtMs: number;
  effectivePeriodEndAtMs: number;
  firstObservedAtMs: number;
  lastObservedAtMs: number;
  lastAvailableAtMs: number | null;
  calibrationStatus: "pending" | "confirmed";
  createdAtMs: number;
  updatedAtMs: number;
};

export type SubscriptionImportPreview = {
  recognized: boolean;
  importable: boolean;
  source: string;
  message: string;
  chatgptPlan: string;
  billingPeriod: string | null;
  billingPeriodLabel: string | null;
  renewalOrExpirationDate: string;
  renewalOrExpirationAtMs: number | null;
  status: string;
  statusLabel: string;
  active: boolean | null;
  accountStructure: string | null;
  accountPlanType: string | null;
  subscriptionPlan: string | null;
  checkedAtMs: number | null;
  rawText: string;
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

export type CollectionRunFinishedEvent = {
  run: SchedulerRunResult;
  dashboard: DashboardResult;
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

export type DataSourceProviderKind =
  | "app_server"
  | "backend_api"
  | "local_codex_data";

export type DataSourceProviderRole = "preferred" | "fallback" | "sole";
export type DataSourceResolutionPolicy = "prefer_in_order" | "sole_provider";
export type DataSourceTransportSource = "live" | "cache" | "empty";
export type DataSourceRouteStatus = "success" | "partial" | "unavailable";
export type DataSourceShadowStatus = "match" | "mismatch" | "unavailable" | "not_run";

export type DataSourceShadowComparison = {
  status: DataSourceShadowStatus;
  primaryProvider: DataSourceProviderKind;
  shadowProvider: DataSourceProviderKind;
  differingFields: string[];
  summary: string;
};

export type DataSourceRuntimeResolution = {
  capabilityKey: string;
  provider: DataSourceProviderKind | null;
  supplementalProviders: DataSourceProviderKind[];
  fallbackUsed: boolean;
  transportSource: DataSourceTransportSource;
  status: DataSourceRouteStatus;
  adapterVersion: string | null;
  collectedAtMs: number;
  detail: string | null;
  shadow: DataSourceShadowComparison | null;
};

export type DashboardDataSources = {
  resolutions: DataSourceRuntimeResolution[];
};

export type CapabilityProvenanceRecord = {
  snapshotId: string;
  collectedAtMs: number;
  capabilityKey: string;
  provider: string | null;
  supplementalProvidersJson: string;
  transportSource: string;
  fallbackUsed: boolean;
  routeStatus: string;
  adapterVersion: string | null;
  detail: string | null;
  shadowSummaryJson: string | null;
};

export type DataSourceProviderRoute = {
  provider: DataSourceProviderKind;
  role: DataSourceProviderRole;
};

export type DataSourceCapability = {
  key: string;
  label: string;
  semanticContract: string;
  policy: DataSourceResolutionPolicy;
  providers: DataSourceProviderRoute[];
};

export type AppServerHealthState = "idle" | "starting" | "ready" | "unavailable";

export type AppServerAccountReadResult = {
  account: AppServerAccount | null;
  requiresOpenaiAuth: boolean | null;
};

export type AppServerAccount = {
  type: string | null;
  email: string | null;
  planType: string | null;
  credentialSource: string | null;
};

export type AccountTokenActivity = {
  summary: AccountTokenActivitySummary | null;
  dailyUsageBuckets: AccountDailyUsageBucket[] | null;
};

export type AccountTokenActivitySummary = {
  lifetimeTokens: number | null;
  peakDailyTokens: number | null;
  longestRunningTurnSec: number | null;
  currentStreakDays: number | null;
  longestStreakDays: number | null;
};

export type AccountDailyUsageBucket = {
  startDate: string;
  tokens: number;
};

export type AppServerHealth = {
  state: AppServerHealthState;
  executable: string;
  pid: number | null;
  connectedAtMs: number | null;
  requestCount: number;
  restartCount: number;
  lastError: string | null;
};

export type AppServerMethodProbe = {
  method: string;
  success: boolean;
  durationMs: number;
  error: string | null;
};

export type AppServerAccountProbeSummary = {
  accountType: string | null;
  planType: string | null;
  credentialSource: string | null;
  hasEmail: boolean;
  requiresOpenaiAuth: boolean | null;
};

export type AppServerRateLimitsProbeSummary = {
  bucketCount: number;
  primaryLimitId: string | null;
  primaryLimitName: string | null;
  windowCount: number;
  windowsWithUsage: number;
  windowsWithDuration: number;
  windowsWithResetTime: number;
  hasPlanType: boolean;
  resetCreditCount: number | null;
  resetCreditDetailsCount: number | null;
};

export type AppServerUsageProbeSummary = {
  hasSummary: boolean;
  populatedSummaryFieldCount: number;
  dailyBucketCount: number | null;
  dailyBucketsHaveDates: boolean;
  dailyBucketsHaveTokens: boolean;
};

export type AppServerProbeReport = {
  health: AppServerHealth;
  methods: AppServerMethodProbe[];
  account: AppServerAccountProbeSummary | null;
  rateLimits: AppServerRateLimitsProbeSummary | null;
  usage: AppServerUsageProbeSummary | null;
};

export type DataSourceDiagnostics = {
  schemaVersion: number;
  generatedAtMs: number;
  automaticRouting: boolean;
  capabilities: DataSourceCapability[];
  latestResolutions: DataSourceRuntimeResolution[];
  runtimeError: string | null;
  appServer: AppServerProbeReport;
};

export type CodexThreadListResult = {
  codexHome: string;
  stateDatabasePath: string;
  totalThreads: number;
  archivedThreads: number;
  mainThreads: number;
  subagentThreads: number;
  otherThreads: number;
  totalTokens: number;
  returnedThreads: number;
  threads: CodexThreadSummary[];
};

export type CodexThreadSummary = {
  id: string;
  title: string;
  preview: string;
  cwd: string;
  rolloutPath: string;
  source: string;
  threadSource: string;
  threadKind: "main" | "subagent" | "other" | string;
  parentThreadId: string | null;
  agentNickname: string | null;
  agentRole: string | null;
  modelProvider: string;
  model: string | null;
  reasoningEffort: string | null;
  tokensUsed: number;
  hasUserEvent: boolean;
  archived: boolean;
  createdAtMs: number | null;
  updatedAtMs: number | null;
  recencyAtMs: number | null;
  rolloutFileSizeBytes: number | null;
  tokenUsage: CodexTokenUsage | null;
  tokenEventCount: number;
};

export type CodexThreadDetail = {
  thread: CodexThreadSummary;
  messages: CodexConversationMessage[];
  calls: CodexToolCall[];
  callSummaries: CodexToolCallSummary[];
  modelSummaries: CodexModelUsageSummary[];
  tokenAggregation: CodexTokenAggregation;
  latestTotalTokenUsage: CodexTokenUsage | null;
  latestLastTokenUsage: CodexTokenUsage | null;
  tokenEventCount: number;
  omittedMessageCount: number;
  omittedCallCount: number;
  parseWarningCount: number;
  parseWarnings: string[];
};

export type CodexConversationMessage = {
  role: "user" | "assistant" | string;
  phase: string | null;
  timestampMs: number | null;
  text: string;
  charCount: number;
  truncated: boolean;
};

export type CodexConversationTimelineItem = {
  itemType: "message" | "toolCall" | string;
  timestampMs: number | null;
  message: CodexConversationMessage | null;
  call: CodexToolCall | null;
};

export type CodexThreadTimelinePage = {
  items: CodexConversationTimelineItem[];
  offset: number;
  nextOffset: number;
  limit: number;
  hasMore: boolean;
  returnedItems: number;
  scannedItemCount: number;
  parseWarningCount: number;
  parseWarnings: string[];
};

export type CodexToolCall = {
  name: string;
  namespace: string | null;
  callId: string | null;
  kind: string;
  timestampMs: number | null;
  argumentsPreview: string;
};

export type CodexToolCallSummary = {
  name: string;
  namespace: string | null;
  count: number;
  latestAtMs: number | null;
  sampleArgumentsPreview: string;
};

export type CodexModelUsageSummary = {
  model: string;
  reasoningEffort: string | null;
  eventCount: number;
  tokenUsage: CodexTokenUsage;
  firstEventAtMs: number | null;
  latestEventAtMs: number | null;
  isFallbackModel: boolean;
};

export type CodexTokenAggregation = {
  usage: CodexTokenUsage | null;
  latestTotalUsage: CodexTokenUsage | null;
  latestLastUsage: CodexTokenUsage | null;
  eventCount: number;
  lastUsageEventCount: number;
  derivedUsageEventCount: number;
  missingUsageEventCount: number;
  firstEventAtMs: number | null;
  latestEventAtMs: number | null;
  modelContextWindow: number | null;
  quality: CodexUsageQuality;
};

export type CodexTokenUsage = {
  inputTokens: number;
  cachedInputTokens: number;
  cacheWriteInputTokens: number;
  outputTokens: number;
  reasoningOutputTokens: number;
  totalTokens: number;
};

export type CodexUsageQuality = {
  tokenEvents: number;
  duplicateEvents: number;
  inheritedEvents: number;
  counterResets: number;
  missingUsageEvents: number;
  invalidLines: number;
  unallocatedBaselineTokens: number;
  unattributedEvents: number;
};
export type CodexStatisticsRequest = {
  startAtMs: number | null;
  endAtMs: number | null;
  threadId: string | null;
  includeDescendants: boolean;
  includeArchived: boolean;
  utcOffsetMinutes: number;
};
export type CodexScanProgress = {
  completedFiles: number;
  totalFiles: number;
  cachedFiles: number;
};
export type CodexUsageTotals = {
  usage: CodexTokenUsage;
  eventCount: number;
  costUsd: number;
  inputCostUsd: number;
  cachedInputCostUsd: number;
  cacheWriteCostUsd: number;
  outputCostUsd: number;
  unpricedTokens: number;
  unpricedEvents: number;
};
export type CodexModelPrice = {
  input: number;
  cachedInput: number;
  cacheWrite: number | null;
  output: number;
  longContextThreshold: number | null;
  source: string;
};
export type CodexModelStatistics = {
  model: string;
  reasoningEffort: string | null;
  totals: CodexUsageTotals;
  price: CodexModelPrice | null;
  longContextEvents: number;
};
export type CodexDailyStatistics = { date: string; totals: CodexUsageTotals };
export type CodexThreadStatistics = {
  id: string;
  title: string;
  parentThreadId: string | null;
  forkedFromId: string | null;
  isSubagent: boolean;
  archived: boolean;
  inScope: boolean;
  own: CodexUsageTotals;
  tree: CodexUsageTotals;
  descendantCount: number;
};
export type CodexUsagePeriod = {
  key: string;
  label: string;
  status: "active" | "unavailable" | "expired" | "disabled";
  precision: "derived" | "sample_interval" | "date" | "calibrated";
  startAtMs: number | null;
  earliestStartAtMs: number | null;
  endAtMs: number | null;
  countedUntilMs: number;
  observedAtMs: number | null;
  remainingPercent: number | null;
  notes: string[];
};
export type CodexPeriodStatistics = {
  accountShare: CodexAccountShare | null;
  boundary: CodexUsagePeriod;
  totals: CodexUsageTotals;
  mainTotals: CodexUsageTotals;
  subagentTotals: CodexUsageTotals;
  uncertainTotals: CodexUsageTotals;
  quality: CodexUsageQuality;
  undatedEvents: number;
  includedThreads: number;
  models: CodexModelStatistics[];
  days: CodexDailyStatistics[];
  threads: CodexThreadStatistics[];
};
export type CodexStatisticsReport = {
  accountLifetimeShare: CodexAccountShare | null;
  periods: CodexPeriodStatistics[];
  codexHome: string;
  scannedFiles: number;
  cachedFiles: number;
  failedFiles: number;
  unstableFiles: number;
  duplicateFiles: number;
  missingRollouts: number;
  discoveredThreads: number;
  includedThreads: number;
  undatedEvents: number;
  elapsedMs: number;
  generatedAtMs: number;
  totals: CodexUsageTotals;
  mainTotals: CodexUsageTotals;
  subagentTotals: CodexUsageTotals;
  quality: CodexUsageQuality;
  models: CodexModelStatistics[];
  days: CodexDailyStatistics[];
  threads: CodexThreadStatistics[];
  warnings: string[];
  pricingDate: string;
  pricingUrl: string;
};

export type CodexAccountShare = {
  status: "reference" | "unavailable" | "inconsistent" | "no_usage";
  percentage: number | null;
  localTokens: number;
  accountTokens: number | null;
  fromDate: string | null;
  toDate: string | null;
  comparedDays: number;
  utcOffsetMinutes: number;
  queriedAtMs: number;
  notes: string[];
};

export type LocaleCode = "zh-CN" | "en-US";
