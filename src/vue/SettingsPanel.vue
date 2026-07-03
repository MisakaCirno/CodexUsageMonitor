<template>
  <div class="vue-settings">
    <n-alert v-if="error" type="error" :show-icon="false">
      <template #header>设置读取失败</template>
      {{ error }}
    </n-alert>

    <n-empty v-else-if="!draft" description="尚未加载设置。" />

    <template v-else>
      <div class="settings-shell">
        <div class="settings-page-toolbar">
          <div>
            <h2>设置</h2>
            <span class="status-text">{{ status }}</span>
          </div>
          <n-space align="center">
            <n-button type="primary" :loading="busy" @click="emitSave">保存设置</n-button>
            <n-button secondary :disabled="busy" @click="$emit('reset')">重置</n-button>
          </n-space>
        </div>

        <n-card title="路径" :bordered="false" class="settings-card">
          <div class="settings-row-grid">
            <article class="settings-row settings-row--wide settings-row--textarea">
              <span class="settings-label">设置文件</span>
              <div class="settings-value">
                <n-input
                  :value="state?.settingsPath ?? '-'"
                  type="textarea"
                  readonly
                  :autosize="{ minRows: 1, maxRows: 3 }"
                />
              </div>
            </article>
            <article class="settings-row settings-row--wide settings-row--textarea">
              <span class="settings-label">数据库</span>
              <div class="settings-value">
                <n-input
                  :value="state?.effectiveDatabasePath ?? '-'"
                  type="textarea"
                  readonly
                  :autosize="{ minRows: 1, maxRows: 3 }"
                />
              </div>
            </article>
          </div>
        </n-card>

        <n-card title="通用" :bordered="false" class="settings-card">
          <div class="settings-row-grid">
            <article class="settings-row">
              <span class="settings-label">语言</span>
              <div class="settings-value">
                <n-select v-model:value="draft.locale" :options="localeOptions" />
              </div>
            </article>
            <article class="settings-row">
              <span class="settings-label">开机自启</span>
              <div class="settings-value settings-value--switch">
                <n-switch v-model:value="draft.launchOnStartup" />
              </div>
            </article>
            <article class="settings-row">
              <span class="settings-label">启动隐藏</span>
              <div class="settings-value settings-value--switch">
                <n-switch v-model:value="draft.startMinimizedToTray" />
              </div>
            </article>
          </div>
        </n-card>

        <n-card title="采集计划" :bordered="false" class="settings-card">
          <template #header-extra>
            <n-space>
              <n-button size="small" type="primary" :loading="schedulerBusy" @click="$emit('startScheduler')">启动</n-button>
              <n-button size="small" secondary :disabled="schedulerBusy" @click="$emit('stopScheduler')">停止</n-button>
              <n-button size="small" secondary :loading="schedulerBusy" @click="$emit('runScheduler')">立即采集</n-button>
            </n-space>
          </template>

          <div class="settings-row-grid">
            <article class="settings-row">
              <span class="settings-label">定时采集</span>
              <div class="settings-value settings-value--switch">
                <n-switch v-model:value="draft.autoRefreshEnabled" />
              </div>
            </article>
            <article class="settings-row">
              <span class="settings-label">启动采集</span>
              <div class="settings-value settings-value--switch">
                <n-switch v-model:value="draft.collectOnStartup" />
              </div>
            </article>
            <article class="settings-row">
              <span class="settings-label">间隔分钟</span>
              <div class="settings-value">
                <n-input-number v-model:value="draft.autoRefreshIntervalMinutes" :min="1" :max="1440" />
              </div>
            </article>
          </div>

          <scheduler-status :status="schedulerStatus" :run-result="schedulerRunResult" />
        </n-card>

        <n-card title="订阅计划" :bordered="false" class="settings-card">
          <template #header-extra>
            <n-button size="small" secondary @click="openSubscriptionPasteDialog">粘贴识别</n-button>
          </template>

          <div class="settings-row-grid">
            <article class="settings-row">
              <span class="settings-label">ChatGPT 套餐</span>
              <div class="settings-value">
                <n-input v-model:value="draft.manualSubscription.chatgptPlan" clearable placeholder="ChatGPT Pro 20x" />
              </div>
            </article>
            <article class="settings-row">
              <span class="settings-label">续订/到期</span>
              <div class="settings-value">
                <n-date-picker
                  v-model:formatted-value="manualSubscriptionDate"
                  type="date"
                  value-format="yyyy-MM-dd"
                  clearable
                  class="full-width-control"
                />
              </div>
            </article>
          </div>
        </n-card>

        <n-card title="提醒与估算" :bordered="false" class="settings-card">
          <div class="settings-row-grid">
            <article class="settings-row">
              <span class="settings-label">周额度估算</span>
              <div class="settings-value settings-value--switch">
                <n-switch v-model:value="draft.weeklyQuota.enabled" />
              </div>
            </article>
            <article class="settings-row">
              <span class="settings-label">阈值提醒</span>
              <div class="settings-value settings-value--switch">
                <n-switch v-model:value="draft.usageAlerts.enabled" />
              </div>
            </article>
            <article class="settings-row">
              <span class="settings-label">不可用提醒</span>
              <div class="settings-value settings-value--switch">
                <n-switch v-model:value="draft.usageAlerts.estimateUnavailableWarning" />
              </div>
            </article>
            <article class="settings-row">
              <span class="settings-label">最小观测</span>
              <div class="settings-value">
                <n-input-number v-model:value="draft.weeklyQuota.minObservedTokens" :min="1" />
              </div>
            </article>
            <article class="settings-row">
              <span class="settings-label">Fallback</span>
              <div class="settings-value">
                <n-input-number v-model:value="draft.weeklyQuota.fallbackTotalTokens" :min="1" clearable placeholder="留空不使用 fallback" />
              </div>
            </article>
            <article class="settings-row">
              <span class="settings-label">5 小时阈值</span>
              <div class="settings-value">
                <n-input-number v-model:value="draft.usageAlerts.primaryRemainingPercentWarning" :min="0" :max="100" :step="0.1" />
              </div>
            </article>
            <article class="settings-row">
              <span class="settings-label">7 天阈值</span>
              <div class="settings-value">
                <n-input-number v-model:value="draft.usageAlerts.secondaryRemainingPercentWarning" :min="0" :max="100" :step="0.1" />
              </div>
            </article>
          </div>
        </n-card>

        <n-card title="数据与路径" :bordered="false" class="settings-card">
          <div class="settings-row-grid">
            <article class="settings-row">
              <span class="settings-label">保留天数</span>
              <div class="settings-value">
                <n-input-number v-model:value="draft.historyRetentionDays" :min="1" :max="3650" clearable />
              </div>
            </article>
            <article class="settings-row">
              <span class="settings-label">保存原始响应</span>
              <div class="settings-value settings-value--switch">
                <n-switch v-model:value="draft.saveRawResponses" />
              </div>
            </article>
            <article class="settings-row settings-row--wide">
              <span class="settings-label">Auth 路径</span>
              <div class="settings-value">
                <n-input v-model:value="draft.codexAuthPathOverride" clearable placeholder="留空使用默认 auth.json" />
              </div>
            </article>
            <article class="settings-row settings-row--wide">
              <span class="settings-label">数据库路径</span>
              <div class="settings-value">
                <n-input v-model:value="draft.databasePathOverride" clearable placeholder="留空使用默认 SQLite 路径" />
              </div>
            </article>
          </div>
        </n-card>

        <n-card title="高级信息" :bordered="false" class="settings-card">
          <n-collapse>
            <n-collapse-item title="诊断信息" name="diagnostics">
              <settings-diagnostics
                :state="state"
                :storage-status="storageStatus"
                :storage-error="storageError"
              />
            </n-collapse-item>
            <n-collapse-item title="通知记录" name="notifications">
              <notification-status :status="notificationStatus" />
            </n-collapse-item>
          </n-collapse>
        </n-card>

        <n-modal
          v-model:show="subscriptionPasteModalVisible"
          preset="card"
          title="识别订阅文本"
          class="subscription-paste-modal"
          style="width: min(560px, 92vw)"
        >
          <n-input
            v-model:value="subscriptionPasteText"
            type="textarea"
            :autosize="{ minRows: 8, maxRows: 14 }"
            placeholder="ChatGPT Pro 20x&#10;&#10;你的套餐将于 2026年7月7日 自动续订"
          />
          <template #footer>
            <n-space justify="end">
              <n-button secondary @click="subscriptionPasteModalVisible = false">取消</n-button>
              <n-button type="primary" @click="applySubscriptionPasteText">识别并填入</n-button>
            </n-space>
          </template>
        </n-modal>
      </div>
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed, defineComponent, h, ref, watch, type PropType } from "vue";
import {
  NAlert,
  NButton,
  NCard,
  NCollapse,
  NCollapseItem,
  NDatePicker,
  NEmpty,
  NInput,
  NInputNumber,
  NModal,
  NSelect,
  NSpace,
  NSwitch,
  NTable
} from "naive-ui";
import {
  formatBytes,
  formatDurationSeconds,
  formatFullDateTime,
  formatNumber
} from "../formatters";
import type {
  AppSettings,
  NotificationStatus as NotificationStatusType,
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
const subscriptionPasteModalVisible = ref(false);
const subscriptionPasteText = ref("");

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

function openSubscriptionPasteDialog(): void {
  subscriptionPasteText.value = draft.value?.manualSubscription.rawText ?? "";
  subscriptionPasteModalVisible.value = true;
}

function applySubscriptionPasteText(): void {
  if (!draft.value) return;
  draft.value.manualSubscription.rawText = subscriptionPasteText.value;
  applySubscriptionPasteDraft(subscriptionPasteText.value, true);
  subscriptionPasteModalVisible.value = false;
}

function applySubscriptionPasteDraft(text: string, overwrite = false): void {
  if (!draft.value) return;
  const parsed = parseSubscriptionPasteDraft(text);
  if (!parsed) return;
  if ((overwrite || !draft.value.manualSubscription.chatgptPlan.trim()) && parsed.chatgptPlan) {
    draft.value.manualSubscription.chatgptPlan = parsed.chatgptPlan;
  }
  if ((overwrite || !draft.value.manualSubscription.renewalOrExpirationDate.trim()) && parsed.renewalOrExpirationDate) {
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
      const statusDetail = status.running
        ? "正在采集"
        : status.enabled
          ? "等待下次采集"
          : "已停止";
      const lastResult = status.lastSuccess === null
        ? "-"
        : status.lastSuccess
          ? "成功"
          : "失败";

      return h("div", { class: "stacked-detail scheduler-detail" }, [
        h("table", { class: "scheduler-status-table" }, [
          h("tbody", [
            statusLine("计划状态", status.enabled ? "已启用" : "已停止", statusDetail),
            statusLine("下次采集", formatFullDateTime(status.nextRunAtMs), `${formatNumber(status.intervalMinutes || 0)} 分钟间隔`),
            statusLine("上次完成", formatFullDateTime(status.lastFinishedAtMs), lastResult),
            statusLine("连续失败", formatNumber(status.consecutiveFailureCount), status.lastError ?? "无错误")
          ])
        ]),
        status.lastError
          ? h(NAlert, { type: "warning", showIcon: false }, () => status.lastError)
          : null,
        componentProps.runResult
          ? h(NAlert, { type: componentProps.runResult.success ? "success" : "error", showIcon: false }, () =>
            `立即采集：${componentProps.runResult?.success ? "成功" : "失败"} · ${componentProps.runResult?.snapshotId ?? componentProps.runResult?.error ?? "-"}`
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
      return h("div", { class: "advanced-stack" }, [
        h("section", { class: "advanced-section" }, [
          h("h4", "通知概览"),
          h("div", { class: "advanced-info-grid" }, [
            infoRow("最近通知", `${formatNumber(status.recentNotifications.length)} 条`),
            infoRow("冷却时间", formatDurationSeconds(status.cooldownMs / 1000), "同类提醒"),
            infoRow("已抑制", `${formatNumber(status.suppressedByCooldownCount)} 次`, "冷却命中")
          ])
        ]),
        status.recentNotifications.length
          ? h("section", { class: "advanced-section" }, [
            h("h4", "最近记录"),
            h("div", { class: "notification-record-list" }, status.recentNotifications.slice(0, 6).map((record) =>
              h("article", { class: "notification-record", key: record.id }, [
                h("div", { class: "notification-record-main" }, [
                  h("strong", record.title),
                  h("span", formatFullDateTime(record.createdAtMs))
                ]),
                h("p", record.body),
                h("div", { class: "notification-record-meta" }, [
                  h("span", `级别：${formatNotificationSeverity(record.severity)}`),
                  h("span", `来源：${record.source}`),
                  h("code", record.key)
                ])
              ])
            ))
          ])
          : h(NEmpty, { description: "还没有本地通知记录。" })
      ]);
    };
  }
});

const SettingsDiagnostics = defineComponent({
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
      return h("div", { class: "advanced-stack" }, [
        h("section", { class: "advanced-section" }, [
          h("h4", "路径与模式"),
          h("div", { class: "advanced-info-list" }, [
            infoRow("便携模式", state.portableMode ? "已启用" : "未启用"),
            infoRow("便携数据目录", state.portableDataDir ?? "-"),
            infoRow("设置文件", state.settingsPath),
            infoRow("Codex 认证文件", state.effectiveCodexAuthPath),
            infoRow("数据库路径", state.effectiveDatabasePath)
          ])
        ]),
        storageStatus
          ? [
            h("section", { class: "advanced-section" }, [
              h("h4", "存储概览"),
              h("div", { class: "advanced-info-grid" }, [
                infoRow("数据库大小", formatBytes(storageStatus.fileSizeBytes), storageStatus.existedBeforeOpen ? "已有数据库" : "检查时创建"),
                infoRow("Schema", String(storageStatus.schemaVersion), `最新 ${storageStatus.latestSchemaVersion}`),
                infoRow("Raw 响应", `${formatNumber(storageStatus.rawResponseCount)} 条`, `${formatNumber(storageStatus.rawResponseChars)} 字符`),
                infoRow("最近快照", formatFullDateTime(storageStatus.latestSnapshotCollectedAtMs), "采集时间")
              ])
            ]),
            h("section", { class: "advanced-section" }, [
              h("h4", "数据表"),
              h(NTable, { size: "small", singleLine: false, class: "advanced-table" }, () => [
                h("thead", [h("tr", [h("th", "表名"), h("th", "行数")])]),
                h("tbody", storageStatus.tableCounts.map((count) =>
                  h("tr", { key: count.tableName }, [h("td", count.tableName), h("td", formatNumber(count.rowCount))])
                ))
              ])
            ])
          ]
          : h(NAlert, { type: "warning", showIcon: false }, () => componentProps.storageError ?? "存储诊断暂不可用。")
      ]);
    };
  }
});

function infoRow(label: string, value: string, detail?: string) {
  return h("div", { class: "advanced-info-row" }, [
    h("span", label),
    h("strong", value),
    detail ? h("em", detail) : null
  ]);
}

function formatNotificationSeverity(severity: string): string {
  switch (severity.toLowerCase()) {
    case "success":
      return "成功";
    case "warning":
      return "警告";
    case "error":
      return "错误";
    case "info":
      return "信息";
    default:
      return severity || "-";
  }
}

function statusLine(label: string, value: string, detail: string) {
  return h("tr", [
    h("th", label),
    h("td", { class: "scheduler-status-main" }, value),
    h("td", { class: "scheduler-status-detail" }, detail)
  ]);
}
</script>

<style scoped>
.vue-settings {
  display: grid;
  gap: 8px;
  justify-items: center;
}

.settings-shell {
  display: grid;
  gap: 10px;
  min-width: 0;
  width: min(100%, 1160px);
}

.settings-page-toolbar {
  align-items: center;
  display: flex;
  gap: 12px;
  justify-content: space-between;
  min-width: 0;
}

.settings-page-toolbar h2 {
  color: #111827;
  font-size: 1rem;
  line-height: 1.2;
  margin: 0 0 2px;
}

.settings-card {
  background: rgba(255, 255, 255, 0.96);
  border: 1px solid #d8dee8;
  border-radius: 8px;
  box-shadow: 0 6px 18px rgba(31, 44, 71, 0.05);
  width: 100%;
}

.settings-card :deep(.n-card-header) {
  align-items: center;
  padding: 10px 14px 6px;
}

.settings-card :deep(.n-card__content) {
  padding: 6px 14px 12px;
}

.settings-row-grid {
  display: grid;
  gap: 0;
  grid-template-columns: 1fr;
  min-width: 0;
  overflow: hidden;
}

.settings-row {
  align-items: center;
  display: grid;
  gap: 14px;
  grid-template-columns: 150px minmax(0, 1fr);
  min-height: 38px;
  min-width: 0;
  padding: 5px 0;
}

.settings-row + .settings-row {
  margin-top: 2px;
}

.settings-row--wide {
  grid-column: auto;
}

.settings-row--textarea {
  align-items: start;
}

.settings-row--textarea .settings-label {
  padding-top: 6px;
}

.settings-label {
  color: #52607a;
  font-size: 0.84rem;
  font-weight: 600;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.settings-value {
  align-items: center;
  display: flex;
  justify-content: flex-start;
  max-width: 460px;
  min-width: 0;
}

.settings-value--switch {
  justify-content: flex-start;
}

.settings-row--wide .settings-value {
  max-width: none;
}

.settings-value :deep(.n-input),
.settings-value :deep(.n-input-number),
.settings-value :deep(.n-select),
.settings-value :deep(.n-date-picker) {
  width: 100%;
}

.settings-value--switch :deep(.n-switch) {
  flex: 0 0 auto;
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
  gap: 8px;
}

.scheduler-detail {
  margin-top: 6px;
}

:deep(.scheduler-status-table) {
  border-collapse: collapse;
  max-width: 760px;
  table-layout: fixed;
  width: 100%;
}

:deep(.scheduler-status-table th),
:deep(.scheduler-status-table td) {
  border-bottom: 1px solid #edf1f6;
  padding: 5px 12px 5px 0;
  text-align: left;
  vertical-align: top;
}

:deep(.scheduler-status-table tr:last-child th),
:deep(.scheduler-status-table tr:last-child td) {
  border-bottom: 0;
}

:deep(.scheduler-status-table th) {
  color: #697586;
  font-size: 0.8rem;
  font-weight: 600;
  width: 92px;
}

:deep(.scheduler-status-main) {
  color: #111827;
  font-size: 0.88rem;
  font-weight: 700;
  width: 190px;
}

:deep(.scheduler-status-detail) {
  color: #697586;
  font-size: 0.8rem;
  word-break: break-word;
}

:deep(.advanced-stack) {
  display: grid;
  gap: 14px;
}

:deep(.advanced-section) {
  display: grid;
  gap: 8px;
  min-width: 0;
}

:deep(.advanced-section h4) {
  color: #334155;
  font-size: 0.84rem;
  font-weight: 700;
  line-height: 1.2;
  margin: 0;
}

:deep(.advanced-info-list) {
  display: grid;
  gap: 2px;
  min-width: 0;
}

:deep(.advanced-info-grid) {
  display: grid;
  gap: 8px 18px;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  min-width: 0;
}

:deep(.advanced-info-row) {
  align-items: baseline;
  display: grid;
  gap: 10px;
  grid-template-columns: 132px minmax(0, 1fr);
  min-width: 0;
  padding: 2px 0;
}

:deep(.advanced-info-grid .advanced-info-row) {
  grid-template-columns: 92px minmax(0, 1fr);
}

:deep(.advanced-info-row span) {
  color: #697586;
  font-size: 0.8rem;
  font-weight: 600;
}

:deep(.advanced-info-row strong) {
  color: #111827;
  font-size: 0.86rem;
  font-weight: 700;
  min-width: 0;
  overflow-wrap: anywhere;
}

:deep(.advanced-info-row em) {
  color: #697586;
  font-size: 0.78rem;
  font-style: normal;
  grid-column: 2;
}

:deep(.advanced-table) {
  max-width: 560px;
}

:deep(.advanced-table th) {
  color: #697586;
  font-weight: 600;
}

:deep(.advanced-table td) {
  color: #111827;
}

:deep(.notification-record-list) {
  display: grid;
  gap: 10px;
  min-width: 0;
}

:deep(.notification-record) {
  border: 1px solid #e3e8ef;
  border-radius: 8px;
  display: grid;
  gap: 6px;
  min-width: 0;
  padding: 9px 10px;
}

:deep(.notification-record-main) {
  align-items: baseline;
  display: flex;
  gap: 12px;
  justify-content: space-between;
  min-width: 0;
}

:deep(.notification-record-main strong) {
  color: #111827;
  font-size: 0.9rem;
  min-width: 0;
}

:deep(.notification-record-main span),
:deep(.notification-record-meta),
:deep(.notification-record-meta span) {
  color: #697586;
  font-size: 0.78rem;
}

:deep(.notification-record p) {
  color: #334155;
  font-size: 0.84rem;
  margin: 0;
}

:deep(.notification-record-meta) {
  align-items: center;
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  min-width: 0;
}

:deep(.notification-record-meta code) {
  color: #697586;
  font-size: 0.78rem;
  overflow-wrap: anywhere;
}

@media (max-width: 760px) {
  .settings-page-toolbar {
    align-items: flex-start;
    flex-direction: column;
  }

  .settings-row-grid {
    grid-template-columns: 1fr;
  }

  .settings-row {
    grid-template-columns: 96px minmax(0, 1fr);
    padding: 7px 10px;
  }

  :deep(.scheduler-status-table) {
    table-layout: auto;
  }

  :deep(.scheduler-status-table th),
  :deep(.scheduler-status-main) {
    width: auto;
  }

  :deep(.advanced-info-grid) {
    grid-template-columns: 1fr;
  }

  :deep(.advanced-info-row),
  :deep(.advanced-info-grid .advanced-info-row) {
    grid-template-columns: 96px minmax(0, 1fr);
  }
}
</style>
