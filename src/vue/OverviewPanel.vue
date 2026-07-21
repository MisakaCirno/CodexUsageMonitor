<template>
  <div class="grid gap-4">
    <n-alert
      v-if="guidance"
      :type="guidance.color"
      :title="guidance.title"
      :show-icon="false"
    >
      {{ guidance.message }}
    </n-alert>

    <n-alert
      v-if="usageAccessState"
      :type="usageAccessState.type"
      :title="usageAccessState.title"
      :show-icon="false"
    >
      {{ usageAccessState.message }}
    </n-alert>

    <section class="grid gap-3">
      <section-header
        title="当前额度"
      />

      <article
        v-if="props.result"
        class="overflow-hidden rounded-lg border bg-white text-sm shadow-sm"
        :class="subscriptionBanner ? subscriptionBannerToneClass : 'border-dashed border-slate-300 bg-white/70'"
      >
        <div
          class="px-4"
          :class="resetCreditListCollapsed
            ? 'flex min-h-11 items-center justify-between gap-3 py-2'
            : 'grid gap-2 py-3 sm:grid-cols-[minmax(0,1fr)_auto] sm:items-center'"
        >
          <div v-if="resetCreditListCollapsed" class="flex min-w-0 items-center gap-2 overflow-hidden text-xs">
            <span class="shrink-0 font-medium text-slate-400">订阅计划</span>
            <span class="h-3 w-px shrink-0 bg-slate-200" aria-hidden="true"></span>
            <template v-if="subscriptionBanner">
              <strong class="min-w-0 truncate text-sm font-semibold text-slate-950">{{ subscriptionBanner.plan }}</strong>
              <span v-if="subscriptionBanner.billingPeriodLabel" class="shrink-0 text-slate-500">{{ subscriptionBanner.billingPeriodLabel }}</span>
              <span class="shrink-0 font-medium text-slate-700">{{ subscriptionBanner.remainingLabel }}</span>
              <button
                v-if="subscriptionBanner.expired"
                type="button"
                class="inline-flex h-6 shrink-0 items-center gap-1 rounded border border-red-200 bg-white/80 px-1.5 text-[11px] font-medium text-red-700 transition hover:border-red-300 hover:bg-white"
                @click="openSubscriptionSettings"
              >
                <pencil-line class="h-3 w-3" aria-hidden="true" />
                填写
              </button>
              <span class="hidden truncate text-slate-500 sm:inline">{{ subscriptionBanner.dateLabel }}</span>
            </template>
            <span v-else class="truncate font-medium text-slate-600">未设置订阅计划</span>
          </div>
          <div v-else class="min-w-0">
            <span class="text-xs font-medium text-slate-400">订阅计划</span>
            <strong v-if="subscriptionBanner" class="mt-0.5 block truncate text-base font-semibold text-slate-950">{{ subscriptionBanner.plan }}</strong>
            <span v-if="subscriptionBanner" class="mt-1 block truncate text-xs text-slate-500">
              <span v-if="subscriptionBanner.billingPeriodLabel" class="mr-2">{{ subscriptionBanner.billingPeriodLabel }}</span>
              <span class="font-medium text-slate-700">{{ subscriptionBanner.remainingLabel }}</span>
              <button
                v-if="subscriptionBanner.expired"
                type="button"
                class="ml-2 inline-flex h-6 items-center gap-1 rounded border border-red-200 bg-white/80 px-1.5 align-middle text-[11px] font-medium text-red-700 transition hover:border-red-300 hover:bg-white"
                @click="openSubscriptionSettings"
              >
                <pencil-line class="h-3 w-3" aria-hidden="true" />
                填写
              </button>
              <span class="ml-2">{{ subscriptionBanner.dateLabel }}</span>
            </span>
            <span v-else class="mt-0.5 block text-sm text-slate-500">
              <span class="font-medium text-slate-700">未设置订阅计划</span>
              <span class="ml-2">可在设置页补充套餐等级和续费/到期日期。</span>
            </span>
          </div>
          <button
            v-if="resetCreditRows.length"
            type="button"
            class="inline-flex shrink-0 items-center justify-center gap-1.5 rounded-md border border-slate-200 bg-white text-xs font-medium text-slate-600 transition hover:border-slate-300 hover:bg-slate-50 hover:text-slate-950"
            :class="resetCreditListCollapsed ? 'h-8 px-2.5' : 'h-9 px-3'"
            :aria-expanded="!resetCreditListCollapsed"
            :aria-label="resetCreditListCollapsed ? `展开 ${resetCreditRows.length} 张重置卡` : '折叠重置卡列表'"
            @click="toggleResetCreditList"
          >
            <span>重置卡 {{ resetCreditRows.length }}</span>
            <chevron-down
              class="h-3.5 w-3.5 text-slate-400 transition-transform"
              :class="{ 'rotate-180': !resetCreditListCollapsed }"
              aria-hidden="true"
            />
          </button>
        </div>
        <div v-if="resetCreditRows.length && !resetCreditListCollapsed" class="border-t border-slate-200">
          <reset-credit-list :credits="resetCreditRows" />
        </div>
      </article>

      <div
        v-if="!quotaWindows.length"
        class="rounded-lg border border-dashed border-slate-300 bg-white/70 px-4 py-8 text-center text-sm text-slate-500"
      >
        {{ quotaEmptyMessage }}
      </div>
      <div v-else class="grid gap-3 md:grid-cols-2">
        <quota-window-panel
          v-for="window in quotaWindows"
          :key="window.key"
          :window="window"
        />
      </div>

      <slot name="quota-detail"></slot>
    </section>

    <section class="grid gap-3">
      <section-header
        title="消耗统计"
      />

      <n-alert
        v-if="usageSummaryError"
        type="warning"
        title="用量汇总读取失败"
        :show-icon="false"
      >
        {{ usageSummaryError }}
      </n-alert>

      <div v-if="consumptionRows.length" class="grid gap-3 md:grid-cols-2">
        <article
          v-for="row in consumptionRows"
          :key="row.key"
          class="app-surface grid gap-4 p-4"
        >
          <header class="grid gap-2 sm:grid-cols-[minmax(0,1fr)_auto] sm:items-start">
            <div class="min-w-0">
              <strong class="block text-base font-semibold text-slate-950">{{ row.title }}</strong>
              <p class="mt-1 truncate text-xs text-slate-500">{{ row.rangeLabel }}</p>
            </div>
            <span class="w-fit rounded-md bg-slate-100 px-2 py-1 text-xs font-semibold text-slate-600">{{ row.note }}</span>
          </header>

          <div class="grid grid-cols-2 gap-2">
            <div class="rounded-md bg-slate-50 px-3 py-2.5">
              <span class="text-xs text-slate-500">Token 总计</span>
              <strong class="mt-1 block text-lg font-semibold tabular-nums text-slate-950">{{ row.tokenLabel }}</strong>
            </div>
            <div class="rounded-md bg-slate-50 px-3 py-2.5">
              <span class="text-xs text-slate-500">估算价格</span>
              <strong class="mt-1 block text-lg font-semibold tabular-nums text-slate-950">{{ row.costLabel }}</strong>
              <span class="mt-1 block truncate text-xs text-slate-500">{{ row.priceLabel }}</span>
            </div>
            <div class="rounded-md bg-slate-50 px-3 py-2.5">
              <span class="text-xs text-slate-500">缓存命中率</span>
              <strong class="mt-1 block text-base font-semibold tabular-nums text-slate-950">{{ row.cacheHitRateLabel }}</strong>
            </div>
            <div class="rounded-md bg-slate-50 px-3 py-2.5">
              <span class="text-xs text-slate-500">Turns / Threads</span>
              <strong class="mt-1 block text-base font-semibold tabular-nums text-slate-950">{{ row.turnsLabel }} / {{ row.threadsLabel }}</strong>
            </div>
          </div>

          <div class="grid gap-3">
            <div class="grid gap-2">
              <div class="flex items-center justify-between gap-3">
                <span class="text-xs font-medium text-slate-500">Token 构成</span>
                <span class="text-xs text-slate-400">真实占比</span>
              </div>
              <div
                class="flex h-2.5 overflow-hidden rounded-full bg-slate-100 ring-1 ring-slate-200"
                :aria-label="row.tokenCompositionLabel"
                role="img"
              >
                <span
                  v-for="segment in row.tokenCompositionSegments"
                  :key="segment.key"
                  class="h-full"
                  :style="{ width: `${segment.percent}%`, backgroundColor: segment.color }"
                  :title="`${segment.label}: ${segment.valueLabel}`"
                ></span>
              </div>
              <div class="grid gap-1 text-xs text-slate-600">
                <span
                  v-for="segment in row.tokenCompositionSegments"
                  :key="segment.key"
                  class="flex justify-between gap-3"
                >
                  <span class="inline-flex items-center gap-1.5">
                    <span class="size-2 rounded-full" :style="{ backgroundColor: segment.color }"></span>
                    <span>{{ segment.label }}</span>
                  </span>
                  <strong class="tabular-nums text-slate-800">{{ segment.valueLabel }}</strong>
                </span>
              </div>
            </div>

            <div class="grid gap-2">
              <div class="flex items-center justify-between gap-3">
                <span class="text-xs font-medium text-slate-500">成本构成</span>
                <span class="text-xs text-slate-400">按当前价格估算</span>
              </div>
              <div
                class="flex h-2.5 overflow-hidden rounded-full bg-slate-100 ring-1 ring-slate-200"
                :aria-label="row.costCompositionLabel"
                role="img"
              >
                <span
                  v-for="segment in row.costCompositionSegments"
                  :key="segment.key"
                  class="h-full"
                  :style="{ width: `${segment.percent}%`, backgroundColor: segment.color }"
                  :title="`${segment.label}: ${segment.valueLabel}`"
                ></span>
              </div>
              <div class="grid gap-1 text-xs text-slate-600">
                <span
                  v-for="segment in row.costCompositionSegments"
                  :key="segment.key"
                  class="flex justify-between gap-3"
                >
                  <span class="inline-flex items-center gap-1.5">
                    <span class="size-2 rounded-full" :style="{ backgroundColor: segment.color }"></span>
                    <span>{{ segment.label }}</span>
                  </span>
                  <strong class="tabular-nums text-slate-800">{{ segment.valueLabel }}</strong>
                </span>
                <span v-if="!row.costCompositionSegments.length" class="text-slate-400">等待价格配置或 token 数据。</span>
              </div>
            </div>
          </div>
        </article>
      </div>

      <article
        v-if="priceDraft"
        class="app-surface"
      >
        <button
          type="button"
          class="grid w-full gap-2 px-4 py-3 text-left sm:grid-cols-[minmax(0,1fr)_auto] sm:items-center"
          :aria-expanded="!priceSettingsCollapsed"
          @click="priceSettingsCollapsed = !priceSettingsCollapsed"
        >
          <div class="min-w-0">
            <span class="text-xs font-medium text-slate-400">价格设置</span>
            <strong class="mt-0.5 block truncate text-sm font-semibold text-slate-950">{{ activePriceDraft.label || activePrice?.label || "未选择价格 profile" }}</strong>
          </div>
          <span class="text-xs font-medium text-slate-500">{{ priceSettingsCollapsed ? `${priceDraft.priceProfiles.length} 项 · 展开` : "折叠" }}</span>
        </button>
        <div v-if="!priceSettingsCollapsed" class="grid gap-3 border-t border-slate-200 px-4 py-3">
          <n-alert
            v-if="priceSettingsError"
            type="warning"
            title="价格设置保存失败"
            :show-icon="false"
          >
            {{ priceSettingsError }}
          </n-alert>

          <div class="overflow-x-auto rounded-md border border-slate-200">
            <table class="min-w-[760px] w-full border-collapse text-sm">
              <thead class="bg-slate-50 text-xs font-medium text-slate-500">
                <tr>
                  <th class="w-16 px-3 py-2 text-left">启用</th>
                  <th class="min-w-52 px-3 py-2 text-left">模型 / profile</th>
                  <th class="w-40 px-3 py-2 text-left">Input $/M</th>
                  <th class="w-44 px-3 py-2 text-left">Cached input $/M</th>
                  <th class="w-40 px-3 py-2 text-left">Output $/M</th>
                  <th class="w-20 px-3 py-2 text-right">操作</th>
                </tr>
              </thead>
              <tbody>
                <tr
                  v-for="profile in priceDraft.priceProfiles"
                  :key="profile.id"
                  class="border-t border-slate-200"
                >
                  <td class="px-3 py-2 align-middle">
                    <input
                      type="radio"
                      name="active-price-profile"
                      class="size-4 accent-slate-950"
                      :checked="priceDraft.activePriceProfileId === profile.id"
                      :aria-label="`启用 ${profile.label || profile.id}`"
                      @change="priceDraft.activePriceProfileId = profile.id"
                    />
                  </td>
                  <td class="px-3 py-2 align-middle">
                    <n-input v-model:value="profile.label" placeholder="模型或价格 profile 名称" />
                  </td>
                  <td class="px-3 py-2 align-middle">
                    <n-input-number v-model:value="profile.inputPerMillion" :min="0" :step="0.0001" class="w-full" />
                  </td>
                  <td class="px-3 py-2 align-middle">
                    <n-input-number v-model:value="profile.cachedInputPerMillion" :min="0" :step="0.0001" class="w-full" />
                  </td>
                  <td class="px-3 py-2 align-middle">
                    <n-input-number v-model:value="profile.outputPerMillion" :min="0" :step="0.0001" class="w-full" />
                  </td>
                  <td class="px-3 py-2 text-right align-middle">
                    <n-button
                      size="small"
                      quaternary
                      type="error"
                      :disabled="priceDraft.priceProfiles.length <= 1"
                      @click="removePriceProfile(profile.id)"
                    >
                      删除
                    </n-button>
                  </td>
                </tr>
              </tbody>
            </table>
          </div>

          <div class="flex flex-wrap items-center justify-between gap-2">
            <span class="text-xs text-slate-500">{{ priceSettingsStatus }}</span>
            <div class="flex flex-wrap items-center gap-2">
              <n-button size="small" secondary @click="addPriceProfile">新增模型价格</n-button>
              <n-button
                size="small"
                type="primary"
                :loading="priceSettingsBusy"
                :disabled="!priceDraft.priceProfiles.length"
                @click="emitSavePriceSettings"
              >
                保存价格设置
              </n-button>
            </div>
          </div>
        </div>
      </article>

      <div
        v-else-if="props.result"
        class="rounded-lg border border-dashed border-slate-300 bg-white/70 px-4 py-4 text-sm text-slate-500"
      >
        还没有可用于估算的价格设置。
      </div>
      <div
        v-else
        class="rounded-lg border border-dashed border-slate-300 bg-white/70 px-4 py-8 text-center text-sm text-slate-500"
      >
        等待实时数据返回。
      </div>
    </section>

  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useRouter } from "vue-router";
import { NAlert, NButton, NInput, NInputNumber } from "naive-ui";
import { ChevronDown, PencilLine } from "lucide-vue-next";
import {
  clampPercent,
  formatCompact,
  formatCurrency,
  formatDateTime,
  formatDurationSeconds,
  formatFullDateTime,
  formatNullablePercent,
  formatWindowLabel,
  formatWindowSeconds
} from "../formatters";
import type {
  ApiEquivalentCostEstimate,
  AppSettings,
  DashboardResult,
  ParsedResetCredit,
  PriceProfileSetting,
  QuotaWindow,
  ReportUsageWindow,
  SettingsState,
  Totals,
  UsageReport
} from "../types";
import QuotaWindowPanel from "./overview/QuotaWindowPanel.vue";
import ResetCreditList from "./overview/ResetCreditList.vue";
import SectionHeader from "./overview/SectionHeader.vue";
import { usePersistentBoolean } from "./persistentUiState";
import type {
  QuotaWindowDisplay,
  ResetCreditDisplay,
  Tone
} from "./overview/types";

const DAY_MS = 24 * 60 * 60 * 1000;

type SubscriptionBanner = {
  plan: string;
  billingPeriodLabel: string | null;
  remainingLabel: string;
  dateLabel: string;
  tone: Tone;
  expired: boolean;
};

type UsageAccessState = {
  type: "info" | "warning" | "error";
  title: string;
  message: string;
};

type ConsumptionRow = {
  key: string;
  title: string;
  rangeLabel: string;
  tokenLabel: string;
  uncachedInputLabel: string;
  cachedInputLabel: string;
  outputLabel: string;
  tokenCompositionSegments: TokenCompositionSegment[];
  tokenCompositionLabel: string;
  costCompositionSegments: TokenCompositionSegment[];
  costCompositionLabel: string;
  cacheHitRateLabel: string;
  turnsLabel: string;
  threadsLabel: string;
  costLabel: string;
  priceLabel: string;
  note: string;
};

type TokenCompositionSegment = {
  key: string;
  label: string;
  valueLabel: string;
  percent: number;
  color: string;
};

type CostBreakdown = {
  input: number;
  cachedInput: number;
  output: number;
  total: number;
};

const props = defineProps<{
  result: DashboardResult | null;
  fatalError: string | null;
  sevenDayUsageReport: UsageReport | null;
  sevenDayUsageRangeLabel: string | null;
  subscriptionUsageReport: UsageReport | null;
  subscriptionUsageRangeLabel: string | null;
  usageSummaryError: string | null;
  settingsState: SettingsState | null;
  priceSettingsBusy: boolean;
  priceSettingsStatus: string;
  priceSettingsError: string | null;
}>();

const emit = defineEmits<{
  savePriceSettings: [settings: AppSettings];
  setResetCreditListCollapsed: [collapsed: boolean];
}>();

const router = useRouter();
const priceSettingsCollapsed = usePersistentBoolean("codex-usage-monitor:overview:price-settings-collapsed", true);
const resetCreditListCollapsed = ref(false);
const priceDraft = ref<AppSettings | null>(null);

watch(
  () => props.settingsState?.settings,
  (settings) => {
    priceDraft.value = settings ? cloneSettings(settings) : null;
  },
  { immediate: true }
);

watch(
  () => props.settingsState?.settings.overviewUi.resetCreditListCollapsed,
  (collapsed) => {
    if (typeof collapsed === "boolean") resetCreditListCollapsed.value = collapsed;
  },
  { immediate: true }
);

function toggleResetCreditList(): void {
  const collapsed = !resetCreditListCollapsed.value;
  resetCreditListCollapsed.value = collapsed;
  emit("setResetCreditListCollapsed", collapsed);
}

function openSubscriptionSettings(): void {
  void router.push({ name: "settings", hash: "#subscription-plan-settings" });
}

const guidance = computed(() => {
  const result = props.result;
  if (props.fatalError) {
    return {
      color: "error" as const,
      title: "刷新失败",
      message: props.fatalError
    };
  }
  if (!result) {
    return {
      color: "info" as const,
      title: "等待刷新",
      message: "刷新后这里会显示 Codex 用量、额度窗口和接口状态。"
    };
  }
  if (result.credentialStatus !== "valid") {
    return {
      color: "error" as const,
      title: "Codex OAuth 凭据不可用",
      message: result.credentialMessage ?? "请检查 Codex 登录状态。"
    };
  }
  if (result.storageError) {
    return {
      color: "warning" as const,
      title: "实时数据已返回，但本地缓存失败",
      message: result.storageError
    };
  }
  if (!result.success) {
    return {
      color: "warning" as const,
      title: "部分接口请求失败",
      message: result.error ?? "实时数据可能不完整。"
    };
  }
  return null;
});

const liveQuotaWindows = computed(() => orderedQuotaWindows(
  quotaWindowsFromParsed(props.result?.usage.parsedResponse ?? null)
));
const cachedQuotaWindowRows = computed(() => props.sevenDayUsageReport?.latestUsageWindows ?? []);
const cachedQuotaWindows = computed(() => orderedQuotaWindows(
  quotaWindowsFromReport(cachedQuotaWindowRows.value)
));
const usingCachedQuotaWindows = computed(() => Boolean(
  props.result
  && !props.result.usage.ok
  && !liveQuotaWindows.value.length
  && cachedQuotaWindows.value.length
));
const displayedQuotaWindows = computed(() => {
  if (liveQuotaWindows.value.length) return liveQuotaWindows.value;
  return usingCachedQuotaWindows.value ? cachedQuotaWindows.value : [];
});
const cachedQuotaCollectedAtMs = computed(() => cachedQuotaWindowRows.value.reduce(
  (latest, window) => Math.max(latest, window.sourceCollectedAtMs),
  0
) || null);

const usageAccessState = computed<UsageAccessState | null>(() => {
  const result = props.result;
  const parsed = result?.usage.parsedResponse;
  if (!result) return null;

  if (usingCachedQuotaWindows.value) {
    const collectedAt = cachedQuotaCollectedAtMs.value;
    return {
      type: "warning",
      title: "当前额度使用最近缓存",
      message: collectedAt
        ? `本次额度接口请求失败，正在显示 ${formatFullDateTime(collectedAt)} 的最近一次成功数据；实际额度可能已经变化。`
        : "本次额度接口请求失败，正在显示最近一次成功数据；实际额度可能已经变化。"
    };
  }

  if (!result.usage.ok || !parsed || parsed.kind !== "wham_usage") return null;

  const planType = parsed.access.planType?.trim().toLowerCase() ?? null;
  const blocked = parsed.access.allowed === false || parsed.access.limitReached === true;
  const window = parsed.windows.find((item) => item.windowKey === "primary") ?? parsed.windows[0];
  const windowLabel = window ? formatWindowLabel(window.limitWindowSeconds, "当前额度窗口") : "当前额度窗口";
  const resetLabel = window?.resetAtMs ? formatFullDateTime(window.resetAtMs) : null;

  if (blocked) {
    const planLabel = planType === "free" ? "免费额度" : "Codex 额度";
    return {
      type: "error",
      title: `${planLabel}已用尽`,
      message: resetLabel
        ? `实时接口报告当前请求已被额度限制，${windowLabel}预计于 ${resetLabel} 重置。`
        : `实时接口报告当前请求已被额度限制，${windowLabel}暂时不可用。`
    };
  }

  if (planType === "free") {
    return {
      type: "warning",
      title: "Codex 当前使用免费额度",
      message: `实时接口报告套餐为 Free，当前仅提供 ${windowLabel}；付费套餐的 5 小时和 7 天额度窗口暂不可用。`
    };
  }

  return null;
});

const fiveHourQuotaUnavailable = computed(() => {
  const parsed = props.result?.usage.parsedResponse;
  if (!parsed || parsed.kind !== "wham_usage") return false;
  if (parsed.access.planType?.trim().toLowerCase() === "free") return false;
  const hasFiveHourWindow = parsed.windows.some((window) => (
    window.limitWindowSeconds === 18_000
    || (window.limitWindowSeconds === null && window.windowKey === "primary")
  ));
  const hasSevenDayWindow = parsed.windows.some((window) => (
    window.limitWindowSeconds === 604_800
    || (window.limitWindowSeconds === null && window.windowKey === "secondary")
  ));
  return hasSevenDayWindow && !hasFiveHourWindow;
});

const quotaWindows = computed<QuotaWindowDisplay[]>(() => {
  const windows: QuotaWindowDisplay[] = displayedQuotaWindows.value.map((window) => {
    const remaining = quotaRemainingPercent(window);
    return {
      key: window.key,
      label: window.label,
      shortLabel: quotaShortLabel(window),
      remainingLabel: formatNullablePercent(remaining),
      remainingPercent: remaining,
      usedLabel: formatNullablePercent(window.usedPercent),
      windowSize: formatWindowSeconds(window.windowSeconds),
      resetAt: formatDateTime(window.resetAtMs),
      resetIn: formatDurationSeconds(window.resetAfterSeconds),
      usedPercent: window.usedPercent,
      tone: quotaTone(remaining),
      availability: "available" as const,
      unavailableHint: null
    };
  });

  if (fiveHourQuotaUnavailable.value && !windows.some((window) => window.shortLabel === "5h")) {
    windows.unshift({
      key: "five-hour-temporarily-unavailable",
      label: "5 小时额度",
      shortLabel: "5h",
      remainingLabel: "-",
      remainingPercent: null,
      usedLabel: "-",
      windowSize: "5 小时",
      resetAt: "-",
      resetIn: "-",
      usedPercent: null,
      tone: "neutral",
      availability: "temporarily_unavailable",
      unavailableHint: "OpenAI 实时接口当前仅返回 7 天额度。5 小时额度不是 0%，也不是已用尽；历史采样仍保留在额度变化图中。"
    });
  }

  return windows;
});

const quotaEmptyMessage = computed(() => props.result && !props.result.usage.ok
  ? "额度接口请求失败，且没有可用的历史额度记录。"
  : "没有解析到额度窗口。"
);

const subscriptionBanner = computed<SubscriptionBanner | null>(() => {
  const subscription = props.settingsState
    ? props.settingsState.manualSubscription
    : props.result?.manualSubscription;
  if (!subscription) return null;

  const expiryMs = subscription.renewalOrExpirationAtMs ?? subscription.renewalOrExpirationDateMs;
  const remaining = subscriptionRemaining(expiryMs, subscription.renewalOrExpirationDate);
  const tone = subscriptionTone(subscription.status, remaining);

  return {
    plan: subscription.chatgptPlan,
    billingPeriodLabel: subscription.billingPeriodLabel,
    remainingLabel: remaining.label ?? subscription.statusLabel,
    dateLabel: `${subscriptionDateLabel(subscription.renewalOrExpirationDate, subscription.renewalOrExpirationAtMs)} ${subscription.statusLabel}`,
    tone,
    expired: remaining.label === "已过期"
  };
});

const subscriptionBannerToneClass = computed(() => {
  const tone = subscriptionBanner.value?.tone ?? "neutral";
  const classes: Record<Tone, string> = {
    ok: "border-emerald-200/80",
    warning: "border-amber-200/90",
    error: "border-red-200/90",
    neutral: "border-slate-200"
  };
  return classes[tone];
});

const activePrice = computed(() => {
  const result = props.result;
  return result ? activePriceProfile(result) : null;
});

const activePriceDraft = computed<PriceProfileSetting>(() => {
  const settings = priceDraft.value;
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

const consumptionRows = computed<ConsumptionRow[]>(() => {
  const result = props.result;
  if (!result) return [];

  const price = activePrice.value;
  const sevenDayTotals = reportTotals(props.sevenDayUsageReport);
  const subscriptionTotals = reportTotals(props.subscriptionUsageReport);
  const sevenDayCost = estimateApiCostBreakdown(sevenDayTotals, price);
  const subscriptionCost = estimateApiCostBreakdown(subscriptionTotals, price);
  const sevenDayPriceLabel = price
    ? price.label
    : "等待价格配置";
  const subscriptionPriceLabel = price
    ? price.label
    : "等待价格配置";
  const hasSubscriptionRange = Boolean(props.subscriptionUsageRangeLabel);

  return [
    {
      key: "current-seven-day-window",
      title: "当前 7d 额度窗口",
      rangeLabel: props.sevenDayUsageRangeLabel ?? "等待当前 7d 额度窗口",
      tokenLabel: formatCompact(sevenDayTotals.totalTokens),
      uncachedInputLabel: formatCompact(sevenDayTotals.uncachedInputTokens),
      cachedInputLabel: formatCompact(sevenDayTotals.cachedInputTokens),
      outputLabel: formatCompact(sevenDayTotals.outputTokens),
      tokenCompositionSegments: tokenCompositionSegments(sevenDayTotals),
      tokenCompositionLabel: tokenCompositionLabel(sevenDayTotals),
      costCompositionSegments: sevenDayCost ? costCompositionSegments(sevenDayCost) : [],
      costCompositionLabel: sevenDayCost ? costCompositionLabel(sevenDayCost) : "等待价格配置",
      cacheHitRateLabel: cacheHitRateLabel(sevenDayTotals),
      turnsLabel: formatCompact(sevenDayTotals.turns),
      threadsLabel: formatCompact(sevenDayTotals.threads),
      costLabel: sevenDayCost === null ? "-" : formatCurrency(sevenDayCost.total),
      priceLabel: sevenDayPriceLabel,
      note: "日报近似"
    },
    {
      key: "subscription-window",
      title: "当前订阅期",
      rangeLabel: props.subscriptionUsageRangeLabel ?? "未设置订阅计划",
      tokenLabel: hasSubscriptionRange ? formatCompact(subscriptionTotals.totalTokens) : "-",
      uncachedInputLabel: hasSubscriptionRange ? formatCompact(subscriptionTotals.uncachedInputTokens) : "-",
      cachedInputLabel: hasSubscriptionRange ? formatCompact(subscriptionTotals.cachedInputTokens) : "-",
      outputLabel: hasSubscriptionRange ? formatCompact(subscriptionTotals.outputTokens) : "-",
      tokenCompositionSegments: hasSubscriptionRange ? tokenCompositionSegments(subscriptionTotals) : [],
      tokenCompositionLabel: hasSubscriptionRange ? tokenCompositionLabel(subscriptionTotals) : "未设置订阅计划",
      costCompositionSegments: hasSubscriptionRange && subscriptionCost ? costCompositionSegments(subscriptionCost) : [],
      costCompositionLabel: hasSubscriptionRange && subscriptionCost ? costCompositionLabel(subscriptionCost) : "等待订阅计划或价格配置",
      cacheHitRateLabel: hasSubscriptionRange ? cacheHitRateLabel(subscriptionTotals) : "-",
      turnsLabel: hasSubscriptionRange ? formatCompact(subscriptionTotals.turns) : "-",
      threadsLabel: hasSubscriptionRange ? formatCompact(subscriptionTotals.threads) : "-",
      costLabel: hasSubscriptionRange && subscriptionCost !== null ? formatCurrency(subscriptionCost.total) : "-",
      priceLabel: hasSubscriptionRange ? subscriptionPriceLabel : "等待订阅计划",
      note: "日报近似"
    }
  ];
});

const resetCreditRows = computed<ResetCreditDisplay[]>(() => {
  const parsed = props.result?.resetCredits.parsedResponse;
  if (!props.result?.resetCredits.ok || !parsed || parsed.kind !== "rate_limit_reset_credits") return [];
  if (safeCount(parsed.availableCount) <= 0) return [];
  return [...parsed.credits].sort(compareResetCredits).map((credit) => ({
    key: `${credit.title}:${credit.status}:${credit.expiresAt ?? ""}`,
    title: credit.title || "重置卡",
    status: resetCreditStatusLabel(credit.status),
    grantedAt: resetCreditDateLabel(credit.grantedAtMs, credit.grantedAt),
    expiresAt: resetCreditDateLabel(credit.expiresAtMs, credit.expiresAt),
    remainingLabel: resetCreditRemainingLabel(credit.expiresAtMs, credit.status),
    available: credit.status.toLowerCase() === "available"
  }));
});

function tokenCompositionSegments(totals: Totals): TokenCompositionSegment[] {
  const uncachedInput = Math.max(0, totals.uncachedInputTokens);
  const cachedInput = Math.max(0, totals.cachedInputTokens);
  const output = Math.max(0, totals.outputTokens);
  const total = uncachedInput + cachedInput + output;

  if (total <= 0) return [];

  const segments = [uncachedInput, cachedInput, output].map((value) => (value / total) * 100);
  return [
    {
      key: "uncached-input",
      label: "Input",
      valueLabel: formatCompact(totals.uncachedInputTokens),
      percent: segments[0],
      color: "#2563eb"
    },
    {
      key: "cached-input",
      label: "Cached input",
      valueLabel: formatCompact(totals.cachedInputTokens),
      percent: segments[1],
      color: "#14b8a6"
    },
    {
      key: "output",
      label: "Output",
      valueLabel: formatCompact(totals.outputTokens),
      percent: segments[2],
      color: "#f59e0b"
    }
  ].filter((segment) => segment.percent > 0);
}

function tokenCompositionLabel(totals: Totals): string {
  return [
    `Input ${formatCompact(totals.uncachedInputTokens)}`,
    `Cached input ${formatCompact(totals.cachedInputTokens)}`,
    `Output ${formatCompact(totals.outputTokens)}`
  ].join(", ");
}

function costCompositionSegments(cost: CostBreakdown): TokenCompositionSegment[] {
  if (cost.total <= 0) return [];
  return [
    {
      key: "input-cost",
      label: "Input",
      valueLabel: formatCurrency(cost.input),
      percent: (cost.input / cost.total) * 100,
      color: "#2563eb"
    },
    {
      key: "cached-input-cost",
      label: "Cached input",
      valueLabel: formatCurrency(cost.cachedInput),
      percent: (cost.cachedInput / cost.total) * 100,
      color: "#14b8a6"
    },
    {
      key: "output-cost",
      label: "Output",
      valueLabel: formatCurrency(cost.output),
      percent: (cost.output / cost.total) * 100,
      color: "#f59e0b"
    }
  ].filter((segment) => segment.percent > 0);
}

function costCompositionLabel(cost: CostBreakdown): string {
  return [
    `Input ${formatCurrency(cost.input)}`,
    `Cached input ${formatCurrency(cost.cachedInput)}`,
    `Output ${formatCurrency(cost.output)}`
  ].join(", ");
}

function cacheHitRateLabel(totals: Totals): string {
  const inputTotal = totals.uncachedInputTokens + totals.cachedInputTokens;
  if (inputTotal <= 0) return "-";
  return formatNullablePercent((totals.cachedInputTokens / inputTotal) * 100);
}

function quotaWindowsFromParsed(parsed: DashboardResult["usage"]["parsedResponse"]): QuotaWindow[] {
  if (!parsed || parsed.kind !== "wham_usage") return [];
  return parsed.windows.map((window) => {
    const fallbackLabel = window.windowKey === "primary"
      ? "主窗口"
      : window.windowKey === "secondary"
        ? "次窗口"
        : window.windowKey;
    return {
      key: window.windowKey,
      label: formatWindowLabel(window.limitWindowSeconds, fallbackLabel),
      usedPercent: clampPercent(window.usedPercent),
      resetAtMs: window.resetAtMs,
      resetAfterSeconds: window.resetAfterSeconds,
      windowSeconds: window.limitWindowSeconds
    };
  });
}

function quotaWindowsFromReport(windows: ReportUsageWindow[]): QuotaWindow[] {
  return windows.map((window) => {
    const fallbackLabel = window.windowKey === "primary"
      ? "主窗口"
      : window.windowKey === "secondary"
        ? "次窗口"
        : window.windowKey;
    return {
      key: window.windowKey,
      label: formatWindowLabel(window.limitWindowSeconds, fallbackLabel),
      usedPercent: clampPercent(window.usedPercent),
      resetAtMs: window.resetAtMs,
      resetAfterSeconds: window.resetAfterSeconds,
      windowSeconds: window.limitWindowSeconds
    };
  });
}

function orderedQuotaWindows(windows: QuotaWindow[]): QuotaWindow[] {
  const fiveHour = windows.find((window) => window.windowSeconds === 18_000)
    ?? windows.find((window) => window.windowSeconds === null && window.key === "primary");
  const sevenDay = windows.find((window) => window.windowSeconds === 604_800)
    ?? windows.find((window) => window.windowSeconds === null && window.key === "secondary");
  const ordered = [fiveHour, sevenDay].filter((window): window is QuotaWindow => Boolean(window));
  return [...ordered, ...windows.filter((window) => !ordered.includes(window))];
}

function quotaRemainingPercent(window: QuotaWindow): number | null {
  return window.usedPercent === null ? null : Math.max(0, 100 - window.usedPercent);
}

function quotaTone(remaining: number | null): Tone {
  if (remaining === null) return "neutral";
  if (remaining <= 10) return "error";
  if (remaining <= 25) return "warning";
  return "ok";
}

function quotaShortLabel(window: QuotaWindow): string {
  if (window.windowSeconds === 18_000) return "5h";
  if (window.windowSeconds === 604_800) return "7d";
  if (window.windowSeconds) return formatWindowSeconds(window.windowSeconds);
  if (window.key === "primary") return "主窗口";
  if (window.key === "secondary") return "次窗口";
  return "API";
}

function reportTotals(report: UsageReport | null): Totals {
  const empty: Totals = {
    users: 0,
    threads: 0,
    turns: 0,
    credits: 0,
    uncachedInputTokens: 0,
    cachedInputTokens: 0,
    outputTokens: 0,
    totalTokens: 0
  };

  return (report?.dailyTotals ?? []).reduce<Totals>((totals, row) => {
    totals.users += row.users;
    totals.threads += row.threads;
    totals.turns += row.turns;
    totals.credits += row.credits;
    totals.uncachedInputTokens += row.uncachedTextInputTokens;
    totals.cachedInputTokens += row.cachedTextInputTokens;
    totals.outputTokens += row.textOutputTokens;
    totals.totalTokens += row.textTotalTokens;
    return totals;
  }, empty);
}

function activePriceProfile(result: DashboardResult): ApiEquivalentCostEstimate | null {
  return result.derivedMetrics.usageEstimate.activeApiEquivalentCost
    ?? result.derivedMetrics.costs.find((cost) => cost.active)
    ?? result.derivedMetrics.costs[0]
    ?? null;
}

function estimateApiCostBreakdown(totals: Totals, price: ApiEquivalentCostEstimate | null): CostBreakdown | null {
  if (!price || totals.totalTokens <= 0) return null;
  const input = totals.uncachedInputTokens * price.inputPerMillion / 1_000_000;
  const cachedInput = totals.cachedInputTokens * price.cachedInputPerMillion / 1_000_000;
  const output = totals.outputTokens * price.outputPerMillion / 1_000_000;
  return {
    input,
    cachedInput,
    output,
    total: input + cachedInput + output
  };
}

function emitSavePriceSettings(): void {
  if (!priceDraft.value) return;
  emit("savePriceSettings", cloneSettings(priceDraft.value));
}

function addPriceProfile(): void {
  if (!priceDraft.value) return;
  const nextIndex = priceDraft.value.priceProfiles.length + 1;
  const id = newPriceProfileId();
  priceDraft.value.priceProfiles.push({
    id,
    label: `模型价格 ${nextIndex}`,
    inputPerMillion: 0,
    cachedInputPerMillion: 0,
    outputPerMillion: 0
  });
  priceDraft.value.activePriceProfileId = id;
}

function removePriceProfile(id: string): void {
  if (!priceDraft.value || priceDraft.value.priceProfiles.length <= 1) return;
  priceDraft.value.priceProfiles = priceDraft.value.priceProfiles.filter((profile) => profile.id !== id);
  if (!priceDraft.value.priceProfiles.some((profile) => profile.id === priceDraft.value?.activePriceProfileId)) {
    priceDraft.value.activePriceProfileId = priceDraft.value.priceProfiles[0]?.id ?? "";
  }
}

function newPriceProfileId(): string {
  const existingIds = new Set(priceDraft.value?.priceProfiles.map((profile) => profile.id) ?? []);
  let index = existingIds.size + 1;
  let id = `custom-${index}`;
  while (existingIds.has(id)) {
    index += 1;
    id = `custom-${index}`;
  }
  return id;
}

function cloneSettings(settings: AppSettings): AppSettings {
  return JSON.parse(JSON.stringify(settings)) as AppSettings;
}

function compareResetCredits(left: ParsedResetCredit, right: ParsedResetCredit): number {
  const leftExpiry = left.expiresAtMs ?? Number.MAX_SAFE_INTEGER;
  const rightExpiry = right.expiresAtMs ?? Number.MAX_SAFE_INTEGER;
  if (leftExpiry !== rightExpiry) return leftExpiry - rightExpiry;
  return left.title.localeCompare(right.title, "zh-CN");
}

function safeCount(value: number | null | undefined): number {
  return Number.isFinite(value) ? Math.max(0, Number(value)) : 0;
}

function resetCreditDateLabel(valueMs: number | null, fallback: string | null): string {
  return valueMs ? formatDateTime(valueMs) : fallback || "-";
}

function resetCreditStatusLabel(status: string): string {
  const normalized = status.trim().toLowerCase();
  const labels: Record<string, string> = {
    available: "可用",
    used: "已使用",
    expired: "已过期"
  };
  return (labels[normalized] ?? status) || "-";
}

function resetCreditRemainingLabel(expiresAtMs: number | null, status: string): string {
  if (status.trim().toLowerCase() !== "available") return resetCreditStatusLabel(status);
  if (!expiresAtMs || !Number.isFinite(expiresAtMs)) return "剩余未知";
  const remainingSeconds = Math.ceil((expiresAtMs - Date.now()) / 1000);
  if (remainingSeconds <= 0) return "已过期";
  if (remainingSeconds < 60) return "剩余不足 1 分钟";
  return `剩余 ${formatDurationSeconds(remainingSeconds)}`;
}

function subscriptionRemaining(expiryMs: number | null, fallbackDate: string): { label: string | null; daysUntil: number | null } {
  if (expiryMs && Number.isFinite(expiryMs)) {
    const remainingSeconds = Math.ceil((expiryMs - Date.now()) / 1000);
    return {
      label: remainingSeconds <= 0
        ? "已过期"
        : remainingSeconds < 60
          ? "剩余不足 1 分钟"
          : `剩余 ${formatDurationSeconds(remainingSeconds)}`,
      daysUntil: remainingSeconds / 86_400
    };
  }

  const daysUntil = daysUntilDateString(fallbackDate);
  return {
    label: daysUntil === null
      ? null
      : daysUntil < 0
        ? "已过期"
        : `剩余 ${formatDurationDays(daysUntil)}`,
    daysUntil
  };
}

function subscriptionTone(status: string, remaining: { label: string | null; daysUntil: number | null }): Tone {
  if (remaining.daysUntil !== null && remaining.daysUntil < 0) return "error";
  if (status === "ends" || status === "expires" || (remaining.daysUntil !== null && remaining.daysUntil <= 3)) return "warning";
  if (status === "unknown") return "neutral";
  return "ok";
}

function subscriptionDateLabel(date: string, preciseMs: number | null): string {
  if (preciseMs && Number.isFinite(preciseMs)) return formatFullDateTime(preciseMs);
  return date;
}

function daysUntilDateString(date: string): number | null {
  const parsed = new Date(`${date}T00:00:00`);
  if (Number.isNaN(parsed.getTime())) return null;
  const today = new Date();
  const todayMidnight = new Date(today.getFullYear(), today.getMonth(), today.getDate());
  return Math.floor((parsed.getTime() - todayMidnight.getTime()) / DAY_MS);
}

function formatDurationDays(days: number): string {
  if (days < 1) return "不足 1 天";
  return `${days.toLocaleString("zh-CN", { maximumFractionDigits: 1 })} 天`;
}
</script>
