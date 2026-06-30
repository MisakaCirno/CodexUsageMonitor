<template>
  <div class="grid min-w-0 gap-1.5" :class="{ 'gap-1': compact }">
    <UBadge class="w-fit" color="neutral" variant="soft" size="xs">
      {{ badge }}
    </UBadge>
    <div class="min-w-0">
      <h2 class="text-base font-semibold text-slate-950">{{ title }}</h2>
      <p v-if="description" class="mt-0.5 text-sm text-slate-500">{{ description }}</p>
    </div>
  </div>
</template>

<script setup lang="ts">
defineProps<{
  badge: string;
  title: string;
  description?: string;
  compact?: boolean;
}>();
</script>
