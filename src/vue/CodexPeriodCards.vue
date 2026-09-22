<template>
  <section class="period-section" aria-label="本机当前周期用量">
    <div class="period-heading"><strong>本机当前周期用量</strong><span>全部本地任务 · 含归档与所有子代理</span></div>
    <p class="period-description">周期相互重叠，不能相加。以下用量按当前额度与订阅时间对齐，包含本机现有日志；金额为 API 等价估算。</p>
    <div class="period-cards">
      <article v-for="item in visiblePeriods" :key="item.boundary.key" class="period-card" :class="{ selected: selectedKey === item.boundary.key }">
        <div class="period-title"><h3>{{ item.boundary.label }}</h3><n-tag size="small" :bordered="false" :type="item.boundary.status === 'active' ? 'info' : 'warning'">{{ statusLabel(item) }}</n-tag></div>
        <template v-if="item.boundary.status === 'active'">
          <div class="period-total"><strong>{{ formatNumber(item.totals.usage.totalTokens) }}</strong><span>{{ item.boundary.precision === 'sample_interval' ? '可确认 Token' : 'Token' }}</span></div>
          <div class="period-cost">{{ costLabel(item.totals) }} <small>USD 等价开销</small></div>
          <div class="period-roles"><span>主任务 {{ formatNumber(item.mainTotals.usage.totalTokens) }}</span><span>子代理 {{ formatNumber(item.subagentTotals.usage.totalTokens) }}</span></div>
          <div class="period-roles"><span>{{ costLabel(item.mainTotals) }}</span><span>{{ costLabel(item.subagentTotals) }}</span></div>
          <p v-if="item.totals.unpricedEvents" class="period-note">其中 {{ formatNumber(item.totals.unpricedTokens) }} Token 未匹配价格。</p>
          <p v-if="item.boundary.precision === 'sample_interval'" class="period-uncertain">另有 {{ formatNumber(item.uncertainTotals.usage.totalTokens) }} Token · {{ costLabel(item.uncertainTotals) }} 处于重置边界，归属待确认。</p>
          <CodexAccountShare v-if="item.accountShare" :share="item.accountShare" title="本机占账号 Token · 完整日参考" compact />
        </template>
        <div v-else class="period-unavailable">{{ item.boundary.status === 'expired' ? '等待刷新周期' : '暂无周期数据' }}</div>
        <dl class="period-times">
          <div><dt>{{ item.boundary.precision === 'sample_interval' ? '可确认起点' : '周期开始' }}</dt><dd>{{ time(item.boundary.startAtMs) }}</dd></div>
          <div><dt>周期结束</dt><dd>{{ time(item.boundary.endAtMs) }}</dd></div>
          <div v-if="item.boundary.earliestStartAtMs !== null"><dt>重置发生于</dt><dd>{{ time(item.boundary.earliestStartAtMs) }} 至 {{ time(item.boundary.startAtMs) }}</dd></div>
          <div v-if="item.boundary.status === 'active'"><dt>用量截至</dt><dd>{{ time(item.boundary.countedUntilMs) }}</dd></div>
          <div v-if="item.boundary.observedAtMs !== null"><dt>周期采样</dt><dd>{{ time(item.boundary.observedAtMs) }}</dd></div>
          <div v-if="item.boundary.remainingPercent !== null"><dt>采样剩余额度</dt><dd>{{ item.boundary.remainingPercent.toFixed(1) }}%</dd></div>
        </dl>
        <ul class="period-notes"><li v-for="note in item.boundary.notes" :key="note">{{ note }}</li></ul>
        <n-button class="period-open" :type="selectedKey === item.boundary.key ? 'primary' : 'default'" :disabled="loading || item.boundary.status !== 'active'" :aria-pressed="selectedKey === item.boundary.key" @click="$emit('select', item.boundary.key)">{{ selectedKey === item.boundary.key ? '正在查看此周期' : '查看周期明细' }}</n-button>
      </article>
    </div>
    <p class="period-description">日志不按登录账号拆分，不含其他电脑的消耗。刷新额度或订阅设置后，点击「更新统计」重新对齐。</p>
  </section>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { NButton, NTag } from 'naive-ui';
import CodexAccountShare from './CodexAccountShare.vue';
import { formatFullDateTime, formatNumber } from '../formatters';
import type { CodexPeriodStatistics, CodexUsageTotals } from '../types';
const props = defineProps<{ periods: CodexPeriodStatistics[]; selectedKey: string | null; loading: boolean }>();
defineEmits<{ select: [key: string] }>();
const visiblePeriods = computed(() => props.periods.filter(p => p.boundary.status !== 'disabled'));
function time(value: number | null) { return value === null ? '—' : formatFullDateTime(value); }
function costLabel(totals: CodexUsageTotals) {
  if (totals.unpricedEvents && totals.unpricedEvents === totals.eventCount) return '未定价';
  const dollars = new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD', maximumFractionDigits: 4 }).format(totals.costUsd);
  return `${dollars}${totals.unpricedEvents ? ' + 未定价' : ''}`;
}
function statusLabel(item: CodexPeriodStatistics) {
  if (item.boundary.status !== 'active') return item.boundary.status === 'expired' ? '待刷新' : '未取得';
  return { derived: '推导边界', sample_interval: '重置边界待确认', date: '日期精度', calibrated: '沿用周期校准' }[item.boundary.precision];
}
</script>

<style scoped>
.period-section { display: grid; grid-template-columns: minmax(0, 1fr); gap: 10px; min-width: 0; }
.period-heading { display: flex; align-items: center; gap: 16px; flex-wrap: wrap; }
.period-heading strong { font-size: 17px; }
.period-heading span, .period-description, .period-notes, .period-note { color: var(--text-secondary, #7a8596); font-size: 12px; line-height: 1.7; }
.period-description { margin: 0; }
.period-cards { display: grid; grid-template-columns: repeat(auto-fit, minmax(280px, 1fr)); gap: 14px; }
.period-card { display: flex; flex-direction: column; padding: 20px; border: 1px solid var(--border-color, #dfe4ed); border-radius: 12px; min-width: 0; }
.period-card.selected { border-color: #5087e6; box-shadow: inset 0 0 0 1px #5087e6; }
.period-title { display: flex; justify-content: space-between; gap: 8px; align-items: center; }
.period-title h3 { margin: 0; font-size: 15px; }
.period-total { display: flex; align-items: baseline; gap: 8px; flex-wrap: wrap; margin: 18px 0 4px; }
.period-total strong { font-size: clamp(22px, 2.3vw, 32px); font-variant-numeric: tabular-nums; overflow-wrap: anywhere; }
.period-total span, .period-cost small, .period-times dt { color: var(--text-secondary, #7a8596); font-size: 12px; }
.period-cost { font-size: 19px; font-variant-numeric: tabular-nums; margin-bottom: 14px; }
.period-roles { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; font-size: 12px; line-height: 1.8; }
.period-uncertain { color: #b98220; font-size: 12px; line-height: 1.7; }
.period-unavailable { font-size: 22px; margin: 24px 0; color: var(--text-secondary, #7a8596); }
.period-times { display: grid; gap: 8px; margin: 18px 0 0; font-size: 12px; }
.period-times > div { display: grid; grid-template-columns: 76px 1fr; gap: 8px; }
.period-times dd { margin: 0; overflow-wrap: anywhere; }
.period-notes { padding-left: 16px; margin: 14px 0; }
.period-open { margin-top: auto; align-self: start; }
@media(max-width: 650px) { .period-cards { grid-template-columns: minmax(0, 1fr); } }
</style>
