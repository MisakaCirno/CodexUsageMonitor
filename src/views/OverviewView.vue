<template>
  <div class="grid gap-4">
    <section class="flex flex-col gap-3 rounded-lg border border-[var(--color-border)] bg-white p-4 shadow-sm sm:flex-row sm:items-center sm:justify-between">
      <div class="min-w-0">
        <strong class="block text-sm font-semibold text-slate-950">实时用量</strong>
        <p class="mt-1 truncate text-sm text-slate-500">{{ refreshDescription }}</p>
      </div>
      <button
        type="button"
        class="inline-flex h-9 shrink-0 items-center justify-center gap-2 rounded-lg bg-slate-950 px-3 text-sm font-medium text-white shadow-sm transition hover:bg-slate-800 disabled:cursor-not-allowed disabled:opacity-60"
        :disabled="isRefreshing"
        @click="refreshDashboard"
      >
        <RefreshCw class="size-4" :class="{ 'animate-spin': isRefreshing }" aria-hidden="true" />
        <span>刷新</span>
      </button>
    </section>

    <overview-panel :result="result" :fatal-error="fatalError" />

    <section class="rounded-lg border border-[var(--color-border)] bg-white p-4 shadow-sm">
      <header class="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
        <div class="min-w-0">
          <h2 class="text-base font-semibold text-slate-950">额度变化</h2>
          <p class="mt-1 text-sm text-slate-500">5h / 7d used_percent 共享时间轴</p>
        </div>
        <div class="flex min-w-0 items-center gap-2">
          <n-tag size="small" round :bordered="false">wham_usage</n-tag>
          <span class="truncate text-xs text-slate-500">{{ quotaWindowRange }}</span>
        </div>
      </header>

      <n-alert
        v-if="quotaHistoryError"
        class="mt-4"
        type="warning"
        title="额度窗口历史读取失败"
        :show-icon="false"
      >
        {{ quotaHistoryError }}
      </n-alert>
      <div
        v-else-if="!quotaHistoryOption"
        class="mt-4 rounded-lg border border-dashed border-slate-300 bg-slate-50/70 px-4 py-10 text-center text-sm text-slate-500"
      >
        还没有缓存 wham_usage 额度窗口历史。开启自动定时采集后，这里会形成 5h / 7d 曲线。
      </div>
      <e-chart-view
        v-else
        class="mt-4"
        :option="quotaHistoryOption"
        chart-label="当前 7d 额度窗口内的 5h 与 7d used_percent 共享时间轴图"
      />
    </section>
  </div>
</template>

<script setup lang="ts">
import { computed, watchEffect } from "vue";
import { useQuery } from "@tanstack/vue-query";
import { RefreshCw } from "lucide-vue-next";
import { NAlert, NTag } from "naive-ui";
import * as backend from "../backend";
import {
  quotaWindowCombinedChartOption,
  quotaWindowCombinedChartRows,
  type QuotaWindowCombinedChartRows,
  type UsageWindowChartRow
} from "../charts";
import EChartView from "../vue/EChartView.vue";
import OverviewPanel from "../vue/OverviewPanel.vue";
import { formatDateTime, formatError } from "../formatters";
import { useAppStore } from "../stores/app";
import type { DashboardResult, ReportUsageWindow } from "../types";

const appStore = useAppStore();

const dashboardQuery = useQuery<DashboardResult>({
  queryKey: ["dashboard"],
  queryFn: backend.refreshDashboard
});

const quotaHistoryQuery = useQuery<ReportUsageWindow[]>({
  queryKey: ["overview", "quota-window-history"],
  queryFn: () => backend.getUsageWindowHistory({ limit: 50_000 })
});

const result = computed(() => dashboardQuery.data.value ?? null);
const isRefreshing = computed(() => dashboardQuery.isFetching.value);
const fatalError = computed(() => dashboardQuery.error.value ? formatError(dashboardQuery.error.value) : null);
const quotaHistoryChartRows = computed(() => usageWindowChartRows(quotaHistoryQuery.data.value ?? []));
const quotaHistoryOption = computed(() => quotaHistoryChartRows.value
  ? quotaWindowCombinedChartOption(quotaHistoryChartRows.value)
  : null);
const quotaWindowRange = computed(() => {
  const rows = quotaHistoryChartRows.value;
  return rows ? `${formatDateTime(rows.domain.min)} - ${formatDateTime(rows.domain.max)}` : "";
});
const quotaHistoryError = computed(() => quotaHistoryQuery.error.value
  ? `额度窗口历史读取失败：${formatError(quotaHistoryQuery.error.value)}`
  : null);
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

function refreshDashboard(): void {
  void dashboardQuery.refetch();
  void quotaHistoryQuery.refetch();
}

function usageWindowChartRows(rows: ReportUsageWindow[]): QuotaWindowCombinedChartRows | null {
  const primaryRows = filterUsageWindowHistory(rows, "primary", 18_000);
  const secondaryRows = filterUsageWindowHistory(rows, "secondary", 604_800);

  if (!primaryRows.length && !secondaryRows.length) return null;

  const chartRows = quotaWindowCombinedChartRows(primaryRows, secondaryRows);
  if (!chartRows.primaryRows.length && !chartRows.secondaryRows.length) return null;

  return chartRows;
}

function filterUsageWindowHistory(
  rows: ReportUsageWindow[],
  windowKey: string,
  limitWindowSeconds: number
): UsageWindowChartRow[] {
  return rows
    .filter((row) => row.windowKey === windowKey || row.limitWindowSeconds === limitWindowSeconds)
    .sort((left, right) => left.sourceCollectedAtMs - right.sourceCollectedAtMs || left.sourceSnapshotId.localeCompare(right.sourceSnapshotId));
}
</script>
