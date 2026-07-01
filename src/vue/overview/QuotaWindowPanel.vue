<template>
  <article class="grid min-w-0 grid-cols-[auto_minmax(0,1fr)] items-center gap-4 rounded-lg border border-slate-200 bg-white p-4 shadow-sm">
    <div
      class="relative grid size-28 shrink-0 place-items-center rounded-full"
      :style="progressRingStyle"
      role="progressbar"
      aria-valuemin="0"
      aria-valuemax="100"
      :aria-valuenow="progressPercent"
      :aria-valuetext="`已用 ${window.usedLabel}`"
    >
      <div class="absolute inset-0 rounded-full bg-[conic-gradient(var(--quota-ring-color)_var(--quota-progress),#e2e8f0_0)]"></div>
      <div class="absolute inset-2 rounded-full bg-white"></div>
      <div class="relative text-center">
        <strong class="text-2xl font-semibold leading-none text-slate-950">{{ window.usedLabel }}</strong>
      </div>
    </div>

    <div class="min-w-0">
      <dl class="grid gap-2 text-sm">
        <div class="grid grid-cols-[4.5rem_minmax(0,1fr)] items-baseline gap-3">
          <dt class="text-slate-400">剩余</dt>
          <dd class="min-w-0 truncate font-medium text-slate-700">{{ window.remainingLabel }}</dd>
        </div>
        <div class="grid grid-cols-[4.5rem_minmax(0,1fr)] items-baseline gap-3">
          <dt class="text-slate-400">重置时间</dt>
          <dd class="min-w-0 truncate font-medium text-slate-700">{{ window.resetAt }}</dd>
        </div>
        <div class="grid grid-cols-[4.5rem_minmax(0,1fr)] items-baseline gap-3">
          <dt class="text-slate-400">倒计时</dt>
          <dd class="min-w-0 truncate font-medium text-slate-700">{{ window.resetIn }}</dd>
        </div>
        <div class="grid grid-cols-[4.5rem_minmax(0,1fr)] items-baseline gap-3">
          <dt class="text-slate-400">窗口</dt>
          <dd class="min-w-0 truncate font-medium text-slate-700">{{ window.windowSize }}</dd>
        </div>
      </dl>
    </div>
  </article>
</template>

<script setup lang="ts">
import { computed } from "vue";
import type { QuotaWindowDisplay, Tone } from "./types";

const props = defineProps<{
  window: QuotaWindowDisplay;
}>();

const toneClasses = computed(() => {
  const classes: Record<Tone, { ring: string }> = {
    ok: {
      ring: "#3b82f6"
    },
    warning: {
      ring: "#f59e0b"
    },
    error: {
      ring: "#ef4444"
    },
    neutral: {
      ring: "#94a3b8"
    }
  };
  return classes[props.window.tone];
});

const progressPercent = computed(() => {
  const percent = props.window.usedPercent ?? 0;
  return Math.max(0, Math.min(100, percent));
});

const progressRingStyle = computed(() => {
  return {
    "--quota-progress": `${progressPercent.value}%`,
    "--quota-ring-color": toneClasses.value.ring
  };
});
</script>
