<template>
  <n-space vertical :size="16">
    <n-card :bordered="false" class="history-toolbar">
      <n-space justify="space-between" align="center">
        <div>
          <strong>本地 SQLite 历史</strong>
          <p>{{ toolbarDescription }}</p>
        </div>
        <n-space>
          <n-button secondary :loading="historyBusy" @click="refreshHistory">
            <template #icon><n-icon :component="RefreshCw" /></template>
            刷新
          </n-button>
          <n-button secondary :loading="backfillMutation.isPending.value" @click="runBackfill">
            <template #icon><n-icon :component="CalendarClock" /></template>
            回填
          </n-button>
          <n-button secondary :loading="reprojectAllMutation.isPending.value" @click="reprojectRecent">
            <template #icon><n-icon :component="Repeat2" /></template>
            批量重解析
          </n-button>
        </n-space>
      </n-space>
    </n-card>

    <n-alert v-if="pageError" type="error" :show-icon="false">
      <template #header>历史读取失败</template>
      {{ pageError }}
    </n-alert>

    <n-grid cols="1 xl:12" responsive="screen" :x-gap="16" :y-gap="16">
      <n-grid-item span="1 xl:4">
        <n-space vertical :size="16">
          <n-card title="同步状态" :bordered="false" class="surface-card">
            <n-empty v-if="!syncStatus" description="同步状态未加载。" />
            <template v-else>
              <div class="metric-grid">
                <metric-cell label="daily rows" :value="formatNumber(syncStatus.rowCount)" :detail="`${formatNumber(syncStatus.observedDayCount)} observed days`" />
                <metric-cell label="date range" :value="formatDateRange(syncStatus.firstUsageDate, syncStatus.latestUsageDate)" :detail="`${formatDays(syncStatus.calendarSpanDays)} span`" />
                <metric-cell label="gaps" :value="formatNumber(syncStatus.calendarGapCount)" detail="calendar gaps" />
                <metric-cell label="refresh" :value="`${formatNumber(syncStatus.incrementalRefreshDays)}d`" detail="normal overlap" />
              </div>
              <n-descriptions :column="1" size="small" class="detail-list">
                <n-descriptions-item label="database_path">{{ syncStatus.databasePath }}</n-descriptions-item>
                <n-descriptions-item label="latest_completed_usage_date">{{ syncStatus.latestCompletedUsageDate }}</n-descriptions-item>
                <n-descriptions-item label="next_backfill">{{ nextBackfillLabel }}</n-descriptions-item>
              </n-descriptions>
            </template>
          </n-card>

          <n-card title="快照" :bordered="false" class="surface-card">
            <template #header-extra>
              <n-tag size="small" round :bordered="false">{{ snapshots.length }}</n-tag>
            </template>
            <n-data-table
              size="small"
              :columns="snapshotColumns"
              :data="snapshots"
              :loading="historyBusy"
              :row-key="snapshotRowKey"
              :row-props="snapshotRowProps"
              :max-height="420"
              virtual-scroll
            />
          </n-card>

          <n-card title="采集日志" :bordered="false" class="surface-card">
            <n-data-table
              size="small"
              :columns="runColumns"
              :data="collectionRuns"
              :loading="historyBusy"
              :row-key="runRowKey"
              :max-height="260"
              virtual-scroll
            />
          </n-card>
        </n-space>
      </n-grid-item>

      <n-grid-item span="1 xl:8">
        <n-card :bordered="false" class="surface-card detail-card">
          <template #header>
            <n-space align="center">
              <span>快照详情</span>
              <n-tag v-if="selectedSnapshotId" size="small" round :bordered="false">{{ selectedSnapshotId }}</n-tag>
            </n-space>
          </template>
          <template #header-extra>
            <n-button
              size="small"
              secondary
              :disabled="!selectedSnapshotId"
              :loading="reprojectCurrentMutation.isPending.value"
              @click="reprojectCurrent"
            >
              <template #icon><n-icon :component="RefreshCcw" /></template>
              重解析当前
            </n-button>
          </template>

          <n-empty v-if="!selectedSnapshotId" description="还没有缓存快照。刷新一次概览后，这里会显示历史详情。" />
          <n-spin v-else :show="detailQuery.isFetching.value">
            <n-alert v-if="detailError" type="error" :show-icon="false">{{ detailError }}</n-alert>
            <snapshot-detail-panel v-else-if="snapshotDetail" :detail="snapshotDetail" />
            <n-empty v-else description="没有找到这个 snapshot。" />
          </n-spin>
        </n-card>
      </n-grid-item>
    </n-grid>
  </n-space>
</template>

<script setup lang="ts">
import { computed, defineComponent, h, ref, watch, watchEffect } from "vue";
import { useMutation, useQuery, useQueryClient } from "@tanstack/vue-query";
import {
  CalendarClock,
  CheckCircle2,
  RefreshCcw,
  RefreshCw,
  Repeat2,
  XCircle
} from "lucide-vue-next";
import {
  NAlert,
  NButton,
  NCard,
  NCollapse,
  NCollapseItem,
  NDataTable,
  NDescriptions,
  NDescriptionsItem,
  NEmpty,
  NGrid,
  NGridItem,
  NIcon,
  NSpace,
  NSpin,
  NTable,
  NTag,
  useMessage,
  type DataTableColumns
} from "naive-ui";
import * as backend from "../backend";
import {
  formatDateTime,
  formatDays,
  formatDecimal,
  formatDurationMs,
  formatDurationSeconds,
  formatError,
  formatFullDateTime,
  formatNullablePercent,
  formatNumber,
  formatRawJson,
  formatRawSize,
  formatWindowSeconds
} from "../formatters";
import { useAppStore } from "../stores/app";
import type {
  CollectionRunRecord,
  DailyClientRowRecord,
  DailyModelRowRecord,
  DailyUsageRowRecord,
  DerivedMetricSnapshotRecord,
  EndpointSampleRecord,
  HistoryDateRange,
  HistorySyncStatus,
  ParserWarningRecord,
  ReprojectBatchResult,
  ReprojectSnapshotResult,
  SnapshotDetail,
  SnapshotSummary,
  UsageWindowRecord
} from "../types";

const appStore = useAppStore();
const message = useMessage();
const queryClient = useQueryClient();
const selectedSnapshotId = ref<string | null>(null);

const snapshotsQuery = useQuery({
  queryKey: ["history", "snapshots"],
  queryFn: () => backend.listSnapshots(50)
});

const collectionRunsQuery = useQuery({
  queryKey: ["history", "collection-runs"],
  queryFn: () => backend.listCollectionRuns(50)
});

const syncStatusQuery = useQuery({
  queryKey: ["history", "sync-status"],
  queryFn: backend.getHistorySyncStatus
});

const detailQuery = useQuery({
  queryKey: computed(() => ["history", "snapshot-detail", selectedSnapshotId.value]),
  queryFn: () => backend.getSnapshotDetail(selectedSnapshotId.value ?? ""),
  enabled: computed(() => Boolean(selectedSnapshotId.value))
});

const backfillMutation = useMutation({
  mutationFn: () => backend.runHistoryBackfill(4),
  onSuccess: async (result) => {
    message[result.success ? "success" : "warning"](
      result.success
        ? `回填完成：${result.requestedWindowCount} windows`
        : `回填部分失败：${result.error ?? "unknown error"}`
    );
    selectedSnapshotId.value = result.latestSnapshotId ?? selectedSnapshotId.value;
    await refreshHistoryData();
  },
  onError: (error) => {
    message.error(`历史回填失败：${formatError(error)}`);
  }
});

const reprojectCurrentMutation = useMutation({
  mutationFn: () => backend.reprojectSnapshot(selectedSnapshotId.value ?? ""),
  onSuccess: async (result) => {
    if (!result) {
      message.warning("当前 snapshot 不存在。");
      return;
    }
    message.success(`已重解析 ${result.snapshotId}`);
    selectedSnapshotId.value = result.snapshotId;
    await refreshHistoryData();
  },
  onError: (error) => {
    message.error(`重解析失败：${formatError(error)}`);
  }
});

const reprojectAllMutation = useMutation({
  mutationFn: () => backend.reprojectAllSnapshots(500),
  onSuccess: async (result) => {
    message.success(`已重解析 ${result.reprojectedSnapshotCount}/${result.foundSnapshotCount} snapshots`);
    await refreshHistoryData();
  },
  onError: (error) => {
    message.error(`批量重解析失败：${formatError(error)}`);
  }
});

const snapshots = computed(() => snapshotsQuery.data.value ?? []);
const collectionRuns = computed(() => collectionRunsQuery.data.value ?? []);
const syncStatus = computed(() => syncStatusQuery.data.value ?? null);
const snapshotDetail = computed(() => detailQuery.data.value ?? null);
const detailError = computed(() => detailQuery.error.value ? formatError(detailQuery.error.value) : null);
const pageError = computed(() => {
  const error = snapshotsQuery.error.value ?? collectionRunsQuery.error.value ?? syncStatusQuery.error.value;
  return error ? formatError(error) : null;
});
const historyBusy = computed(() =>
  snapshotsQuery.isFetching.value
  || collectionRunsQuery.isFetching.value
  || syncStatusQuery.isFetching.value
);
const toolbarDescription = computed(() => {
  if (historyBusy.value) return "正在读取 snapshots、collection runs 和 daily usage 同步状态";
  if (pageError.value) return pageError.value;
  return `${snapshots.value.length} snapshots · ${collectionRuns.value.length} collection runs`;
});
const nextBackfillLabel = computed(() => formatRange(syncStatus.value?.nextBackfillRange ?? null));

const snapshotColumns: DataTableColumns<SnapshotSummary> = [
  {
    title: "collected",
    key: "collectedAtMs",
    minWidth: 150,
    render(row) {
      return h("div", { class: "table-primary" }, [
        h("strong", formatDateTime(row.collectedAtMs)),
        h("span", row.overallStatus)
      ]);
    }
  },
  {
    title: "samples",
    key: "endpointSampleCount",
    width: 84,
    align: "right",
    render(row) {
      return formatNumber(row.endpointSampleCount);
    }
  },
  {
    title: "auth",
    key: "credentialStatus",
    width: 92,
    render(row) {
      return h(NTag, { size: "small", type: row.credentialStatus === "valid" ? "success" : "warning" }, () => row.credentialStatus);
    }
  }
];

const runColumns: DataTableColumns<CollectionRunRecord> = [
  {
    title: "started",
    key: "startedAtMs",
    minWidth: 150,
    render(row) {
      return h("div", { class: "table-primary" }, [
        h("strong", formatDateTime(row.startedAtMs)),
        h("span", row.trigger)
      ]);
    }
  },
  {
    title: "result",
    key: "success",
    width: 96,
    render(row) {
      const icon = row.success === false ? XCircle : CheckCircle2;
      const type = row.success === false ? "error" : row.success === true ? "success" : "default";
      return h(NTag, { size: "small", type }, {
        icon: () => h(NIcon, null, { default: () => h(icon) }),
        default: () => row.success === null ? "running" : row.success ? "ok" : "fail"
      });
    }
  },
  {
    title: "duration",
    key: "finishedAtMs",
    width: 94,
    render(row) {
      return formatDurationMs(row.startedAtMs, row.finishedAtMs);
    }
  }
];

watch(
  snapshots,
  (rows) => {
    if (!rows.length) {
      selectedSnapshotId.value = null;
      return;
    }
    if (!selectedSnapshotId.value || !rows.some((row) => row.id === selectedSnapshotId.value)) {
      selectedSnapshotId.value = rows[0].id;
    }
  },
  { immediate: true }
);

watchEffect(() => {
  if (pageError.value || detailError.value) {
    appStore.setStatus("历史异常", "error");
    return;
  }
  if (historyBusy.value || detailQuery.isFetching.value || backfillMutation.isPending.value || reprojectCurrentMutation.isPending.value || reprojectAllMutation.isPending.value) {
    appStore.setStatus("正在读取历史", "info");
    return;
  }
  appStore.setStatus(snapshots.value.length ? "历史已就绪" : "无历史快照", snapshots.value.length ? "success" : "warning");
});

function snapshotRowKey(row: SnapshotSummary): string {
  return row.id;
}

function runRowKey(row: CollectionRunRecord): string {
  return row.id;
}

function snapshotRowProps(row: SnapshotSummary) {
  return {
    class: row.id === selectedSnapshotId.value ? "selected-row" : "",
    onClick: () => {
      selectedSnapshotId.value = row.id;
    }
  };
}

async function refreshHistoryData(): Promise<void> {
  await Promise.all([
    queryClient.invalidateQueries({ queryKey: ["history"] }),
    queryClient.invalidateQueries({ queryKey: ["dashboard"] }),
    queryClient.invalidateQueries({ queryKey: ["report"] })
  ]);
}

function refreshHistory(): void {
  void refreshHistoryData();
}

function runBackfill(): void {
  backfillMutation.mutate();
}

function reprojectCurrent(): void {
  if (!selectedSnapshotId.value) return;
  reprojectCurrentMutation.mutate();
}

function reprojectRecent(): void {
  reprojectAllMutation.mutate();
}

function formatDateRange(firstDate: string | null, lastDate: string | null): string {
  if (!firstDate && !lastDate) return "-";
  if (firstDate === lastDate) return firstDate ?? "-";
  return `${firstDate ?? "-"} - ${lastDate ?? "-"}`;
}

function formatRange(range: HistoryDateRange | null): string {
  if (!range) return "-";
  return `${range.startDate} - ${range.endDate} · ${formatNumber(range.dayCount)}d`;
}

const MetricCell = defineComponent({
  props: {
    label: { type: String, required: true },
    value: { type: String, required: true },
    detail: { type: String, required: true }
  },
  setup(props) {
    return () => h("article", { class: "metric-cell" }, [
      h("span", props.label),
      h("strong", props.value),
      h("em", props.detail)
    ]);
  }
});

const SnapshotDetailPanel = defineComponent({
  props: {
    detail: {
      type: Object as () => SnapshotDetail,
      required: true
    }
  },
  setup(props) {
    return () => {
      const detail = props.detail;
      return h("div", { class: "snapshot-detail-panel" }, [
        h(NDescriptions, { column: 2, size: "small", class: "detail-list" }, () => [
          description("collected_at", formatFullDateTime(detail.snapshot.collectedAtMs)),
          description("account_id", detail.snapshot.accountId ?? "-"),
          description("credential_status", detail.snapshot.credentialStatus),
          description("overall_status", detail.snapshot.overallStatus),
          description("endpoint_samples", formatNumber(detail.snapshot.endpointSampleCount)),
          description("snapshot_id", detail.snapshot.id)
        ]),
        h("div", { class: "metric-grid" }, [
          metric("usage_windows", formatNumber(detail.usageWindows.length), "quota rows"),
          metric("daily_usage_rows", formatNumber(detail.dailyUsageRows.length), lastUsageDate(detail.dailyUsageRows)),
          metric("daily_client_rows", formatNumber(detail.dailyClientRows.length), "client rows"),
          metric("daily_model_rows", formatNumber(detail.dailyModelRows.length), "model rows"),
          metric("parser_warnings", formatNumber(detail.parserWarnings.length), "warnings"),
          metric("derived_metrics", formatNumber(detail.derivedMetricSnapshots.length), "metric snapshots")
        ]),
        h(NCollapse, { defaultExpandedNames: ["usage_windows", "endpoint_samples"] }, () => [
          collapseItem("usage_windows", `${detail.usageWindows.length} rows`, usageWindowTable(detail.usageWindows)),
          collapseItem("daily_usage_rows", `${detail.dailyUsageRows.length} rows`, dailyUsageTable(detail.dailyUsageRows)),
          collapseItem("top_clients", `${detail.dailyClientRows.length} rows`, clientTable(detail.dailyClientRows)),
          collapseItem("top_models", `${detail.dailyModelRows.length} rows`, modelTable(detail.dailyModelRows)),
          collapseItem("parser_warnings", `${detail.parserWarnings.length} warnings`, parserWarnings(detail.parserWarnings)),
          collapseItem("derived_metrics", `${detail.derivedMetricSnapshots.length} metrics`, derivedMetrics(detail.derivedMetricSnapshots)),
          collapseItem("endpoint_samples", `${detail.endpointSamples.length} samples`, endpointSamples(detail.endpointSamples))
        ])
      ]);
    };
  }
});

function description(label: string, value: string) {
  return h(NDescriptionsItem, { label }, () => value);
}

function metric(label: string, value: string, detail: string) {
  return h(MetricCell, { label, value, detail });
}

function collapseItem(name: string, title: string, content: unknown) {
  return h(NCollapseItem, { name, title }, () => content);
}

function lastUsageDate(rows: DailyUsageRowRecord[]): string {
  return rows.length ? rows[rows.length - 1].usageDate : "no rows";
}

function usageWindowTable(rows: UsageWindowRecord[]) {
  if (!rows.length) return h(NEmpty, { description: "没有 usage window 投影。" });
  return h(NTable, { size: "small", singleLine: false }, () => [
    h("thead", [h("tr", ["window", "used", "limit", "reset_at", "reset_after", "parser"].map((title) => h("th", title)))]),
    h("tbody", rows.map((row) => h("tr", [
      h("td", row.windowKey),
      h("td", formatNullablePercent(row.usedPercent)),
      h("td", formatWindowSeconds(row.limitWindowSeconds)),
      h("td", formatDateTime(row.resetAtMs)),
      h("td", formatDurationSeconds(row.resetAfterSeconds)),
      h("td", `${row.endpointKey}@${row.parserVersion}`)
    ])))
  ]);
}

function dailyUsageTable(rows: DailyUsageRowRecord[]) {
  if (!rows.length) return h(NEmpty, { description: "没有 daily usage 投影。" });
  const visibleRows = rows.slice(-14);
  return h(NTable, { size: "small", singleLine: false }, () => [
    h("thead", [h("tr", ["date", "tokens", "input", "cached", "output", "turns", "credits"].map((title) => h("th", title)))]),
    h("tbody", visibleRows.map((row) => h("tr", [
      h("td", row.usageDate),
      h("td", formatNumber(row.textTotalTokens)),
      h("td", formatNumber(row.uncachedTextInputTokens)),
      h("td", formatNumber(row.cachedTextInputTokens)),
      h("td", formatNumber(row.textOutputTokens)),
      h("td", formatNumber(row.turns)),
      h("td", formatDecimal(row.credits))
    ])))
  ]);
}

function clientTable(rows: DailyClientRowRecord[]) {
  if (!rows.length) return h(NEmpty, { description: "没有 client row 投影。" });
  const visibleRows = [...rows].sort((a, b) => b.textTotalTokens - a.textTotalTokens).slice(0, 10);
  return h(NTable, { size: "small", singleLine: false }, () => [
    h("thead", [h("tr", ["client", "date", "tokens", "turns"].map((title) => h("th", title)))]),
    h("tbody", visibleRows.map((row) => h("tr", [
      h("td", row.clientId),
      h("td", row.usageDate),
      h("td", formatNumber(row.textTotalTokens)),
      h("td", formatNumber(row.turns))
    ])))
  ]);
}

function modelTable(rows: DailyModelRowRecord[]) {
  if (!rows.length) return h(NEmpty, { description: "没有 model row 投影。" });
  const visibleRows = [...rows].sort((a, b) => b.turns - a.turns).slice(0, 10);
  return h(NTable, { size: "small", singleLine: false }, () => [
    h("thead", [h("tr", ["model", "date", "turns", "credits"].map((title) => h("th", title)))]),
    h("tbody", visibleRows.map((row) => h("tr", [
      h("td", row.model),
      h("td", row.usageDate),
      h("td", formatNumber(row.turns)),
      h("td", formatDecimal(row.credits))
    ])))
  ]);
}

function parserWarnings(rows: ParserWarningRecord[]) {
  if (!rows.length) return h(NAlert, { type: "success", showIcon: false }, () => "0 parser warnings");
  return h("div", { class: "stack-list" }, rows.map((row) => h("article", { class: "warning-card", key: row.id }, [
    h("strong", row.warningKey),
    h("span", `${row.endpointKey} · ${row.parserName}@${row.parserVersion}`),
    h("p", row.message),
    h("em", row.jsonPath ?? "-")
  ])));
}

function derivedMetrics(rows: DerivedMetricSnapshotRecord[]) {
  if (!rows.length) return h(NEmpty, { description: "没有 derived metric snapshot。" });
  return h("div", { class: "stack-list" }, rows.map((row) => h("article", { class: "metric-json-card", key: row.metricKey }, [
    h("strong", row.metricKey),
    h("span", `${row.formulaName}@${row.formulaVersion}`),
    h("pre", formatRawJson(row.metricValueJson))
  ])));
}

function endpointSamples(rows: EndpointSampleRecord[]) {
  if (!rows.length) return h(NEmpty, { description: "这个 snapshot 没有 endpoint sample。" });
  return h("div", { class: "stack-list" }, rows.map((row) => h("article", { class: ["sample-card", row.ok ? "ok" : "error"], key: row.id }, [
    h("header", [
      h("div", [
        h("strong", row.endpointKey),
        h("span", `${row.method} · ${row.url}`)
      ]),
      h(NTag, { type: row.ok ? "success" : "error", size: "small" }, () => row.statusCode === null ? "ERR" : String(row.statusCode))
    ]),
    h(NDescriptions, { column: 3, size: "small" }, () => [
      description("duration_ms", formatNumber(row.durationMs)),
      description("parser", `${row.parserName}@${row.parserVersion}`),
      description("raw_size", formatRawSize(row.rawJson)),
      description("schema_hash", row.schemaHash ?? "-"),
      description("collected_at", formatFullDateTime(row.collectedAtMs)),
      description("error", row.error ?? "-")
    ]),
    h(NCollapse, null, () => [
      h(NCollapseItem, { name: "raw", title: "raw_json" }, () => h("pre", formatRawJson(row.rawJson)))
    ])
  ])));
}
</script>

<style scoped>
.history-toolbar,
.surface-card {
  border: 1px solid rgba(152, 162, 179, 0.28);
}

.history-toolbar strong {
  display: block;
  font-size: 0.96rem;
}

.history-toolbar p {
  color: #667085;
  margin-top: 3px;
}

.detail-card {
  min-height: 640px;
}

.metric-grid {
  display: grid;
  gap: 10px;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  margin-bottom: 14px;
}

.metric-cell {
  background: #f7f9fc;
  border: 1px solid rgba(152, 162, 179, 0.28);
  border-radius: 8px;
  display: grid;
  gap: 5px;
  min-width: 0;
  padding: 10px;
}

.metric-cell span,
.metric-cell em,
.table-primary span,
.sample-card span,
.warning-card span,
.warning-card em,
.metric-json-card span {
  color: #667085;
  font-size: 0.78rem;
  font-style: normal;
}

.metric-cell strong,
.table-primary strong {
  color: #1f2937;
  overflow: hidden;
  text-overflow: ellipsis;
}

.detail-list {
  margin-bottom: 14px;
}

.table-primary {
  display: grid;
  gap: 2px;
}

:deep(.selected-row td) {
  background: #eaf1ff !important;
}

:deep(.n-data-table-tr) {
  cursor: pointer;
}

.snapshot-detail-panel {
  display: grid;
  gap: 14px;
}

.stack-list {
  display: grid;
  gap: 10px;
}

.sample-card,
.warning-card,
.metric-json-card {
  border: 1px solid rgba(152, 162, 179, 0.28);
  border-radius: 8px;
  display: grid;
  gap: 10px;
  padding: 12px;
}

.sample-card.ok {
  border-left: 4px solid #198038;
}

.sample-card.error,
.warning-card {
  border-left: 4px solid #da1e28;
}

.sample-card header {
  align-items: flex-start;
  display: flex;
  justify-content: space-between;
  gap: 12px;
}

.sample-card header div,
.warning-card,
.metric-json-card {
  min-width: 0;
}

.sample-card pre,
.metric-json-card pre {
  background: #111827;
  border-radius: 8px;
  color: #eef2ff;
  margin: 0;
  max-height: 360px;
  overflow: auto;
  padding: 12px;
  white-space: pre-wrap;
  word-break: break-word;
}

.warning-card p {
  margin: 0;
}

@media (max-width: 980px) {
  .metric-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

@media (max-width: 640px) {
  .metric-grid {
    grid-template-columns: 1fr;
  }
}
</style>
