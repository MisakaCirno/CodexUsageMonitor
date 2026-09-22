<template>
  <div class="statistics-panel">
    <n-card :bordered="false" class="surface-card">
      <template #header>Token 与开销统计</template>
      <template #header-extra><n-tag :bordered="false" size="small">本地 JSONL</n-tag></template>
      <p class="stats-description">按实际模型汇总输入、缓存与输出用量，支持查看主任务和所有层级子代理。首次扫描需要读取本地日志，之后自动复用未变化的文件。</p>
      <section class="current-period-entry" aria-label="按当前周期统计">
        <strong>按当前周期统计本机 Token、费用与账号参考占比</strong>
        <p class="stats-muted">点击下方按钮即可统计当前额度或订阅周期，包含全部本地任务、归档和子代理。一次扫描同时生成所有周期的结果，账号占比按已结束的完整日期对比。</p>
        <n-space>
          <n-button v-if="showFiveHourEntry" type="primary" secondary :disabled="loading" @click="openCurrentPeriod('5h')">当前 5h</n-button>
          <n-button type="primary" secondary :disabled="loading" @click="openCurrentPeriod('7d')">当前 7d</n-button>
          <n-button type="primary" secondary :disabled="loading" @click="openCurrentPeriod('subscription')">当前订阅周期</n-button>
        </n-space>
        <p v-if="fiveHourDisabled" class="stats-muted">当前未启用 5h 额度，已隐藏对应入口。</p>
      </section>
      <div class="custom-filter-heading">自选时间与任务范围</div>
      <div class="stats-filters">
        <label>时间范围<n-select v-model:value="period" :options="periodOptions" :disabled="loading" /></label>
        <label class="task-filter">任务范围<n-select v-model:value="threadId" :options="threadOptions" filterable clearable placeholder="全部本地任务" :disabled="loading" /></label>
        <label class="stats-switch"><n-switch v-model:value="includeArchived" :disabled="loading" />包含归档</label>
        <label class="stats-switch"><n-switch v-model:value="includeDescendants" :disabled="loading || !threadId" />包含子代理</label>
      </div>
      <n-date-picker v-if="period === 'custom'" v-model:value="customRange" type="daterange" clearable :disabled="loading" class="date-range" />
      <n-space align="center" class="stats-actions">
        <n-button type="primary" :loading="loading" @click="scan()">{{ report ? '更新统计' : '开始统计' }}</n-button>
        <n-button v-if="loading" :disabled="cancelling" @click="cancel">{{ cancelling ? '正在取消…' : '取消扫描' }}</n-button>
        <span v-if="dirty && !loading && !selectedPeriod" class="stats-muted">点击更新统计应用上方的自选筛选。</span>
      </n-space>
      <div v-if="loading" class="scan-progress" role="status" aria-live="polite">
        <n-progress type="line" :percentage="progressPercent" :indicator-placement="'inside'" :processing="true" />
        <span>已扫描 {{ formatNumber(progress.completedFiles) }} / {{ formatNumber(progress.totalFiles) }} 个文件 · 缓存命中 {{ formatNumber(progress.cachedFiles) }}</span>
      </div>
      <n-alert v-if="error" type="error" :show-icon="false" class="stats-alert">{{ error }}</n-alert>
    </n-card>

    <template v-if="report && detailReport">
      <CodexAccountShare v-if="report.accountLifetimeShare" :share="report.accountLifetimeShare" title="本机全部日志 / 账号累计 Token · 参考比值" />
      <CodexPeriodCards :periods="report.periods" :selected-key="selectedPeriodKey" :loading="loading" @select="openCurrentPeriod" />
      <div class="stats-result-heading"><strong>{{ selectedPeriod ? `${selectedPeriod.boundary.label} · 明细 · 全部本地任务（含归档）` : appliedLabel }}</strong><span>{{ formatFullDateTime(report.generatedAtMs) }} · {{ (report.elapsedMs / 1000).toFixed(1) }} 秒</span></div>
      <n-space v-if="selectedPeriod" align="center">
        <n-button size="small" @click="selectedPeriodKey = null">返回自选范围统计</n-button>
        <span class="stats-muted">{{ formatFullDateTime(selectedPeriod.boundary.startAtMs!) }} 至 {{ formatFullDateTime(selectedPeriod.boundary.countedUntilMs) }}<template v-if="selectedPeriod.boundary.precision === 'sample_interval'"> · 边界待确认用量未计入以下明细</template></span>
      </n-space>
      <div class="stats-metrics">
        <div class="stats-metric"><span>总 Token</span><strong>{{ formatNumber(detailReport.totals.usage.totalTokens) }}</strong><small>{{ formatNumber(detailReport.totals.eventCount) }} 条有效用量记录</small></div>
        <div class="stats-metric"><span>API 等价开销 · USD</span><strong>{{ costLabel(detailReport.totals) }}</strong><small>{{ detailReport.totals.unpricedEvents ? `${formatNumber(detailReport.totals.unpricedTokens)} token 尚未定价` : '已为全部有效用量匹配价格' }}</small></div>
        <div class="stats-metric"><span>主任务自身</span><strong>{{ formatNumber(detailReport.mainTotals.usage.totalTokens) }}</strong><small>{{ costLabel(detailReport.mainTotals) }}</small></div>
        <div class="stats-metric"><span>子代理自身</span><strong>{{ formatNumber(detailReport.subagentTotals.usage.totalTokens) }}</strong><small>{{ costLabel(detailReport.subagentTotals) }} · 已包含在总计中</small></div>
      </div>
      <n-card :bordered="false" class="surface-card">
        <div class="token-breakdown">
          <div><span>普通输入</span><strong>{{ formatNumber(uncachedTokens) }}</strong></div>
          <div><span>缓存读取</span><strong>{{ formatNumber(detailReport.totals.usage.cachedInputTokens) }}</strong></div>
          <div><span>缓存写入</span><strong>{{ formatNumber(detailReport.totals.usage.cacheWriteInputTokens) }}</strong></div>
          <div><span>输出</span><strong>{{ formatNumber(detailReport.totals.usage.outputTokens) }}</strong></div>
          <div><span>其中推理输出</span><strong>{{ formatNumber(detailReport.totals.usage.reasoningOutputTokens) }}</strong></div>
        </div>
        <p class="stats-muted">推理 token 已包含在输出中。费用为当前标准 API 单价下的等价估算，不代表订阅账单或 5h / 7d 额度扣减；不含工具、图片等单独收费项目。</p>
      </n-card>

      <n-card :bordered="false" class="surface-card">
        <n-tabs type="line" animated>
          <n-tab-pane name="models" tab="按模型">
            <n-data-table :columns="modelColumns" :data="detailReport.models" :row-key="modelKey" :scroll-x="1100" :pagination="{ pageSize: 12 }" :bordered="false" />
            <p class="stats-muted">新模型采用 {{ report.pricingDate }} 的 OpenAI Standard 价格；超过 272k 输入的单次请求按长上下文费率估算。其他模型仅匹配同名本地价格配置，未识别模型保留为未定价。服务层级与历史折扣不在此估算中。</p>
            <a :href="report.pricingUrl" target="_blank" rel="noreferrer" class="pricing-link">查看价格来源</a>
          </n-tab-pane>
          <n-tab-pane name="days" tab="按日">
            <div v-if="detailReport.days.length" class="daily-bars" aria-label="每日 token 用量">
              <n-tooltip v-for="day in chartDays" :key="day.date">
                <template #trigger><div class="daily-bar-item"><div class="daily-bar" :style="{ height: `${Math.max(2, day.totals.usage.totalTokens / maxDailyTokens * 100)}%` }" /><span>{{ day.date.slice(5) }}</span></div></template>
                {{ day.date }} · {{ formatNumber(day.totals.usage.totalTokens) }} token · {{ costLabel(day.totals) }}
              </n-tooltip>
            </div>
            <p class="stats-muted">按扫描时所在时区划分日期；图表展示最近 30 个有记录的日期，表格包含完整结果。</p>
            <n-data-table :columns="dayColumns" :data="detailReport.days" :row-key="(row: CodexDailyStatistics) => row.date" :pagination="{ pageSize: 14 }" :bordered="false" />
          </n-tab-pane>
          <n-tab-pane name="threads" tab="任务与子代理">
            <n-input v-model:value="threadSearch" placeholder="搜索任务标题或 ID" clearable class="thread-search" />
            <p class="stats-muted">此表列出当前筛选范围内的任务。含子代理列递归汇总所有后代，各行有重叠，不能相加；顶部总计只累计每个任务自身一次。点击任务标题可筛选该任务。</p>
            <n-data-table :columns="threadColumns" :data="visibleThreads" :row-key="(row: CodexThreadStatistics) => row.id" :scroll-x="1000" :pagination="{ pageSize: 15 }" :bordered="false" />
          </n-tab-pane>
          <n-tab-pane name="quality" tab="数据完整性">
            <div class="quality-grid">
              <div v-for="item in qualityItems" :key="item.label"><span>{{ item.label }}</span><strong>{{ formatNumber(item.value) }}</strong></div>
            </div>
            <p class="stats-muted">计数质量覆盖所选任务的完整日志，时间筛选只作用于有效用量。重复累计值与分叉继承记录不计入总计；累计回退优先使用该次用量。首次出现的大额历史基线不计入当前任务，也不套用当前模型价格。</p>
            <p class="stats-muted">没有时间戳的用量仅在「全部时间」中计入。缓存按文件大小、修改时间及解析版本校验；扫描期间仍在写入的文件不缓存。统计仅覆盖本机现有日志。</p>
            <ul v-if="report.warnings.length" class="stats-warnings"><li v-for="warning in report.warnings" :key="warning">{{ warning }}</li></ul>
            <p class="stats-muted stats-path">数据目录：{{ report.codexHome }}</p>
          </n-tab-pane>
        </n-tabs>
      </n-card>
      <n-alert v-if="hasQualityIssues" type="warning" :show-icon="false">部分日志存在缺失、计数回退或无法归属的记录；费用中可能有未定价部分。请查看「数据完整性」了解覆盖范围。</n-alert>
    </template>
    <n-empty v-else-if="!loading" description="点击上方「当前 7d」或「当前订阅周期」开始统计，也可以自选时间与任务。" class="stats-empty" />
  </div>
</template>

<script setup lang="ts">
import { computed, h, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import { NAlert, NButton, NCard, NDataTable, NDatePicker, NEmpty, NInput, NProgress, NSelect, NSpace, NSwitch, NTabPane, NTabs, NTag, NTooltip, type DataTableColumns } from "naive-ui";
import * as backend from "../backend";
import CodexPeriodCards from './CodexPeriodCards.vue';
import CodexAccountShare from './CodexAccountShare.vue';
import { formatError, formatFullDateTime, formatNumber } from "../formatters";
import type { CodexDailyStatistics, CodexModelStatistics, CodexScanProgress, CodexStatisticsReport, CodexStatisticsRequest, CodexThreadStatistics, CodexUsageTotals, MiniUsageSummary } from "../types";

const period = ref("7d");
const customRange = ref<[number, number] | null>(null);
const exactRange = ref<[number, number] | null>(null);
const selectedPeriodKey = ref<string | null>(null);
const threadId = ref<string | null>(null);
const includeArchived = ref(true);
const includeDescendants = ref(true);
const threadSearch = ref("");
const loading = ref(false);
const cancelling = ref(false);
const error = ref("");
const report = ref<CodexStatisticsReport | null>(null);
const miniUsage = ref<MiniUsageSummary | null>(null);
const fiveHourDisabled = computed(() => {
  const saved = report.value?.periods.find(p => p.boundary.key === '5h');
  return saved ? saved.boundary.status === 'disabled' : miniUsage.value?.quotaMode === 'weekly_only';
});
const showFiveHourEntry = computed(() => {
  const saved = report.value?.periods.find(p => p.boundary.key === '5h');
  return saved ? saved.boundary.status !== 'disabled' : miniUsage.value?.windows.some(w => w.windowKey === '5h' && w.availability === 'available');
});
const selectedPeriod = computed(() => report.value?.periods.find(p => p.boundary.key === selectedPeriodKey.value && p.boundary.status === 'active') ?? null);
const detailReport = computed(() => selectedPeriod.value ?? report.value);
const appliedKey = ref("");
const appliedLabel = ref("");
const progress = ref<CodexScanProgress>({ completedFiles: 0, totalFiles: 0, cachedFiles: 0 });
const periodOptions = computed(() => [{ label: "今天", value: "today" }, { label: "近 7 天", value: "7d" }, { label: "近 30 天", value: "30d" }, { label: "全部时间", value: "all" }, { label: "自定义日期", value: "custom" }, ...(exactRange.value ? [{ label: '所选周期（精确时间）', value: 'exact' }] : [])]);
const filterKey = computed(() => JSON.stringify([period.value, customRange.value, exactRange.value, threadId.value, includeArchived.value, includeDescendants.value]));
const dirty = computed(() => !!report.value && filterKey.value !== appliedKey.value);
const threadOptions = computed(() => (report.value?.threads ?? []).map(t => ({ label: `${t.isSubagent ? '子代理 · ' : ''}${t.title} · ${t.id.slice(0, 8)}`, value: t.id })));
const progressPercent = computed(() => progress.value.totalFiles ? Math.round(progress.value.completedFiles / progress.value.totalFiles * 100) : 0);
const uncachedTokens = computed(() => { const u = detailReport.value?.totals.usage; return u ? Math.max(0, u.inputTokens - u.cachedInputTokens - u.cacheWriteInputTokens) : 0; });
const chartDays = computed(() => (detailReport.value?.days ?? []).filter(d => d.date !== "日期未知").slice(-30));
const maxDailyTokens = computed(() => Math.max(1, ...chartDays.value.map(d => d.totals.usage.totalTokens)));
const visibleThreads = computed(() => (detailReport.value?.threads ?? []).filter(t => t.inScope && (t.own.eventCount || t.tree.eventCount)).filter(t => `${t.title} ${t.id}`.toLowerCase().includes(threadSearch.value.toLowerCase())));
const qualityItems = computed(() => {
  const r = report.value;
  const d = detailReport.value;
  if (!r || !d) return [];
  return [
    { label: '扫描文件', value: r.scannedFiles }, { label: '缓存命中', value: r.cachedFiles },
    { label: '发现任务', value: r.discoveredThreads }, { label: '纳入任务', value: d.includedThreads },
    { label: '读取失败文件', value: r.failedFiles }, { label: '扫描期间变化的文件', value: r.unstableFiles },
    { label: '同任务重复文件', value: r.duplicateFiles }, { label: '索引中缺少日志的任务', value: r.missingRollouts },
    { label: '已去除重复事件', value: d.quality.duplicateEvents }, { label: '已去除继承事件', value: d.quality.inheritedEvents },
    { label: '累计计数回退', value: d.quality.counterResets }, { label: '缺少有效用量的事件', value: d.quality.missingUsageEvents },
    { label: '无法解析的行', value: d.quality.invalidLines }, { label: '未归入当前任务的历史基线 token', value: d.quality.unallocatedBaselineTokens },
    { label: '无法归属模型的事件', value: d.quality.unattributedEvents }, { label: '缺少时间戳的事件', value: d.undatedEvents }
  ];
});
const hasQualityIssues = computed(() => { const r = report.value; const d = detailReport.value; return !!r && !!d && !!(r.failedFiles + r.missingRollouts + d.undatedEvents + d.quality.counterResets + d.quality.missingUsageEvents + d.quality.invalidLines + d.quality.unallocatedBaselineTokens + d.totals.unpricedEvents); });

function dollars(value: number) { return new Intl.NumberFormat("en-US", { style: "currency", currency: "USD", minimumFractionDigits: 2, maximumFractionDigits: 4 }).format(value); }
function costLabel(totals: CodexUsageTotals) {
  if (totals.unpricedEvents && totals.unpricedEvents === totals.eventCount) return "未定价";
  return `${dollars(totals.costUsd)}${totals.unpricedEvents ? ' + 未定价' : ''}`;
}
function modelKey(row: CodexModelStatistics) { return `${row.model}:${row.reasoningEffort ?? ''}`; }
const modelColumns: DataTableColumns<CodexModelStatistics> = [
  { title: '模型 / 推理级别', key: 'model', width: 210, fixed: 'left', render: r => h('div', [h('strong', r.model), h('div', { class: 'stats-muted' }, r.reasoningEffort ?? '未记录')]) },
  { title: '输入', key: 'input', sorter: (a,b) => a.totals.usage.inputTokens - b.totals.usage.inputTokens, render: r => formatNumber(r.totals.usage.inputTokens) },
  { title: '缓存读取', key: 'cached', render: r => formatNumber(r.totals.usage.cachedInputTokens) },
  { title: '缓存写入', key: 'write', render: r => formatNumber(r.totals.usage.cacheWriteInputTokens) },
  { title: '输出', key: 'output', render: r => formatNumber(r.totals.usage.outputTokens) },
  { title: '总 Token', key: 'total', sorter: (a,b) => a.totals.usage.totalTokens - b.totals.usage.totalTokens, render: r => formatNumber(r.totals.usage.totalTokens) },
  { title: '等价开销 (USD)', key: 'cost', width: 185, render: r => h(NTooltip, {}, { trigger: () => h('span', costLabel(r.totals)), default: () => r.price ? `${r.price.source}；每百万 token：输入 $${r.price.input} / 缓存读 $${r.price.cachedInput} / 缓存写 ${r.price.cacheWrite === null ? '未知' : '$' + r.price.cacheWrite} / 输出 $${r.price.output}；长上下文 ${r.longContextEvents} 次` : '未匹配模型价格，未计入已知费用' }) }
];
const dayColumns: DataTableColumns<CodexDailyStatistics> = [
  { title: '日期', key: 'date', sorter: 'default' },
  { title: '总 Token', key: 'total', render: r => formatNumber(r.totals.usage.totalTokens), sorter: (a,b) => a.totals.usage.totalTokens-b.totals.usage.totalTokens },
  { title: '用量记录', key: 'events', render: r => formatNumber(r.totals.eventCount) },
  { title: '等价开销 (USD)', key: 'cost', render: r => costLabel(r.totals) }
];
const threadColumns: DataTableColumns<CodexThreadStatistics> = [
  { title: '任务', key: 'title', width: 330, ellipsis: { tooltip: true }, render: r => h(NButton, { text: true, type: 'primary', onClick: () => focusThread(r.id) }, { default: () => `${r.isSubagent ? '↳ ' : ''}${r.title}` }) },
  { title: '类型', key: 'kind', width: 110, render: r => `${r.isSubagent ? '子代理' : r.forkedFromId ? '分叉任务' : '主任务'}${r.archived ? ' · 归档' : ''}` },
  { title: '自身 Token', key: 'own', sorter: (a,b) => a.own.usage.totalTokens-b.own.usage.totalTokens, render: r => formatNumber(r.own.usage.totalTokens) },
  { title: '含子代理 Token', key: 'tree', sorter: (a,b) => a.tree.usage.totalTokens-b.tree.usage.totalTokens, render: r => formatNumber(r.tree.usage.totalTokens) },
  { title: '后代数', key: 'descendantCount', width: 90 },
  { title: '自身 / 含子代理开销', key: 'cost', width: 220, render: r => `${costLabel(r.own)} / ${costLabel(r.tree)}` }
];

function focusThread(id: string) {
  const boundary = selectedPeriod.value?.boundary;
  if (boundary?.startAtMs !== null && boundary?.startAtMs !== undefined) {
    exactRange.value = [boundary.startAtMs, boundary.countedUntilMs];
    period.value = 'exact';
    includeArchived.value = true;
  }
  threadId.value = id;
  selectedPeriodKey.value = null;
}

async function openCurrentPeriod(key: string) {
  if (loading.value) return;
  if (!report.value) await scan(key);
  const item = report.value?.periods.find(p => p.boundary.key === key);
  if (!item || item.boundary.status === 'disabled') return;
  selectedPeriodKey.value = item.boundary.status === 'active' ? key : null;
  await nextTick();
  document.querySelector('.period-section')?.scrollIntoView({ behavior: 'smooth', block: 'start' });
}

async function scan(currentPeriodKey: string | null = null) {
  if (loading.value) return;
  error.value = '';
  if (!currentPeriodKey && period.value === 'custom' && !customRange.value) { error.value = '请选择开始和结束日期'; return; }
  const today = new Date(); today.setHours(0,0,0,0);
  let startAtMs: number | null = null;
  let endAtMs: number | null = null;
  if (currentPeriodKey) {
    // Period shortcuts operate on all local tasks, independently of draft filters.
  } else if (period.value === 'exact' && exactRange.value) {
    [startAtMs, endAtMs] = exactRange.value;
  } else if (period.value === 'custom' && customRange.value) {
    startAtMs = customRange.value[0]; const end = new Date(customRange.value[1]); end.setDate(end.getDate()+1); endAtMs = end.getTime();
  } else if (period.value !== 'all') {
    const start = new Date(today); start.setDate(start.getDate() - (period.value === '30d' ? 29 : period.value === '7d' ? 6 : 0));
    startAtMs = start.getTime(); const end = new Date(today); end.setDate(end.getDate()+1); endAtMs = end.getTime();
  }
  const request: CodexStatisticsRequest = { startAtMs, endAtMs, threadId: currentPeriodKey ? null : threadId.value, includeDescendants: currentPeriodKey ? true : includeDescendants.value, includeArchived: currentPeriodKey ? true : includeArchived.value, utcOffsetMinutes: -new Date().getTimezoneOffset() };
  const timeLabel = period.value === 'exact' && exactRange.value ? `${formatFullDateTime(exactRange.value[0])} 至 ${formatFullDateTime(exactRange.value[1])}` : periodOptions.value.find(p => p.value === period.value)?.label;
  const label = currentPeriodKey ? '全部时间 · 全部本地任务 · 含归档' : `${timeLabel} · ${threadId.value ? report.value?.threads.find(t => t.id === threadId.value)?.title ?? threadId.value : '全部本地任务'}${threadId.value ? includeDescendants.value ? '（含子代理）' : '（仅自身）' : ''}${includeArchived.value ? ' · 含归档' : ' · 未归档'}`;
  const key = currentPeriodKey ? 'current-periods' : filterKey.value;
  loading.value = true; cancelling.value = false;
  progress.value = { completedFiles: 0, totalFiles: 0, cachedFiles: 0 };
  try {
    report.value = await backend.getCodexStatistics(request, value => { progress.value = value; });
    selectedPeriodKey.value = report.value.periods.some(p => p.boundary.key === currentPeriodKey && p.boundary.status === 'active') ? currentPeriodKey : null;
    appliedKey.value = key; appliedLabel.value = label;
  } catch (e) { error.value = formatError(e); }
  finally { loading.value = false; cancelling.value = false; }
}
async function cancel() {
  cancelling.value = true;
  try { await backend.cancelCodexStatistics(); }
  catch (e) { error.value = formatError(e); cancelling.value = false; }
}
onBeforeUnmount(() => { if (loading.value) void backend.cancelCodexStatistics().catch(() => {}); });
onMounted(() => { void backend.getMiniUsage().then(value => { miniUsage.value = value; }).catch(() => {}); });
</script>

<style scoped>
.statistics-panel { display: grid; grid-template-columns: minmax(0, 1fr); gap: 16px; min-width: 0; }
.statistics-panel > * { min-width: 0; }
.stats-description, .stats-muted { color: var(--text-secondary, #7a8596); font-size: 12px; line-height: 1.7; }
.stats-description { margin: 0 0 18px; font-size: 13px; }
.current-period-entry { padding: 16px; margin-bottom: 20px; border: 1px solid var(--border-color, #dfe4ed); border-radius: 10px; }
.current-period-entry > strong { font-size: 14px; }
.current-period-entry p { margin: 8px 0 12px; }
.current-period-entry p:last-child { margin-bottom: 0; }
.custom-filter-heading { margin-bottom: 12px; font-size: 13px; font-weight: 600; }
.stats-filters { display: flex; align-items: end; flex-wrap: wrap; gap: 16px; }
.stats-filters > label { display: grid; gap: 8px; min-width: 130px; font-size: 12px; }
.stats-filters .task-filter { flex: 1; min-width: 240px; }
.stats-filters .stats-switch { display: flex; align-items: center; min-width: auto; min-height: 34px; gap: 8px; }
.date-range { max-width: 400px; margin-top: 14px; }
.stats-actions { margin-top: 18px; }
.scan-progress { display: grid; gap: 8px; margin-top: 18px; font-size: 12px; }
.stats-alert { margin-top: 14px; }
.stats-result-heading { display: flex; gap: 12px; justify-content: space-between; flex-wrap: wrap; font-size: 12px; }
.stats-result-heading span { color: var(--text-secondary, #7a8596); }
.stats-metrics { display: grid; grid-template-columns: repeat(4, minmax(0,1fr)); gap: 14px; }
.stats-metric { display: grid; align-content: start; gap: 8px; border: 1px solid var(--border-color, #dfe4ed); border-radius: 12px; padding: 20px; }
.stats-metric > span, .stats-metric small { color: var(--text-secondary, #7a8596); font-size: 12px; }
.stats-metric strong { font-size: clamp(18px, 2vw, 28px); font-variant-numeric: tabular-nums; overflow-wrap: anywhere; }
.token-breakdown { display: grid; grid-template-columns: repeat(5,minmax(0,1fr)); gap: 18px; }
.token-breakdown > div, .quality-grid > div { display: grid; gap: 7px; }
.token-breakdown span, .quality-grid span { color: var(--text-secondary, #7a8596); font-size: 12px; }
.token-breakdown strong { font-size: 17px; font-variant-numeric: tabular-nums; }
.quality-grid { display: grid; grid-template-columns: repeat(4,minmax(0,1fr)); gap: 20px; margin: 12px 0 24px; }
.stats-warnings, .stats-path { overflow-wrap: anywhere; }
.stats-warnings { padding-left: 20px; line-height: 1.8; }
.stats-empty { padding: 50px; }
.thread-search { max-width: 380px; margin: 6px 0 12px; }
.pricing-link { font-size: 12px; color: #5087e6; }
.daily-bars { display: flex; gap: 6px; height: 170px; padding: 16px 0 28px; overflow: hidden; }
.daily-bar-item { position: relative; display: flex; align-items: end; flex: 1; height: 100%; min-width: 10px; }
.daily-bar { background: #5087e6; border-radius: 4px 4px 0 0; width: 100%; opacity: .85; }
.daily-bar-item:hover .daily-bar { opacity: 1; }
.daily-bar-item > span { position: absolute; top: 100%; margin-top: 7px; left: 50%; transform: translateX(-50%); font-size: 10px; white-space: nowrap; color: var(--text-secondary, #7a8596); }
@media (max-width: 1100px) { .stats-metrics, .quality-grid { grid-template-columns: repeat(2,minmax(0,1fr)); } .token-breakdown { grid-template-columns: repeat(3,minmax(0,1fr)); } }
</style>
