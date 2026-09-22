<template>
  <section class="account-share" :class="{ compact }" :aria-label="title">
    <div class="share-heading"><span>{{ title }}</span><strong v-if="share.percentage !== null">≈ {{ share.percentage.toFixed(1) }}%</strong><strong v-else class="share-unavailable">{{ share.status === 'inconsistent' ? '数据尚未对齐' : '暂无法计算' }}</strong></div>
    <p v-if="share.fromDate && share.toDate" class="share-range">对比日期：{{ share.fromDate }} 至 {{ share.toDate }} · {{ timezone }}</p>
    <div v-if="share.accountTokens !== null" class="share-counts">
      <span>本机 {{ formatNumber(share.localTokens) }} Token</span><span>账号 {{ formatNumber(share.accountTokens) }} Token</span>
    </div>
    <ul><li v-for="note in share.notes" :key="note">{{ note }}</li></ul>
    <small>账号查询时间：{{ formatFullDateTime(share.queriedAtMs) }}（非数据结算时间）</small>
  </section>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { formatNumber, formatFullDateTime } from '../formatters';
import type { CodexAccountShare } from '../types';
const props = defineProps<{ share: CodexAccountShare; title: string; compact?: boolean }>();
const timezone = computed(() => {
  const offset = props.share.utcOffsetMinutes;
  return `UTC${offset >= 0 ? '+' : '-'}${String(Math.floor(Math.abs(offset) / 60)).padStart(2, '0')}:${String(Math.abs(offset) % 60).padStart(2, '0')}`;
});
</script>

<style scoped>
.account-share { min-width: 0; overflow-wrap: anywhere; border: 1px solid var(--border-color, #dfe4ed); border-radius: 12px; padding: 18px 20px; }
.account-share.compact { margin-top: 16px; padding: 14px; border-radius: 8px; }
.share-heading { display: flex; gap: 12px; justify-content: space-between; align-items: center; flex-wrap: wrap; }
.share-heading > span { font-size: 13px; font-weight: 600; }
.share-heading strong { font-size: 24px; color: #5087e6; font-variant-numeric: tabular-nums; }
.share-heading strong.share-unavailable { font-size: 13px; color: var(--text-secondary, #7a8596); }
.share-range, .share-counts, ul, small { font-size: 12px; line-height: 1.7; }
.share-range { margin: 9px 0; }
.share-counts { display: flex; flex-wrap: wrap; gap: 4px 20px; margin-top: 8px; }
ul { margin: 10px 0 6px; padding-left: 16px; color: var(--text-secondary, #7a8596); }
small { color: var(--text-secondary, #7a8596); }
</style>
