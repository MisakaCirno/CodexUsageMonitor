<template>
  <div class="grid gap-4">
    <section class="app-surface p-4">
      <header class="grid gap-3 sm:grid-cols-[minmax(0,1fr)_auto_auto] sm:items-start">
        <div class="min-w-0">
          <strong class="block text-sm font-semibold text-slate-950">实时用量</strong>
          <p class="mt-1 truncate text-sm text-slate-500">{{ refreshDescription }}</p>
          <div v-if="quotaSourceResolution" class="mt-2 flex flex-wrap items-center gap-1.5 text-xs text-slate-500">
            <span
              class="rounded-full px-2 py-0.5 font-semibold"
              :class="quotaSourceBadgeClass"
            >
              {{ quotaSourceLabel }}
            </span>
            <span v-if="quotaSupplementLabel">{{ quotaSupplementLabel }}</span>
            <span v-if="quotaShadowLabel" :title="quotaSourceResolution.shadow?.summary ?? undefined">
              {{ quotaShadowLabel }}
            </span>
          </div>
        </div>
        <div
          class="flex h-9 items-center justify-center gap-2 sm:px-4"
          :class="endpointListCollapsed && endpointSummaries.length ? '' : 'invisible pointer-events-none'"
          :aria-hidden="!endpointListCollapsed || !endpointSummaries.length"
          :aria-label="endpointListCollapsed && endpointSummaries.length ? endpointStatusSummaryLabel : undefined"
        >
          <n-tooltip
            v-for="endpoint in endpointSummaries"
            :key="endpoint.key"
            trigger="hover"
          >
            <template #trigger>
              <span
                class="inline-flex size-5 items-center justify-center rounded-full focus:outline-none focus:ring-2 focus:ring-slate-300"
                tabindex="0"
                :aria-label="endpointTooltipLabel(endpoint)"
              >
                <span
                  class="size-2.5 rounded-full ring-2 ring-white"
                  :class="endpointToneDotClass(endpoint.tone)"
                ></span>
              </span>
            </template>
            <div class="grid max-w-80 gap-1 text-xs">
              <strong>{{ endpoint.key }}</strong>
              <span>{{ endpoint.purpose }}</span>
              <span>状态：{{ endpoint.status }}</span>
              <span>耗时：{{ endpoint.durationLabel }}</span>
              <span>解析器：{{ endpoint.parserLabel }}</span>
              <span>{{ endpoint.detail }}</span>
            </div>
          </n-tooltip>
        </div>
        <div class="flex shrink-0 items-center gap-2 sm:justify-self-end">
          <button
            type="button"
            class="inline-flex size-9 items-center justify-center rounded-lg border border-slate-200 bg-white text-slate-600 transition hover:border-slate-300 hover:bg-slate-50 hover:text-slate-950"
            :aria-expanded="!endpointListCollapsed"
            :title="endpointListToggleLabel"
            @click="endpointListCollapsed = !endpointListCollapsed"
          >
            <ChevronDown
              class="size-4 transition-transform"
              :class="{ '-rotate-90': endpointListCollapsed }"
              aria-hidden="true"
            />
            <span class="sr-only">{{ endpointListToggleLabel }}</span>
          </button>
          <button
            type="button"
            class="inline-flex h-9 min-w-24 shrink-0 items-center justify-center gap-2 rounded-lg bg-slate-950 px-3 text-sm font-medium text-white shadow-sm transition hover:bg-slate-800 disabled:cursor-not-allowed disabled:opacity-60"
            :disabled="isRefreshing"
            @click="refreshDashboard"
          >
            <RefreshCw class="size-4" :class="{ 'animate-spin': isRefreshing }" aria-hidden="true" />
            <span>刷新</span>
          </button>
        </div>
      </header>

      <div v-if="!endpointListCollapsed && endpointSummaries.length" class="mt-3 overflow-hidden rounded-md border border-slate-200">
        <div
          class="hidden grid-cols-[minmax(0,1.35fr)_88px_92px_minmax(0,1fr)] gap-3 bg-slate-50 px-3 py-2 text-xs font-medium text-slate-500 md:grid"
        >
          <span>API</span>
          <span>状态</span>
          <span>耗时</span>
          <span>解析器</span>
        </div>
        <div
          v-for="endpoint in endpointSummaries"
          :key="endpoint.key"
          class="grid gap-2 border-t border-slate-200 px-3 py-2.5 text-xs first:border-t-0 md:grid-cols-[minmax(0,1.35fr)_88px_92px_minmax(0,1fr)] md:items-center md:gap-3 md:first:border-t"
          :title="endpoint.detail"
        >
          <div class="grid min-w-0 grid-cols-[auto_minmax(0,1fr)] items-center gap-2">
            <span class="size-2 shrink-0 rounded-full" :class="endpointToneDotClass(endpoint.tone)"></span>
            <div class="min-w-0">
              <strong class="block truncate font-semibold text-slate-800">{{ endpoint.key }}</strong>
              <span class="block truncate text-slate-500">{{ endpoint.purpose }}</span>
            </div>
          </div>
          <span
            class="w-fit rounded-md px-1.5 py-0.5 font-semibold"
            :class="endpointToneBadgeClass(endpoint.tone)"
          >
            {{ endpoint.status }}
          </span>
          <span class="text-slate-600">{{ endpoint.durationLabel }}</span>
          <span class="min-w-0 truncate text-slate-500">{{ endpoint.parserLabel }}</span>
        </div>
      </div>
      <p v-else-if="!endpointListCollapsed" class="mt-3 rounded-md border border-dashed border-slate-300 bg-slate-50/70 px-3 py-4 text-center text-xs text-slate-400">
        等待接口请求结果。
      </p>
    </section>

    <account-activity-panel
      :account-result="accountResult"
      :account-activity="accountTokenActivity"
      :account-error="accountError"
      :activity-error="accountTokenActivityError"
      :account-busy="accountBusy"
      :activity-busy="accountTokenActivityBusy"
    />

    <overview-panel
      :result="result"
      :fatal-error="fatalError"
      :seven-day-usage-report="sevenDayUsageReport"
      :seven-day-usage-range-label="sevenDayUsageRangeLabel"
      :subscription-usage-report="subscriptionUsageReport"
      :subscription-usage-range-label="subscriptionUsageRangeLabel"
      :usage-summary-error="usageSummaryError"
      :settings-state="settingsState"
      :price-settings-busy="priceSettingsBusy"
      :price-settings-status="priceSettingsStatus"
      :price-settings-error="priceSettingsError"
      @save-price-settings="savePriceSettings"
      @set-reset-credit-list-collapsed="setResetCreditListCollapsed"
    >
      <template #quota-detail>
        <section class="grid gap-3">
          <header class="min-w-0">
            <div class="min-w-0">
              <h2 class="text-base font-semibold text-slate-950">额度变化</h2>
              <p v-if="quotaWindowRange" class="mt-1 truncate text-sm text-slate-500">{{ quotaWindowRange }}</p>
            </div>
          </header>

          <div v-if="quotaHistoryOption" class="grid gap-2">
            <div class="flex flex-wrap items-center justify-between gap-2">
              <div class="flex flex-wrap items-center gap-2">
                <span class="text-xs font-semibold text-slate-500">快捷范围</span>
                <n-button-group>
                  <n-button
                    v-for="preset in quotaHistoryRangePresets"
                    :key="preset.value"
                    size="small"
                    :type="quotaHistoryChartPreset === preset.value ? 'primary' : 'default'"
                    :secondary="quotaHistoryChartPreset !== preset.value"
                    :disabled="preset.disabled"
                    :title="preset.title"
                    @click="selectQuotaHistoryRangePreset(preset.value)"
                  >
                    {{ preset.label }}
                  </n-button>
                </n-button-group>
              </div>
              <div class="flex flex-wrap items-center justify-end gap-2 text-xs text-slate-600">
              <div class="inline-flex h-8 items-center rounded-lg border border-slate-200 bg-white p-0.5 font-medium" aria-label="额度图表指标">
                <button
                  type="button"
                  class="inline-flex h-6 items-center rounded-md px-2 transition"
                  :class="quotaHistoryValueMode === 'used' ? 'bg-slate-900 text-white shadow-sm' : 'text-slate-500 hover:text-slate-950'"
                  @click="quotaHistoryValueMode = 'used'"
                >
                  已用
                </button>
                <button
                  type="button"
                  class="inline-flex h-6 items-center rounded-md px-2 transition"
                  :class="quotaHistoryValueMode === 'remaining' ? 'bg-slate-900 text-white shadow-sm' : 'text-slate-500 hover:text-slate-950'"
                  @click="quotaHistoryValueMode = 'remaining'"
                >
                  剩余
                </button>
              </div>
              <span class="text-slate-400">采样点</span>
              <label class="inline-flex h-8 items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-2.5 font-medium">
                <input
                  v-model="showPrimaryQuotaPoints"
                  type="checkbox"
                  class="size-3.5 accent-slate-950"
                />
                <span>5小时</span>
              </label>
              <label class="inline-flex h-8 items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-2.5 font-medium">
                <input
                  v-model="showSecondaryQuotaPoints"
                  type="checkbox"
                  class="size-3.5 accent-slate-950"
                />
                <span>7天</span>
              </label>
              </div>
            </div>
          </div>

          <n-alert
            v-if="quotaHistoryError"
            type="warning"
            title="额度窗口历史读取失败"
            :show-icon="false"
          >
            {{ quotaHistoryError }}
          </n-alert>
          <div
            v-else-if="!quotaHistoryOption"
            class="rounded-lg border border-dashed border-slate-300 bg-slate-50/70 px-4 py-10 text-center text-sm text-slate-500"
          >
            还没有缓存额度窗口历史。开启自动定时采集后，这里会形成 5h / 7d 曲线。
          </div>
          <e-chart-view
            v-else
            :key="quotaHistoryChartKey"
            :option="quotaHistoryOption"
            :chart-label="quotaHistoryChartAriaLabel"
            :series-density-rules="QUOTA_WINDOW_SERIES_DENSITY_RULES"
            @data-zoom="handleQuotaHistoryDataZoom"
          />
        </section>
      </template>
    </overview-panel>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch, watchEffect } from "vue";
import { useMutation, useQuery, useQueryClient } from "@tanstack/vue-query";
import { ChevronDown, RefreshCw } from "lucide-vue-next";
import { NAlert, NButton, NButtonGroup, NTooltip } from "naive-ui";
import * as backend from "../backend";
import {
  QUOTA_WINDOW_SERIES_DENSITY_RULES,
  quotaWindowCombinedChartDomain,
  quotaWindowCombinedChartOption,
  quotaWindowCombinedChartRows,
  type QuotaWindowChartDisplayOptions,
  type QuotaWindowChartValueMode,
  type QuotaWindowCombinedChartRows,
  type TimeDomain,
  type UsageWindowChartRow
} from "../charts";
import EChartView from "../vue/EChartView.vue";
import OverviewPanel from "../vue/OverviewPanel.vue";
import AccountActivityPanel from "../vue/overview/AccountActivityPanel.vue";
import { oneOf, usePersistentBoolean, usePersistentUiState } from "../vue/persistentUiState";
import { formatDateTime, formatError } from "../formatters";
import { useAppStore } from "../stores/app";
import type {
  AccountTokenActivity,
  AppServerAccountReadResult,
  AppSettings,
  DashboardResult,
  DataSourceRuntimeResolution,
  ParsedUsageAccess,
  ReportUsageWindow,
  SettingsState,
  SubscriptionPeriod,
  UsageReport
} from "../types";

const QUOTA_HISTORY_SEED_LIMIT = 1_000;
const QUOTA_HISTORY_WINDOW_LIMIT = 50_000;
const SEVEN_DAY_WINDOW_MS = 7 * 24 * 60 * 60 * 1000;

type UsageWindowHistoryRange = {
  fromMs: number;
  toMs: number;
};

type UsageReportDateRange = {
  fromDate: string;
  toDate: string;
};

type EndpointSummary = {
  key: string;
  ok: boolean;
  tone: EndpointTone;
  status: string;
  purpose: string;
  durationLabel: string;
  parserLabel: string;
  detail: string;
};

type EndpointTone = "ok" | "warning" | "error";

type QuotaHistoryChartFocus = "current-window" | "current-seven-day" | "today";
type QuotaHistoryRangePreset = QuotaHistoryChartFocus;
type DataZoomRange = {
  startValue: number;
  endValue: number;
};

const appStore = useAppStore();
const queryClient = useQueryClient();
const endpointListCollapsed = usePersistentBoolean("codex-usage-monitor:overview:endpoint-list-collapsed", false);
const preferredQuotaHistoryChartFocus = usePersistentUiState<QuotaHistoryChartFocus>(
  "codex-usage-monitor:overview:quota-range-preset",
  "current-window",
  oneOf<QuotaHistoryChartFocus>(["current-window", "current-seven-day", "today"])
);
const quotaHistoryChartFocus = ref<QuotaHistoryChartFocus>(preferredQuotaHistoryChartFocus.value);
const quotaHistoryChartPreset = ref<QuotaHistoryChartFocus | null>(preferredQuotaHistoryChartFocus.value);
const quotaHistoryUsingUnavailableFallback = ref(false);
const quotaHistoryChartResetRevision = ref(0);
const quotaHistoryValueMode = usePersistentUiState<QuotaWindowChartValueMode>(
  "codex-usage-monitor:quota-chart:value-mode",
  "remaining",
  oneOf<QuotaWindowChartValueMode>(["remaining", "used"])
);
const showPrimaryQuotaPoints = usePersistentBoolean("codex-usage-monitor:overview:show-primary-quota-points", true);
const showSecondaryQuotaPoints = usePersistentBoolean("codex-usage-monitor:overview:show-secondary-quota-points", true);

const dashboardQuery = useQuery<DashboardResult>({
  queryKey: ["dashboard"],
  queryFn: backend.refreshDashboard
});

const accountQuery = useQuery<AppServerAccountReadResult>({
  queryKey: ["overview", "account"],
  queryFn: backend.getAppServerAccount
});

const accountTokenActivityQuery = useQuery<AccountTokenActivity>({
  queryKey: ["overview", "account-token-activity"],
  queryFn: backend.getAccountTokenActivity
});

const result = computed(() => dashboardQuery.data.value ?? null);
const accountResult = computed(() => accountQuery.data.value ?? null);
const accountTokenActivity = computed(() => accountTokenActivityQuery.data.value ?? null);
const quotaSourceResolution = computed<DataSourceRuntimeResolution | null>(() =>
  result.value?.dataSources?.resolutions.find(
    (resolution) => resolution.capabilityKey === "quota_and_reset_credits"
  ) ?? null
);
const quotaSourceLabel = computed(() => {
  const resolution = quotaSourceResolution.value;
  if (!resolution?.provider) return "额度来源不可用";
  const provider = formatDataSourceProvider(resolution.provider);
  return resolution.fallbackUsed ? `额度：${provider}（已回退）` : `额度：${provider}`;
});
const quotaSupplementLabel = computed(() => {
  const providers = quotaSourceResolution.value?.supplementalProviders ?? [];
  return providers.length
    ? `补充：${providers.map(formatDataSourceProvider).join("、")}`
    : null;
});
const quotaShadowLabel = computed(() => {
  const resolution = quotaSourceResolution.value;
  const shadow = resolution?.shadow;
  if (!shadow) return null;
  const provider = formatDataSourceProvider(shadow.shadowProvider);
  switch (shadow.status) {
    case "match":
      return `· ${provider} 对照一致`;
    case "mismatch":
      return `· ${provider} 对照有 ${shadow.differingFields.length} 项差异`;
    case "unavailable":
      return resolution.fallbackUsed
        ? `· ${provider} 不可用`
        : `· ${provider} 对照不可用`;
    case "not_run":
      return `· 未执行 ${provider} 对照`;
  }
});
const quotaSourceBadgeClass = computed(() => {
  const resolution = quotaSourceResolution.value;
  if (!resolution || resolution.status === "unavailable") return "bg-red-100 text-red-700";
  if (resolution.fallbackUsed || resolution.status === "partial") return "bg-amber-100 text-amber-700";
  if (resolution.shadow?.status === "mismatch") return "bg-amber-100 text-amber-700";
  return "bg-emerald-100 text-emerald-700";
});

const settingsQuery = useQuery<SettingsState>({
  queryKey: ["settings"],
  queryFn: backend.getSettings
});
const settingsState = computed(() => settingsQuery.data.value ?? null);
const currentManualSubscription = computed(() => settingsState.value
  ? settingsState.value.manualSubscription
  : result.value?.manualSubscription ?? null);
const currentSubscriptionPeriod = computed(() => result.value?.subscriptionPeriod
  ?? settingsState.value?.subscriptionPeriod
  ?? null);

const saveSettingsMutation = useMutation({
  mutationFn: backend.saveSettings,
  onSuccess: async () => {
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: ["settings"] }),
      queryClient.invalidateQueries({ queryKey: ["dashboard"] })
    ]);
  }
});

const saveResetCreditListCollapsedMutation = useMutation({
  mutationFn: backend.saveOverviewResetCreditListCollapsed,
  onSuccess: async () => {
    await queryClient.invalidateQueries({ queryKey: ["settings"] });
  }
});

const quotaHistorySeedQuery = useQuery<ReportUsageWindow[]>({
  queryKey: ["overview", "quota-window-history", "seed"],
  queryFn: () => backend.getUsageWindowHistory({ limit: QUOTA_HISTORY_SEED_LIMIT })
});

const currentQuotaHistoryRange = computed(() => usageWindowHistoryRange(quotaHistorySeedQuery.data.value ?? []));
const quotaHistoryRequestRange = computed(() => currentQuotaHistoryRange.value);

const quotaHistoryQuery = useQuery<ReportUsageWindow[]>({
  queryKey: computed(() => [
    "overview",
    "quota-window-history",
    "window",
    quotaHistoryRequestRange.value?.fromMs ?? null,
    quotaHistoryRequestRange.value?.toMs ?? null
  ]),
  queryFn: () => {
    const range = quotaHistoryRequestRange.value;
    if (!range) return [];
    return backend.getUsageWindowHistory({
      limit: QUOTA_HISTORY_WINDOW_LIMIT,
      fromMs: range.fromMs,
      toMs: range.toMs
    });
  },
  enabled: computed(() => Boolean(quotaHistoryRequestRange.value))
});

const sevenDayUsageRange = computed(() => currentSevenDayQuotaDateRange(result.value) ?? recentDateRange(7));
const subscriptionUsageRange = computed(() => subscriptionDateRange(currentSubscriptionPeriod.value));

const sevenDayUsageReportQuery = useQuery<UsageReport>({
  queryKey: computed(() => [
    "overview",
    "usage-summary",
    "seven-day",
    result.value?.snapshot?.id ?? null,
    sevenDayUsageRange.value.fromDate,
    sevenDayUsageRange.value.toDate
  ]),
  queryFn: () => backend.getUsageReport({
    fromDate: sevenDayUsageRange.value.fromDate,
    toDate: sevenDayUsageRange.value.toDate,
    topN: 5
  }),
  enabled: computed(() => Boolean(result.value))
});

const subscriptionUsageReportQuery = useQuery<UsageReport>({
  queryKey: computed(() => [
    "overview",
    "usage-summary",
    "subscription",
    result.value?.snapshot?.id ?? null,
    subscriptionUsageRange.value?.fromDate ?? null,
    subscriptionUsageRange.value?.toDate ?? null
  ]),
  queryFn: () => {
    const range = subscriptionUsageRange.value;
    if (!range) {
      return backend.getUsageReport({ fromDate: null, toDate: null, topN: 5 });
    }
    return backend.getUsageReport({
      fromDate: range.fromDate,
      toDate: range.toDate,
      topN: 5
    });
  },
  enabled: computed(() => Boolean(result.value && subscriptionUsageRange.value))
});

const endpointSummaries = computed<EndpointSummary[]>(() => {
  const dashboard = result.value;
  if (!dashboard) return [];
  return [dashboard.usage, dashboard.dailyWorkspace, dashboard.resetCredits].map((endpoint) => {
    const tone = endpointDisplayTone(endpoint);
    return {
      key: endpoint.key,
      ok: tone === "ok",
      tone,
      status: endpointStatusLabel(endpoint),
      purpose: endpoint.purpose || endpoint.endpoint,
      durationLabel: endpointDurationLabel(endpoint),
      parserLabel: endpointParserLabel(endpoint),
      detail: endpointDetail(endpoint)
    };
  });
});
const endpointListToggleLabel = computed(() => endpointListCollapsed.value ? "展开接口列表" : "折叠接口列表");
const endpointStatusSummaryLabel = computed(() => {
  const summaries = endpointSummaries.value;
  const okCount = summaries.filter((endpoint) => endpoint.ok).length;
  return `${okCount}/${summaries.length} 个接口正常`;
});
const isRefreshing = computed(() =>
  dashboardQuery.isFetching.value
  || accountQuery.isFetching.value
  || accountTokenActivityQuery.isFetching.value
  || quotaHistorySeedQuery.isFetching.value
  || quotaHistoryQuery.isFetching.value
);
const fatalError = computed(() => dashboardQuery.error.value ? formatError(dashboardQuery.error.value) : null);
const accountError = computed(() => accountQuery.error.value ? formatError(accountQuery.error.value) : null);
const accountTokenActivityError = computed(() => accountTokenActivityQuery.error.value
  ? formatError(accountTokenActivityQuery.error.value)
  : null);
const accountBusy = computed(() => accountQuery.isFetching.value);
const accountTokenActivityBusy = computed(() => accountTokenActivityQuery.isFetching.value);
const sevenDayUsageReport = computed(() => sevenDayUsageReportQuery.data.value ?? null);
const subscriptionUsageReport = computed(() => subscriptionUsageReportQuery.data.value ?? null);
const sevenDayUsageRangeLabel = computed(() => `${sevenDayUsageRange.value.fromDate} - ${sevenDayUsageRange.value.toDate}`);
const subscriptionUsageRangeLabel = computed(() => {
  const range = subscriptionUsageRange.value;
  return range ? `${range.fromDate} - ${range.toDate}` : null;
});
const usageSummaryError = computed(() => {
  const error = sevenDayUsageReportQuery.error.value ?? subscriptionUsageReportQuery.error.value;
  return error ? formatError(error) : null;
});
const priceSettingsError = computed(() => {
  const error = settingsQuery.error.value ?? saveSettingsMutation.error.value;
  return error ? formatError(error) : null;
});
const priceSettingsBusy = computed(() => settingsQuery.isFetching.value || saveSettingsMutation.isPending.value);
const priceSettingsStatus = computed(() => {
  if (saveSettingsMutation.isPending.value) return "正在保存";
  if (settingsQuery.isFetching.value) return "正在读取";
  if (priceSettingsError.value) return "保存失败";
  return settingsState.value ? "已加载" : "未加载";
});
const quotaHistoryRows = computed(() => quotaHistoryQuery.data.value ?? quotaHistorySeedQuery.data.value ?? []);
const quotaHistoryChartRows = computed(() => usageWindowChartRows(
  quotaHistoryRows.value,
  null
));
const fiveHourQuotaUnavailable = computed(() => isFiveHourQuotaUnavailable(result.value));
const fiveHourUnavailableFromMs = computed(() => fiveHourQuotaUnavailable.value
  ? observedFiveHourUnavailableFromMs(quotaHistoryChartRows.value) ?? result.value?.queriedAt ?? null
  : null);
const quotaHistoryFocusedChartRows = computed(() => quotaHistoryChartRows.value
  ? focusQuotaHistoryChartRows(quotaHistoryChartRows.value, quotaHistoryChartFocus.value)
  : null);
const quotaHistoryRangePresets = computed(() => [
  {
    value: "current-window" as const,
    label: "当前 5h 窗口",
    disabled: fiveHourQuotaUnavailable.value,
    title: fiveHourQuotaUnavailable.value ? "5 小时限制当前未启用" : "回到当前 5 小时额度窗口"
  },
  {
    value: "current-seven-day" as const,
    label: "当前 7d 窗口",
    disabled: false,
    title: "回到当前 7 天额度窗口"
  },
  {
    value: "today" as const,
    label: "今天",
    disabled: false,
    title: "缩放到今天"
  }
]);
const quotaHistoryOption = computed(() => quotaHistoryFocusedChartRows.value
  ? quotaWindowCombinedChartOption(quotaHistoryFocusedChartRows.value, quotaHistoryChartDisplay.value)
  : null);
const quotaHistoryChartDisplay = computed<QuotaWindowChartDisplayOptions>(() => ({
  showPrimaryPoints: showPrimaryQuotaPoints.value,
  showSecondaryPoints: showSecondaryQuotaPoints.value,
  valueMode: quotaHistoryValueMode.value,
  fiveHourUnavailableFromMs: fiveHourUnavailableFromMs.value
}));
const quotaHistoryChartKey = computed(() => {
  const rows = quotaHistoryFocusedChartRows.value;
  if (!rows) return `quota-history-empty:${quotaHistoryChartResetRevision.value}`;
  return [
    "quota-history",
    rows.domain.min,
    rows.domain.max,
    rows.domain.startValue,
    rows.domain.endValue,
    quotaHistoryChartFocus.value,
    quotaHistoryValueMode.value,
    showPrimaryQuotaPoints.value,
    showSecondaryQuotaPoints.value,
    fiveHourUnavailableFromMs.value,
    quotaHistoryChartResetRevision.value
  ].join(":");
});
const quotaHistoryChartAriaLabel = computed(() =>
  `${fiveHourQuotaUnavailable.value ? "当前仅显示 7 天额度窗口" : "默认聚焦当前 5h、可拖拽查看完整 7d"}的${quotaHistoryValueMode.value === "remaining" ? "剩余百分比" : "已用百分比"}折线图`
);
const quotaWindowRange = computed(() => {
  const rows = quotaHistoryChartRows.value;
  return rows ? `${formatDateTime(rows.domain.min)} - ${formatDateTime(rows.domain.max)}` : "";
});
const quotaHistoryError = computed(() => {
  const error = quotaHistorySeedQuery.error.value ?? quotaHistoryQuery.error.value;
  return error ? `额度窗口历史读取失败：${formatError(error)}` : null;
});
const refreshDescription = computed(() => {
  const dashboard = result.value;
  if (dashboard) {
    return `${formatDateTime(dashboard.queriedAt)} · ${dashboard.success ? "请求成功" : "部分失败"}`;
  }
  if (dashboardQuery.isFetching.value) return "正在读取 Codex 用量接口";
  if (fatalError.value) return fatalError.value;
  return "等待首次刷新";
});

watchEffect(() => {
  if (dashboardQuery.isFetching.value) {
    appStore.setStatus("正在刷新", "info");
    return;
  }
  if (fatalError.value) {
    appStore.setStatus("刷新失败", "error");
    return;
  }
  if (result.value) {
    appStore.setStatus(result.value.success ? "已刷新" : "部分失败", result.value.success ? "success" : "warning");
  }
});

watch(fiveHourQuotaUnavailable, (unavailable) => {
  if (unavailable && quotaHistoryChartPreset.value === "current-window") {
    quotaHistoryUsingUnavailableFallback.value = true;
    applyQuotaHistoryChartFocus("current-seven-day", false);
    return;
  }
  if (!unavailable && quotaHistoryUsingUnavailableFallback.value) {
    quotaHistoryUsingUnavailableFallback.value = false;
    applyQuotaHistoryChartFocus(preferredQuotaHistoryChartFocus.value, false);
  }
}, { immediate: true });

async function refreshDashboard(): Promise<void> {
  await Promise.all([
    dashboardQuery.refetch(),
    accountQuery.refetch(),
    accountTokenActivityQuery.refetch()
  ]);
  await quotaHistorySeedQuery.refetch();
  await quotaHistoryQuery.refetch();
  await sevenDayUsageReportQuery.refetch();
  if (subscriptionUsageRange.value) await subscriptionUsageReportQuery.refetch();
}

function savePriceSettings(settings: AppSettings): void {
  saveSettingsMutation.mutate(settings);
}

function setResetCreditListCollapsed(collapsed: boolean): void {
  saveResetCreditListCollapsedMutation.mutate(collapsed);
}

function fitQuotaChartToCurrentWindow(): void {
  if (fiveHourQuotaUnavailable.value) {
    fitQuotaChartToCurrentSevenDayWindow();
    return;
  }
  applyQuotaHistoryChartFocus("current-window");
}

function fitQuotaChartToToday(): void {
  applyQuotaHistoryChartFocus("today");
}

function fitQuotaChartToCurrentSevenDayWindow(): void {
  applyQuotaHistoryChartFocus("current-seven-day");
}

function applyQuotaHistoryChartFocus(focus: QuotaHistoryChartFocus, persist = true): void {
  quotaHistoryChartFocus.value = focus;
  quotaHistoryChartPreset.value = focus;
  if (persist) {
    preferredQuotaHistoryChartFocus.value = focus;
    quotaHistoryUsingUnavailableFallback.value = false;
  }
  quotaHistoryChartResetRevision.value += 1;
}

function handleQuotaHistoryDataZoom(range: DataZoomRange): void {
  if (!Number.isFinite(range.startValue) || !Number.isFinite(range.endValue)) return;
  quotaHistoryChartPreset.value = null;
}

function selectQuotaHistoryRangePreset(preset: QuotaHistoryRangePreset): void {
  if (preset === "current-window") {
    fitQuotaChartToCurrentWindow();
    return;
  }
  if (preset === "current-seven-day") {
    fitQuotaChartToCurrentSevenDayWindow();
    return;
  }
  fitQuotaChartToToday();
}

function usageWindowHistoryRange(rows: ReportUsageWindow[]): UsageWindowHistoryRange | null {
  const domain = usageWindowDomain(rows);
  if (!domain) return null;

  return {
    fromMs: domain.min,
    toMs: domain.max
  };
}

function usageWindowDomain(rows: ReportUsageWindow[]): TimeDomain | null {
  const primaryRows = filterUsageWindowHistory(rows, "primary", 18_000);
  const secondaryRows = filterUsageWindowHistory(rows, "secondary", 604_800);

  return quotaWindowCombinedChartDomain(primaryRows, secondaryRows);
}

function usageWindowChartRows(
  rows: ReportUsageWindow[],
  selectedRange: UsageWindowHistoryRange | null
): QuotaWindowCombinedChartRows | null {
  const primaryRows = filterUsageWindowHistory(rows, "primary", 18_000);
  const secondaryRows = filterUsageWindowHistory(rows, "secondary", 604_800);

  if (!primaryRows.length && !secondaryRows.length) return null;

  const selectedDomain: TimeDomain | undefined = selectedRange
    ? {
        min: selectedRange.fromMs,
        max: selectedRange.toMs,
        startValue: selectedRange.fromMs,
        endValue: selectedRange.toMs
      }
    : undefined;
  const chartRows = quotaWindowCombinedChartRows(primaryRows, secondaryRows, selectedDomain);
  if (!chartRows.primaryRows.length && !chartRows.secondaryRows.length) return null;

  return chartRows;
}

function recentDateRange(days: number): UsageReportDateRange {
  const today = localDateStart(new Date());
  const from = new Date(today);
  from.setDate(today.getDate() - Math.max(1, days) + 1);

  return {
    fromDate: formatLocalDate(from),
    toDate: formatLocalDate(today)
  };
}

function currentSevenDayQuotaDateRange(dashboard: DashboardResult | null): UsageReportDateRange | null {
  const parsed = dashboard?.usage.parsedResponse;
  if (!parsed || parsed.kind !== "wham_usage") return null;

  const weeklyWindow = parsed.windows.find((window) =>
    window.windowKey === "secondary" || window.limitWindowSeconds === 604_800
  );
  if (!weeklyWindow?.resetAtMs || !weeklyWindow.limitWindowSeconds) return null;

  const from = new Date(weeklyWindow.resetAtMs - weeklyWindow.limitWindowSeconds * 1000);
  const to = new Date(weeklyWindow.resetAtMs - 1);
  if (!Number.isFinite(from.getTime()) || !Number.isFinite(to.getTime()) || from.getTime() > to.getTime()) {
    return null;
  }

  return {
    fromDate: formatLocalDate(localDateStart(from)),
    toDate: formatLocalDate(localDateStart(to))
  };
}

function subscriptionDateRange(period: SubscriptionPeriod | null): UsageReportDateRange | null {
  if (!period) return null;
  const from = new Date(period.effectivePeriodStartAtMs);
  const to = new Date(period.effectivePeriodEndAtMs - 1);
  if (!Number.isFinite(from.getTime()) || !Number.isFinite(to.getTime()) || from.getTime() > to.getTime()) {
    return null;
  }
  return {
    fromDate: formatLocalDate(from),
    toDate: formatLocalDate(to)
  };
}

function parseLocalDate(value: string): Date | null {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value);
  if (!match) return null;
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  const date = new Date(year, month - 1, day);
  if (date.getFullYear() !== year || date.getMonth() !== month - 1 || date.getDate() !== day) return null;
  return date;
}

function localDateStart(value: Date): Date {
  return new Date(value.getFullYear(), value.getMonth(), value.getDate());
}

function formatLocalDate(value: Date): string {
  const year = value.getFullYear();
  const month = String(value.getMonth() + 1).padStart(2, "0");
  const day = String(value.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

function focusQuotaHistoryChartRows(
  rows: QuotaWindowCombinedChartRows,
  focus: QuotaHistoryChartFocus
): QuotaWindowCombinedChartRows {
  if (focus === "current-window") return rows;

  if (focus === "current-seven-day") {
    const sevenDayRange = currentSevenDayDomainRange(rows);
    if (!sevenDayRange) return rows;

    return {
      ...rows,
      domain: {
        ...rows.domain,
        startValue: sevenDayRange.fromMs,
        endValue: sevenDayRange.toMs
      }
    };
  }

  const todayRange = todayDomainRange(rows.domain);
  if (!todayRange) return rows;

  return {
    ...rows,
    domain: {
      ...rows.domain,
      startValue: todayRange.fromMs,
      endValue: todayRange.toMs
    }
  };
}

function currentSevenDayDomainRange(rows: QuotaWindowCombinedChartRows): UsageWindowHistoryRange | null {
  const latest = rows.secondaryRows.reduce<UsageWindowChartRow | null>((current, row) => {
    if (!current || row.sourceCollectedAtMs > current.sourceCollectedAtMs) return row;
    return current;
  }, null);
  if (!latest) return null;

  const windowMs = latest.limitWindowSeconds && latest.limitWindowSeconds > 0
    ? latest.limitWindowSeconds * 1000
    : SEVEN_DAY_WINDOW_MS;
  const resetAtMs = latest.resetAtMs && latest.resetAtMs > latest.sourceCollectedAtMs
    ? latest.resetAtMs
    : latest.sourceCollectedAtMs + windowMs;
  const fromMs = Math.max(rows.domain.min, resetAtMs - windowMs);
  const toMs = Math.min(rows.domain.max, resetAtMs);

  if (!Number.isFinite(fromMs) || !Number.isFinite(toMs) || fromMs >= toMs) return null;
  return { fromMs, toMs };
}

function todayDomainRange(domain: TimeDomain): UsageWindowHistoryRange | null {
  const now = new Date();
  const todayStart = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const tomorrowStart = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1).getTime();
  const fromMs = Math.max(domain.min, todayStart);
  const toMs = Math.min(domain.max, tomorrowStart);

  if (!Number.isFinite(fromMs) || !Number.isFinite(toMs) || fromMs >= toMs) return null;
  return { fromMs, toMs };
}

function filterUsageWindowHistory(
  rows: ReportUsageWindow[],
  windowKey: string,
  limitWindowSeconds: number
): UsageWindowChartRow[] {
  return rows
    .filter((row) => row.limitWindowSeconds === null
      ? row.windowKey === windowKey
      : row.limitWindowSeconds === limitWindowSeconds)
    .sort((left, right) => left.sourceCollectedAtMs - right.sourceCollectedAtMs || left.sourceSnapshotId.localeCompare(right.sourceSnapshotId));
}

function isFiveHourQuotaUnavailable(dashboard: DashboardResult | null): boolean {
  const parsed = dashboard?.usage.parsedResponse;
  if (!parsed || parsed.kind !== "wham_usage") return false;
  if (parsed.access.planType?.trim().toLowerCase() === "free") return false;

  const hasFiveHourWindow = parsed.windows.some((window) =>
    window.limitWindowSeconds === 18_000
    || (window.limitWindowSeconds === null && window.windowKey === "primary")
  );
  const hasSevenDayWindow = parsed.windows.some((window) =>
    window.limitWindowSeconds === 604_800
    || (window.limitWindowSeconds === null && window.windowKey === "secondary")
  );
  return hasSevenDayWindow && !hasFiveHourWindow;
}

function observedFiveHourUnavailableFromMs(rows: QuotaWindowCombinedChartRows | null): number | null {
  if (!rows?.secondaryRows.length) return null;

  const primarySnapshots = new Set(rows.primaryRows.map((row) => row.sourceSnapshotId));
  let unavailableFromMs: number | null = null;

  for (let index = rows.secondaryRows.length - 1; index >= 0; index -= 1) {
    const row = rows.secondaryRows[index];
    if (!row || primarySnapshots.has(row.sourceSnapshotId)) break;
    unavailableFromMs = row.sourceCollectedAtMs;
  }

  return unavailableFromMs;
}

function endpointParserLabel(endpoint: DashboardResult["usage"]): string {
  const warnings = endpoint.parserWarnings.length ? ` · ${endpoint.parserWarnings.length} warnings` : "";
  return `${endpoint.parserName}@${endpoint.parserVersion}${warnings}`;
}

function formatDataSourceProvider(
  provider: DataSourceRuntimeResolution["provider"]
): string {
  switch (provider) {
    case "app_server":
      return "Codex App Server";
    case "backend_api":
      return "Backend API";
    case "local_codex_data":
      return "本地 Codex 数据";
    case null:
      return "未知";
  }
}

function endpointStatusLabel(endpoint: DashboardResult["usage"]): string {
  const access = endpointUsageAccess(endpoint);
  if (access?.allowed === false || access?.limitReached === true) return "额度用尽";
  if (access?.planType?.trim().toLowerCase() === "free") return "免费额度";
  if (endpoint.source === "cache") return "缓存";
  if (endpoint.source === "empty") return endpoint.ok ? "OK" : "未请求";
  return endpoint.ok ? String(endpoint.status ?? "OK") : String(endpoint.status ?? "ERR");
}

function endpointDurationLabel(endpoint: DashboardResult["usage"]): string {
  if (endpoint.source === "cache") return "缓存";
  if (endpoint.source === "empty") return "-";
  return `${endpoint.durationMs} ms`;
}

function endpointDetail(endpoint: DashboardResult["usage"]): string {
  const access = endpointUsageAccess(endpoint);
  const accessDetail = access?.allowed === false || access?.limitReached === true
    ? " · 当前额度已用尽"
    : access?.planType?.trim().toLowerCase() === "free"
      ? " · 当前套餐为 Free"
      : "";
  if (!endpoint.ok) return endpoint.error ?? "请求失败";
  if (endpoint.source === "cache") {
    const cachedAt = endpoint.cachedAtMs ? formatDateTime(endpoint.cachedAtMs) : "未知时间";
    return `缓存于 ${cachedAt} · ${endpoint.method} ${endpoint.endpoint}${accessDetail}`;
  }
  return `${endpoint.method} ${endpoint.endpoint}${accessDetail}`;
}

function endpointUsageAccess(endpoint: DashboardResult["usage"]): ParsedUsageAccess | null {
  const parsed = endpoint.parsedResponse;
  return parsed?.kind === "wham_usage" ? parsed.access : null;
}

function endpointDisplayTone(endpoint: DashboardResult["usage"]): EndpointTone {
  if (!endpoint.ok) return "error";
  const access = endpointUsageAccess(endpoint);
  if (access?.allowed === false || access?.limitReached === true) return "error";
  if (access?.planType?.trim().toLowerCase() === "free") return "warning";
  return "ok";
}

function endpointToneDotClass(tone: EndpointTone): string {
  if (tone === "error") return "bg-red-500";
  if (tone === "warning") return "bg-amber-500";
  return "bg-emerald-500";
}

function endpointToneBadgeClass(tone: EndpointTone): string {
  if (tone === "error") return "bg-red-100 text-red-700";
  if (tone === "warning") return "bg-amber-100 text-amber-700";
  return "bg-emerald-100 text-emerald-700";
}

function endpointTooltipLabel(endpoint: EndpointSummary): string {
  return `${endpoint.key}: ${endpoint.status}, ${endpoint.durationLabel}, ${endpoint.parserLabel}`;
}
</script>
