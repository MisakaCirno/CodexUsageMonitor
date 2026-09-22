<template>
  <settings-panel
    :state="settingsState"
    :storage-status="storageStatus"
    :storage-error="storageError"
    :data-source-diagnostics="dataSourceDiagnostics"
    :data-source-error="dataSourceError"
    :data-source-busy="dataSourceBusy"
    :scheduler-status="schedulerStatus"
    :scheduler-run-result="schedulerRunResult"
    :notification-status="notificationStatus"
    :busy="settingsBusy"
    :scheduler-busy="schedulerBusy"
    :status="settingsStatus"
    :error="settingsError"
    @save="saveSettings"
    @reset="resetSettings"
    @start-scheduler="startScheduler"
    @stop-scheduler="stopScheduler"
    @run-scheduler="runSchedulerNow"
    @refresh-data-sources="refreshDataSourceDiagnostics"
  />
</template>

<script setup lang="ts">
import { computed, ref, watchEffect } from "vue";
import { useMutation, useQuery, useQueryClient } from "@tanstack/vue-query";
import * as backend from "../backend";
import SettingsPanel from "../vue/SettingsPanel.vue";
import { formatError } from "../formatters";
import { useAppStore } from "../stores/app";
import type {
  AppSettings,
  DataSourceDiagnostics,
  SchedulerRunResult,
  SettingsState,
  StorageMaintenanceStatus
} from "../types";

type StorageStatusResult = {
  status: StorageMaintenanceStatus | null;
  error: string | null;
};

const queryClient = useQueryClient();
const appStore = useAppStore();
const schedulerRunResult = ref<SchedulerRunResult | null>(null);

const settingsQuery = useQuery<SettingsState>({
  queryKey: ["settings"],
  queryFn: backend.getSettings
});

const schedulerQuery = useQuery({
  queryKey: ["scheduler-status"],
  queryFn: backend.getSchedulerStatus
});

const storageQuery = useQuery<StorageStatusResult>({
  queryKey: ["storage-maintenance-status"],
  queryFn: storageMaintenanceStatusResult
});

const notificationQuery = useQuery({
  queryKey: ["notification-status"],
  queryFn: backend.getNotificationStatus
});

const dataSourceQuery = useQuery<DataSourceDiagnostics>({
  queryKey: ["data-source-diagnostics"],
  queryFn: backend.getDataSourceDiagnostics,
  enabled: false
});

const saveMutation = useMutation({
  mutationFn: backend.saveSettings,
  onSuccess: async (state) => {
    appStore.setLocale(state.settings.locale);
    queryClient.setQueryData(["settings"], state);
    await refreshSettingsData();
  }
});

const resetMutation = useMutation({
  mutationFn: backend.resetSettings,
  onSuccess: async (state) => {
    appStore.setLocale(state.settings.locale);
    queryClient.setQueryData(["settings"], state);
    await refreshSettingsData();
  }
});

const startSchedulerMutation = useMutation({
  mutationFn: backend.startScheduler,
  onSuccess: async () => {
    schedulerRunResult.value = null;
    await queryClient.invalidateQueries({ queryKey: ["scheduler-status"] });
  }
});

const stopSchedulerMutation = useMutation({
  mutationFn: backend.stopScheduler,
  onSuccess: async () => {
    schedulerRunResult.value = null;
    await queryClient.invalidateQueries({ queryKey: ["scheduler-status"] });
  }
});

const runSchedulerMutation = useMutation({
  mutationFn: backend.runSchedulerNow,
  onSuccess: async (result) => {
    schedulerRunResult.value = result;
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: ["scheduler-status"] }),
      queryClient.invalidateQueries({ queryKey: ["storage-maintenance-status"] }),
      queryClient.invalidateQueries({ queryKey: ["notification-status"] })
    ]);
  }
});

const settingsState = computed(() => settingsQuery.data.value ?? null);
const storageStatus = computed(() => storageQuery.data.value?.status ?? null);
const storageError = computed(() => storageQuery.data.value?.error ?? null);
const schedulerStatus = computed(() => schedulerQuery.data.value ?? null);
const notificationStatus = computed(() => notificationQuery.data.value ?? null);
const dataSourceDiagnostics = computed(() => dataSourceQuery.data.value ?? null);
const dataSourceError = computed(() =>
  dataSourceQuery.error.value ? formatError(dataSourceQuery.error.value) : null
);
const dataSourceBusy = computed(() => dataSourceQuery.isFetching.value);
const settingsError = computed(() => settingsQuery.error.value ? formatError(settingsQuery.error.value) : null);
const settingsBusy = computed(() =>
  settingsQuery.isFetching.value
  || saveMutation.isPending.value
  || resetMutation.isPending.value
);
const schedulerBusy = computed(() =>
  startSchedulerMutation.isPending.value
  || stopSchedulerMutation.isPending.value
  || runSchedulerMutation.isPending.value
);
const mutationError = computed(() =>
  saveMutation.error.value
  ?? resetMutation.error.value
  ?? startSchedulerMutation.error.value
  ?? stopSchedulerMutation.error.value
  ?? runSchedulerMutation.error.value
  ?? null
);
const settingsStatus = computed(() => {
  if (saveMutation.isPending.value) return "正在保存";
  if (resetMutation.isPending.value) return "正在重置";
  if (settingsQuery.isFetching.value) return "正在读取";
  if (mutationError.value) return `操作失败：${formatError(mutationError.value)}`;
  if (storageError.value) return "已加载，缓存诊断失败";
  return settingsState.value ? "已加载" : "未加载";
});

watchEffect(() => {
  const state = settingsState.value;
  if (state) appStore.setLocale(state.settings.locale);

  if (settingsError.value || mutationError.value) {
    appStore.setStatus("设置异常", "error");
    return;
  }
  if (settingsBusy.value || schedulerBusy.value) {
    appStore.setStatus("正在处理", "info");
    return;
  }
  if (state) appStore.setStatus("设置已就绪", "success");
});

async function storageMaintenanceStatusResult(): Promise<StorageStatusResult> {
  try {
    return {
      status: await backend.getStorageMaintenanceStatus(),
      error: null
    };
  } catch (error) {
    return {
      status: null,
      error: formatError(error)
    };
  }
}

async function refreshSettingsData(): Promise<void> {
  await Promise.all([
    queryClient.invalidateQueries({ queryKey: ["settings"] }),
    queryClient.invalidateQueries({ queryKey: ["scheduler-status"] }),
    queryClient.invalidateQueries({ queryKey: ["storage-maintenance-status"] }),
    queryClient.invalidateQueries({ queryKey: ["notification-status"] })
  ]);
}

function saveSettings(settings: AppSettings): void {
  saveMutation.mutate(settings);
}

function resetSettings(): void {
  schedulerRunResult.value = null;
  resetMutation.mutate();
}

function startScheduler(): void {
  startSchedulerMutation.mutate();
}

function stopScheduler(): void {
  stopSchedulerMutation.mutate();
}

function runSchedulerNow(): void {
  runSchedulerMutation.mutate();
}

async function refreshDataSourceDiagnostics(): Promise<void> {
  await dataSourceQuery.refetch();
}
</script>
