<template>
  <article class="min-w-0 rounded-lg border border-slate-200 bg-white p-5 shadow-sm">
    <div class="flex min-w-0 items-center justify-between gap-3">
      <div class="flex min-w-0 items-center gap-2">
        <span
          class="inline-flex items-center rounded-md border px-2 py-0.5 text-xs font-semibold"
          :class="toneClasses.badge"
        >
          {{ window.shortLabel }}
        </span>
        <span class="truncate text-sm font-medium text-slate-600">{{ window.label }}</span>
      </div>
      <span class="shrink-0 text-xs font-medium text-slate-400">{{ window.windowSize }}</span>
    </div>

    <div class="mt-6 grid gap-1">
      <span class="text-sm font-medium text-slate-500">剩余额度</span>
      <strong class="text-4xl font-semibold leading-none text-slate-950">{{ window.remainingLabel }}</strong>
      <span class="text-sm text-slate-500">已用 {{ window.usedLabel }}</span>
    </div>

    <div class="mt-5 h-2.5 overflow-hidden rounded-full bg-slate-100">
      <div
        class="h-full rounded-full transition-[width]"
        :class="toneClasses.bar"
        :style="{ width: progressWidth }"
      ></div>
    </div>

    <dl class="mt-5 grid grid-cols-2 gap-3 text-sm sm:grid-cols-3">
      <div>
        <dt class="text-slate-400">重置时间</dt>
        <dd class="mt-1 truncate font-medium text-slate-700">{{ window.resetAt }}</dd>
      </div>
      <div>
        <dt class="text-slate-400">距重置</dt>
        <dd class="mt-1 truncate font-medium text-slate-700">{{ window.resetIn }}</dd>
      </div>
      <div>
        <dt class="text-slate-400">窗口</dt>
        <dd class="mt-1 truncate font-medium text-slate-700">{{ window.windowSize }}</dd>
      </div>
    </dl>
  </article>
</template>

<script setup lang="ts">
import { computed } from "vue";
import type { QuotaWindowDisplay, Tone } from "./types";

const props = defineProps<{
  window: QuotaWindowDisplay;
}>();

const toneClasses = computed(() => {
  const classes: Record<Tone, { badge: string; bar: string }> = {
    ok: {
      badge: "border-blue-100 bg-blue-50 text-blue-700",
      bar: "bg-blue-500"
    },
    warning: {
      badge: "border-amber-100 bg-amber-50 text-amber-700",
      bar: "bg-amber-500"
    },
    error: {
      badge: "border-red-100 bg-red-50 text-red-700",
      bar: "bg-red-500"
    },
    neutral: {
      badge: "border-slate-200 bg-slate-50 text-slate-600",
      bar: "bg-slate-400"
    }
  };
  return classes[props.window.tone];
});

const progressWidth = computed(() => {
  const percent = props.window.usedPercent ?? 0;
  return `${Math.max(0, Math.min(100, percent))}%`;
});
</script>
