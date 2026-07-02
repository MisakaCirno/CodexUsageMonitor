<template>
  <n-space vertical :size="16" class="report-page">
    <n-card :bordered="false" class="report-toolbar">
      <div class="toolbar-layout">
        <div class="toolbar-title">
          <strong>每日分析</strong>
          <p>{{ toolbarDescription }}</p>
        </div>
        <div class="toolbar-actions">
          <n-form-item label="起始日期" label-placement="top" :show-feedback="false">
            <n-date-picker v-model:formatted-value="filters.fromDate" type="date" value-format="yyyy-MM-dd" clearable />
          </n-form-item>
          <n-form-item label="结束日期" label-placement="top" :show-feedback="false">
            <n-date-picker v-model:formatted-value="filters.toDate" type="date" value-format="yyyy-MM-dd" clearable />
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
        </div>
      </div>
    </n-card>

    <n-alert v-if="pageError" type="error" :show-icon="false">
      <template #header>报表读取失败</template>
      {{ pageError }}
    </n-alert>

    <n-grid cols="1 m:2 xl:4" responsive="screen" :x-gap="12" :y-gap="12">
      <n-grid-item v-for="card in summaryCards" :key="card.label">
        <article class="summary-card">
          <span>{{ card.label }}</span>
          <strong>{{ card.value }}</strong>
          <em>{{ card.detail }}</em>
        </article>
      </n-grid-item>
    </n-grid>

    <n-tabs type="segment" animated class="report-tabs">
      <n-tab-pane name="overview" tab="综合视图">
        <div class="analysis-layout">
          <n-card title="Token 趋势" :bordered="false" class="surface-card">
            <n-empty v-if="!dailyRows.length" description="所选时间段内没有每日用量数据。" />
            <e-chart-view
              v-else
              :option="compositeDailyChartOption"
              chart-label="综合视图 Token 构成趋势图"
              :chart-height="COMPOSITE_CHART_HEIGHT"
              :group="COMPOSITE_CHART_GROUP"
              @chart-click="selectDailyChartPoint"
            />
          </n-card>

          <n-card :title="distributionChartTitle" :bordered="false" class="surface-card">
            <template #header-extra>
              <div class="mode-switch">
                <n-button
                  v-for="option in distributionModeOptions"
                  :key="option.value"
                  size="small"
                  :type="distributionChartMode === option.value ? 'primary' : 'default'"
                  :secondary="distributionChartMode !== option.value"
                  @click="distributionChartMode = option.value"
                >
                  {{ option.label }}
                </n-button>
              </div>
            </template>
            <n-empty v-if="!compositeDistributionChartOption" :description="distributionChartEmptyDescription" />
            <e-chart-view
              v-else
              :option="compositeDistributionChartOption"
              chart-label="综合视图使用分布折线图"
              :chart-height="COMPOSITE_CHART_HEIGHT"
              :group="COMPOSITE_CHART_GROUP"
              @chart-click="selectDailyChartPoint"
            />
          </n-card>

          <n-card title="交互趋势" :bordered="false" class="surface-card">
            <n-empty v-if="!dailyRows.length" description="所选时间段内没有交互数据。" />
            <e-chart-view
              v-else
              :option="compositeDailyActivityOption"
              chart-label="综合视图 turns 和 threads 趋势图"
              :chart-height="COMPOSITE_CHART_HEIGHT"
              :group="COMPOSITE_CHART_GROUP"
              @chart-click="selectDailyChartPoint"
            />
          </n-card>

          <n-grid cols="1 xl:2" responsive="screen" :x-gap="16" :y-gap="16">
            <n-grid-item>
              <n-card title="时间范围总览" :bordered="false" class="surface-card">
                <div class="detail-list prominent">
                  <div v-for="metric in compositeRangeMetrics" :key="metric.label" class="detail-row">
                    <span>{{ metric.label }}</span>
                    <strong>{{ metric.value }}</strong>
                  </div>
                </div>
              </n-card>
            </n-grid-item>

            <n-grid-item>
              <n-card title="选中日期摘要" :bordered="false" class="surface-card">
                <template #header-extra>
                  <n-select
                    v-model:value="selectedDate"
                    :options="dateOptions"
                    size="small"
                    class="day-select"
                    :disabled="!dateOptions.length"
                  />
                </template>
                <n-empty v-if="!selectedDailyRow" description="暂无选中日期数据。" />
                <div v-else class="detail-list prominent">
                  <div v-for="metric in compositeSelectedMetrics" :key="metric.label" class="detail-row">
                    <span>{{ metric.label }}</span>
                    <strong>{{ metric.value }}</strong>
                  </div>
                </div>
              </n-card>
            </n-grid-item>
          </n-grid>
        </div>
      </n-tab-pane>

      <n-tab-pane name="tokens" tab="Token 概览">
        <div class="analysis-layout">
          <n-card title="每日 Token 趋势" :bordered="false" class="surface-card">
            <n-empty v-if="!dailyRows.length" description="所选时间段内没有每日用量数据。" />
            <e-chart-view
              v-else
              :option="dailyChartOption"
              chart-label="每日 Token 构成趋势图"
              @chart-click="selectDailyChartPoint"
            />
          </n-card>

          <n-grid cols="1 xl:2" responsive="screen" :x-gap="16" :y-gap="16">
            <n-grid-item>
              <n-card title="时间范围 Token 总览" :bordered="false" class="surface-card">
                <n-empty v-if="!totals.totalTokens" description="暂无时间范围 Token 数据。" />
                <template v-else>
                  <div class="composition-bar" aria-label="时间范围 Token 构成">
                    <span
                      v-for="segment in rangeTokenSegments"
                      :key="segment.key"
                      class="composition-segment"
                      :style="segmentStyle(segment)"
                    />
                  </div>
                  <div class="composition-list compact">
                    <div v-for="segment in rangeTokenSegments" :key="segment.key" class="composition-row">
                      <span class="composition-dot" :style="{ backgroundColor: segment.color }" />
                      <span>{{ segment.label }}</span>
                      <strong>{{ segment.valueLabel }} · {{ formatNullablePercent(segment.percent) }}</strong>
                    </div>
                  </div>
                  <div class="detail-list">
                    <div v-for="metric in rangeTokenMetrics" :key="metric.label" class="detail-row">
                      <span>{{ metric.label }}</span>
                      <strong>{{ metric.value }}</strong>
                    </div>
                  </div>
                </template>
              </n-card>
            </n-grid-item>

            <n-grid-item>
            <n-card title="当日 Token 详情" :bordered="false" class="surface-card">
              <template #header-extra>
                <n-select
                  v-model:value="selectedDate"
                  :options="dateOptions"
                  size="small"
                  class="day-select"
                  :disabled="!dateOptions.length"
                />
              </template>
              <n-empty v-if="!selectedDailyRow" description="暂无当日 Token 数据。" />
              <template v-else>
                <div class="day-detail-head">
                  <strong>{{ selectedDailyRow.usageDate }}</strong>
                  <span>采集 {{ formatDateTime(selectedDailyRow.sourceCollectedAtMs) }}</span>
                </div>
                <div class="composition-bar" aria-label="Token 构成">
                  <span
                    v-for="segment in selectedTokenSegments"
                    :key="segment.key"
                    class="composition-segment"
                    :style="segmentStyle(segment)"
                  />
                </div>
                <div class="composition-list compact">
                  <div v-for="segment in selectedTokenSegments" :key="segment.key" class="composition-row">
                    <span class="composition-dot" :style="{ backgroundColor: segment.color }" />
                    <span>{{ segment.label }}</span>
                    <strong>{{ segment.valueLabel }} · {{ formatNullablePercent(segment.percent) }}</strong>
                  </div>
                </div>
                <div class="detail-list">
                  <div v-for="metric in selectedTokenMetrics" :key="metric.label" class="detail-row">
                    <span>{{ metric.label }}</span>
                    <strong>{{ metric.value }}</strong>
                  </div>
                </div>
              </template>
            </n-card>
            </n-grid-item>
          </n-grid>
        </div>
      </n-tab-pane>

      <n-tab-pane name="distribution" tab="使用分布">
        <div class="analysis-layout">
          <n-card :title="distributionChartTitle" :bordered="false" class="surface-card">
            <template #header-extra>
              <div class="mode-switch">
                <n-button
                  v-for="option in distributionModeOptions"
                  :key="option.value"
                  size="small"
                  :type="distributionChartMode === option.value ? 'primary' : 'default'"
                  :secondary="distributionChartMode !== option.value"
                  @click="distributionChartMode = option.value"
                >
                  {{ option.label }}
                </n-button>
              </div>
            </template>
            <n-empty v-if="!distributionChartOption" :description="distributionChartEmptyDescription" />
            <e-chart-view
              v-else
              :option="distributionChartOption"
              chart-label="每日使用分布折线图"
              @chart-click="selectDailyChartPoint"
            />
          </n-card>

          <n-grid cols="1 xl:2" responsive="screen" :x-gap="16" :y-gap="16">
            <n-grid-item>
              <n-card title="时间范围使用分布" :bordered="false" class="surface-card">
                <div class="detail-list prominent">
                  <div v-for="metric in rangeDistributionMetrics" :key="metric.label" class="detail-row">
                    <span>{{ metric.label }}</span>
                    <strong>{{ metric.value }}</strong>
                  </div>
                </div>
                <n-empty v-if="!rangeDistributionRows.length" description="暂无时间范围使用分布数据。" />
                <div v-else class="rank-list detail-rank-list">
                  <article v-for="row in rangeDistributionRows" :key="row.key" class="rank-row">
                    <div class="rank-main">
                      <strong>{{ row.label }}</strong>
                      <span>{{ row.detail }}</span>
                    </div>
                    <strong class="rank-value">{{ row.valueLabel }}</strong>
                    <div class="rank-bar-track">
                      <div class="rank-bar-fill" :class="{ segmented: row.segments?.length }" :style="distributionFillStyle(row)">
                        <span
                          v-for="segment in row.segments"
                          :key="segment.key"
                          class="rank-bar-segment"
                          :style="segmentStyle(segment)"
                        />
                      </div>
                    </div>
                  </article>
                </div>
              </n-card>
            </n-grid-item>

            <n-grid-item>
              <n-card title="当日使用分布" :bordered="false" class="surface-card">
                <template #header-extra>
                  <n-select
                    v-model:value="selectedDate"
                    :options="dateOptions"
                    size="small"
                    class="day-select"
                    :disabled="!dateOptions.length"
                  />
                </template>
                <div class="detail-list prominent">
                  <div v-for="metric in selectedDistributionMetrics" :key="metric.label" class="detail-row">
                    <span>{{ metric.label }}</span>
                    <strong>{{ metric.value }}</strong>
                  </div>
                </div>
                <n-empty v-if="!selectedDistributionRows.length" description="所选日期没有使用分布明细。" />
                <div v-else class="rank-list detail-rank-list">
                  <article v-for="row in selectedDistributionRows" :key="row.key" class="rank-row">
                    <div class="rank-main">
                      <strong>{{ row.label }}</strong>
                      <span>{{ row.detail }}</span>
                    </div>
                    <strong class="rank-value">{{ row.valueLabel }}</strong>
                    <div class="rank-bar-track">
                      <div class="rank-bar-fill" :class="{ segmented: row.segments?.length }" :style="distributionFillStyle(row)">
                        <span
                          v-for="segment in row.segments"
                          :key="segment.key"
                          class="rank-bar-segment"
                          :style="segmentStyle(segment)"
                        />
                      </div>
                    </div>
                  </article>
                </div>
              </n-card>
            </n-grid-item>
          </n-grid>
        </div>
      </n-tab-pane>

      <n-tab-pane name="activity" tab="交互明细">
        <div class="analysis-layout">
          <n-card title="每日交互趋势" :bordered="false" class="surface-card">
            <n-empty v-if="!dailyRows.length" description="所选时间段内没有交互数据。" />
            <e-chart-view
              v-else
              :option="dailyActivityOption"
              chart-label="每日 turns 和 threads 趋势图"
              @chart-click="selectDailyChartPoint"
            />
          </n-card>

          <n-grid cols="1 xl:2" responsive="screen" :x-gap="16" :y-gap="16">
            <n-grid-item>
              <n-card title="时间范围交互总览" :bordered="false" class="surface-card">
                <div class="detail-list prominent">
                  <div v-for="metric in rangeActivityMetrics" :key="metric.label" class="detail-row">
                    <span>{{ metric.label }}</span>
                    <strong>{{ metric.value }}</strong>
                  </div>
                </div>
              </n-card>
            </n-grid-item>

            <n-grid-item>
            <n-card title="当日交互详情" :bordered="false" class="surface-card">
              <template #header-extra>
                <n-select
                  v-model:value="selectedDate"
                  :options="dateOptions"
                  size="small"
                  class="day-select"
                  :disabled="!dateOptions.length"
                />
              </template>
              <n-empty v-if="!selectedDailyRow" description="暂无当日交互数据。" />
              <template v-else>
                <div class="day-detail-head">
                  <strong>{{ selectedDailyRow.usageDate }}</strong>
                  <span>采集 {{ formatDateTime(selectedDailyRow.sourceCollectedAtMs) }}</span>
                </div>
                <div class="detail-list prominent">
                  <div v-for="metric in selectedActivityMetrics" :key="metric.label" class="detail-row">
                    <span>{{ metric.label }}</span>
                    <strong>{{ metric.value }}</strong>
                  </div>
                </div>
              </template>
            </n-card>
            </n-grid-item>
          </n-grid>
        </div>
      </n-tab-pane>
    </n-tabs>
  </n-space>
</template>

<script setup lang="ts">
import { computed, reactive, ref, watch, watchEffect } from "vue";
import { useMutation, useQuery, useQueryClient } from "@tanstack/vue-query";
import { FileSpreadsheet, FileText, RefreshCw } from "lucide-vue-next";
import {
  NAlert,
  NButton,
  NCard,
  NDatePicker,
  NEmpty,
  NFormItem,
  NGrid,
  NGridItem,
  NIcon,
  NSelect,
  NSpace,
  NTabPane,
  NTabs,
  useMessage,
} from "naive-ui";
import * as backend from "../backend";
import {
  dailyCategoryLineChartOption,
  dailyActivityChartOption,
  dailyTokenChartOption,
  type DailyActivityChartRow,
  type DailyChartLayoutOptions,
  type DailyCategoryChartRow,
  type DailyChartRow
} from "../charts";
import EChartView from "../vue/EChartView.vue";
import {
  formatBytes,
  formatCompact,
  formatDateTime,
  formatDecimal,
  formatError,
  formatNullableDateRange,
  formatNullablePercent,
  formatNumber
} from "../formatters";
import { useAppStore } from "../stores/app";
import type {
  ReportClientUsageTotal,
  ReportDailyClientUsageTotal,
  ReportDailyModelUsageTotal,
  ReportDailyUsageTotal,
  ReportModelUsageTotal,
  Totals,
  UsageReport,
  UsageReportExportFormat
} from "../types";

type SummaryCard = {
  label: string;
  value: string;
  detail: string;
};

type TokenSegment = {
  key: string;
  label: string;
  valueLabel: string;
  percent: number;
  color: string;
};

type DistributionRow = {
  key: string;
  label: string;
  valueLabel: string;
  detail: string;
  percent: number;
  color: string;
  segments?: TokenSegment[];
};

type DetailMetric = {
  label: string;
  value: string;
};

type ChartClickPoint = {
  name: string | null;
  dataIndex: number | null;
  value: unknown;
};

type DistributionChartMode = "client_tokens" | "model_turns";

const TOKEN_COLORS = {
  uncached: "#2563eb",
  cached: "#059669",
  output: "#7c3aed",
  model: "#f97316"
} as const;
const distributionModeOptions = [
  { label: "Client Token", value: "client_tokens" },
  { label: "Model Turns", value: "model_turns" }
] as const;
const COMPOSITE_CHART_GROUP = "daily-analysis-overview";
const COMPOSITE_CHART_HEIGHT = 240;
const COMPOSITE_CHART_LAYOUT: DailyChartLayoutOptions = {
  gridTop: 58,
  gridRight: 58,
  gridBottom: 58,
  gridLeft: 64,
  sliderBottom: 10,
  sliderHeight: 18
};

const appStore = useAppStore();
const message = useMessage();
const queryClient = useQueryClient();
const filters = reactive({
  fromDate: null as string | null,
  toDate: null as string | null
});
const selectedDate = ref<string | null>(null);
const distributionChartMode = ref<DistributionChartMode>("client_tokens");

const reportQuery = useQuery<UsageReport>({
  queryKey: computed(() => ["report", filters.fromDate, filters.toDate]),
  queryFn: () => backend.getUsageReport(normalizedReportArgs())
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

const report = computed(() => reportQuery.data.value ?? null);
const pageError = computed(() => reportQuery.error.value ? formatError(reportQuery.error.value) : null);
const reportBusy = computed(() => reportQuery.isFetching.value);
const dailyRows = computed(() => report.value?.dailyTotals ?? []);
const clientTotalRows = computed(() => report.value?.clientTotals ?? []);
const modelTotalRows = computed(() => report.value?.modelTotals ?? []);
const dailyClientRows = computed(() => report.value?.dailyClientTotals ?? []);
const dailyModelRows = computed(() => report.value?.dailyModelTotals ?? []);
const selectedDailyRow = computed(() => dailyRows.value.find((row) => row.usageDate === selectedDate.value) ?? null);
const dailyChartRows = computed<DailyChartRow[]>(() => dailyRows.value.map(reportDailyToChartRow));
const dailyActivityRows = computed<DailyActivityChartRow[]>(() => dailyRows.value.map(reportDailyToActivityRow));
const dailyChartOption = computed(() => dailyChartRows.value.length
  ? dailyTokenChartOption(dailyChartRows.value, 30)
  : null);
const dailyActivityOption = computed(() => dailyActivityRows.value.length
  ? dailyActivityChartOption(dailyActivityRows.value, 30)
  : null);
const compositeDailyChartOption = computed(() => dailyChartRows.value.length
  ? dailyTokenChartOption(dailyChartRows.value, 30, COMPOSITE_CHART_LAYOUT)
  : null);
const compositeDailyActivityOption = computed(() => dailyActivityRows.value.length
  ? dailyActivityChartOption(dailyActivityRows.value, 30, COMPOSITE_CHART_LAYOUT)
  : null);
const distributionChartRows = computed<DailyCategoryChartRow[]>(() => {
  if (distributionChartMode.value === "client_tokens") {
    return dailyClientRows.value.map((row) => ({
      date: row.usageDate,
      category: row.clientId,
      value: row.textTotalTokens
    }));
  }

  return dailyModelRows.value.map((row) => ({
    date: row.usageDate,
    category: row.model,
    value: row.turns
  }));
});
const distributionValueLabel = computed(() => distributionChartMode.value === "client_tokens" ? "Token" : "Turns");
const distributionChartTitle = computed(() => distributionChartMode.value === "client_tokens"
  ? "Client Token 使用分布"
  : "Model Turns 使用分布");
const distributionChartEmptyDescription = computed(() => distributionChartMode.value === "client_tokens"
  ? "所选时间段内没有 Client 明细。"
  : "所选时间段内没有 Model 明细。");
const distributionChartOption = computed(() => distributionChartRows.value.length
  ? dailyCategoryLineChartOption(distributionChartRows.value, {
      dates: dailyRows.value.map((row) => row.usageDate),
      valueLabel: distributionValueLabel.value,
      visibleWindowDays: 30
    })
  : null);
const compositeDistributionChartOption = computed(() => distributionChartRows.value.length
  ? dailyCategoryLineChartOption(distributionChartRows.value, {
      dates: dailyRows.value.map((row) => row.usageDate),
      valueLabel: distributionValueLabel.value,
      visibleWindowDays: 30,
      layout: COMPOSITE_CHART_LAYOUT
    })
  : null);
const totals = computed(() => sumReportDailyRows(dailyRows.value));
const inputTokenTotal = computed(() => totals.value.uncachedInputTokens + totals.value.cachedInputTokens);
const selectedInputTokenTotal = computed(() => {
  const row = selectedDailyRow.value;
  return row ? row.uncachedTextInputTokens + row.cachedTextInputTokens : 0;
});
const observedRangeLabel = computed(() => {
  const firstDate = dailyRows.value[0]?.usageDate ?? null;
  const lastDate = dailyRows.value[dailyRows.value.length - 1]?.usageDate ?? null;
  return formatNullableDateRange(firstDate, lastDate);
});
const filterRangeLabel = computed(() => report.value
  ? reportRangeLabel(report.value.range)
  : reportRangeLabel({ fromDate: filters.fromDate, toDate: filters.toDate }));
const toolbarDescription = computed(() => {
  if (reportBusy.value) return "正在读取所选时间段的每日用量";
  if (pageError.value) return pageError.value;
  if (!report.value) return "选择时间段后查看每日用量可视化";
  const range = observedRangeLabel.value === "-" ? filterRangeLabel.value : observedRangeLabel.value;
  return `${range} · ${formatNumber(dailyRows.value.length)} 天`;
});
const summaryCards = computed<SummaryCard[]>(() => {
  const totalsValue = totals.value;
  const dayCount = dailyRows.value.length;
  const dailyAverage = dayCount ? totalsValue.totalTokens / dayCount : 0;
  const cacheHitRate = percentOf(totalsValue.cachedInputTokens, inputTokenTotal.value);

  return [
    {
      label: "统计天数",
      value: `${formatNumber(dayCount)} 天`,
      detail: observedRangeLabel.value === "-" ? filterRangeLabel.value : observedRangeLabel.value
    },
    {
      label: "Token 总量",
      value: formatCompact(totalsValue.totalTokens),
      detail: `日均 ${formatCompact(dailyAverage)}`
    },
    {
      label: "缓存命中",
      value: formatNullablePercent(cacheHitRate),
      detail: `${formatCompact(totalsValue.cachedInputTokens)} 缓存输入`
    },
    {
      label: "交互规模",
      value: `${formatCompact(totalsValue.turns)} turns`,
      detail: `${formatCompact(totalsValue.threads)} threads · ${formatDecimal(totalsValue.credits)} credits`
    }
  ];
});
const compositeRangeMetrics = computed<DetailMetric[]>(() => [
  { label: "日期范围", value: observedRangeLabel.value === "-" ? filterRangeLabel.value : observedRangeLabel.value },
  { label: "Token 总量", value: formatNumber(totals.value.totalTokens) },
  { label: "缓存命中", value: formatNullablePercent(percentOf(totals.value.cachedInputTokens, inputTokenTotal.value)) },
  { label: "Turns / Threads", value: `${formatNumber(totals.value.turns)} / ${formatNumber(totals.value.threads)}` },
  { label: "Client / Model", value: `${formatNumber(clientTotalRows.value.length)} / ${formatNumber(modelTotalRows.value.length)}` }
]);
const compositeSelectedMetrics = computed<DetailMetric[]>(() => {
  const row = selectedDailyRow.value;
  if (!row) return [];
  const clientRows = selectedDailyClientRows();
  const modelRows = selectedDailyModelRows();
  const selectedInputTotal = row.uncachedTextInputTokens + row.cachedTextInputTokens;

  return [
    { label: "日期", value: row.usageDate },
    { label: "Token 总量", value: formatNumber(row.textTotalTokens) },
    { label: "缓存命中", value: formatNullablePercent(percentOf(row.cachedTextInputTokens, selectedInputTotal)) },
    { label: "Turns / Threads", value: `${formatNumber(row.turns)} / ${formatNumber(row.threads)}` },
    { label: "主要 Client", value: clientRows[0]?.clientId ?? "-" },
    { label: "主要 Model", value: modelRows[0]?.model ?? "-" }
  ];
});
const selectedTokenSegments = computed(() => {
  const row = selectedDailyRow.value;
  if (!row) return [];

  return buildTokenSegments({
    uncachedInputTokens: row.uncachedTextInputTokens,
    cachedInputTokens: row.cachedTextInputTokens,
    outputTokens: row.textOutputTokens,
    totalTokens: row.textTotalTokens
  });
});
const rangeTokenSegments = computed(() => buildTokenSegments({
  uncachedInputTokens: totals.value.uncachedInputTokens,
  cachedInputTokens: totals.value.cachedInputTokens,
  outputTokens: totals.value.outputTokens,
  totalTokens: totals.value.totalTokens
}));
const rangeTokenMetrics = computed<DetailMetric[]>(() => {
  const dayCount = dailyRows.value.length;
  return [
    { label: "Token 总量", value: formatNumber(totals.value.totalTokens) },
    { label: "日均 Token", value: dayCount ? formatNumber(totals.value.totalTokens / dayCount) : "-" },
    { label: "缓存命中", value: formatNullablePercent(percentOf(totals.value.cachedInputTokens, inputTokenTotal.value)) },
    { label: "输入总量", value: formatNumber(inputTokenTotal.value) },
    { label: "输出占比", value: formatNullablePercent(percentOf(totals.value.outputTokens, totals.value.totalTokens)) }
  ];
});
const selectedTokenMetrics = computed<DetailMetric[]>(() => {
  const row = selectedDailyRow.value;
  if (!row) return [];
  return [
    { label: "Token 总量", value: formatNumber(row.textTotalTokens) },
    { label: "缓存命中", value: formatNullablePercent(percentOf(row.cachedTextInputTokens, selectedInputTokenTotal.value)) },
    { label: "输入总量", value: formatNumber(selectedInputTokenTotal.value) },
    { label: "输出占比", value: formatNullablePercent(percentOf(row.textOutputTokens, row.textTotalTokens)) }
  ];
});
const rangeActivityMetrics = computed<DetailMetric[]>(() => {
  const dayCount = dailyRows.value.length;
  return [
    { label: "Turns", value: formatNumber(totals.value.turns) },
    { label: "Threads", value: formatNumber(totals.value.threads) },
    { label: "Users", value: formatNumber(totals.value.users) },
    { label: "Credits", value: formatDecimal(totals.value.credits) },
    { label: "日均 Turns", value: dayCount ? formatNumber(totals.value.turns / dayCount) : "-" },
    { label: "Token / Turn", value: totals.value.turns > 0 ? formatNumber(totals.value.totalTokens / totals.value.turns) : "-" }
  ];
});
const selectedActivityMetrics = computed<DetailMetric[]>(() => {
  const row = selectedDailyRow.value;
  if (!row) return [];
  return [
    { label: "Turns", value: formatNumber(row.turns) },
    { label: "Threads", value: formatNumber(row.threads) },
    { label: "Users", value: formatNumber(row.users) },
    { label: "Credits", value: formatDecimal(row.credits) },
    { label: "Token / Turn", value: row.turns > 0 ? formatNumber(row.textTotalTokens / row.turns) : "-" }
  ];
});
const dateOptions = computed(() => dailyRows.value.map((row) => ({
  label: row.usageDate,
  value: row.usageDate
})));
const rangeClientDistributionRows = computed<DistributionRow[]>(() => {
  const rows = clientTotalRows.value;
  const maxTokens = Math.max(...rows.map((row) => row.textTotalTokens), 0);
  return rows.map((row) => clientTotalToDistributionRow(row, maxTokens));
});
const rangeModelDistributionRows = computed<DistributionRow[]>(() => {
  const rows = modelTotalRows.value;
  const maxTurns = Math.max(...rows.map((row) => row.turns), 0);
  return rows.map((row) => modelTotalToDistributionRow(row, maxTurns));
});
const selectedClientDistributionRows = computed<DistributionRow[]>(() => {
  const rows = selectedDailyClientRows();
  const maxTokens = Math.max(...rows.map((row) => row.textTotalTokens), 0);
  return rows.map((row) => dailyClientToDistributionRow(row, maxTokens));
});
const selectedModelDistributionRows = computed<DistributionRow[]>(() => {
  const rows = selectedDailyModelRows();
  const maxTurns = Math.max(...rows.map((row) => row.turns), 0);
  return rows.map((row) => dailyModelToDistributionRow(row, maxTurns));
});
const rangeDistributionRows = computed(() => distributionChartMode.value === "client_tokens"
  ? rangeClientDistributionRows.value
  : rangeModelDistributionRows.value);
const selectedDistributionRows = computed(() => distributionChartMode.value === "client_tokens"
  ? selectedClientDistributionRows.value
  : selectedModelDistributionRows.value);
const rangeDistributionMetrics = computed<DetailMetric[]>(() => {
  if (distributionChartMode.value === "client_tokens") {
    return [
      { label: "Client 数", value: formatNumber(clientTotalRows.value.length) },
      { label: "主要 Client", value: clientTotalRows.value[0]?.clientId ?? "-" },
      { label: "Token 总量", value: formatNumber(totals.value.totalTokens) },
      { label: "Turns", value: formatNumber(totals.value.turns) }
    ];
  }

  return [
    { label: "Model 数", value: formatNumber(modelTotalRows.value.length) },
    { label: "主要 Model", value: modelTotalRows.value[0]?.model ?? "-" },
    { label: "Turns", value: formatNumber(totals.value.turns) },
    { label: "Credits", value: formatDecimal(totals.value.credits) }
  ];
});
const selectedDistributionMetrics = computed<DetailMetric[]>(() => {
  const row = selectedDailyRow.value;
  if (distributionChartMode.value === "client_tokens") {
    const rows = selectedDailyClientRows();
    return [
      { label: "日期", value: selectedDate.value ?? "-" },
      { label: "Client 数", value: formatNumber(rows.length) },
      { label: "主要 Client", value: rows[0]?.clientId ?? "-" },
      { label: "Token 总量", value: row ? formatNumber(row.textTotalTokens) : "-" }
    ];
  }

  const rows = selectedDailyModelRows();
  return [
    { label: "日期", value: selectedDate.value ?? "-" },
    { label: "Model 数", value: formatNumber(rows.length) },
    { label: "主要 Model", value: rows[0]?.model ?? "-" },
    { label: "Turns", value: row ? formatNumber(row.turns) : "-" }
  ];
});

watch(
  dailyRows,
  (rows) => {
    if (!rows.length) {
      selectedDate.value = null;
      return;
    }
    if (!selectedDate.value || !rows.some((row) => row.usageDate === selectedDate.value)) {
      selectedDate.value = rows[rows.length - 1]?.usageDate ?? null;
    }
  },
  { immediate: true }
);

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
    topN: null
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

function reportDailyToActivityRow(row: ReportDailyUsageTotal): DailyActivityChartRow {
  return {
    date: row.usageDate,
    turns: row.turns,
    threads: row.threads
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

function selectedDailyClientRows(): ReportDailyClientUsageTotal[] {
  if (!selectedDate.value) return [];
  return dailyClientRows.value.filter((row) => row.usageDate === selectedDate.value);
}

function selectedDailyModelRows(): ReportDailyModelUsageTotal[] {
  if (!selectedDate.value) return [];
  return dailyModelRows.value.filter((row) => row.usageDate === selectedDate.value);
}

function clientTotalToDistributionRow(row: ReportClientUsageTotal, maxTokens: number): DistributionRow {
  return {
    key: row.clientId,
    label: row.clientId,
    valueLabel: formatCompact(row.textTotalTokens),
    detail: `${formatNumber(row.days)} 天 · ${formatCompact(row.turns)} turns · ${formatDecimal(row.credits)} credits`,
    percent: percentForBar(row.textTotalTokens, maxTokens),
    color: TOKEN_COLORS.uncached,
    segments: buildTokenSegments({
      uncachedInputTokens: row.uncachedTextInputTokens,
      cachedInputTokens: row.cachedTextInputTokens,
      outputTokens: row.textOutputTokens,
      totalTokens: row.textTotalTokens
    })
  };
}

function modelTotalToDistributionRow(row: ReportModelUsageTotal, maxTurns: number): DistributionRow {
  return {
    key: row.model,
    label: row.model,
    valueLabel: `${formatCompact(row.turns)} turns`,
    detail: `${formatNumber(row.days)} 天 · ${formatCompact(row.threads)} threads · ${formatDecimal(row.credits)} credits`,
    percent: percentForBar(row.turns, maxTurns),
    color: TOKEN_COLORS.model
  };
}

function dailyClientToDistributionRow(row: ReportDailyClientUsageTotal, maxTokens: number): DistributionRow {
  return {
    key: `${row.usageDate}:${row.clientId}`,
    label: row.clientId,
    valueLabel: formatCompact(row.textTotalTokens),
    detail: `${formatCompact(row.turns)} turns · ${formatCompact(row.threads)} threads · ${formatDecimal(row.credits)} credits`,
    percent: percentForBar(row.textTotalTokens, maxTokens),
    color: TOKEN_COLORS.uncached,
    segments: buildTokenSegments({
      uncachedInputTokens: row.uncachedTextInputTokens,
      cachedInputTokens: row.cachedTextInputTokens,
      outputTokens: row.textOutputTokens,
      totalTokens: row.textTotalTokens
    })
  };
}

function dailyModelToDistributionRow(row: ReportDailyModelUsageTotal, maxTurns: number): DistributionRow {
  return {
    key: `${row.usageDate}:${row.model}`,
    label: row.model,
    valueLabel: `${formatCompact(row.turns)} turns`,
    detail: `${formatCompact(row.threads)} threads · ${formatDecimal(row.credits)} credits`,
    percent: percentForBar(row.turns, maxTurns),
    color: TOKEN_COLORS.model
  };
}

function buildTokenSegments(tokens: {
  uncachedInputTokens: number;
  cachedInputTokens: number;
  outputTokens: number;
  totalTokens: number;
}): TokenSegment[] {
  const total = Math.max(tokens.totalTokens, tokens.uncachedInputTokens + tokens.cachedInputTokens + tokens.outputTokens);

  return [
    {
      key: "uncached",
      label: "非缓存输入",
      valueLabel: formatCompact(tokens.uncachedInputTokens),
      percent: percentForBar(tokens.uncachedInputTokens, total),
      color: TOKEN_COLORS.uncached
    },
    {
      key: "cached",
      label: "缓存输入",
      valueLabel: formatCompact(tokens.cachedInputTokens),
      percent: percentForBar(tokens.cachedInputTokens, total),
      color: TOKEN_COLORS.cached
    },
    {
      key: "output",
      label: "输出",
      valueLabel: formatCompact(tokens.outputTokens),
      percent: percentForBar(tokens.outputTokens, total),
      color: TOKEN_COLORS.output
    }
  ];
}

function segmentStyle(segment: TokenSegment): Record<string, string> {
  return {
    backgroundColor: segment.color,
    width: `${segment.percent}%`
  };
}

function distributionFillStyle(row: DistributionRow): Record<string, string> {
  const style: Record<string, string> = {
    width: `${row.percent}%`
  };
  if (!row.segments?.length) {
    style.backgroundColor = row.color;
  }
  return style;
}

function percentForBar(value: number, total: number): number {
  if (total <= 0 || !Number.isFinite(value) || !Number.isFinite(total)) return 0;
  return Math.max(0, Math.min(100, value / total * 100));
}

function percentOf(value: number, total: number): number | null {
  if (total <= 0) return null;
  return value / total * 100;
}

function selectDailyChartPoint(point: ChartClickPoint): void {
  const byName = typeof point.name === "string"
    ? dailyRows.value.find((row) => row.usageDate === point.name)
    : null;
  const byIndex = point.dataIndex !== null ? dailyRows.value[point.dataIndex] : null;
  const nextDate = byName?.usageDate ?? byIndex?.usageDate ?? null;
  if (nextDate) selectedDate.value = nextDate;
}

function reportRangeLabel(range: { fromDate: string | null; toDate: string | null }): string {
  return `${range.fromDate ?? "最早"} - ${range.toDate ?? "最新"}`;
}
</script>

<style scoped>
.report-page {
  min-width: 0;
}

.report-toolbar,
.surface-card {
  border: 1px solid rgba(152, 162, 179, 0.28);
}

.toolbar-layout {
  align-items: flex-end;
  display: flex;
  gap: 16px;
  justify-content: space-between;
}

.toolbar-title {
  min-width: 220px;
}

.toolbar-title strong {
  display: block;
  font-size: 1.05rem;
}

.toolbar-title p {
  color: #667085;
  margin-top: 3px;
}

.toolbar-actions {
  align-items: flex-end;
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
  justify-content: flex-end;
}

.toolbar-actions :deep(.n-form-item) {
  margin-bottom: 0;
}

.toolbar-actions :deep(.n-date-picker) {
  width: 148px;
}

.summary-card {
  background: #fff;
  border: 1px solid rgba(152, 162, 179, 0.28);
  border-radius: 8px;
  box-shadow: 0 10px 24px rgba(16, 24, 40, 0.05);
  display: grid;
  gap: 5px;
  min-width: 0;
  padding: 13px 14px;
}

.summary-card span,
.summary-card em,
.rank-main span,
.composition-row,
.detail-row,
.day-detail-head span,
.day-selector span {
  color: #667085;
  font-size: 0.8rem;
  font-style: normal;
}

.summary-card strong {
  color: #111827;
  font-size: 1.18rem;
  overflow: hidden;
  text-overflow: ellipsis;
}

.composition-bar {
  background: #eef2f7;
  border: 1px solid rgba(152, 162, 179, 0.24);
  border-radius: 999px;
  display: flex;
  height: 18px;
  overflow: hidden;
}

.composition-segment,
.rank-bar-segment {
  display: block;
  min-width: 0;
}

.composition-list {
  display: grid;
  gap: 11px;
  margin-top: 16px;
}

.composition-list.compact {
  gap: 9px;
  margin-top: 12px;
}

.composition-row {
  align-items: center;
  display: grid;
  gap: 9px;
  grid-template-columns: auto minmax(0, 1fr) auto;
}

.composition-row strong {
  color: #1f2937;
  font-size: 0.82rem;
}

.composition-dot {
  border-radius: 999px;
  height: 9px;
  width: 9px;
}

.rank-list {
  display: grid;
  gap: 2px;
}

.report-tabs :deep(.n-tabs-nav) {
  margin-bottom: 14px;
}

.analysis-layout {
  display: grid;
  gap: 16px;
}

.mode-switch {
  display: flex;
  gap: 6px;
}

.day-select {
  width: 150px;
}

.rank-row {
  display: grid;
  gap: 8px 12px;
  grid-template-columns: minmax(0, 1fr) auto;
  padding: 10px 0;
}

.rank-row + .rank-row {
  border-top: 1px solid rgba(152, 162, 179, 0.18);
}

.rank-main {
  display: grid;
  gap: 2px;
  min-width: 0;
}

.rank-main strong {
  color: #1f2937;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rank-value {
  color: #1f2937;
  font-size: 0.88rem;
  white-space: nowrap;
}

.rank-bar-track {
  background: #eef2f7;
  border-radius: 999px;
  grid-column: 1 / -1;
  height: 8px;
  overflow: hidden;
}

.rank-bar-fill {
  border-radius: 999px;
  height: 100%;
}

.rank-bar-fill.segmented {
  display: flex;
  overflow: hidden;
}

.detail-rank-list {
  margin-top: 12px;
}

.day-detail-head {
  display: grid;
  gap: 3px;
  margin-bottom: 12px;
}

.day-detail-head strong {
  color: #111827;
  font-size: 1.16rem;
}

.detail-list {
  display: grid;
  margin-top: 12px;
}

.detail-list.prominent {
  margin-top: 0;
}

.detail-row {
  align-items: center;
  border-top: 1px solid rgba(152, 162, 179, 0.18);
  display: grid;
  gap: 12px;
  grid-template-columns: minmax(0, 1fr) auto;
  min-height: 38px;
}

.detail-list.prominent .detail-row:first-child,
.detail-list:not(.prominent) .detail-row:first-child {
  border-top: 0;
}

.detail-row strong {
  color: #1f2937;
  font-size: 0.94rem;
}

@media (max-width: 900px) {
  .toolbar-layout {
    align-items: stretch;
    display: grid;
  }

  .toolbar-actions {
    justify-content: flex-start;
  }
}
</style>
