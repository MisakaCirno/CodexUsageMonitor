<template>
  <div class="overflow-hidden bg-white">
    <article
      v-for="credit in credits"
      :key="credit.key"
      class="grid min-w-0 grid-cols-[minmax(8rem,1.25fr)_minmax(7rem,0.8fr)_minmax(7rem,0.8fr)_auto] items-center gap-3 border-t border-slate-200 px-4 py-3 text-left first:border-t-0"
    >
      <div class="flex min-w-0 items-center gap-2">
        <span
          class="size-2.5 shrink-0 rounded-full"
          :class="credit.available ? 'bg-emerald-500' : 'bg-slate-300'"
        ></span>
        <strong class="block min-w-0 truncate text-sm font-semibold text-slate-950">{{ credit.title }}</strong>
      </div>
      <div class="min-w-0 text-sm">
        <span class="mr-2 text-xs text-slate-400">发放</span>
        <span class="truncate font-medium tabular-nums text-slate-700">{{ credit.grantedAt }}</span>
      </div>
      <div class="min-w-0 text-sm">
        <span class="mr-2 text-xs text-slate-400">过期</span>
        <span class="truncate font-medium tabular-nums text-slate-700">{{ credit.expiresAt }}</span>
      </div>
      <span
        class="inline-flex w-fit shrink-0 items-center justify-center justify-self-end rounded-full border px-2.5 py-1 text-xs font-semibold"
        :class="credit.available ? 'border-emerald-100 bg-emerald-50 text-emerald-700' : 'border-slate-200 bg-slate-50 text-slate-600'"
        :title="credit.status"
      >
        {{ credit.remainingLabel }}
      </span>
    </article>
  </div>
</template>

<script setup lang="ts">
import type { ResetCreditDisplay } from "./types";

defineProps<{
  credits: ResetCreditDisplay[];
}>();
</script>
