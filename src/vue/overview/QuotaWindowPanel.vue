<template>
  <article
    class="app-surface grid min-w-0 grid-cols-[auto_minmax(0,1fr)] items-center gap-4 p-4"
    :class="{ 'quota-window-panel--unavailable': isUnavailable }"
    :aria-disabled="isUnavailable"
  >
    <div
      class="relative grid size-28 shrink-0 place-items-center rounded-full"
      :role="isUnavailable ? 'status' : 'progressbar'"
      :aria-valuemin="isUnavailable ? undefined : 0"
      :aria-valuemax="isUnavailable ? undefined : 100"
      :aria-valuenow="isUnavailable ? undefined : progressPercent"
      :aria-valuetext="isUnavailable ? '5 小时额度暂不可用' : `剩余 ${window.remainingLabel}，已使用 ${window.usedLabel}`"
    >
      <div class="absolute inset-0 rounded-full" :style="ringSurfaceStyle"></div>
      <div class="absolute inset-2 rounded-full" :class="isUnavailable ? 'bg-slate-50' : 'bg-white'"></div>
      <div v-if="isUnavailable" class="relative grid max-w-20 gap-1 text-center">
        <span class="text-xs font-medium text-slate-400">5 小时</span>
        <strong class="text-sm font-semibold leading-tight text-slate-600">暂不可用</strong>
        <span class="text-xs text-slate-400">不是 0%</span>
      </div>
      <div v-else class="relative grid gap-1 text-center">
        <span class="text-xs font-medium text-slate-400">剩余</span>
        <strong class="text-2xl font-semibold leading-none text-slate-950">{{ window.remainingLabel }}</strong>
        <span class="text-xs font-medium" :style="{ color: progressTone.text }">{{ progressTone.label }}</span>
      </div>
    </div>

    <div class="min-w-0">
      <div class="mb-2 flex min-w-0 items-center gap-1.5">
        <strong class="block truncate text-sm font-semibold" :class="isUnavailable ? 'text-slate-600' : 'text-slate-950'">
          {{ windowTitle }}
        </strong>
        <n-tooltip v-if="isUnavailable && window.unavailableHint" trigger="hover">
          <template #trigger>
            <button
              type="button"
              class="inline-flex size-5 shrink-0 items-center justify-center rounded-md text-slate-400 transition hover:bg-slate-200 hover:text-slate-700"
              aria-label="查看 5 小时额度说明"
            >
              <Info class="size-3.5" aria-hidden="true" />
            </button>
          </template>
          <span class="block max-w-72 text-xs leading-5">{{ window.unavailableHint }}</span>
        </n-tooltip>
      </div>
      <dl v-if="isUnavailable" class="grid gap-2 text-sm">
        <div class="grid grid-cols-[4.5rem_minmax(0,1fr)] items-baseline gap-3">
          <dt class="text-slate-400">实时接口</dt>
          <dd class="min-w-0 truncate font-medium text-slate-600">暂未提供</dd>
        </div>
        <div class="grid grid-cols-[4.5rem_minmax(0,1fr)] items-baseline gap-3">
          <dt class="text-slate-400">历史数据</dt>
          <dd class="min-w-0 truncate font-medium text-slate-600">仍保留</dd>
        </div>
      </dl>
      <dl v-else class="grid gap-2 text-sm">
        <div class="grid grid-cols-[4.5rem_minmax(0,1fr)] items-baseline gap-3">
          <dt class="text-slate-400">已使用</dt>
          <dd class="min-w-0 truncate font-medium text-slate-700">{{ window.usedLabel }}</dd>
        </div>
        <div class="grid grid-cols-[4.5rem_minmax(0,1fr)] items-baseline gap-3">
          <dt class="text-slate-400">重置时间</dt>
          <dd class="min-w-0 truncate font-medium text-slate-700">{{ window.resetAt }}</dd>
        </div>
        <div class="grid grid-cols-[4.5rem_minmax(0,1fr)] items-baseline gap-3">
          <dt class="text-slate-400">倒计时</dt>
          <dd class="min-w-0 truncate font-medium text-slate-700">{{ window.resetIn }}</dd>
        </div>
      </dl>
    </div>
  </article>
</template>

<script setup lang="ts">
import { computed } from "vue";
import { Info } from "lucide-vue-next";
import { NTooltip } from "naive-ui";
import type { QuotaWindowDisplay } from "./types";

const props = defineProps<{
  window: QuotaWindowDisplay;
}>();

const isUnavailable = computed(() => props.window.availability === "temporarily_unavailable");

type ProgressTone = {
  label: string;
  bar: string;
  text: string;
};

const progressPercent = computed(() => {
  const percent = props.window.remainingPercent ?? 0;
  return Math.max(0, Math.min(100, percent));
});

const windowTitle = computed(() => {
  if (props.window.shortLabel === "5h") return "5小时";
  if (props.window.shortLabel === "7d") return "7天";
  return props.window.label;
});

const progressTone = computed<ProgressTone>(() => {
  const remaining = props.window.remainingPercent;
  if (remaining === null) {
    return {
      label: "未知",
      bar: "#94a3b8",
      text: "#64748b"
    };
  }
  if (remaining <= 10) {
    return {
      label: "紧急",
      bar: "#dc2626",
      text: "#b91c1c"
    };
  }
  if (remaining <= 25) {
    return {
      label: "偏低",
      bar: "#ea580c",
      text: "#c2410c"
    };
  }
  if (remaining <= 50) {
    return {
      label: "注意",
      bar: "#ca8a04",
      text: "#a16207"
    };
  }
  if (remaining <= 80) {
    return {
      label: "健康",
      bar: "#059669",
      text: "#047857"
    };
  }
  return {
    label: "充足",
    bar: "#2563eb",
    text: "#1d4ed8"
  };
});

const ringSurfaceStyle = computed(() => {
  if (isUnavailable.value) {
    return { background: "#cbd5e1" };
  }
  return {
    background: `conic-gradient(${progressTone.value.bar} ${progressPercent.value}%, #e2e8f0 0)`
  };
});
</script>

<style scoped>
.quota-window-panel--unavailable {
  background: rgba(248, 250, 252, 0.88);
  border-color: #cbd5e1;
  border-style: dashed;
  box-shadow: none;
}
</style>
