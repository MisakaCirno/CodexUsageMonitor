<template>
  <n-card :bordered="false" size="small" class="page-toolbar">
    <div class="page-toolbar__layout">
      <div class="page-toolbar__context">
        <span>{{ eyebrow }}</span>
        <strong :title="summary">{{ summary }}</strong>
      </div>
      <div v-if="$slots.actions" class="page-toolbar__actions">
        <slot name="actions"></slot>
      </div>
    </div>
    <div v-if="$slots.default" class="page-toolbar__body">
      <slot></slot>
    </div>
  </n-card>
</template>

<script setup lang="ts">
import { NCard } from "naive-ui";

defineProps<{
  eyebrow: string;
  summary: string;
}>();
</script>

<style scoped>
.page-toolbar {
  border: 1px solid var(--color-border);
  box-shadow: var(--shadow-panel);
  min-width: 0;
}

.page-toolbar__layout {
  align-items: center;
  display: flex;
  gap: 12px 18px;
  justify-content: space-between;
  min-width: 0;
}

.page-toolbar__context {
  display: grid;
  flex: 1 1 220px;
  gap: 2px;
  min-width: 0;
}

.page-toolbar__context span {
  color: var(--color-muted);
  font-size: 0.76rem;
  font-weight: 600;
}

.page-toolbar__context strong {
  color: var(--color-text);
  font-size: 0.9rem;
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.page-toolbar__actions {
  align-items: center;
  display: flex;
  flex: 0 1 auto;
  flex-wrap: wrap;
  gap: 10px;
  justify-content: flex-end;
  min-width: 0;
}

.page-toolbar__body {
  margin-top: 12px;
}

@media (max-width: 900px) {
  .page-toolbar__layout {
    align-items: stretch;
    flex-direction: column;
  }

  .page-toolbar__context {
    flex-basis: auto;
  }

  .page-toolbar__actions {
    justify-content: flex-start;
    width: 100%;
  }
}
</style>
