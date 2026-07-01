import type { EChartsOption } from "echarts/types/dist/shared";
import {
  clampPercent,
  escapeHtml,
  formatChartAxisTick,
  formatCompact,
  formatDateTime,
  formatFullDateTime,
  formatNullablePercent,
  formatNumber,
  formatWindowSeconds,
  lastItem
} from "./formatters";

export type DailyChartRow = {
  date: string;
  uncachedInputTokens: number;
  cachedInputTokens: number;
  outputTokens: number;
  totalTokens: number;
};

export type UsageWindowChartRow = {
  sourceCollectedAtMs: number;
  sourceSnapshotId: string;
  windowKey: string;
  usedPercent: number | null;
  limitWindowSeconds: number | null;
  resetAtMs: number | null;
};

export type TimeDomain = {
  min: number;
  max: number;
  startValue: number;
  endValue: number;
};

export type QuotaWindowCombinedChartRows = {
  domain: TimeDomain;
  primaryRows: UsageWindowChartRow[];
  secondaryRows: UsageWindowChartRow[];
};

type QuotaWindowPointValue = [number, number, string, number | null, number | null];

type EChartTooltipParam = {
  axisValue?: string | number;
  axisValueLabel?: string;
  marker?: string;
  name?: string;
  seriesName?: string;
  value?: unknown;
  data?: unknown;
};

const MINUTE_MS = 60 * 1000;
const HOUR_MS = 60 * MINUTE_MS;
const FIVE_HOUR_WINDOW_MS = 5 * HOUR_MS;
const SEVEN_DAY_WINDOW_MS = 7 * 24 * HOUR_MS;
const CHART_COLORS = {
  uncached: "#0f62fe",
  cached: "#007d79",
  output: "#6929c4",
  primaryWindow: "#0f62fe",
  secondaryWindow: "#007d79",
  accent: "#ff832b",
  muted: "#667085",
  axis: "#98a2b3",
  grid: "#d9e2ec",
  tooltipBg: "#111827"
} as const;
const FIVE_HOUR_POINT_COLORS = [
  "#0f62fe",
  "#007d79",
  "#6929c4",
  "#fa4d56",
  "#ff832b",
  "#8a3ffc",
  "#1192e8",
  "#198038"
] as const;

export function dailyTokenChartOption(rows: DailyChartRow[], visibleWindowDays?: number): EChartsOption {
  const visibleDays = Math.max(1, visibleWindowDays ?? rows.length);
  const needsZoom = rows.length > visibleDays;
  const visibleStart = rows[Math.max(0, rows.length - visibleDays)]?.date;
  const visibleEnd = lastItem(rows)?.date;

  return {
    aria: { enabled: true },
    color: [CHART_COLORS.uncached, CHART_COLORS.cached, CHART_COLORS.output],
    animationDuration: 220,
    grid: {
      top: 42,
      right: 18,
      bottom: needsZoom ? 58 : 30,
      left: 58,
      outerBoundsMode: "same",
      outerBoundsContain: "axisLabel"
    },
    legend: {
      top: 0,
      left: 0,
      itemWidth: 10,
      itemHeight: 10,
      textStyle: chartTextStyle()
    },
    tooltip: {
      trigger: "axis",
      confine: true,
      backgroundColor: CHART_COLORS.tooltipBg,
      borderWidth: 0,
      textStyle: { color: "#f9fafb" },
      axisPointer: {
        type: "shadow",
        shadowStyle: { color: "rgba(15, 98, 254, 0.08)" }
      },
      formatter: (params: unknown) => dailyTokenTooltip(params, rows)
    },
    xAxis: {
      type: "category",
      data: rows.map((row) => row.date),
      axisLabel: {
        color: CHART_COLORS.muted,
        formatter: (value: string) => value.slice(5)
      },
      axisLine: { lineStyle: { color: CHART_COLORS.axis } },
      axisTick: { show: false }
    },
    yAxis: {
      type: "value",
      axisLabel: {
        color: CHART_COLORS.muted,
        formatter: (value: number) => formatCompact(value)
      },
      splitLine: { lineStyle: { color: CHART_COLORS.grid, type: "dashed" } }
    },
    dataZoom: needsZoom
      ? [
          {
            type: "inside",
            xAxisIndex: 0,
            filterMode: "none",
            startValue: visibleStart,
            endValue: visibleEnd
          },
          {
            type: "slider",
            xAxisIndex: 0,
            height: 18,
            bottom: 10,
            borderColor: "transparent",
            fillerColor: "rgba(15, 98, 254, 0.12)",
            handleStyle: { color: CHART_COLORS.uncached },
            startValue: visibleStart,
            endValue: visibleEnd,
            textStyle: chartTextStyle(11)
          }
        ]
      : undefined,
    series: [
      dailyBarSeries("非缓存输入", rows.map((row) => row.uncachedInputTokens)),
      dailyBarSeries("缓存输入", rows.map((row) => row.cachedInputTokens)),
      dailyBarSeries("输出", rows.map((row) => row.outputTokens))
    ]
  };
}

export function quotaWindowCombinedChartOption(rows: QuotaWindowCombinedChartRows): EChartsOption {
  const denseSecondary = rows.secondaryRows.length > 240;
  const densePrimary = rows.primaryRows.length > 720;
  const resetBoundaries = fiveHourResetBoundaries(rows.primaryRows, rows.domain);

  return {
    aria: { enabled: true },
    color: [CHART_COLORS.secondaryWindow, CHART_COLORS.primaryWindow],
    animationDuration: 220,
    grid: {
      top: 42,
      right: 18,
      bottom: 58,
      left: 52,
      outerBoundsMode: "same",
      outerBoundsContain: "axisLabel"
    },
    legend: {
      top: 0,
      left: 0,
      itemWidth: 10,
      itemHeight: 10,
      textStyle: chartTextStyle()
    },
    tooltip: {
      trigger: "axis",
      confine: true,
      backgroundColor: CHART_COLORS.tooltipBg,
      borderWidth: 0,
      textStyle: { color: "#f9fafb" },
      axisPointer: {
        type: "line",
        lineStyle: { color: CHART_COLORS.accent, width: 1.5 }
      },
      formatter: (params: unknown) => quotaWindowTooltip(params)
    },
    xAxis: {
      type: "time",
      min: rows.domain.min,
      max: rows.domain.max,
      minInterval: MINUTE_MS,
      boundaryGap: [0, 0],
      axisLabel: {
        color: CHART_COLORS.muted,
        formatter: (value: number) => formatChartAxisTick(value, "hour")
      },
      axisLine: { lineStyle: { color: CHART_COLORS.axis } },
      axisTick: { show: false }
    },
    yAxis: {
      type: "value",
      min: 0,
      max: 100,
      axisLabel: {
        color: CHART_COLORS.muted,
        formatter: "{value}%"
      },
      splitLine: { lineStyle: { color: CHART_COLORS.grid, type: "dashed" } }
    },
    dataZoom: [
      {
        type: "inside",
        xAxisIndex: 0,
        filterMode: "none",
        minValueSpan: MINUTE_MS,
        startValue: rows.domain.startValue,
        endValue: rows.domain.endValue
      },
      {
        type: "slider",
        xAxisIndex: 0,
        height: 16,
        bottom: 8,
        borderColor: "transparent",
        fillerColor: `${CHART_COLORS.secondaryWindow}22`,
        handleStyle: { color: CHART_COLORS.secondaryWindow },
        minValueSpan: MINUTE_MS,
        startValue: rows.domain.startValue,
        endValue: rows.domain.endValue,
        textStyle: chartTextStyle(11)
      }
    ],
    series: [
      {
        name: "7d used_percent",
        type: "line",
        smooth: false,
        showSymbol: !denseSecondary,
        symbol: "circle",
        symbolSize: denseSecondary ? 3 : 7,
        lineStyle: { width: 3 },
        itemStyle: { color: CHART_COLORS.secondaryWindow },
        areaStyle: { color: `${CHART_COLORS.secondaryWindow}18` },
        emphasis: {
          focus: "series",
          scale: 1.35,
          itemStyle: {
            borderColor: "#ffffff",
            borderWidth: 2,
            shadowBlur: 10,
            shadowColor: `${CHART_COLORS.secondaryWindow}55`
          }
        },
        markLine: resetBoundaries.length > 0
          ? {
              silent: true,
              symbol: "none",
              label: { show: false },
              lineStyle: {
                color: "rgba(102, 112, 133, 0.24)",
                type: "dashed",
                width: 1
              },
              data: resetBoundaries.map((value) => ({ xAxis: value }))
            }
          : undefined,
        data: rows.secondaryRows.map((row) => quotaWindowPointValue(row))
      },
      {
        name: "5h samples",
        type: "scatter",
        symbol: "circle",
        symbolSize: densePrimary ? 6 : 9,
        large: densePrimary,
        itemStyle: {
          borderColor: "#ffffff",
          borderWidth: 1
        },
        emphasis: {
          focus: "series",
          scale: 1.45,
          itemStyle: {
            borderColor: "#ffffff",
            borderWidth: 2,
            shadowBlur: 10,
            shadowColor: "rgba(15, 23, 42, 0.18)"
          }
        },
        data: rows.primaryRows.map((row) => ({
          value: quotaWindowPointValue(row),
          itemStyle: { color: fiveHourPointColor(row, rows.domain) }
        }))
      }
    ]
  };
}

export function quotaWindowCombinedChartRows(
  primaryRows: UsageWindowChartRow[],
  secondaryRows: UsageWindowChartRow[]
): QuotaWindowCombinedChartRows {
  const secondaryDrawable = drawableUsageWindowRows(secondaryRows);
  const primaryDrawable = drawableUsageWindowRows(primaryRows);
  const domain = currentSevenDayWindowDomain(secondaryDrawable, primaryDrawable) ?? fallbackSevenDayWindowDomain();

  return {
    domain,
    primaryRows: rowsInsideDomain(primaryDrawable, domain),
    secondaryRows: rowsInsideDomain(secondaryDrawable, domain)
  };
}

export function quotaWindowCombinedChartDomain(
  primaryRows: UsageWindowChartRow[],
  secondaryRows: UsageWindowChartRow[]
): TimeDomain | null {
  const secondaryDrawable = drawableUsageWindowRows(secondaryRows);
  const primaryDrawable = drawableUsageWindowRows(primaryRows);

  return currentSevenDayWindowDomain(secondaryDrawable, primaryDrawable);
}

function dailyBarSeries(name: string, data: number[]): Record<string, unknown> {
  return {
    name,
    type: "bar",
    stack: "tokens",
    data,
    barMaxWidth: 28,
    emphasis: {
      focus: "series",
      itemStyle: {
        shadowBlur: 10,
        shadowColor: "rgba(15, 23, 42, 0.18)"
      }
    }
  };
}

function drawableUsageWindowRows(rows: UsageWindowChartRow[]): UsageWindowChartRow[] {
  return rows.filter((row) => row.usedPercent !== null && Number.isFinite(row.usedPercent));
}

function rowsInsideDomain(rows: UsageWindowChartRow[], domain: TimeDomain): UsageWindowChartRow[] {
  return rows.filter((row) => row.sourceCollectedAtMs >= domain.min && row.sourceCollectedAtMs <= domain.max);
}

function fiveHourResetBoundaries(rows: UsageWindowChartRow[], domain: TimeDomain): number[] {
  const boundaries = new Set<number>();

  rows.forEach((row) => {
    if (row.resetAtMs === null || !Number.isFinite(row.resetAtMs)) return;
    if (row.resetAtMs <= domain.min || row.resetAtMs >= domain.max) return;
    boundaries.add(row.resetAtMs);
  });

  return [...boundaries].sort((left, right) => left - right);
}

function currentSevenDayWindowDomain(
  secondaryRows: UsageWindowChartRow[],
  fallbackRows: UsageWindowChartRow[]
): TimeDomain | null {
  const latestSecondary = latestUsageWindowRow(secondaryRows);
  const fallbackLatest = latestUsageWindowRow(fallbackRows);
  const latest = latestSecondary ?? fallbackLatest;

  if (!latest) {
    return null;
  }

  const windowMs = latestSecondary
    ? windowDurationMs(latestSecondary, SEVEN_DAY_WINDOW_MS)
    : SEVEN_DAY_WINDOW_MS;
  const resetAtMs = latest.resetAtMs && latest.resetAtMs > latest.sourceCollectedAtMs
    ? latest.resetAtMs
    : latest.sourceCollectedAtMs + windowMs;
  const max = ceilTime(resetAtMs, HOUR_MS);
  const min = max - windowMs;

  return {
    min,
    max,
    startValue: min,
    endValue: max
  };
}

function fallbackSevenDayWindowDomain(): TimeDomain {
  const max = ceilTime(Date.now(), HOUR_MS);
  const min = max - SEVEN_DAY_WINDOW_MS;

  return {
    min,
    max,
    startValue: min,
    endValue: max
  };
}

function ceilTime(value: number, unitMs: number): number {
  return Math.ceil(value / unitMs) * unitMs;
}

function latestUsageWindowRow(rows: UsageWindowChartRow[]): UsageWindowChartRow | undefined {
  return rows.reduce<UsageWindowChartRow | undefined>((latest, row) => {
    if (!latest || row.sourceCollectedAtMs > latest.sourceCollectedAtMs) return row;
    return latest;
  }, undefined);
}

function windowDurationMs(row: UsageWindowChartRow, fallbackMs: number): number {
  if (row.limitWindowSeconds && row.limitWindowSeconds > 0) {
    return row.limitWindowSeconds * 1000;
  }

  return fallbackMs;
}

function quotaWindowPointValue(row: UsageWindowChartRow): QuotaWindowPointValue {
  return [
    row.sourceCollectedAtMs,
    clampPercent(row.usedPercent) ?? 0,
    row.sourceSnapshotId,
    row.resetAtMs,
    row.limitWindowSeconds
  ];
}

function fiveHourPointColor(row: UsageWindowChartRow, domain: TimeDomain): string {
  const windowEnd = row.resetAtMs && Number.isFinite(row.resetAtMs)
    ? row.resetAtMs
    : row.sourceCollectedAtMs;
  const bucket = Math.max(0, Math.floor((windowEnd - domain.min) / FIVE_HOUR_WINDOW_MS));
  return FIVE_HOUR_POINT_COLORS[bucket % FIVE_HOUR_POINT_COLORS.length];
}

function chartTextStyle(fontSize = 12): { color: string; fontSize: number; fontFamily: string } {
  return {
    color: CHART_COLORS.muted,
    fontSize,
    fontFamily: "Inter, Segoe UI, Microsoft YaHei, sans-serif"
  };
}

function dailyTokenTooltip(params: unknown, rows: DailyChartRow[]): string {
  const items = tooltipItems(params);
  const first = items[0];
  const date = String(first?.axisValue ?? first?.name ?? "");
  const row = rows.find((candidate) => candidate.date === date);
  const lines = items
    .map((item) => `${item.marker ?? ""}${escapeHtml(item.seriesName ?? "-")}: <strong>${escapeHtml(formatNumber(tooltipNumber(item.value)))}</strong>`)
    .join("<br/>");
  const total = row ? `<br/><span>总量: <strong>${escapeHtml(formatNumber(row.totalTokens))}</strong></span>` : "";

  return `<strong>${escapeHtml(date || "-")}</strong><br/>${lines}${total}`;
}

function quotaWindowTooltip(params: unknown): string {
  const items = tooltipItems(params);
  const lines = items.map((item) => {
    const data = tooltipDataValue(item.data);
    const collectedAt = Number(data[0] ?? item.axisValue ?? 0);
    const used = Number(data[1] ?? 0);
    const resetAtMs = data[3] === null || data[3] === undefined ? null : Number(data[3]);
    const limitSeconds = data[4] === null || data[4] === undefined ? null : Number(data[4]);

    return [
      `${item.marker ?? ""}<strong>${escapeHtml(item.seriesName ?? "-")}</strong>`,
      `used_percent: <strong>${escapeHtml(formatNullablePercent(used))}</strong>`,
      `采集: <strong>${escapeHtml(formatFullDateTime(collectedAt))}</strong>`,
      `reset: <strong>${escapeHtml(formatDateTime(resetAtMs))}</strong>`,
      `窗口: <strong>${escapeHtml(formatWindowSeconds(limitSeconds))}</strong>`
    ].join("<br/>");
  });
  const first = items[0];
  const axisValue = Number(first?.axisValue ?? 0);

  return [
    `<strong>${escapeHtml(formatFullDateTime(axisValue))}</strong>`,
    ...lines
  ].join("<br/><br/>");
}

function tooltipDataValue(data: unknown): unknown[] {
  if (Array.isArray(data)) return data;
  if (data && typeof data === "object" && "value" in data) {
    const value = (data as { value?: unknown }).value;
    if (Array.isArray(value)) return value;
  }

  return [];
}

function tooltipItems(params: unknown): EChartTooltipParam[] {
  return (Array.isArray(params) ? params : [params]).filter(Boolean) as EChartTooltipParam[];
}

function tooltipNumber(value: unknown): number {
  if (Array.isArray(value)) {
    return Number(value[1]) || 0;
  }

  return Number(value) || 0;
}
