<template>
  <div class="vue-settings">
    <n-alert v-if="error" type="error" :show-icon="false">
      <template #header>设置读取失败</template>
      {{ error }}
    </n-alert>

    <n-grid v-else cols="1 xl:2" responsive="screen" :x-gap="12" :y-gap="12">
      <n-grid-item>
        <n-card title="设置" :bordered="false" class="settings-card">
          <template #header-extra>
            <n-space align="center">
              <span class="status-text">{{ status }}</span>
              <n-button type="primary" :loading="busy" @click="emitSave">保存设置</n-button>
              <n-button secondary :disabled="busy" @click="$emit('reset')">重置</n-button>
            </n-space>
          </template>

          <n-empty v-if="!draft" description="尚未加载设置。" />
          <n-form v-else label-placement="top" class="settings-form-vue">
            <n-grid cols="1 m:2" responsive="screen" :x-gap="12" :y-gap="10">
              <n-form-item-gi label="语言">
                <n-select v-model:value="draft.locale" :options="localeOptions" />
              </n-form-item-gi>
              <n-form-item-gi label="Codex auth path override">
                <n-input v-model:value="draft.codexAuthPathOverride" clearable placeholder="留空使用默认 auth.json" />
              </n-form-item-gi>
              <n-form-item-gi label="Database path override">
                <n-input v-model:value="draft.databasePathOverride" clearable placeholder="留空使用默认 SQLite 路径" />
              </n-form-item-gi>
              <n-form-item-gi label="ChatGPT 套餐">
                <n-input v-model:value="draft.manualSubscription.chatgptPlan" clearable placeholder="ChatGPT Pro 20x" />
              </n-form-item-gi>
              <n-form-item-gi label="续订/到期日期">
                <n-date-picker
                  v-model:formatted-value="manualSubscriptionDate"
                  type="date"
                  value-format="yyyy-MM-dd"
                  clearable
                  class="full-width-control"
                />
              </n-form-item-gi>
              <n-form-item-gi label="粘贴识别文本" span="1 m:2">
                <n-input
                  v-model:value="draft.manualSubscription.rawText"
                  type="textarea"
                  :autosize="{ minRows: 3, maxRows: 6 }"
                  placeholder="ChatGPT Pro 20x&#10;&#10;你的套餐将于 2026年7月7日 自动续订"
                  @input="applySubscriptionPasteDraft"
                />
              </n-form-item-gi>
            </n-grid>

            <n-divider />

            <n-grid cols="1 s:2 m:4" responsive="screen" :x-gap="12" :y-gap="10">
              <n-form-item-gi label="开机自启"><n-switch v-model:value="draft.launchOnStartup" /></n-form-item-gi>
              <n-form-item-gi label="启动时隐藏到托盘"><n-switch v-model:value="draft.startMinimizedToTray" /></n-form-item-gi>
              <n-form-item-gi label="自动定时采集"><n-switch v-model:value="draft.autoRefreshEnabled" /></n-form-item-gi>
              <n-form-item-gi label="启动时采集一次"><n-switch v-model:value="draft.collectOnStartup" /></n-form-item-gi>
              <n-form-item-gi label="保存 raw response"><n-switch v-model:value="draft.saveRawResponses" /></n-form-item-gi>
              <n-form-item-gi label="周额度估算"><n-switch v-model:value="draft.weeklyQuota.enabled" /></n-form-item-gi>
              <n-form-item-gi label="阈值提醒"><n-switch v-model:value="draft.usageAlerts.enabled" /></n-form-item-gi>
              <n-form-item-gi label="估算不可用提醒"><n-switch v-model:value="draft.usageAlerts.estimateUnavailableWarning" /></n-form-item-gi>
            </n-grid>

            <n-divider />

            <n-grid cols="1 m:3" responsive="screen" :x-gap="12" :y-gap="10">
              <n-form-item-gi label="刷新间隔（分钟）">
                <n-input-number v-model:value="draft.autoRefreshIntervalMinutes" :min="1" :max="1440" />
              </n-form-item-gi>
              <n-form-item-gi label="历史保留天数">
                <n-input-number v-model:value="draft.historyRetentionDays" :min="1" :max="3650" clearable />
              </n-form-item-gi>
              <n-form-item-gi label="价格 profile">
                <n-select v-model:value="draft.activePriceProfileId" :options="priceProfileOptions" />
              </n-form-item-gi>
              <n-form-item-gi label="profile 名称">
                <n-input v-model:value="activePriceProfile.label" />
              </n-form-item-gi>
              <n-form-item-gi label="input $/M">
                <n-input-number v-model:value="activePriceProfile.inputPerMillion" :min="0" :step="0.0001" />
              </n-form-item-gi>
              <n-form-item-gi label="cached input $/M">
                <n-input-number v-model:value="activePriceProfile.cachedInputPerMillion" :min="0" :step="0.0001" />
              </n-form-item-gi>
              <n-form-item-gi label="output $/M">
                <n-input-number v-model:value="activePriceProfile.outputPerMillion" :min="0" :step="0.0001" />
              </n-form-item-gi>
              <n-form-item-gi label="周额度最小观测 tokens">
                <n-input-number v-model:value="draft.weeklyQuota.minObservedTokens" :min="1" />
              </n-form-item-gi>
              <n-form-item-gi label="周额度 fallback tokens">
                <n-input-number v-model:value="draft.weeklyQuota.fallbackTotalTokens" :min="1" clearable placeholder="留空不使用 fallback" />
              </n-form-item-gi>
              <n-form-item-gi label="5 小时低余量阈值 %">
                <n-input-number v-model:value="draft.usageAlerts.primaryRemainingPercentWarning" :min="0" :max="100" :step="0.1" />
              </n-form-item-gi>
              <n-form-item-gi label="每周低余量阈值 %">
                <n-input-number v-model:value="draft.usageAlerts.secondaryRemainingPercentWarning" :min="0" :max="100" :step="0.1" />
              </n-form-item-gi>
            </n-grid>
          </n-form>
        </n-card>
      </n-grid-item>

      <n-grid-item>
        <n-space vertical :size="12">
          <n-card title="调度器" :bordered="false" class="settings-card">
            <template #header-extra>
              <n-space>
                <n-button size="small" type="primary" :loading="schedulerBusy" @click="$emit('startScheduler')">启动</n-button>
                <n-button size="small" secondary :disabled="schedulerBusy" @click="$emit('stopScheduler')">停止</n-button>
                <n-button size="small" secondary :loading="schedulerBusy" @click="$emit('runScheduler')">立即采集</n-button>
              </n-space>
            </template>
            <scheduler-status :status="schedulerStatus" :run-result="schedulerRunResult" />
          </n-card>

          <n-card title="通知中心" :bordered="false" class="settings-card">
            <notification-status :status="notificationStatus" />
          </n-card>

          <n-card title="路径与价格" :bordered="false" class="settings-card">
            <settings-detail
              :state="state"
              :storage-status="storageStatus"
              :storage-error="storageError"
            />
          </n-card>
        </n-space>
      </n-grid-item>
    </n-grid>
  </div>
</template>

<script setup lang="ts">
import { computed, defineComponent, h, ref, watch, type PropType } from "vue";
import {
  NAlert,
  NButton,
  NCard,
  NDatePicker,
  NDescriptions,
  NDescriptionsItem,
  NDivider,
  NEmpty,
  NForm,
  NFormItemGi,
  NGrid,
  NGridItem,
  NInput,
  NInputNumber,
  NSelect,
  NSpace,
  NSwitch,
  NTable
} from "naive-ui";
import {
  formatBytes,
  formatCompact,
  formatCurrency,
  formatDurationSeconds,
  formatFullDateTime,
  formatNullablePercent,
  formatNumber
} from "../formatters";
import type {
  AppSettings,
  NotificationStatus as NotificationStatusType,
  PriceProfileSetting,
  SchedulerRunResult,
  SchedulerStatus as SchedulerStatusType,
  SettingsState,
  StorageMaintenanceStatus
} from "../types";

const props = defineProps<{
  state: SettingsState | null;
  storageStatus: StorageMaintenanceStatus | null;
  storageError: string | null;
  schedulerStatus: SchedulerStatusType | null;
  schedulerRunResult: SchedulerRunResult | null;
  notificationStatus: NotificationStatusType | null;
  busy: boolean;
  schedulerBusy: boolean;
  status: string;
  error: string | null;
}>();

const emit = defineEmits<{
  save: [settings: AppSettings];
  reset: [];
  startScheduler: [];
  stopScheduler: [];
  runScheduler: [];
}>();

const draft = ref<AppSettings | null>(null);

const localeOptions = [
  { label: "中文", value: "zh-CN" },
  { label: "English", value: "en-US" }
];

watch(
  () => props.state?.settings,
  (settings) => {
    draft.value = settings ? cloneSettings(settings) : null;
  },
  { immediate: true }
);

const priceProfileOptions = computed(() => {
  return (draft.value?.priceProfiles ?? []).map((profile) => ({
    label: profile.label,
    value: profile.id
  }));
});

const activePriceProfile = computed<PriceProfileSetting>(() => {
  const settings = draft.value;
  const fallback = {
    id: "",
    label: "",
    inputPerMillion: 0,
    cachedInputPerMillion: 0,
    outputPerMillion: 0
  };
  if (!settings) return fallback;
  return settings.priceProfiles.find((profile) => profile.id === settings.activePriceProfileId)
    ?? settings.priceProfiles[0]
    ?? fallback;
});

const manualSubscriptionDate = computed<string | null>({
  get: () => {
    const value = draft.value?.manualSubscription.renewalOrExpirationDate.trim() ?? "";
    return value || null;
  },
  set: (value) => {
    if (draft.value) draft.value.manualSubscription.renewalOrExpirationDate = value ?? "";
  }
});

function emitSave(): void {
  if (!draft.value) return;
  emit("save", cloneSettings(draft.value));
}

function cloneSettings(settings: AppSettings): AppSettings {
  return JSON.parse(JSON.stringify(settings)) as AppSettings;
}

function applySubscriptionPasteDraft(text: string): void {
  if (!draft.value) return;
  const parsed = parseSubscriptionPasteDraft(text);
  if (!parsed) return;
  if (!draft.value.manualSubscription.chatgptPlan.trim() && parsed.chatgptPlan) {
    draft.value.manualSubscription.chatgptPlan = parsed.chatgptPlan;
  }
  if (!draft.value.manualSubscription.renewalOrExpirationDate.trim() && parsed.renewalOrExpirationDate) {
    draft.value.manualSubscription.renewalOrExpirationDate = parsed.renewalOrExpirationDate;
  }
}

function parseSubscriptionPasteDraft(text: string): { chatgptPlan: string; renewalOrExpirationDate: string } | null {
  const chatgptPlan = text
    .split(/\r?\n/)
    .map((line) => line.trim())
    .find((line) => line
      && !line.includes("套餐")
      && !line.includes("订阅")
      && !line.includes("续订")
      && !line.includes("到期")
    ) ?? "";
  const renewalOrExpirationDate = parseSubscriptionDateDraft(text);
  if (!chatgptPlan && !renewalOrExpirationDate) return null;
  return { chatgptPlan: chatgptPlan.slice(0, 80), renewalOrExpirationDate };
}

function parseSubscriptionDateDraft(text: string): string {
  const normalized = text.replace(/[０-９]/g, (char) => String(char.charCodeAt(0) - "０".charCodeAt(0)));
  const match = normalized.match(/(20\d{2}|2100)\D+(\d{1,2})\D+(\d{1,2})/);
  if (!match) return "";
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  const date = new Date(year, month - 1, day);
  if (date.getFullYear() !== year || date.getMonth() !== month - 1 || date.getDate() !== day) return "";
  return [
    String(year).padStart(4, "0"),
    String(month).padStart(2, "0"),
    String(day).padStart(2, "0")
  ].join("-");
}

const SchedulerStatus = defineComponent({
  props: {
    status: Object as () => SchedulerStatusType | null,
    runResult: Object as () => SchedulerRunResult | null
  },
  setup(componentProps) {
    return () => {
      const status = componentProps.status;
      if (!status) return h(NEmpty, { description: "调度器状态未加载。" });
      return h("div", { class: "stacked-detail" }, [
        h("div", { class: "status-grid-vue" }, [
          metric("enabled", status.enabled ? "1" : "0", status.enabled ? "running interval" : "stopped"),
          metric("running", status.running ? "1" : "0", status.running ? "collection in progress" : "idle"),
          metric("interval", String(status.intervalMinutes || 0), "minutes"),
          metric("run_count", String(status.runCount), `generation ${status.generation}`)
        ]),
        h(NDescriptions, { column: 2, size: "small", class: "compact-descriptions" }, () => [
          description("next_run_at", formatFullDateTime(status.nextRunAtMs)),
          description("last_started_at", formatFullDateTime(status.lastStartedAtMs)),
          description("last_finished_at", formatFullDateTime(status.lastFinishedAtMs)),
          description("last_snapshot_id", status.lastSnapshotId ?? "-"),
          description("last_success", status.lastSuccess === null ? "-" : String(status.lastSuccess)),
          description("last_error", status.lastError ?? "-"),
          description("consecutive_failures", formatNumber(status.consecutiveFailureCount)),
          description("recovered_unfinished_runs", formatNumber(status.recoveredUnfinishedRunCount))
        ]),
        componentProps.runResult
          ? h(NAlert, { type: componentProps.runResult.success ? "success" : "error", showIcon: false }, () =>
            `run_now: ${componentProps.runResult?.success ? "success" : "failed"} · ${componentProps.runResult?.snapshotId ?? componentProps.runResult?.error ?? "-"}`
          )
          : null
      ]);
    };
  }
});

const NotificationStatus = defineComponent({
  props: {
    status: Object as () => NotificationStatusType | null
  },
  setup(componentProps) {
    return () => {
      const status = componentProps.status;
      if (!status) return h(NEmpty, { description: "通知状态未加载。" });
      return h("div", { class: "stacked-detail" }, [
        h("div", { class: "status-grid-vue" }, [
          metric("recent", String(status.recentNotifications.length), "notifications"),
          metric("cooldown", formatDurationSeconds(status.cooldownMs / 1000), "per key"),
          metric("suppressed", String(status.suppressedByCooldownCount), "cooldown hits")
        ]),
        status.recentNotifications.length
          ? h("div", { class: "notification-list-vue" }, status.recentNotifications.slice(0, 6).map((record) =>
            h("article", { class: "notification-card-vue", key: record.id }, [
              h("strong", record.title),
              h("span", `${record.severity} · ${record.source} · ${formatFullDateTime(record.createdAtMs)}`),
              h("p", record.body),
              h("code", record.key)
            ])
          ))
          : h(NEmpty, { description: "还没有本地通知记录。" })
      ]);
    };
  }
});

const SettingsDetail = defineComponent({
  props: {
    state: Object as () => SettingsState | null,
    storageStatus: Object as () => StorageMaintenanceStatus | null,
    storageError: {
      type: String as PropType<string | null>,
      default: null
    }
  },
  setup(componentProps) {
    return () => {
      const state = componentProps.state;
      if (!state) return h(NEmpty, { description: "设置详情未加载。" });
      const storageStatus = componentProps.storageStatus;
      return h("div", { class: "stacked-detail" }, [
        h(NDescriptions, { column: 1, size: "small" }, () => [
          description("portable_mode", state.portableMode ? "enabled" : "disabled"),
          description("portable_data_dir", state.portableDataDir ?? "-"),
          description("settings_path", state.settingsPath),
          description("effective_codex_auth_path", state.effectiveCodexAuthPath),
          description("effective_database_path", state.effectiveDatabasePath),
          description("weekly_quota", `${state.settings.weeklyQuota.enabled ? "enabled" : "disabled"} · min ${formatCompact(state.settings.weeklyQuota.minObservedTokens)} · fallback ${state.settings.weeklyQuota.fallbackTotalTokens === null ? "-" : formatCompact(state.settings.weeklyQuota.fallbackTotalTokens)}`),
          description("usage_alerts", `${state.settings.usageAlerts.enabled ? "enabled" : "disabled"} · primary ${formatNullablePercent(state.settings.usageAlerts.primaryRemainingPercentWarning)} · secondary ${formatNullablePercent(state.settings.usageAlerts.secondaryRemainingPercentWarning)}`),
          description("subscription", state.manualSubscription
            ? `${state.manualSubscription.chatgptPlan} · ${state.manualSubscription.renewalOrExpirationDate} · ${state.manualSubscription.statusLabel}`
            : "not configured")
        ]),
        h(NTable, { size: "small", singleLine: false }, () => [
          h("thead", [h("tr", [h("th", "profile"), h("th", "id"), h("th", "input/M"), h("th", "cached/M"), h("th", "output/M")])]),
          h("tbody", state.settings.priceProfiles.map((profile) =>
            h("tr", { key: profile.id }, [
              h("td", `${profile.label}${profile.id === state.settings.activePriceProfileId ? " · active" : ""}`),
              h("td", profile.id),
              h("td", formatCurrency(profile.inputPerMillion)),
              h("td", formatCurrency(profile.cachedInputPerMillion)),
              h("td", formatCurrency(profile.outputPerMillion))
            ])
          ))
        ]),
        storageStatus
          ? h("div", { class: "stacked-detail" }, [
            h("div", { class: "status-grid-vue" }, [
              metric("file_size", formatBytes(storageStatus.fileSizeBytes), storageStatus.existedBeforeOpen ? "existing database" : "created on inspection"),
              metric("schema", String(storageStatus.schemaVersion), `latest ${storageStatus.latestSchemaVersion}`),
              metric("raw_responses", String(storageStatus.rawResponseCount), `${formatNumber(storageStatus.rawResponseChars)} chars`),
              metric("latest_snapshot", formatFullDateTime(storageStatus.latestSnapshotCollectedAtMs), "collected_at")
            ]),
            h(NDescriptions, { column: 1, size: "small" }, () => [
              description("database_path", storageStatus.databasePath)
            ]),
            h(NTable, { size: "small", singleLine: false }, () => [
              h("thead", [h("tr", [h("th", "table"), h("th", "rows")])]),
              h("tbody", storageStatus.tableCounts.map((count) =>
                h("tr", { key: count.tableName }, [h("td", count.tableName), h("td", formatNumber(count.rowCount))])
              ))
            ])
          ])
          : h(NAlert, { type: "warning", showIcon: false }, () => componentProps.storageError ?? "Storage diagnostics are unavailable.")
      ]);
    };
  }
});

function metric(label: string, value: string, detail: string) {
  return h("article", { class: "metric-vue" }, [
    h("span", label),
    h("strong", value),
    h("em", detail)
  ]);
}

function description(label: string, value: string) {
  return h(NDescriptionsItem, { label }, () => value);
}
</script>

<style scoped>
.vue-settings {
  display: grid;
  gap: 12px;
}

.settings-card {
  background: rgba(255, 255, 255, 0.96);
  border: 1px solid #d8dee8;
  border-radius: 8px;
  box-shadow: 0 10px 28px rgba(31, 44, 71, 0.08);
}

.settings-form-vue :deep(.n-input-number) {
  width: 100%;
}

.full-width-control {
  width: 100%;
}

.status-text {
  color: #697586;
  font-size: 0.84rem;
}

.stacked-detail {
  display: grid;
  gap: 12px;
}

.status-grid-vue {
  display: grid;
  gap: 10px;
  grid-template-columns: repeat(2, minmax(0, 1fr));
}

.metric-vue {
  background: #f7f9fc;
  border: 1px solid #d8dee8;
  border-radius: 8px;
  display: grid;
  gap: 5px;
  min-width: 0;
  padding: 10px;
}

.metric-vue span,
.metric-vue em,
.notification-card-vue span {
  color: #697586;
  font-size: 0.78rem;
  font-style: normal;
}

.metric-vue strong {
  color: #111827;
  font-size: 1rem;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}

.notification-list-vue {
  display: grid;
  gap: 10px;
}

.notification-card-vue {
  background: #fff8e1;
  border: 1px solid #f1c21b;
  border-radius: 8px;
  display: grid;
  gap: 5px;
  padding: 10px;
}

.notification-card-vue p {
  margin: 0;
}

.notification-card-vue code {
  color: #697586;
  font-size: 0.78rem;
}

@media (max-width: 760px) {
  .status-grid-vue {
    grid-template-columns: 1fr;
  }
}
</style>
