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

    <section class="grid gap-3">
      <section-header
        badge="wham_usage"
        title="当前额度"
        description="左侧 5h，右侧 7d，对比剩余比例、已用比例和重置时间"
      />

      <div
        v-if="!quotaWindows.length"
        class="rounded-lg border border-dashed border-slate-300 bg-white/70 px-4 py-8 text-center text-sm text-slate-500"
      >
        没有解析到额度窗口。
      </div>
      <div v-else class="grid gap-3 lg:grid-cols-2">
        <quota-window-panel
          v-for="window in quotaWindows"
          :key="window.key"
          :window="window"
        />
      </div>
    </section>

    <section class="grid gap-3">
      <section-header
        badge="Dashboard"
        title="当前状态"
        description="状态、近期消耗、周额度、成本估算和订阅信息"
      />

      <div v-if="summaryCards.length" class="grid gap-3 md:grid-cols-2 xl:grid-cols-4">
        <metric-tile
          v-for="(card, index) in summaryCards"
          :key="card.label"
          :card="card"
          :featured="index === 0"
        />
      </div>
      <div
        v-else
        class="rounded-lg border border-dashed border-slate-300 bg-white/70 px-4 py-8 text-center text-sm text-slate-500"
      >
        等待实时数据返回。
      </div>
    </section>

    <section v-if="resetCreditRows.length" class="grid gap-3">
      <section-header
        badge="Reset"
        title="重置卡明细"
        :description="`${resetCreditRows.length} 张可显示卡片`"
        compact
      />
      <reset-credit-list :credits="resetCreditRows" />
    </section>

    <section class="grid gap-3">
      <section-header
        badge="Endpoint"
        title="接口状态"
        description="最近一次刷新核心接口的请求结果"
        compact
      />
      <div v-if="endpoints.length" class="grid gap-3 md:grid-cols-2">
        <endpoint-status-card
          v-for="endpoint in endpoints"
          :key="endpoint.key"
          :endpoint="endpoint"
        />
      </div>
      <div
        v-else
        class="rounded-lg border border-dashed border-slate-300 bg-white/70 px-4 py-8 text-center text-sm text-slate-500"
      >
        等待接口请求结果。
      </div>
    </section>
  </div>
</template>

<script setup lang="ts">
import { computed } from "vue";
import { NAlert } from "naive-ui";
import {
  clampPercent,
  formatCompact,
  formatCurrency,
  formatDateTime,
  formatDurationSeconds,
  formatNullableCompact,
  formatNullablePercent,
  formatWindowLabel,
  formatWindowSeconds
} from "../formatters";
import type { DashboardResult, EndpointResult, ParsedResetCredit, QuotaWindow } from "../types";
import EndpointStatusCard from "./overview/EndpointStatusCard.vue";
import MetricTile from "./overview/MetricTile.vue";
import QuotaWindowPanel from "./overview/QuotaWindowPanel.vue";
import ResetCreditList from "./overview/ResetCreditList.vue";
import SectionHeader from "./overview/SectionHeader.vue";
import type {
  EndpointDisplay,
  QuotaWindowDisplay,
  ResetCreditDisplay,
  SummaryCard,
  Tone
} from "./overview/types";

const DAY_MS = 24 * 60 * 60 * 1000;

const props = defineProps<{
  result: DashboardResult | null;
  fatalError: string | null;
}>();

const endpoints = computed<EndpointDisplay[]>(() => {
  if (!props.result) return [];
  return [props.result.usage, props.result.dailyWorkspace].map((endpoint) => ({
    key: endpoint.key,
    ok: endpoint.ok,
    status: endpoint.ok ? String(endpoint.status ?? "OK") : String(endpoint.status ?? "ERR"),
    meta: endpointMeta(endpoint)
  }));
});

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

const quotaWindows = computed<QuotaWindowDisplay[]>(() => orderedQuotaWindows(quotaWindowsFromParsed(props.result?.usage.parsedResponse ?? null))
  .map((window) => {
    const remaining = quotaRemainingPercent(window);
    return {
      key: window.key,
      label: window.label,
      shortLabel: quotaShortLabel(window),
      remainingLabel: formatNullablePercent(remaining),
      usedLabel: formatNullablePercent(window.usedPercent),
      windowSize: formatWindowSeconds(window.windowSeconds),
      resetAt: formatDateTime(window.resetAtMs),
      resetIn: formatDurationSeconds(window.resetAfterSeconds),
      usedPercent: window.usedPercent,
      tone: quotaTone(remaining)
    };
  }));

const summaryCards = computed<SummaryCard[]>(() => {
  const result = props.result;
  if (!result) return [];

  const recentTotals = result.derivedMetrics.recentTotals;
  const weeklyEstimate = result.derivedMetrics.usageEstimate.weeklyTokenQuota
    ?? result.derivedMetrics.remaining.weeklyEstimate;
  const activeCost = result.derivedMetrics.usageEstimate.activeApiEquivalentCost;
  const resetCreditsOverview = resetCreditsMetric(result);
  const manualSubscriptionOverview = manualSubscriptionMetric(result.manualSubscription);
  const alertCount = result.derivedMetrics.usageEstimate.alerts.length;
  const warningCount = result.derivedMetrics.usageEstimate.warnings.length;
  const storageValue = result.storageError
    ? "缓存失败"
    : result.snapshot
      ? "已缓存"
      : "未缓存";
  const statusTone = overviewStatusTone(result, alertCount);
  const statusValue = result.credentialStatus !== "valid"
    ? "凭据异常"
    : alertCount > 0
      ? `${alertCount} 条提醒`
      : result.success && !result.storageError
        ? "正常"
        : "需处理";
  const weeklyRemaining = weeklyEstimate ? Math.max(0, 100 - weeklyEstimate.usedPercent) : null;
  const cards: SummaryCard[] = [
    {
      label: "状态",
      value: statusValue,
      detail: `${endpointOkCount(result)}/2 core endpoints · ${storageValue}${warningCount ? ` · ${warningCount} warnings` : ""}`,
      tone: statusTone
    },
    {
      label: `最近 ${result.derivedMetrics.recentWindowDays} 天`,
      value: formatCompact(recentTotals.totalTokens),
      detail: `${formatCompact(recentTotals.turns)} turns · ${formatCompact(recentTotals.threads)} threads`,
      tone: recentTotals.totalTokens > 0 ? "ok" : "neutral"
    },
    {
      label: "周额度估算",
      value: formatNullablePercent(weeklyRemaining),
      detail: weeklyEstimate
        ? `${formatNullableCompact(weeklyEstimate.remainingTokens)} tokens · ${weeklyEstimate.confidence}`
        : "等待更多 daily rows",
      tone: weeklyRemaining === null ? "neutral" : weeklyRemaining <= 20 ? "warning" : "ok"
    },
    {
      label: "API 等价成本",
      value: activeCost ? formatCurrency(activeCost.total) : "-",
      detail: activeCost
        ? `${activeCost.label} · ${result.derivedMetrics.usageEstimate.confidence}`
        : "等待成本估算",
      tone: activeCost ? "ok" : "neutral"
    }
  ];

  if (resetCreditsOverview) cards.push(resetCreditsOverview);
  if (manualSubscriptionOverview) cards.push(manualSubscriptionOverview);
  return cards;
});

const resetCreditRows = computed<ResetCreditDisplay[]>(() => {
  const parsed = props.result?.resetCredits.parsedResponse;
  if (!props.result?.resetCredits.ok || !parsed || parsed.kind !== "rate_limit_reset_credits") return [];
  if (safeCount(parsed.availableCount) <= 0) return [];
  return [...parsed.credits].sort(compareResetCredits).map((credit) => ({
    key: `${credit.title}:${credit.status}:${credit.expiresAt ?? ""}`,
    title: credit.title || "Reset credit",
    status: credit.status || "-",
    grantedAt: credit.grantedAt || "-",
    expiresAt: credit.expiresAt || "-",
    available: credit.status.toLowerCase() === "available"
  }));
});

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

function orderedQuotaWindows(windows: QuotaWindow[]): QuotaWindow[] {
  const primary = windows.find((window) => window.key === "primary" || window.windowSeconds === 18_000);
  const secondary = windows.find((window) => window.key === "secondary" || window.windowSeconds === 604_800);
  const ordered = [primary, secondary].filter((window): window is QuotaWindow => Boolean(window));
  const orderedKeys = new Set(ordered.map((window) => window.key));
  return [...ordered, ...windows.filter((window) => !orderedKeys.has(window.key))];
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
  if (window.key === "primary" || window.windowSeconds === 18_000) return "5h";
  if (window.key === "secondary" || window.windowSeconds === 604_800) return "7d";
  return "API";
}

function endpointOkCount(result: DashboardResult): number {
  return [result.usage, result.dailyWorkspace].filter((endpoint) => endpoint.ok).length;
}

function overviewStatusTone(result: DashboardResult, alertCount: number): Tone {
  if (result.credentialStatus !== "valid") return "error";
  if (result.storageError) return "warning";
  if (!result.success) return "warning";
  if (alertCount > 0) return "warning";
  return "ok";
}

function endpointMeta(endpoint: EndpointResult): string {
  if (!endpoint.ok) return endpoint.error ?? "请求失败";
  const warnings = endpoint.parserWarnings.length ? ` · ${endpoint.parserWarnings.length} warnings` : "";
  return `${endpoint.durationMs} ms · ${endpoint.parserName}@${endpoint.parserVersion}${warnings}`;
}

function resetCreditsMetric(result: DashboardResult): SummaryCard | null {
  const endpoint = result.resetCredits;
  const parsed = endpoint.parsedResponse;
  if (!endpoint.ok || !parsed || parsed.kind !== "rate_limit_reset_credits") return null;

  const availableCount = safeCount(parsed.availableCount);
  if (availableCount <= 0) return null;
  const availableCredits = parsed.credits.filter((credit) => credit.status.toLowerCase() === "available");
  const displayCredits = availableCredits.length ? availableCredits : parsed.credits;
  const nearestExpiry = nearestResetCreditExpiry(displayCredits);
  const title = nearestExpiry?.title || displayCredits[0]?.title || "可用重置卡";
  const expiresAtMs = nearestExpiry?.expiresAtMs ?? null;
  const daysUntilExpiry = expiresAtMs ? (expiresAtMs - Date.now()) / DAY_MS : null;
  const tone = daysUntilExpiry === null
    ? "ok"
    : daysUntilExpiry < 0
      ? "error"
      : daysUntilExpiry <= 3
        ? "warning"
        : "ok";

  return {
    label: "重置卡",
    value: `${availableCount} 张`,
    detail: `${title} · 到期 ${expiresAtMs ? formatDateTime(expiresAtMs) : "未知"}`,
    tone
  };
}

function manualSubscriptionMetric(subscription: DashboardResult["manualSubscription"]): SummaryCard | null {
  if (!subscription) return null;
  const daysUntilDate = daysUntilDateString(subscription.renewalOrExpirationDate);
  const distance = daysUntilDate === null
    ? ""
    : daysUntilDate < 0
      ? " · 已过期"
      : ` · ${formatDurationDays(daysUntilDate)}`;
  const tone = daysUntilDate !== null && daysUntilDate < 0
    ? "error"
    : subscription.status === "ends" || subscription.status === "expires" || (daysUntilDate !== null && daysUntilDate <= 3)
      ? "warning"
      : subscription.status === "unknown"
        ? "neutral"
        : "ok";

  return {
    label: "订阅计划",
    value: subscription.chatgptPlan,
    detail: `${subscription.renewalOrExpirationDate} ${subscription.statusLabel}${distance}`,
    tone
  };
}

function nearestResetCreditExpiry(credits: ParsedResetCredit[]): ParsedResetCredit | null {
  return credits
    .filter((credit) => credit.expiresAtMs !== null)
    .sort((left, right) => (left.expiresAtMs ?? Number.MAX_SAFE_INTEGER) - (right.expiresAtMs ?? Number.MAX_SAFE_INTEGER))[0] ?? null;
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
