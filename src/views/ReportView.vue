<template>
  <n-space vertical :size="16">
    <n-card :bordered="false" class="report-toolbar">
      <n-space justify="space-between" align="end">
        <div>
          <strong>每日用量分析</strong>
          <p>{{ toolbarDescription }}</p>
        </div>
        <n-space align="end">
          <n-form-item label="from" label-placement="top" :show-feedback="false">
            <n-date-picker v-model:formatted-value="filters.fromDate" type="date" value-format="yyyy-MM-dd" clearable />
          </n-form-item>
          <n-form-item label="to" label-placement="top" :show-feedback="false">
            <n-date-picker v-model:formatted-value="filters.toDate" type="date" value-format="yyyy-MM-dd" clearable />
          </n-form-item>
          <n-form-item label="top" label-placement="top" :show-feedback="false">
            <n-input-number v-model:value="filters.topN" :min="1" :max="50" />
          </n-form-item>
          <n-button type="primary" :loading="reportBusy" @click="refreshReport">
            <template #icon><n-icon :component="RefreshCw" /></template>
            刷新
          </n-button>
          <n-button secondary :loading="exportMarkdownMutation.isPending.value" @click="exportReport('markdown')">
            <template #icon><n-icon :component="FileText" /></template>
            Markdown
          </n-button>
          <n-button secondary :loading="exportCsvMutation.isPending.value" @click="exportReport('csv')">
            <template #icon><n-icon :component="FileSpreadsheet" /></template>
            CSV
          </n-button>
        </n-space>
      </n-space>
    </n-card>

    <n-alert v-if="pageError" type="error" :show-icon="false">
      <template #header>报表读取失败</template>
      {{ pageError }}
    </n-alert>

    <n-grid cols="1 m:2 xl:6" responsive="screen" :x-gap="12" :y-gap="12">
      <n-grid-item v-for="card in summaryCards" :key="card.label">
        <metric-card :label="card.label" :value="card.value" :detail="card.detail" />
      </n-grid-item>
    </n-grid>

    <n-grid cols="1 xl:12" responsive="screen" :x-gap="16" :y-gap="16">
      <n-grid-item span="1 xl:8">
        <n-card title="Daily tokens" :bordered="false" class="surface-card">
          <template #header-extra>
            <n-tag size="small" round :bordered="false">{{ dailyRows.length }} rows</n-tag>
          </template>
          <n-empty v-if="!dailyRows.length" description="这个报表范围内没有 daily workspace usage。" />
          <e-chart-view
            v-else
            :option="dailyChartOption"
            chart-label="每日 token 输入输出堆叠图"
          />
        </n-card>
      </n-grid-item>

      <n-grid-item span="1 xl:4">
        <n-card title="趋势" :bordered="false" class="surface-card">
          <n-empty v-if="!trends" description="趋势数据未加载。" />
          <template v-else>
            <div class="metric-grid compact">
              <metric-card label="sample days" :value="formatNumber(trends.sampleDayCount)" :detail="formatDateRange(trends.firstDate, trends.lastDate)" />
              <metric-card label="daily burn" :value="formatNullableCompact(trends.activeDailyBurnTokens)" :detail="`${trends.activeDailyBurnSampleDays} day sample`" />
            </div>
            <n-collapse v-if="trends.quotaProjections.length" default-expanded-names="quota">
              <n-collapse-item name="quota" title="额度耗尽估算">
                <div class="stack-list">
                  <article v-for="projection in trends.quotaProjections" :key="projection.windowKey" class="projection-card">
                    <strong>{{ projectionLabel(projection) }}</strong>
                    <span>{{ projectionSummary(projection) }}</span>
                    <em>{{ projectionDetail(projection) }}</em>
                  </article>
                </div>
              </n-collapse-item>
            </n-collapse>
            <div v-if="trends.warnings.length" class="stack-list">
              <n-alert v-for="warning in trends.warnings" :key="warning.warningKey" type="warning" :show-icon="false">
                <template #header>{{ warning.warningKey }}</template>
                {{ warning.message }}
              </n-alert>
            </div>
          </template>
        </n-card>
      </n-grid-item>
    </n-grid>

    <n-grid cols="1 xl:2" responsive="screen" :x-gap="16" :y-gap="16">
      <n-grid-item>
        <n-card title="Client 排行" :bordered="false" class="surface-card">
          <n-data-table
            size="small"
            :columns="clientColumns"
            :data="clientRows"
            :loading="reportBusy"
            :pagination="{ pageSize: 10 }"
          />
        </n-card>
      </n-grid-item>
      <n-grid-item>
        <n-card title="Model 排行" :bordered="false" class="surface-card">
          <n-data-table
            size="small"
            :columns="modelColumns"
            :data="modelRows"
            :loading="reportBusy"
            :pagination="{ pageSize: 10 }"
          />
        </n-card>
      </n-grid-item>
    </n-grid>

    <n-card title="Daily rows" :bordered="false" class="surface-card">
      <n-data-table
        size="small"
        :columns="dailyColumns"
        :data="dailyRows"
        :loading="reportBusy"
        :pagination="{ pageSize: 14 }"
      />
    </n-card>
  </n-space>
</template>

<script setup lang="ts">
import { computed, defineComponent, h, reactive, watchEffect } from "vue";
import { useMutation, useQuery, useQueryClient } from "@tanstack/vue-query";
import { FileSpreadsheet, FileText, RefreshCw } from "lucide-vue-next";
import {
  NAlert,
  NButton,
  NCard,
  NCollapse,
  NCollapseItem,
  NDataTable,
  NDatePicker,
  NEmpty,
  NFormItem,
  NGrid,
  NGridItem,
  NIcon,
  NInputNumber,
  NSpace,
  NTag,
  useMessage,
  type DataTableColumns
} from "naive-ui";
import * as backend from "../backend";
import { dailyTokenChartOption, type DailyChartRow } from "../charts";
import EChartView from "../vue/EChartView.vue";
import {
  formatBytes,
  formatCompact,
  formatDateTime,
  formatDays,
  formatDecimal,
  formatError,
  formatNullableCompact,
  formatNullableDateRange,
  formatNullablePercent,
  formatNumber,
  formatReportRange,
  formatTrendStatus,
  formatWindowLabel
} from "../formatters";
import { useAppStore } from "../stores/app";
import type {
  QuotaDepletionProjection,
  ReportClientUsageTotal,
  ReportDailyUsageTotal,
  ReportModelUsageTotal,
  Totals,
  UsageReport,
  UsageReportExportFormat,
  UsageTrends
} from "../types";

type ReportPayload = {
  report: UsageReport;
  trends: UsageTrends;
};

type SummaryCard = {
  label: string;
  value: string;
  detail: string;
};

const appStore = useAppStore();
const message = useMessage();
const queryClient = useQueryClient();
const filters = reactive({
  fromDate: null as string | null,
  toDate: null as string | null,
  topN: 10
});

const reportQuery = useQuery<ReportPayload>({
  queryKey: computed(() => ["report", filters.fromDate, filters.toDate, filters.topN]),
  queryFn: async () => {
    const args = normalizedReportArgs();
    const [report, trends] = await Promise.all([
      backend.getUsageReport(args),
      backend.getUsageTrends({ fromDate: args.fromDate, toDate: args.toDate })
    ]);
    return { report, trends };
  }
});

const exportMarkdownMutation = useMutation({
  mutationFn: () => backend.saveUsageReportExport({ ...normalizedReportArgs(), format: "markdown" }),
  onSuccess: (exported) => {
    message.success(`已保存 ${exported.fileName} · ${formatBytes(exported.byteCount)}`);
  },
  onError: (error) => {
    message.error(`导出失败：${formatError(error)}`);
  }
});

const exportCsvMutation = useMutation({
  mutationFn: () => backend.saveUsageReportExport({ ...normalizedReportArgs(), format: "csv" }),
  onSuccess: (exported) => {
    message.success(`已保存 ${exported.fileName} · ${formatBytes(exported.byteCount)}`);
  },
  onError: (error) => {
    message.error(`导出失败：${formatError(error)}`);
  }
});

const report = computed(() => reportQuery.data.value?.report ?? null);
const trends = computed(() => reportQuery.data.value?.trends ?? null);
const pageError = computed(() => reportQuery.error.value ? formatError(reportQuery.error.value) : null);
const reportBusy = computed(() => reportQuery.isFetching.value);
const dailyRows = computed(() => report.value?.dailyTotals ?? []);
const clientRows = computed(() => report.value?.clientTotals ?? []);
const modelRows = computed(() => report.value?.modelTotals ?? []);
const dailyChartRows = computed<DailyChartRow[]>(() => dailyRows.value.map(reportDailyToChartRow));
const dailyChartOption = computed(() => dailyChartRows.value.length
  ? dailyTokenChartOption(dailyChartRows.value, 30)
  : null);
const totals = computed(() => sumReportDailyRows(dailyRows.value));
const toolbarDescription = computed(() => {
  if (reportBusy.value) return "正在读取 SQLite daily usage 聚合";
  if (pageError.value) return pageError.value;
  if (!report.value) return "等待报表数据";
  return `${formatReportRange(report.value.range)} · ${formatNumber(dailyRows.value.length)} daily rows`;
});
const summaryCards = computed<SummaryCard[]>(() => {
  const reportValue = report.value;
  const totalsValue = totals.value;
  const outputShare = percentOf(totalsValue.outputTokens, totalsValue.totalTokens);
  const cachedShare = percentOf(totalsValue.cachedInputTokens, totalsValue.totalTokens);
  const successRate = reportValue && reportValue.snapshotStats.totalSnapshots > 0
    ? reportValue.snapshotStats.successSnapshots / reportValue.snapshotStats.totalSnapshots * 100
    : null;

  return [
    {
      label: "Daily Rows",
      value: formatNumber(dailyRows.value.length),
      detail: reportValue ? formatReportRange(reportValue.range) : "-"
    },
    {
      label: "Total Tokens",
      value: formatCompact(totalsValue.totalTokens),
      detail: `${formatCompact(totalsValue.uncachedInputTokens)} uncached input`
    },
    {
      label: "Output Share",
      value: formatNullablePercent(outputShare),
      detail: `${formatCompact(totalsValue.outputTokens)} output tokens`
    },
    {
      label: "Cached Share",
      value: formatNullablePercent(cachedShare),
      detail: `${formatCompact(totalsValue.cachedInputTokens)} cached input`
    },
    {
      label: "Turns",
      value: formatCompact(totalsValue.turns),
      detail: `${formatCompact(totalsValue.threads)} threads`
    },
    {
      label: "Snapshots",
      value: formatNumber(reportValue?.snapshotStats.totalSnapshots ?? 0),
      detail: `${formatNullablePercent(successRate)} success`
    }
  ];
});

const dailyColumns: DataTableColumns<ReportDailyUsageTotal> = [
  { title: "date", key: "usageDate", width: 120 },
  { title: "tokens", key: "textTotalTokens", align: "right", render: (row) => formatNumber(row.textTotalTokens) },
  { title: "uncached", key: "uncachedTextInputTokens", align: "right", render: (row) => formatNumber(row.uncachedTextInputTokens) },
  { title: "cached", key: "cachedTextInputTokens", align: "right", render: (row) => formatNumber(row.cachedTextInputTokens) },
  { title: "output", key: "textOutputTokens", align: "right", render: (row) => formatNumber(row.textOutputTokens) },
  { title: "turns", key: "turns", align: "right", render: (row) => formatNumber(row.turns) },
  { title: "credits", key: "credits", align: "right", render: (row) => formatDecimal(row.credits) }
];

const clientColumns: DataTableColumns<ReportClientUsageTotal> = [
  {
    title: "client",
    key: "clientId",
    minWidth: 180,
    render(row) {
      return h("div", { class: "table-primary" }, [
        h("strong", row.clientId),
        h("span", `${row.firstDate} - ${row.lastDate}`)
      ]);
    }
  },
  { title: "tokens", key: "textTotalTokens", align: "right", render: (row) => formatNumber(row.textTotalTokens) },
  { title: "turns", key: "turns", align: "right", render: (row) => formatNumber(row.turns) },
  { title: "credits", key: "credits", align: "right", render: (row) => formatDecimal(row.credits) }
];

const modelColumns: DataTableColumns<ReportModelUsageTotal> = [
  {
    title: "model",
    key: "model",
    minWidth: 180,
    render(row) {
      return h("div", { class: "table-primary" }, [
        h("strong", row.model),
        h("span", `${row.firstDate} - ${row.lastDate}`)
      ]);
    }
  },
  { title: "turns", key: "turns", align: "right", render: (row) => formatNumber(row.turns) },
  { title: "credits", key: "credits", align: "right", render: (row) => formatDecimal(row.credits) },
  { title: "days", key: "days", align: "right", render: (row) => formatNumber(row.days) }
];

watchEffect(() => {
  if (pageError.value) {
    appStore.setStatus("报表异常", "error");
    return;
  }
  if (reportBusy.value || exportMarkdownMutation.isPending.value || exportCsvMutation.isPending.value) {
    appStore.setStatus("正在处理报表", "info");
    return;
  }
  appStore.setStatus(report.value ? "报表已就绪" : "等待报表", report.value ? "success" : "warning");
});

function normalizedReportArgs() {
  return {
    fromDate: filters.fromDate || null,
    toDate: filters.toDate || null,
    topN: Math.max(1, Number(filters.topN) || 10)
  };
}

function refreshReport(): void {
  void queryClient.invalidateQueries({ queryKey: ["report"] });
}

function exportReport(format: UsageReportExportFormat): void {
  if (format === "markdown") {
    exportMarkdownMutation.mutate();
  } else {
    exportCsvMutation.mutate();
  }
}

function reportDailyToChartRow(row: ReportDailyUsageTotal): DailyChartRow {
  return {
    date: row.usageDate,
    uncachedInputTokens: row.uncachedTextInputTokens,
    cachedInputTokens: row.cachedTextInputTokens,
    outputTokens: row.textOutputTokens,
    totalTokens: row.textTotalTokens
  };
}

function sumReportDailyRows(rows: ReportDailyUsageTotal[]): Totals {
  return rows.reduce((nextTotals, row) => {
    nextTotals.users += row.users;
    nextTotals.threads += row.threads;
    nextTotals.turns += row.turns;
    nextTotals.credits += row.credits;
    nextTotals.uncachedInputTokens += row.uncachedTextInputTokens;
    nextTotals.cachedInputTokens += row.cachedTextInputTokens;
    nextTotals.outputTokens += row.textOutputTokens;
    nextTotals.totalTokens += row.textTotalTokens;
    return nextTotals;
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

function percentOf(value: number, total: number): number | null {
  if (total <= 0) return null;
  return value / total * 100;
}

function formatDateRange(firstDate: string | null, lastDate: string | null): string {
  return formatNullableDateRange(firstDate, lastDate);
}

function projectionLabel(projection: QuotaDepletionProjection): string {
  return `${formatWindowLabel(projection.limitWindowSeconds, projection.windowKey)} · ${projection.windowKey}`;
}

function projectionSummary(projection: QuotaDepletionProjection): string {
  if (projection.warning) return projection.warning;
  if (projection.daysUntilEmpty === null) return "无法估算耗尽时间";
  return `${formatDays(projection.daysUntilEmpty)} 后耗尽 · ${formatTrendStatus(projection.status)}`;
}

function projectionDetail(projection: QuotaDepletionProjection): string {
  return [
    `剩余 ${formatNullableCompact(projection.remainingTokens)}`,
    `${formatNullablePercent(projection.remainingPercent)}`,
    `日均 ${formatNullableCompact(projection.dailyBurnTokens)}`,
    `reset ${formatDateTime(projection.resetAtMs)}`,
    projection.confidence
  ].join(" · ");
}

const MetricCard = defineComponent({
  props: {
    label: { type: String, required: true },
    value: { type: String, required: true },
    detail: { type: String, required: true }
  },
  setup(props) {
    return () => h("article", { class: "metric-card" }, [
      h("span", props.label),
      h("strong", props.value),
      h("em", props.detail)
    ]);
  }
});
</script>

<style scoped>
.report-toolbar,
.surface-card {
  border: 1px solid rgba(152, 162, 179, 0.28);
}

.report-toolbar strong {
  display: block;
  font-size: 0.96rem;
}

.report-toolbar p {
  color: #667085;
  margin-top: 3px;
}

.metric-grid {
  display: grid;
  gap: 10px;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  margin-bottom: 14px;
}

.metric-grid.compact {
  grid-template-columns: 1fr;
}

.metric-card {
  background: #fff;
  border: 1px solid rgba(152, 162, 179, 0.28);
  border-radius: 8px;
  box-shadow: 0 10px 28px rgba(16, 24, 40, 0.06);
  display: grid;
  gap: 5px;
  min-width: 0;
  padding: 12px;
}

.metric-card span,
.metric-card em,
.table-primary span,
.projection-card span,
.projection-card em {
  color: #667085;
  font-size: 0.78rem;
  font-style: normal;
}

.metric-card strong {
  color: #1f2937;
  font-size: 1.1rem;
  overflow: hidden;
  text-overflow: ellipsis;
}

.table-primary {
  display: grid;
  gap: 2px;
}

.stack-list {
  display: grid;
  gap: 10px;
  margin-top: 12px;
}

.projection-card {
  background: #f7f9fc;
  border: 1px solid rgba(152, 162, 179, 0.28);
  border-radius: 8px;
  display: grid;
  gap: 5px;
  padding: 10px;
}

@media (max-width: 760px) {
  .metric-grid {
    grid-template-columns: 1fr;
  }
}
</style>
