<template>
  <div
    class="mini-quota-display"
    :class="`mini-quota-display--${displayMode}`"
    :style="displayVariables"
    aria-label="当前额度"
  >
    <section class="quota-content">
      <article
        v-for="window in windows"
        :key="window.windowKey"
        class="quota-item"
        :class="{ 'quota-item--unavailable': window.availability === 'temporarily_unavailable' }"
        :style="displayMode === 'ring' ? ringStyle(window) : undefined"
        :title="quotaTitle(window)"
      >
        <template v-if="displayMode === 'ring'">
          <div class="quota-ring-inner">
            <strong>{{ percentLabel(window.remainingPercent) }}</strong>
            <span>{{ window.windowKey }}</span>
          </div>
        </template>
        <template v-else>
          <span class="quota-label">{{ window.windowKey }}</span>
          <div class="quota-track" aria-hidden="true">
            <span class="quota-fill" :style="barStyle(window)"></span>
          </div>
          <strong class="quota-percent">{{ percentLabel(window.remainingPercent) }}</strong>
        </template>
      </article>
    </section>
  </div>
</template>

<script setup lang="ts">
import { computed } from "vue";
import type { MiniQuotaWindow, MiniWindowDisplayMode } from "../types";

const props = defineProps<{
  displayMode: MiniWindowDisplayMode;
  windows: MiniQuotaWindow[];
  contentPaddingPx: number;
  borderRadiusPx: number;
}>();

const displayVariables = computed(() => ({
  "--mini-content-padding": `${props.contentPaddingPx}px`,
  "--mini-content-padding-double": `${props.contentPaddingPx * 2}px`,
  "--mini-border-radius": `${props.borderRadiusPx}px`
}));

function percentLabel(value: number | null): string {
  return value === null ? "--" : `${Math.round(value)}%`;
}

function tone(value: number | null): string {
  if (value === null) return "#94a3b8";
  if (value <= 10) return "#ef4444";
  if (value <= 25) return "#f97316";
  if (value <= 50) return "#eab308";
  if (value <= 80) return "#10b981";
  return "#3b82f6";
}

function normalizedPercent(value: number | null): number {
  return Math.max(0, Math.min(100, value ?? 0));
}

function ringStyle(window: MiniQuotaWindow): Record<string, string> {
  return {
    background: `conic-gradient(${tone(window.remainingPercent)} ${normalizedPercent(window.remainingPercent)}%, rgba(255, 255, 255, 0.16) 0)`
  };
}

function barStyle(window: MiniQuotaWindow): Record<string, string> {
  return {
    "--quota-color": tone(window.remainingPercent),
    "--quota-percent": `${normalizedPercent(window.remainingPercent)}%`
  };
}

function quotaTitle(window: MiniQuotaWindow): string {
  if (window.availability === "temporarily_unavailable") {
    return `${window.label}额度：OpenAI 当前暂不提供`;
  }
  return `${window.label}剩余额度：${percentLabel(window.remainingPercent)}`;
}
</script>

<style scoped>
.mini-quota-display {
  backdrop-filter: blur(14px);
  background: rgba(15, 23, 42, 0.72);
  border: 1px solid rgba(255, 255, 255, 0.18);
  border-radius: var(--mini-border-radius);
  container-type: size;
  height: 100%;
  overflow: hidden;
  width: 100%;
}

.quota-content {
  height: 100%;
  pointer-events: none;
  width: 100%;
}

.quota-item--unavailable {
  opacity: 0.72;
}

.mini-quota-display--ring .quota-content {
  align-items: center;
  display: flex;
  gap: min(6px, 4cqw);
  justify-content: center;
  padding: var(--mini-content-padding);
}

.mini-quota-display--ring .quota-item {
  --ring-size: min(
    calc(50cqw - var(--mini-content-padding) - 3px),
    calc(100cqh - var(--mini-content-padding-double)),
    104px
  );
  border-radius: 999px;
  display: grid;
  flex: 0 0 var(--ring-size);
  height: var(--ring-size);
  padding: clamp(3px, 3cqh, 6px);
  place-items: center;
  width: var(--ring-size);
}

.mini-quota-display--ring .quota-item:only-child {
  --ring-size: min(
    calc(100cqw - var(--mini-content-padding-double)),
    calc(100cqh - var(--mini-content-padding-double)),
    104px
  );
}

.quota-ring-inner {
  align-content: center;
  background: rgba(15, 23, 42, 0.9);
  border-radius: inherit;
  display: grid;
  height: 100%;
  justify-items: center;
  width: 100%;
}

.quota-ring-inner strong {
  color: #f8fafc;
  font-size: clamp(0.66rem, 8cqw, 1rem);
  line-height: 1;
}

.quota-ring-inner span,
.quota-label {
  color: rgba(226, 232, 240, 0.72);
  font-size: clamp(0.5rem, 4cqw, 0.62rem);
  font-weight: 600;
  line-height: 1;
}

.quota-ring-inner span {
  margin-top: min(4px, 3cqh);
}

.mini-quota-display--horizontal .quota-content {
  align-content: center;
  display: grid;
  gap: 3px;
  padding: var(--mini-content-padding);
}

.mini-quota-display--horizontal .quota-item {
  align-items: center;
  display: grid;
  gap: 4px;
  grid-template-columns: 18px minmax(8px, 1fr) 29px;
  min-width: 0;
}

.quota-track {
  background: rgba(255, 255, 255, 0.16);
  border-radius: 999px;
  overflow: hidden;
  position: relative;
}

.mini-quota-display--horizontal .quota-track {
  height: 6px;
  width: 100%;
}

.quota-fill {
  background: var(--quota-color);
  border-radius: inherit;
  display: block;
  position: absolute;
}

.mini-quota-display--horizontal .quota-fill {
  height: 100%;
  inset: 0 auto 0 0;
  width: var(--quota-percent);
}

.quota-percent {
  color: #f8fafc;
  font-size: 0.64rem;
  line-height: 1;
  text-align: right;
}

.mini-quota-display--vertical .quota-content {
  align-items: stretch;
  display: flex;
  gap: 8px;
  justify-content: center;
  padding: var(--mini-content-padding);
}

.mini-quota-display--vertical .quota-item {
  align-items: center;
  display: grid;
  flex: 0 0 28px;
  gap: 3px;
  grid-template-columns: 28px;
  grid-template-rows: auto minmax(20px, 1fr) auto;
  justify-items: center;
  min-height: 0;
}

.mini-quota-display--vertical .quota-label {
  grid-column: 1;
  grid-row: 1;
}

.mini-quota-display--vertical .quota-track {
  grid-column: 1;
  grid-row: 2;
  height: 100%;
  min-height: 20px;
  width: 8px;
}

.mini-quota-display--vertical .quota-fill {
  bottom: 0;
  height: var(--quota-percent);
  left: 0;
  width: 100%;
}

.mini-quota-display--vertical .quota-percent {
  grid-column: 1;
  grid-row: 3;
  text-align: center;
}
</style>
