<template>
  <article
    class="min-w-0 rounded-lg border bg-white p-4 shadow-sm transition"
    :class="[toneClasses, featured ? 'md:col-span-2' : '']"
  >
    <div class="flex min-w-0 items-center justify-between gap-3">
      <span class="truncate text-xs font-semibold uppercase text-slate-500">{{ card.label }}</span>
      <span class="size-2.5 shrink-0 rounded-full" :class="dotClass" aria-hidden="true"></span>
    </div>
    <strong class="mt-3 block break-words text-2xl font-semibold leading-tight text-slate-950">
      {{ card.value }}
    </strong>
    <p class="mt-2 min-w-0 break-words text-sm leading-5 text-slate-500">{{ card.detail }}</p>
  </article>
</template>

<script setup lang="ts">
import { computed } from "vue";
import type { SummaryCard, Tone } from "./types";

const props = defineProps<{
  card: SummaryCard;
  featured?: boolean;
}>();

const toneClasses = computed(() => {
  const classes: Record<Tone, string> = {
    ok: "border-emerald-200/80 hover:border-emerald-300",
    warning: "border-amber-200/90 hover:border-amber-300",
    error: "border-red-200/90 hover:border-red-300",
    neutral: "border-slate-200 hover:border-slate-300"
  };
  return classes[props.card.tone];
});

const dotClass = computed(() => {
  const classes: Record<Tone, string> = {
    ok: "bg-emerald-500",
    warning: "bg-amber-500",
    error: "bg-red-500",
    neutral: "bg-slate-400"
  };
  return classes[props.card.tone];
});
</script>
