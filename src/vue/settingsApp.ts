import { createApp, h, shallowRef } from "vue";
import { NConfigProvider, NGlobalStyle } from "naive-ui";
import SettingsPanel from "./SettingsPanel.vue";
import { naiveThemeOverrides } from "./theme";
import type {
  AppSettings,
  NotificationStatus,
  SchedulerRunResult,
  SchedulerStatus,
  SettingsState,
  StorageMaintenanceStatus
} from "../types";

export type SettingsAppData = {
  state: SettingsState | null;
  storageStatus: StorageMaintenanceStatus | null;
  storageError: string | null;
  schedulerStatus: SchedulerStatus | null;
  schedulerRunResult?: SchedulerRunResult | null;
  notificationStatus: NotificationStatus | null;
  status: string;
  error?: string | null;
};

export type SettingsAppCallbacks = {
  save(settings: AppSettings): void;
  reset(): void;
  startScheduler(): void;
  stopScheduler(): void;
  runScheduler(): void;
};

export type SettingsAppHandle = {
  setData(data: SettingsAppData): void;
  setBusy(busy: boolean, status?: string): void;
  setSchedulerBusy(busy: boolean): void;
  setError(message: string): void;
};

export function mountSettingsApp(
  target: HTMLElement,
  callbacks: SettingsAppCallbacks
): SettingsAppHandle {
  const state = shallowRef<SettingsState | null>(null);
  const storageStatus = shallowRef<StorageMaintenanceStatus | null>(null);
  const storageError = shallowRef<string | null>(null);
  const schedulerStatus = shallowRef<SchedulerStatus | null>(null);
  const schedulerRunResult = shallowRef<SchedulerRunResult | null>(null);
  const notificationStatus = shallowRef<NotificationStatus | null>(null);
  const busy = shallowRef(false);
  const schedulerBusy = shallowRef(false);
  const status = shallowRef("未加载");
  const error = shallowRef<string | null>(null);

  const app = createApp({
    render: () => h(NConfigProvider, { themeOverrides: naiveThemeOverrides }, () => [
      h(NGlobalStyle),
      h(SettingsPanel, {
        state: state.value,
        storageStatus: storageStatus.value,
        storageError: storageError.value,
        schedulerStatus: schedulerStatus.value,
        schedulerRunResult: schedulerRunResult.value,
        notificationStatus: notificationStatus.value,
        busy: busy.value,
        schedulerBusy: schedulerBusy.value,
        status: status.value,
        error: error.value,
        onSave: callbacks.save,
        onReset: callbacks.reset,
        onStartScheduler: callbacks.startScheduler,
        onStopScheduler: callbacks.stopScheduler,
        onRunScheduler: callbacks.runScheduler
      })
    ])
  });

  app.mount(target);

  return {
    setData(data) {
      state.value = data.state;
      storageStatus.value = data.storageStatus;
      storageError.value = data.storageError;
      schedulerStatus.value = data.schedulerStatus;
      schedulerRunResult.value = data.schedulerRunResult ?? null;
      notificationStatus.value = data.notificationStatus;
      status.value = data.status;
      error.value = data.error ?? null;
    },
    setBusy(nextBusy, nextStatus) {
      busy.value = nextBusy;
      if (nextStatus) status.value = nextStatus;
    },
    setSchedulerBusy(nextBusy) {
      schedulerBusy.value = nextBusy;
    },
    setError(message) {
      error.value = message;
      status.value = "读取失败";
    }
  };
}
