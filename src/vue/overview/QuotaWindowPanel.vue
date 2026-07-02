<template>
  <article
    class="grid min-w-0 grid-cols-[auto_minmax(0,1fr)] items-center gap-4 rounded-lg border border-slate-200 bg-white p-4 shadow-sm"
  >
    <div
      class="relative grid size-28 shrink-0 place-items-center rounded-full"
      role="progressbar"
      aria-valuemin="0"
      aria-valuemax="100"
      :aria-valuenow="progressPercent"
      :aria-valuetext="`剩余 ${window.remainingLabel}，已使用 ${window.usedLabel}`"
    >
      <div class="absolute inset-0 rounded-full" :style="ringSurfaceStyle"></div>
      <div class="absolute inset-2 rounded-full bg-white"></div>
      <div class="relative grid gap-1 text-center">
        <span class="text-xs font-medium text-slate-400">剩余</span>
        <strong class="text-2xl font-semibold leading-none text-slate-950">{{ window.remainingLabel }}</strong>
        <span class="text-xs font-medium" :style="{ color: progressTone.text }">{{ progressTone.label }}</span>
      </div>
    </div>

    <div class="min-w-0">
      <strong class="mb-2 block truncate text-sm font-semibold text-slate-950">{{ windowTitle }}</strong>
      <dl class="grid gap-2 text-sm">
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
import type { QuotaWindowDisplay } from "./types";

const props = defineProps<{
  window: QuotaWindowDisplay;
}>();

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
  return {
    background: `conic-gradient(${progressTone.value.bar} ${progressPercent.value}%, #e2e8f0 0)`
  };
});
</script>
