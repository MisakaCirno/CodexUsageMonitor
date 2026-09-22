<template>
  <div class="vue-settings">
    <n-alert v-if="error" type="error" :show-icon="false">
      <template #header>设置读取失败</template>
      {{ error }}
    </n-alert>

    <n-empty v-else-if="!draft" description="尚未加载设置。" />

    <template v-else>
      <div class="settings-shell">
        <div class="app-action-bar settings-page-toolbar">
          <div class="settings-save-state">
            <span :class="settingsStatusDotClass" aria-hidden="true"></span>
            <strong>{{ status }}</strong>
          </div>
          <n-space align="center">
            <n-button type="primary" :loading="busy" @click="emitSave">
              <template #icon><n-icon :component="Save" /></template>
              保存设置
            </n-button>
            <n-button secondary :disabled="busy" @click="$emit('reset')">
              <template #icon><n-icon :component="RotateCcw" /></template>
              重置
            </n-button>
          </n-space>
        </div>

        <n-card title="路径" :bordered="false" class="app-surface settings-card">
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

        <n-card title="通用" :bordered="false" class="app-surface settings-card">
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

        <n-card title="悬浮窗" :bordered="false" class="app-surface settings-card">
          <div class="settings-row-grid">
            <article class="settings-row">
              <span class="settings-label">启用悬浮窗</span>
              <div class="settings-value settings-value--switch">
                <n-switch v-model:value="draft.miniWindow.enabled" />
              </div>
            </article>
            <article class="settings-row">
              <span class="settings-label">显示模式</span>
              <div class="settings-value">
                <n-radio-group v-model:value="draft.miniWindow.displayMode" size="small">
                  <n-radio-button
                    v-for="option in MINI_WINDOW_DISPLAY_MODES"
                    :key="option.value"
                    :value="option.value"
                    :label="option.label"
                  />
                </n-radio-group>
              </div>
            </article>
            <article class="settings-row">
              <span class="settings-label">内容留白</span>
              <div class="settings-value settings-value--range">
                <n-slider
                  v-model:value="draft.miniWindow.contentPaddingPx"
                  :min="0"
                  :max="16"
                  :step="1"
                />
                <n-input-number
                  v-model:value="draft.miniWindow.contentPaddingPx"
                  :min="0"
                  :max="16"
                  :step="1"
                >
                  <template #suffix>px</template>
                </n-input-number>
              </div>
            </article>
            <article class="settings-row">
              <span class="settings-label">底板圆角</span>
              <div class="settings-value settings-value--range">
                <n-slider
                  v-model:value="draft.miniWindow.borderRadiusPx"
                  :min="0"
                  :max="24"
                  :step="1"
                />
                <n-input-number
                  v-model:value="draft.miniWindow.borderRadiusPx"
                  :min="0"
                  :max="24"
                  :step="1"
                >
                  <template #suffix>px</template>
                </n-input-number>
              </div>
            </article>
            <article class="settings-row settings-row--preview">
              <span class="settings-label">效果预览</span>
              <div class="settings-value mini-preview-stage">
                <mini-quota-display
                  class="mini-settings-preview"
                  :style="miniPreviewStyle"
                  :display-mode="draft.miniWindow.displayMode"
                  :windows="miniPreviewWindows"
                  :content-padding-px="draft.miniWindow.contentPaddingPx"
                  :border-radius-px="draft.miniWindow.borderRadiusPx"
                />
              </div>
            </article>
            <article class="settings-row">
              <span class="settings-label">窗口位置</span>
              <div class="settings-value settings-value--position">
                <span>{{ miniWindowPositionLabel }}</span>
                <n-button size="small" secondary :loading="recenteringMiniWindow" @click="recenterMiniWindow">
                  重新居中
                </n-button>
              </div>
            </article>
            <article class="settings-row">
              <span class="settings-label">窗口尺寸</span>
              <div class="settings-value">
                <span>{{ miniWindowSizeLabel }}</span>
              </div>
            </article>
          </div>
        </n-card>

        <n-card title="采集计划" :bordered="false" class="app-surface settings-card">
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

        <n-card
          id="subscription-plan-settings"
          title="订阅计划"
          :bordered="false"
          class="app-surface settings-card"
        >
          <template #header-extra>
            <n-button size="small" secondary @click="openSubscriptionPasteDialog">网页导入</n-button>
          </template>

          <div class="settings-row-grid">
            <article class="settings-row">
              <span class="settings-label">ChatGPT 套餐</span>
              <div class="settings-value">
                <n-input v-model:value="draft.manualSubscription.chatgptPlan" clearable placeholder="ChatGPT Pro 20x" />
              </div>
            </article>
            <article class="settings-row">
              <span class="settings-label">订阅周期</span>
              <div class="settings-value">
                <n-select
                  v-model:value="draft.manualSubscription.billingPeriod"
                  :options="billingPeriodOptions"
                  clearable
                  placeholder="未设置"
                />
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
            <article v-if="draft.manualSubscription.renewalOrExpirationAtMs" class="settings-row">
              <span class="settings-label">精确时间</span>
              <div class="settings-value">
                <n-input :value="formatFullDateTime(draft.manualSubscription.renewalOrExpirationAtMs)" readonly />
              </div>
            </article>
            <template v-if="state?.subscriptionPeriod">
              <article class="settings-row">
                <span class="settings-label">API 订阅周期</span>
                <div class="settings-value settings-period-value">
                  <strong>{{ subscriptionPeriodRangeLabel(
                    state.subscriptionPeriod.apiPeriodStartAtMs,
                    state.subscriptionPeriod.apiPeriodEndAtMs
                  ) }}</strong>
                  <span>接口声明的计费周期</span>
                </div>
              </article>
              <article class="settings-row">
                <span class="settings-label">实际使用周期</span>
                <div class="settings-value settings-period-value">
                  <strong>{{ subscriptionPeriodRangeLabel(
                    state.subscriptionPeriod.effectivePeriodStartAtMs,
                    state.subscriptionPeriod.effectivePeriodEndAtMs
                  ) }}</strong>
                  <span>{{ subscriptionPeriodStatusLabel }}</span>
                </div>
              </article>
            </template>
          </div>
        </n-card>

        <n-card title="提醒与估算" :bordered="false" class="app-surface settings-card">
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

        <n-card title="数据与路径" :bordered="false" class="app-surface settings-card">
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

        <n-card title="高级信息" :bordered="false" class="app-surface settings-card">
          <n-collapse v-model:expanded-names="expandedAdvancedPanels">
            <n-collapse-item title="诊断信息" name="diagnostics">
              <settings-diagnostics
                :state="state"
                :storage-status="storageStatus"
                :storage-error="storageError"
                :data-source-diagnostics="dataSourceDiagnostics"
                :data-source-error="dataSourceError"
                :data-source-busy="dataSourceBusy"
                @refresh="emit('refreshDataSources')"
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
          title="导入 ChatGPT 订阅信息"
          class="subscription-paste-modal"
          style="width: min(760px, 94vw)"
        >
          <div class="subscription-import-stack">
            <section class="subscription-import-section">
              <div class="subscription-import-title">
                <strong>1. 添加 JS 书签</strong>
                <span>推荐方式</span>
              </div>
              <div class="subscription-bookmarklet-row">
                <a
                  :href="subscriptionBookmarkletUrl"
                  class="subscription-bookmarklet-link"
                  draggable="true"
                  title="拖到浏览器书签栏"
                  @click.prevent="copySubscriptionBookmarklet"
                >
                  <bookmark class="size-4" aria-hidden="true" />
                  Codex 订阅采集
                </a>
                <n-button size="small" secondary @click="copySubscriptionBookmarklet">
                  <template #icon><copy class="size-4" aria-hidden="true" /></template>
                  {{ subscriptionBookmarkletCopyLabel }}
                </n-button>
              </div>
              <p>将蓝色链接拖到浏览器书签栏；若无法跨窗口拖动，复制地址后新建书签。使用时在已登录的 chatgpt.com 页面点击该书签。</p>
            </section>

            <n-collapse
              v-model:expanded-names="subscriptionImportExpandedPanels"
              class="subscription-console-fallback"
            >
              <n-collapse-item title="控制台脚本（备用）" name="console-script">
                <div class="subscription-import-section">
                  <div class="subscription-import-title">
                    <span>复制后在 chatgpt.com 的 DevTools Console 中执行。</span>
                    <n-button size="small" secondary @click="copySubscriptionScript">
                      <template #icon><copy class="size-4" aria-hidden="true" /></template>
                      {{ subscriptionScriptCopyLabel }}
                    </n-button>
                  </div>
                  <n-input
                    :value="subscriptionDialogScript"
                    type="textarea"
                    readonly
                    :autosize="{ minRows: 5, maxRows: 8 }"
                  />
                </div>
              </n-collapse-item>
            </n-collapse>

            <section class="subscription-import-section">
              <div class="subscription-import-title">
                <strong>2. 粘贴结果</strong>
                <span>支持脚本 JSON，也兼容旧的订阅文本。</span>
              </div>
              <n-input
                v-model:value="subscriptionPasteText"
                type="textarea"
                :autosize="{ minRows: 7, maxRows: 12 }"
                placeholder="{&#10;  &quot;default_account&quot;: { ... }&#10;}"
              />
            </section>

            <n-alert v-if="subscriptionPasteError" type="warning" :show-icon="false">
              {{ subscriptionPasteError }}
            </n-alert>

            <section
              v-if="subscriptionImportPreview"
              class="subscription-import-preview"
              :class="{ 'subscription-import-preview--blocked': !subscriptionImportPreview.importable }"
            >
              <div class="subscription-import-title">
                <strong>3. 预览结果</strong>
                <span>{{ subscriptionImportPreview.message }}</span>
              </div>
              <dl class="subscription-import-preview-grid">
                <div>
                  <dt>套餐</dt>
                  <dd>{{ subscriptionImportPreview.chatgptPlan || "-" }}</dd>
                </div>
                <div>
                  <dt>有效订阅</dt>
                  <dd>{{ subscriptionImportActiveLabel(subscriptionImportPreview.active) }}</dd>
                </div>
                <div>
                  <dt>订阅周期</dt>
                  <dd>{{ subscriptionImportPreview.billingPeriodLabel || subscriptionImportPreview.billingPeriod || "-" }}</dd>
                </div>
                <div>
                  <dt>续订/到期</dt>
                  <dd>{{ subscriptionImportTimeLabel(subscriptionImportPreview) }}</dd>
                </div>
                <div>
                  <dt>状态</dt>
                  <dd>{{ subscriptionImportPreview.statusLabel || "-" }}</dd>
                </div>
                <div>
                  <dt>来源</dt>
                  <dd>{{ subscriptionImportSourceLabel(subscriptionImportPreview.source) }}</dd>
                </div>
                <div>
                  <dt>检查时间</dt>
                  <dd>
                    {{
                      subscriptionImportPreview.checkedAtMs
                        ? formatFullDateTime(subscriptionImportPreview.checkedAtMs)
                        : "-"
                    }}
                  </dd>
                </div>
              </dl>
            </section>
          </div>
          <template #footer>
            <n-space justify="end">
              <n-button secondary @click="subscriptionPasteModalVisible = false">取消</n-button>
              <n-button secondary :loading="subscriptionImportBusy" @click="parseSubscriptionPasteText">解析结果</n-button>
              <n-button
                type="primary"
                :disabled="busy || !subscriptionImportPreview?.importable"
                @click="applySubscriptionPasteText"
              >
                导入并保存
              </n-button>
            </n-space>
          </template>
        </n-modal>
      </div>
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed, defineComponent, h, nextTick, onBeforeUnmount, onMounted, ref, watch, type PropType } from "vue";
import { useRoute } from "vue-router";
import { Bookmark, Copy, RefreshCw, RotateCcw, Save } from "lucide-vue-next";
import { isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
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
  NIcon,
  NModal,
  NRadioButton,
  NRadioGroup,
  NSelect,
  NSlider,
  NSpace,
  NSwitch,
  NTable,
  NTag
} from "naive-ui";
import {
  formatBytes,
  formatDurationSeconds,
  formatFullDateTime,
  formatNumber
} from "../formatters";
import * as backend from "../backend";
import {
  MINI_WINDOW_DISPLAY_MODES,
  miniWindowRecommendedSize,
  visibleMiniQuotaWindows
} from "../miniWindow";
import MiniQuotaDisplay from "./MiniQuotaDisplay.vue";
import { arrayOf, oneOf, usePersistentUiState } from "./persistentUiState";
import subscriptionBookmarkletScript from "../../scripts/chatgpt-subscription-bookmarklet.js?raw";
import subscriptionDialogScript from "../../scripts/chatgpt-subscription-dialog.js?raw";
import type {
  AppSettings,
  DataSourceCapability,
  DataSourceDiagnostics,
  DataSourceProviderKind,
  DataSourceProviderRole,
  DataSourceResolutionPolicy,
  DataSourceRuntimeResolution,
  MiniQuotaWindow,
  MiniUsageSummary,
  NotificationStatus as NotificationStatusType,
  SchedulerRunResult,
  SchedulerStatus as SchedulerStatusType,
  SettingsState,
  StorageMaintenanceStatus,
  SubscriptionImportPreview
} from "../types";

const props = defineProps<{
  state: SettingsState | null;
  storageStatus: StorageMaintenanceStatus | null;
  storageError: string | null;
  dataSourceDiagnostics: DataSourceDiagnostics | null;
  dataSourceError: string | null;
  dataSourceBusy: boolean;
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
  refreshDataSources: [];
}>();

const route = useRoute();
const settingsStatusDotClass = computed(() => {
  const normalized = props.status.toLowerCase();
  if (normalized.includes("诊断失败")) return "settings-status-dot--warning";
  if (normalized.includes("失败") || normalized.includes("异常")) return "settings-status-dot--error";
  if (normalized.includes("正在")) return "settings-status-dot--info";
  return "settings-status-dot--success";
});

const draft = ref<AppSettings | null>(null);
type AdvancedSettingsPanel = "diagnostics" | "notifications";
const expandedAdvancedPanels = usePersistentUiState<AdvancedSettingsPanel[]>(
  "codex-usage-monitor:settings:expanded-advanced-panels",
  [],
  arrayOf(oneOf<AdvancedSettingsPanel>(["diagnostics", "notifications"]))
);
const subscriptionPasteModalVisible = ref(false);
const subscriptionPasteText = ref("");
const subscriptionPasteError = ref<string | null>(null);
const subscriptionImportPreview = ref<SubscriptionImportPreview | null>(null);
const subscriptionImportBusy = ref(false);
const subscriptionImportExpandedPanels = ref<string[]>(["console-script"]);
const subscriptionScriptCopyLabel = ref("复制脚本");
const subscriptionBookmarkletCopyLabel = ref("复制书签地址");
const subscriptionBookmarkletUrl = `javascript:${encodeURIComponent(subscriptionBookmarkletScript.trim())}`;
const miniPreviewSummary = ref<MiniUsageSummary | null>(null);
const recenteringMiniWindow = ref(false);
let unlistenSettings: UnlistenFn | null = null;

const localeOptions = [
  { label: "中文", value: "zh-CN" },
  { label: "English", value: "en-US" }
];
const billingPeriodOptions = [
  { label: "月度", value: "monthly" },
  { label: "年度", value: "yearly" },
  { label: "每周", value: "weekly" },
  { label: "每日", value: "daily" }
];

watch(
  () => props.state?.settings,
  (settings) => {
    draft.value = settings ? cloneSettings(settings) : null;
  },
  { immediate: true }
);

watch(subscriptionPasteText, () => {
  subscriptionImportPreview.value = null;
  subscriptionPasteError.value = null;
});

watch(
  () => ({ hash: route.hash, ready: Boolean(draft.value) }),
  async ({ hash, ready }) => {
    if (hash !== "#subscription-plan-settings" || !ready) return;
    await nextTick();
    document.getElementById("subscription-plan-settings")?.scrollIntoView({
      behavior: "smooth",
      block: "start"
    });
  },
  { immediate: true }
);

const fallbackMiniPreviewWindows: MiniQuotaWindow[] = [
  previewWindow("5h", "5 小时", 82),
  previewWindow("7d", "7 天", 46)
];

const miniPreviewWindows = computed(() => {
  const summary = miniPreviewSummary.value;
  if (!summary?.windows.some((window) => window.remainingPercent !== null)) {
    return fallbackMiniPreviewWindows;
  }
  return visibleMiniQuotaWindows(summary.windows, summary.quotaMode);
});

const miniPreviewStyle = computed(() => {
  const mode = draft.value?.miniWindow.displayMode ?? "ring";
  const size = miniWindowRecommendedSize(
    mode,
    miniPreviewWindows.value.length,
    draft.value?.miniWindow.contentPaddingPx ?? 2
  );
  return {
    height: `${size.height}px`,
    width: `${size.width}px`
  };
});

const miniWindowPositionLabel = computed(() => {
  const settings = draft.value?.miniWindow;
  if (settings?.positionX === null || settings?.positionY === null || !settings) {
    return "尚未记录，启动时居中";
  }
  return `X ${settings.positionX} · Y ${settings.positionY}`;
});

const miniWindowSizeLabel = computed(() => {
  const settings = draft.value?.miniWindow;
  if (settings?.width === null || settings?.height === null || !settings) {
    return "尚未记录，首次显示时使用推荐尺寸";
  }
  return `${settings.width} × ${settings.height} px`;
});

onMounted(() => {
  void backend.getMiniUsage().then((summary) => {
    miniPreviewSummary.value = summary;
  }).catch(() => undefined);

  if (isTauri()) {
    void listen<AppSettings>("settings-updated", (event) => {
      if (!draft.value) return;
      draft.value.miniWindow.enabled = event.payload.miniWindow.enabled;
      draft.value.miniWindow.positionX = event.payload.miniWindow.positionX;
      draft.value.miniWindow.positionY = event.payload.miniWindow.positionY;
      draft.value.miniWindow.width = event.payload.miniWindow.width;
      draft.value.miniWindow.height = event.payload.miniWindow.height;
    }).then((unlisten) => {
      unlistenSettings = unlisten;
    }).catch(() => undefined);
  }
});

onBeforeUnmount(() => {
  unlistenSettings?.();
});

const manualSubscriptionDate = computed<string | null>({
  get: () => {
    const value = draft.value?.manualSubscription.renewalOrExpirationDate.trim() ?? "";
    return value || null;
  },
  set: (value) => {
    if (draft.value) {
      draft.value.manualSubscription.renewalOrExpirationDate = value ?? "";
      draft.value.manualSubscription.renewalOrExpirationAtMs = null;
    }
  }
});
const subscriptionPeriodStatusLabel = computed(() => {
  const period = props.state?.subscriptionPeriod;
  if (!period) return "";
  const includesGracePeriod = period.effectivePeriodEndAtMs > period.apiPeriodEndAtMs;
  if (period.calibrationStatus === "confirmed") {
    return includesGracePeriod ? "已校准，包含缓冲期" : "已校准";
  }
  return includesGracePeriod ? "已临时计入缓冲期，等待下一周期校准" : "与 API 周期对齐，等待下一周期校准";
});

function emitSave(): void {
  if (!draft.value) return;
  emit("save", cloneSettings(draft.value));
}

function cloneSettings(settings: AppSettings): AppSettings {
  return JSON.parse(JSON.stringify(settings)) as AppSettings;
}

function subscriptionPeriodRangeLabel(fromMs: number, toMs: number): string {
  return `${formatFullDateTime(fromMs)} - ${formatFullDateTime(toMs)}`;
}

async function recenterMiniWindow(): Promise<void> {
  if (!draft.value) return;
  recenteringMiniWindow.value = true;
  try {
    const settings = await backend.recenterMiniWindow();
    draft.value.miniWindow.enabled = settings.enabled;
    draft.value.miniWindow.positionX = settings.positionX;
    draft.value.miniWindow.positionY = settings.positionY;
  } catch (error) {
    console.error("Failed to recenter mini window", error);
  } finally {
    recenteringMiniWindow.value = false;
  }
}

function previewWindow(
  windowKey: "5h" | "7d",
  label: string,
  remainingPercent: number
): MiniQuotaWindow {
  return {
    windowKey,
    label,
    usedPercent: 100 - remainingPercent,
    remainingPercent,
    resetAtMs: null,
    collectedAtMs: null,
    availability: "available",
    lastReset: null
  };
}

function openSubscriptionPasteDialog(): void {
  subscriptionPasteText.value = "";
  subscriptionPasteError.value = null;
  subscriptionImportPreview.value = null;
  subscriptionImportBusy.value = false;
  subscriptionImportExpandedPanels.value = ["console-script"];
  subscriptionScriptCopyLabel.value = "复制脚本";
  subscriptionBookmarkletCopyLabel.value = "复制书签地址";
  subscriptionPasteModalVisible.value = true;
}

async function parseSubscriptionPasteText(): Promise<void> {
  const text = subscriptionPasteText.value.trim();
  if (!text) {
    subscriptionImportPreview.value = null;
    subscriptionPasteError.value = "请先粘贴脚本返回的 JSON。";
    return;
  }

  subscriptionImportBusy.value = true;
  try {
    const preview = await backend.parseSubscriptionImport(text);
    subscriptionImportPreview.value = preview;
    subscriptionPasteError.value = preview.recognized ? null : preview.message;
  } catch (error) {
    subscriptionImportPreview.value = null;
    subscriptionPasteError.value = formatSubscriptionImportError(error);
  } finally {
    subscriptionImportBusy.value = false;
  }
}

function applySubscriptionPasteText(): void {
  if (!draft.value) return;
  const preview = subscriptionImportPreview.value;
  if (!preview?.importable) {
    subscriptionPasteError.value = preview?.message ?? "请先解析并确认可导入的订阅信息。";
    return;
  }

  draft.value.manualSubscription.rawText = preview.rawText || subscriptionPasteText.value.trim();
  draft.value.manualSubscription.chatgptPlan = preview.chatgptPlan;
  draft.value.manualSubscription.billingPeriod = preview.billingPeriod ?? "";
  draft.value.manualSubscription.renewalOrExpirationDate = preview.renewalOrExpirationDate;
  draft.value.manualSubscription.renewalOrExpirationAtMs = preview.renewalOrExpirationAtMs;
  subscriptionPasteError.value = null;
  emit("save", cloneSettings(draft.value));
  subscriptionPasteModalVisible.value = false;
}

async function copySubscriptionScript(): Promise<void> {
  try {
    await navigator.clipboard.writeText(subscriptionDialogScript);
    subscriptionScriptCopyLabel.value = "已复制";
    window.setTimeout(() => {
      subscriptionScriptCopyLabel.value = "复制脚本";
    }, 1200);
  } catch {
    subscriptionScriptCopyLabel.value = "复制失败";
  }
}

async function copySubscriptionBookmarklet(): Promise<void> {
  try {
    await navigator.clipboard.writeText(subscriptionBookmarkletUrl);
    subscriptionBookmarkletCopyLabel.value = "已复制";
    window.setTimeout(() => {
      subscriptionBookmarkletCopyLabel.value = "复制书签地址";
    }, 1200);
  } catch {
    subscriptionBookmarkletCopyLabel.value = "复制失败";
  }
}

function formatSubscriptionImportError(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function subscriptionImportActiveLabel(value: boolean | null): string {
  if (value === true) return "有效";
  if (value === false) return "无有效订阅";
  return "未知";
}

function subscriptionImportSourceLabel(source: string): string {
  if (source === "chatgpt_web") return "ChatGPT 网页";
  if (source === "manual_text") return "旧文本";
  return "未知";
}

function subscriptionImportTimeLabel(preview: SubscriptionImportPreview): string {
  if (preview.renewalOrExpirationAtMs) {
    return formatFullDateTime(preview.renewalOrExpirationAtMs);
  }
  return preview.renewalOrExpirationDate || "-";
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
    },
    dataSourceDiagnostics: {
      type: Object as PropType<DataSourceDiagnostics | null>,
      default: null
    },
    dataSourceError: {
      type: String as PropType<string | null>,
      default: null
    },
    dataSourceBusy: {
      type: Boolean,
      default: false
    }
  },
  emits: {
    refresh: () => true
  },
  setup(componentProps, { emit: componentEmit }) {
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
        renderDataSourceDiagnostics(
          componentProps.dataSourceDiagnostics,
          componentProps.dataSourceError,
          componentProps.dataSourceBusy,
          () => componentEmit("refresh")
        ),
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

function renderDataSourceDiagnostics(
  diagnostics: DataSourceDiagnostics | null,
  error: string | null,
  busy: boolean,
  refresh: () => void
) {
  const heading = h("div", { class: "advanced-section-heading" }, [
    h("h4", "数据源支持矩阵"),
    h(
      NButton,
      {
        size: "small",
        secondary: true,
        loading: busy,
        onClick: refresh
      },
      {
        icon: () => h(NIcon, null, { default: () => h(RefreshCw) }),
        default: () => diagnostics ? "重新探测" : "探测数据源"
      }
    )
  ]);

  if (!diagnostics) {
    return h("section", { class: "advanced-section" }, [
      heading,
      error
        ? h(NAlert, { type: "error", showIcon: false }, () => error)
        : h(NEmpty, {
          description: "手动探测后显示自动路由规则与 App Server 运行状态。"
        })
    ]);
  }

  const appServer = diagnostics.appServer;
  const health = appServer.health;
  const latestResolutionByCapability = new Map(
    diagnostics.latestResolutions.map((resolution) => [resolution.capabilityKey, resolution])
  );
  return h("section", { class: "advanced-section" }, [
    heading,
    h("div", { class: "advanced-info-grid" }, [
      infoRow("自动路由", diagnostics.automaticRouting ? "已启用" : "未启用"),
      infoRow("矩阵 Schema", String(diagnostics.schemaVersion)),
      infoRow("最近探测", formatFullDateTime(diagnostics.generatedAtMs)),
      infoRow("App Server", formatAppServerHealth(health.state), health.executable),
      infoRow("连接时间", formatFullDateTime(health.connectedAtMs)),
      infoRow(
        "请求 / 重启",
        `${formatNumber(health.requestCount)} / ${formatNumber(health.restartCount)}`
      )
    ]),
    error ? h(NAlert, { type: "error", showIcon: false }, () => error) : null,
    diagnostics.runtimeError
      ? h(NAlert, { type: "warning", showIcon: false }, () => diagnostics.runtimeError)
      : null,
    health.lastError
      ? h(NAlert, { type: "warning", showIcon: false }, () => health.lastError)
      : null,
    h("div", { class: "data-source-table-scroll" }, [
      h(NTable, { size: "small", singleLine: false, class: "advanced-table data-source-table" }, () => [
        h("thead", [
          h("tr", [
            h("th", "数据项"),
            h("th", "支持路径"),
            h("th", "路由规则"),
            h("th", "最近实际来源"),
            h("th", "语义边界")
          ])
        ]),
        h(
          "tbody",
          diagnostics.capabilities.map((capability) =>
            h("tr", { key: capability.key }, [
              h("td", { class: "data-source-capability-cell" }, [
                h("strong", formatCapabilityLabel(capability)),
                h("code", capability.key)
              ]),
              h("td", renderProviderRoutes(capability)),
              h("td", formatResolutionPolicy(capability.policy)),
              h(
                "td",
                { class: "data-source-runtime-cell" },
                renderRuntimeResolution(latestResolutionByCapability.get(capability.key) ?? null)
              ),
              h("td", { class: "data-source-contract-cell" }, formatCapabilityContract(capability))
            ])
          )
        )
      ])
    ]),
    h("div", { class: "advanced-section-heading advanced-section-heading--subtle" }, [
      h("h4", "App Server 核心方法探测"),
      h(
        NTag,
        {
          size: "small",
          bordered: false,
          type: health.state === "ready" ? "success" : "warning"
        },
        { default: () => formatAppServerHealth(health.state) }
      )
    ]),
    appServer.methods.length
      ? h("div", { class: "data-source-table-scroll" }, [
        h(NTable, { size: "small", singleLine: false, class: "advanced-table data-source-method-table" }, () => [
          h("thead", [
            h("tr", [h("th", "方法"), h("th", "状态"), h("th", "耗时"), h("th", "说明")])
          ]),
          h(
            "tbody",
            appServer.methods.map((method) =>
              h("tr", { key: method.method }, [
                h("td", [h("strong", formatAppServerMethod(method.method)), h("code", method.method)]),
                h("td", [
                  h(
                    NTag,
                    {
                      size: "small",
                      bordered: false,
                      type: method.success ? "success" : "error"
                    },
                    { default: () => method.success ? "可用" : "不可用" }
                  )
                ]),
                h("td", `${formatNumber(method.durationMs)} ms`),
                h("td", method.error ?? "-")
              ])
            )
          )
        ])
      ])
      : h(NEmpty, { description: "没有方法探测结果。" }),
    renderAppServerShapeSummary(diagnostics)
  ]);
}

function renderRuntimeResolution(resolution: DataSourceRuntimeResolution | null) {
  if (!resolution) {
    return h(
      NTag,
      { size: "small", bordered: false, type: "default" },
      { default: () => "尚无运行记录" }
    );
  }

  const sourceSummary = resolution.provider
    ? formatProvider(resolution.provider)
    : "无可用来源";
  const supplements = resolution.supplementalProviders.length
    ? `补充：${resolution.supplementalProviders.map(formatProvider).join("、")}`
    : null;
  const shadow = resolution.shadow
    ? formatShadowComparison(resolution)
    : null;

  return h("div", { class: "data-source-runtime-stack" }, [
    h(
      NTag,
      {
        size: "small",
        bordered: false,
        type: runtimeResolutionTagType(resolution)
      },
      {
        default: () => resolution.fallbackUsed
          ? `${sourceSummary} · 已回退`
          : sourceSummary
      }
    ),
    supplements ? h("span", supplements) : null,
    h("span", `${formatTransportSource(resolution.transportSource)} · ${formatRouteStatus(resolution.status)}`),
    shadow ? h("span", shadow) : null,
    h("time", { datetime: new Date(resolution.collectedAtMs).toISOString() }, formatFullDateTime(resolution.collectedAtMs)),
    resolution.detail ? h("em", resolution.detail) : null
  ]);
}

function renderProviderRoutes(capability: DataSourceCapability) {
  return h(
    NSpace,
    { size: 5, wrap: true },
    {
      default: () => capability.providers.map((route) =>
        h(
          NTag,
          {
            key: `${capability.key}:${route.provider}`,
            size: "small",
            bordered: false,
            type: providerRoleTagType(route.role)
          },
          { default: () => `${formatProvider(route.provider)} · ${formatProviderRole(route.role)}` }
        )
      )
    }
  );
}

function renderAppServerShapeSummary(diagnostics: DataSourceDiagnostics) {
  const report = diagnostics.appServer;
  if (!report.account && !report.rateLimits && !report.usage) return null;

  return h("section", { class: "advanced-section" }, [
    h("h4", "已确认的数据形状"),
    h("div", { class: "advanced-info-grid" }, [
      infoRow("账户 / 计划", report.account
        ? `${report.account.accountType ?? "-"} / ${report.account.planType ?? "-"}`
        : "不可用"),
      infoRow("额度桶 / 窗口", report.rateLimits
        ? `${formatNumber(report.rateLimits.bucketCount)} / ${formatNumber(report.rateLimits.windowCount)}`
        : "不可用"),
      infoRow("重置额度", report.rateLimits?.resetCreditCount == null
        ? "未知"
        : formatNumber(report.rateLimits.resetCreditCount)),
      infoRow("账户日桶", report.usage?.dailyBucketCount == null
        ? "未知"
        : `${formatNumber(report.usage.dailyBucketCount)} 天`)
    ])
  ]);
}

const capabilityCopy: Record<string, { label: string; contract: string }> = {
  account_and_plan: {
    label: "账户与套餐",
    contract: "当前账号邮箱、认证提供方与套餐身份。"
  },
  quota_and_reset_credits: {
    label: "额度窗口与重置额度",
    contract: "当前计量窗口、重置时间与可用重置额度。"
  },
  account_token_activity: {
    label: "账户 Token 活动",
    contract: "账户级累计、峰值、连续使用与每日 Token 活动；不等同于工作区统计。"
  },
  workspace_daily_usage: {
    label: "工作区每日用量",
    contract: "按日期、客户端和模型聚合的工作区分析数据。"
  },
  supplementary_workspace_analytics: {
    label: "工作区补充分析",
    contract: "代码审查、插件、Skill、额度事件等 backend 专有分析。"
  },
  session_rollups_and_timeline: {
    label: "会话汇总与时间线",
    contract: "从本地 rollout JSONL 得出的单会话 Token 汇总与事件时间线。"
  }
};

function formatCapabilityLabel(capability: DataSourceCapability): string {
  return capabilityCopy[capability.key]?.label ?? capability.label;
}

function formatCapabilityContract(capability: DataSourceCapability): string {
  return capabilityCopy[capability.key]?.contract ?? capability.semanticContract;
}

function formatProvider(provider: DataSourceProviderKind): string {
  switch (provider) {
    case "app_server":
      return "Codex App Server";
    case "backend_api":
      return "Backend API";
    case "local_codex_data":
      return "本地 Codex 数据";
  }
}

function formatProviderRole(role: DataSourceProviderRole): string {
  switch (role) {
    case "preferred":
      return "首选";
    case "fallback":
      return "回退";
    case "sole":
      return "唯一来源";
  }
}

function providerRoleTagType(role: DataSourceProviderRole): "success" | "warning" | "default" {
  switch (role) {
    case "preferred":
      return "success";
    case "fallback":
      return "warning";
    case "sole":
      return "default";
  }
}

function runtimeResolutionTagType(
  resolution: DataSourceRuntimeResolution
): "success" | "warning" | "error" | "default" {
  if (resolution.status === "unavailable") return "error";
  if (resolution.fallbackUsed || resolution.status === "partial") return "warning";
  return resolution.provider ? "success" : "default";
}

function formatTransportSource(source: DataSourceRuntimeResolution["transportSource"]): string {
  switch (source) {
    case "live":
      return "实时";
    case "cache":
      return "缓存";
    case "empty":
      return "无数据";
  }
}

function formatRouteStatus(status: DataSourceRuntimeResolution["status"]): string {
  switch (status) {
    case "success":
      return "完整";
    case "partial":
      return "部分可用";
    case "unavailable":
      return "不可用";
  }
}

function formatShadowComparison(resolution: DataSourceRuntimeResolution): string {
  const shadow = resolution.shadow;
  if (!shadow) return "";
  const provider = formatProvider(shadow.shadowProvider);
  switch (shadow.status) {
    case "match":
      return `${provider} 对照：一致`;
    case "mismatch":
      return `${provider} 对照：${shadow.differingFields.length} 项差异`;
    case "unavailable":
      return resolution.fallbackUsed
        ? `${provider}：不可用`
        : `${provider} 对照：不可用`;
    case "not_run":
      return `${provider} 对照：未执行`;
  }
}

function formatResolutionPolicy(policy: DataSourceResolutionPolicy): string {
  return policy === "prefer_in_order" ? "按顺序自动选择" : "保留唯一来源";
}

function formatAppServerHealth(state: DataSourceDiagnostics["appServer"]["health"]["state"]): string {
  switch (state) {
    case "idle":
      return "未启动";
    case "starting":
      return "启动中";
    case "ready":
      return "就绪";
    case "unavailable":
      return "不可用";
  }
}

function formatAppServerMethod(method: string): string {
  switch (method) {
    case "account/read":
      return "账户信息";
    case "account/rateLimits/read":
      return "额度与重置";
    case "account/usage/read":
      return "账户用量";
    default:
      return method;
  }
}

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

.settings-save-state {
  align-items: center;
  color: #697586;
  display: inline-flex;
  font-size: 0.82rem;
  gap: 7px;
  min-width: 0;
}

.settings-save-state > span {
  border-radius: 999px;
  height: 7px;
  width: 7px;
}

.settings-status-dot--success {
  background: var(--color-success);
}

.settings-status-dot--info {
  background: var(--color-primary);
}

.settings-status-dot--warning {
  background: var(--color-warning);
}

.settings-status-dot--error {
  background: var(--color-danger);
}

.settings-save-state strong {
  font-weight: 600;
}

.settings-card {
  width: 100%;
}

#subscription-plan-settings {
  scroll-margin-top: 112px;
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

.settings-row--preview {
  align-items: start;
}

.settings-row--preview .settings-label {
  padding-top: 8px;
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

.settings-period-value {
  align-items: flex-start;
  display: grid;
  gap: 2px;
}

.settings-period-value strong {
  color: #1f2937;
  font-size: 0.85rem;
  font-weight: 650;
}

.settings-period-value span {
  color: #697586;
  font-size: 0.76rem;
}

.settings-value--range {
  display: grid;
  gap: 12px;
  grid-template-columns: minmax(120px, 1fr) 104px;
}

.settings-value--position {
  gap: 12px;
  justify-content: space-between;
}

.settings-value--position > span {
  color: #52607a;
  font-size: 0.84rem;
}

.mini-preview-stage {
  align-items: center;
  background: #eef2f7;
  border: 1px dashed #c7d0df;
  justify-content: center;
  min-height: 116px;
  padding: 12px;
}

.mini-settings-preview {
  flex: 0 0 auto;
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

.subscription-import-stack {
  display: grid;
  gap: 14px;
  min-width: 0;
}

.subscription-import-section {
  display: grid;
  gap: 8px;
  min-width: 0;
}

.subscription-import-title {
  align-items: center;
  display: flex;
  gap: 10px;
  justify-content: space-between;
  min-width: 0;
}

.subscription-import-title strong {
  color: #111827;
  font-size: 0.9rem;
}

.subscription-import-title span,
.subscription-import-section p {
  color: #697586;
  font-size: 0.8rem;
}

.subscription-import-section p {
  margin: 0;
}

.subscription-bookmarklet-row {
  align-items: center;
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.subscription-bookmarklet-link {
  align-items: center;
  background: #eff6ff;
  border: 1px solid #bfdbfe;
  border-radius: 6px;
  color: #1d4ed8;
  cursor: grab;
  display: inline-flex;
  font-size: 0.82rem;
  font-weight: 600;
  gap: 7px;
  min-height: 32px;
  padding: 0 10px;
  text-decoration: none;
}

.subscription-bookmarklet-link:hover {
  background: #dbeafe;
  border-color: #93c5fd;
}

.subscription-console-fallback {
  border-bottom: 1px solid #e5e7eb;
  border-top: 1px solid #e5e7eb;
}

.subscription-import-preview {
  background: #f8fafc;
  border: 1px solid #dbe5f0;
  border-radius: 8px;
  display: grid;
  gap: 10px;
  min-width: 0;
  padding: 12px;
}

.subscription-import-preview--blocked {
  background: #fff7ed;
  border-color: #fed7aa;
}

.subscription-import-preview-grid {
  display: grid;
  gap: 8px 18px;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  margin: 0;
}

.subscription-import-preview-grid div {
  display: grid;
  gap: 2px;
  min-width: 0;
}

.subscription-import-preview-grid dt {
  color: #697586;
  font-size: 0.75rem;
}

.subscription-import-preview-grid dd {
  color: #1f2937;
  font-size: 0.86rem;
  font-weight: 650;
  margin: 0;
  min-width: 0;
  overflow-wrap: anywhere;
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

:deep(.advanced-section-heading) {
  align-items: center;
  display: flex;
  gap: 12px;
  justify-content: space-between;
  min-width: 0;
}

:deep(.advanced-section-heading--subtle) {
  border-top: 1px solid #e8edf3;
  margin-top: 2px;
  padding-top: 12px;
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

:deep(.data-source-table-scroll) {
  max-width: 100%;
  overflow-x: auto;
}

:deep(.data-source-table) {
  max-width: none;
  min-width: 1120px;
}

:deep(.data-source-method-table) {
  max-width: none;
  min-width: 640px;
}

:deep(.data-source-capability-cell) {
  display: grid;
  gap: 3px;
  min-width: 150px;
}

:deep(.data-source-capability-cell strong) {
  font-size: 0.84rem;
}

:deep(.data-source-capability-cell code),
:deep(.data-source-method-table code) {
  color: #697586;
  display: block;
  font-size: 0.72rem;
  margin-top: 2px;
  overflow-wrap: anywhere;
}

:deep(.data-source-contract-cell) {
  color: #526173;
  font-size: 0.8rem;
  min-width: 230px;
}

:deep(.data-source-runtime-cell) {
  min-width: 190px;
}

:deep(.data-source-runtime-stack) {
  align-items: start;
  display: grid;
  gap: 3px;
}

:deep(.data-source-runtime-stack > span),
:deep(.data-source-runtime-stack > time),
:deep(.data-source-runtime-stack > em) {
  color: #697586;
  font-size: 0.72rem;
  font-style: normal;
  overflow-wrap: anywhere;
}

:deep(.data-source-runtime-stack > em) {
  color: #526173;
  max-width: 260px;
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
