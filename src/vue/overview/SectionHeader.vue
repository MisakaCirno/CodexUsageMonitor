<template>
  <div class="grid min-w-0 gap-1.5" :class="{ 'gap-1': compact }">
    <n-tag v-if="badge" class="w-fit" size="small" round :bordered="false">
      {{ badge }}
    </n-tag>
    <div class="min-w-0">
      <h2 class="text-base font-semibold text-slate-950">{{ title }}</h2>
      <p v-if="description" class="mt-0.5 text-sm text-slate-500">{{ description }}</p>
    </div>
  </div>
</template>

<script setup lang="ts">
import { NTag } from "naive-ui";

defineProps<{
  badge?: string;
  title: string;
  description?: string;
  compact?: boolean;
}>();
</script>
