<template>
  <div class="grid gap-3 md:grid-cols-2">
    <article
      v-for="credit in credits"
      :key="credit.key"
      class="min-w-0 rounded-lg border border-slate-200 bg-white p-4 shadow-sm"
    >
      <div class="flex min-w-0 items-center justify-between gap-3">
        <strong class="truncate text-sm font-semibold text-slate-950">{{ credit.title }}</strong>
        <span
          class="inline-flex items-center rounded-md border px-2 py-0.5 text-xs font-semibold"
          :class="credit.available ? 'border-blue-100 bg-blue-50 text-blue-700' : 'border-slate-200 bg-slate-50 text-slate-600'"
        >
          {{ credit.status }}
        </span>
      </div>
      <dl class="mt-4 grid grid-cols-2 gap-3 text-sm">
        <div>
          <dt class="text-slate-400">granted</dt>
          <dd class="mt-1 truncate font-medium text-slate-700">{{ credit.grantedAt }}</dd>
        </div>
        <div>
          <dt class="text-slate-400">expires</dt>
          <dd class="mt-1 truncate font-medium text-slate-700">{{ credit.expiresAt }}</dd>
        </div>
      </dl>
    </article>
  </div>
</template>

<script setup lang="ts">
import type { ResetCreditDisplay } from "./types";

defineProps<{
  credits: ResetCreditDisplay[];
}>();
</script>
