<template>
  <article
    class="min-w-0 rounded-lg border bg-white p-4 shadow-sm"
    :class="endpoint.ok ? 'border-emerald-200/80' : 'border-red-200/90'"
  >
    <div class="flex min-w-0 items-center justify-between gap-3">
      <div class="min-w-0">
        <span class="text-xs font-semibold uppercase text-slate-500">请求状态</span>
        <strong class="mt-1 block truncate text-sm font-semibold text-slate-950">{{ endpoint.key }}</strong>
      </div>
      <span
        class="inline-flex items-center rounded-md border px-2 py-0.5 text-xs font-semibold"
        :class="endpoint.ok ? 'border-emerald-100 bg-emerald-50 text-emerald-700' : 'border-red-100 bg-red-50 text-red-700'"
      >
        {{ endpoint.status }}
      </span>
    </div>
    <p class="mt-3 break-words text-sm leading-5 text-slate-500">{{ endpoint.meta }}</p>
  </article>
</template>

<script setup lang="ts">
import type { EndpointDisplay } from "./types";

defineProps<{
  endpoint: EndpointDisplay;
}>();
</script>
