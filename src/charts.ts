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

export type DailyActivityChartRow = {
  date: string;
  turns: number;
  threads: number;
};

export type DailyCategoryChartRow = {
  date: string;
  category: string;
  value: number;
};

export type DailyCategoryChartOptions = {
  dates: string[];
  valueLabel: string;
  visibleWindowDays?: number;
  layout?: DailyChartLayoutOptions;
};

export type ClientUsageDistributionChartRow = {
  clientId: string;
  tokens: number;
  turns: number;
};

export type DailyChartLayoutOptions = {
  gridTop?: number;
  gridRight?: number;
  gridBottom?: number;
  gridLeft?: number;
  sliderBottom?: number;
  sliderHeight?: number;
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

export type QuotaWindowChartValueMode = "used" | "remaining";

export type QuotaWindowChartDisplayOptions = {
  showPrimaryPoints: boolean;
  showSecondaryPoints: boolean;
  valueMode: QuotaWindowChartValueMode;
  fiveHourUnavailableFromMs: number | null;
};

type QuotaWindowPointValue = [number, number | null, string, number | null, number | null, number | null];
type QuotaWindowStatusPointValue = [number, number, string];
type QuotaWindowPointData = QuotaWindowPointValue | {
  value: QuotaWindowPointValue;
  symbol: string;
  symbolSize: number;
  itemStyle?: {
    color?: string;
    opacity?: number;
    borderColor?: string;
    borderWidth?: number;
  };
};

type QuotaWindowRange = {
  min: number;
  max: number;
};

type QuotaWindowSegment = {
  resetAtMs: number;
  rows: UsageWindowChartRow[];
};

type EChartTooltipParam = {
  axisValue?: string | number;
  axisValueLabel?: string;
  marker?: string;
  name?: string;
  percent?: number;
  seriesName?: string;
  value?: unknown;
  data?: unknown;
};

const MINUTE_MS = 60 * 1000;
const HOUR_MS = 60 * MINUTE_MS;
const FIVE_HOUR_WINDOW_MS = 5 * HOUR_MS;
const SEVEN_DAY_WINDOW_MS = 7 * 24 * HOUR_MS;
const QUOTA_WINDOW_DOMAIN_PADDING_RATIO = 0.02;
const FIVE_HOUR_SEGMENT_RESET_TOLERANCE_MS = 30 * MINUTE_MS;
const FIVE_HOUR_UNAVAILABLE_STATUS = "five_hour_unavailable";
const MAX_UNAVAILABLE_VISIBLE_POINTS = 80;
const MAX_PRIMARY_VISIBLE_POINTS = 180;
const MAX_SECONDARY_VISIBLE_POINTS = 180;
const MAX_IDLE_VISIBLE_POINTS = 120;
const HIDE_PRIMARY_POINTS_ABOVE = 1_800;
const HIDE_SECONDARY_POINTS_ABOVE = 1_800;
const HIDE_IDLE_POINTS_ABOVE = 1_200;
const QUOTA_LINE_WIDTH = 3;
const QUOTA_EMPHASIS_LINE_WIDTH = 3.5;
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
const QUOTA_SECONDARY_LINE_OPACITY = 0.48;
const FIVE_HOUR_SEGMENT_COLORS = [
  "#0f62fe",
  "#8a3ffc",
  "#ff832b"
] as const;
export const QUOTA_WINDOW_SERIES_DENSITY_RULES = [
  {
    seriesName: "5小时额度",
    intervalMs: FIVE_HOUR_WINDOW_MS,
    hideBelowPixels: 8,
    showAbovePixels: 10
  }
] as const;
const CATEGORY_SERIES_COLORS = [
  "#2563eb",
  "#059669",
  "#f97316",
  "#7c3aed",
  "#0ea5e9",
  "#dc2626",
  "#64748b",
  "#ca8a04",
  "#0891b2",
  "#be185d"
] as const;
const DEFAULT_QUOTA_WINDOW_CHART_DISPLAY: QuotaWindowChartDisplayOptions = {
  showPrimaryPoints: true,
  showSecondaryPoints: true,
  valueMode: "remaining",
  fiveHourUnavailableFromMs: null
};
export function dailyTokenChartOption(
  rows: DailyChartRow[],
  visibleWindowDays?: number,
  layout?: DailyChartLayoutOptions
): EChartsOption {
  const visibleDays = Math.max(1, visibleWindowDays ?? rows.length);
  const needsZoom = rows.length > visibleDays;
  const visibleStart = rows[Math.max(0, rows.length - visibleDays)]?.date;
  const visibleEnd = lastItem(rows)?.date;

  return {
    aria: { enabled: true },
    color: [CHART_COLORS.uncached, CHART_COLORS.cached, CHART_COLORS.output],
    animationDuration: 220,
    grid: {
      top: layout?.gridTop ?? 42,
      right: layout?.gridRight ?? 18,
      bottom: layout?.gridBottom ?? (needsZoom ? 58 : 30),
      left: layout?.gridLeft ?? 58,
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
            height: layout?.sliderHeight ?? 18,
            bottom: layout?.sliderBottom ?? 10,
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

export function dailyActivityChartOption(
  rows: DailyActivityChartRow[],
  visibleWindowDays?: number,
  layout?: DailyChartLayoutOptions
): EChartsOption {
  const visibleDays = Math.max(1, visibleWindowDays ?? rows.length);
  const needsZoom = rows.length > visibleDays;
  const visibleStart = rows[Math.max(0, rows.length - visibleDays)]?.date;
  const visibleEnd = lastItem(rows)?.date;

  return {
    aria: { enabled: true },
    color: [CHART_COLORS.accent, CHART_COLORS.primaryWindow],
    animationDuration: 220,
    grid: {
      top: layout?.gridTop ?? 42,
      right: layout?.gridRight ?? 48,
      bottom: layout?.gridBottom ?? (needsZoom ? 58 : 30),
      left: layout?.gridLeft ?? 58,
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
        shadowStyle: { color: "rgba(255, 131, 43, 0.1)" }
      },
      formatter: (params: unknown) => dailyActivityTooltip(params)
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
    yAxis: [
      {
        type: "value",
        name: "Turns",
        axisLabel: {
          color: CHART_COLORS.muted,
          formatter: (value: number) => formatCompact(value)
        },
        nameTextStyle: chartTextStyle(11),
        splitLine: { lineStyle: { color: CHART_COLORS.grid, type: "dashed" } }
      },
      {
        type: "value",
        name: "Threads",
        axisLabel: {
          color: CHART_COLORS.muted,
          formatter: (value: number) => formatCompact(value)
        },
        nameTextStyle: chartTextStyle(11),
        splitLine: { show: false }
      }
    ],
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
            height: layout?.sliderHeight ?? 18,
            bottom: layout?.sliderBottom ?? 10,
            borderColor: "transparent",
            fillerColor: "rgba(255, 131, 43, 0.12)",
            handleStyle: { color: CHART_COLORS.accent },
            startValue: visibleStart,
            endValue: visibleEnd,
            textStyle: chartTextStyle(11)
          }
        ]
      : undefined,
    series: [
      {
        name: "Turns",
        type: "bar",
        data: rows.map((row) => row.turns),
        barMaxWidth: 24,
        emphasis: {
          focus: "series",
          itemStyle: {
            shadowBlur: 10,
            shadowColor: "rgba(15, 23, 42, 0.16)"
          }
        }
      },
      {
        name: "Threads",
        type: "line",
        yAxisIndex: 1,
        smooth: false,
        showSymbol: rows.length <= 60,
        symbolSize: 6,
        data: rows.map((row) => row.threads),
        lineStyle: {
          width: 2.5,
          color: CHART_COLORS.primaryWindow
        },
        itemStyle: { color: CHART_COLORS.primaryWindow },
        emphasis: {
          focus: "series",
          scale: 1.3
        }
      }
    ]
  };
}

export function dailyCategoryLineChartOption(
  rows: DailyCategoryChartRow[],
  options: DailyCategoryChartOptions
): EChartsOption {
  const layout = options.layout;
  const dates = options.dates.length ? options.dates : uniqueSorted(rows.map((row) => row.date));
  const visibleDays = Math.max(1, options.visibleWindowDays ?? dates.length);
  const needsZoom = dates.length > visibleDays;
  const visibleStart = dates[Math.max(0, dates.length - visibleDays)];
  const visibleEnd = lastItem(dates);
  const categories = categoryTotals(rows)
    .sort((left, right) => right.total - left.total || left.category.localeCompare(right.category))
    .map((item) => item.category);
  const valueMap = new Map(rows.map((row) => [`${row.date}\u0000${row.category}`, row.value]));

  return {
    aria: { enabled: true },
    color: CATEGORY_SERIES_COLORS as unknown as string[],
    animationDuration: 220,
    grid: {
      top: layout?.gridTop ?? 58,
      right: layout?.gridRight ?? 18,
      bottom: layout?.gridBottom ?? (needsZoom ? 58 : 30),
      left: layout?.gridLeft ?? 58,
      outerBoundsMode: "same",
      outerBoundsContain: "axisLabel"
    },
    legend: {
      type: "scroll",
      top: 0,
      left: 0,
      right: 0,
      itemWidth: 10,
      itemHeight: 10,
      textStyle: chartTextStyle(),
      pageIconColor: CHART_COLORS.primaryWindow,
      pageIconInactiveColor: CHART_COLORS.axis,
      pageTextStyle: chartTextStyle(11)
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
      formatter: (params: unknown) => dailyCategoryTooltip(params, options.valueLabel)
    },
    xAxis: {
      type: "category",
      data: dates,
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
            height: layout?.sliderHeight ?? 18,
            bottom: layout?.sliderBottom ?? 10,
            borderColor: "transparent",
            fillerColor: "rgba(15, 98, 254, 0.12)",
            handleStyle: { color: CHART_COLORS.primaryWindow },
            startValue: visibleStart,
            endValue: visibleEnd,
            textStyle: chartTextStyle(11)
          }
        ]
      : undefined,
    series: categories.map((category) => ({
      name: category,
      type: "line",
      smooth: false,
      showSymbol: dates.length <= 60,
      symbolSize: 6,
      connectNulls: false,
      data: dates.map((date) => valueMap.get(`${date}\u0000${category}`) ?? null),
      lineStyle: {
        width: 2.4
      },
      emphasis: {
        focus: "series",
        scale: 1.25
      }
    }))
  };
}

export function clientUsageDistributionPieChartOption(
  rows: ClientUsageDistributionChartRow[]
): EChartsOption {
  const orderedRows = [...rows]
    .filter((row) => row.tokens > 0 || row.turns > 0)
    .sort((left, right) => right.tokens - left.tokens || right.turns - left.turns || left.clientId.localeCompare(right.clientId));
  const tokenTotal = orderedRows.reduce((total, row) => total + row.tokens, 0);
  const turnTotal = orderedRows.reduce((total, row) => total + row.turns, 0);
  const commonSeries = {
    type: "pie" as const,
    radius: ["34%", "58%"] as [string, string],
    top: 38,
    bottom: 34,
    avoidLabelOverlap: true,
    stillShowZeroSum: false,
    itemStyle: {
      borderColor: "#ffffff",
      borderWidth: 2
    },
    label: {
      show: true,
      formatter: "{b}\n{d}%",
      alignTo: "edge" as const,
      edgeDistance: 10,
      distanceToLabelLine: 4,
      color: "#475467",
      fontSize: 11,
      lineHeight: 15
    },
    labelLine: {
      show: true,
      length: 10,
      length2: 8,
      lineStyle: {
        color: "#98a2b3"
      }
    },
    emphasis: {
      scaleSize: 6,
      label: {
        show: true,
        fontSize: 12,
        fontWeight: 600,
        color: "#1f2937"
      }
    }
  };

  return {
    aria: { enabled: true },
    color: CATEGORY_SERIES_COLORS as unknown as string[],
    animationDuration: 220,
    legend: {
      type: "scroll",
      bottom: 0,
      left: 0,
      right: 0,
      itemWidth: 10,
      itemHeight: 10,
      textStyle: chartTextStyle(),
      pageIconColor: CHART_COLORS.primaryWindow,
      pageIconInactiveColor: CHART_COLORS.axis,
      pageTextStyle: chartTextStyle(11)
    },
    tooltip: {
      trigger: "item",
      confine: true,
      backgroundColor: CHART_COLORS.tooltipBg,
      borderWidth: 0,
      textStyle: { color: "#f9fafb" },
      formatter: (params: unknown) => clientUsageDistributionTooltip(params)
    },
    title: [
      {
        text: "Token 占比",
        subtext: formatCompact(tokenTotal),
        left: "25%",
        top: "44%",
        textAlign: "center",
        textStyle: { ...chartTextStyle(13), color: "#1f2937", fontWeight: 600 },
        subtextStyle: chartTextStyle(12)
      },
      {
        text: "Turns 占比",
        subtext: formatCompact(turnTotal),
        left: "75%",
        top: "44%",
        textAlign: "center",
        textStyle: { ...chartTextStyle(13), color: "#1f2937", fontWeight: 600 },
        subtextStyle: chartTextStyle(12)
      }
    ],
    series: [
      {
        ...commonSeries,
        name: "Tokens",
        left: 0,
        width: "50%",
        center: ["50%", "50%"],
        data: orderedRows.map((row) => ({ name: row.clientId, value: row.tokens }))
      },
      {
        ...commonSeries,
        name: "Turns",
        left: "50%",
        right: 0,
        center: ["50%", "50%"],
        data: orderedRows.map((row) => ({ name: row.clientId, value: row.turns }))
      }
    ]
  };
}

export function quotaWindowCombinedChartOption(
  rows: QuotaWindowCombinedChartRows,
  display: QuotaWindowChartDisplayOptions = DEFAULT_QUOTA_WINDOW_CHART_DISPLAY
): EChartsOption {
  const denseSecondary = rows.secondaryRows.length > 240;
  const densePrimary = rows.primaryRows.length > 720;
  const resetBoundaries = fiveHourResetBoundaries(rows.primaryRows, rows.domain);
  const unavailableRange = fiveHourUnavailableRange(rows.domain, display.fiveHourUnavailableFromMs);
  const unavailableRows = fiveHourUnavailableRows(
    rows.secondaryRows,
    display.fiveHourUnavailableFromMs
  );

  return {
    aria: { enabled: true },
    color: [CHART_COLORS.secondaryWindow, CHART_COLORS.primaryWindow],
    animationDuration: 220,
    grid: {
      top: 42,
      right: 18,
      bottom: 46,
      left: 0,
      outerBoundsMode: "same"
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
      formatter: (params: unknown) => quotaWindowTooltip(params, display.valueMode)
    },
    xAxis: {
      type: "time",
      min: rows.domain.min,
      max: rows.domain.max,
      minInterval: MINUTE_MS,
      boundaryGap: [0, 0],
      axisLabel: {
        color: CHART_COLORS.muted,
        fontSize: 11,
        hideOverlap: true,
        lineHeight: 13,
        margin: 5,
        formatter: (value: number) => quotaWindowAxisTick(value)
      },
      axisLine: { lineStyle: { color: CHART_COLORS.axis } },
      axisTick: { show: false }
    },
    yAxis: [
      {
        type: "value",
        min: 0,
        max: 100,
        axisLabel: {
          color: CHART_COLORS.muted,
          fontSize: 11,
          margin: 3,
          formatter: "{value}%"
        },
        splitLine: { lineStyle: { color: CHART_COLORS.grid, type: "dashed" } }
      },
      {
        type: "value",
        min: 0,
        max: 1,
        show: false
      }
    ],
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
        height: 30,
        bottom: 2,
        showDataShadow: false,
        showDetail: false,
        borderColor: "transparent",
        fillerColor: `${CHART_COLORS.secondaryWindow}22`,
        handleStyle: { color: CHART_COLORS.secondaryWindow },
        minValueSpan: MINUTE_MS,
        startValue: rows.domain.startValue,
        endValue: rows.domain.endValue,
        textStyle: chartTextStyle(10),
        labelFormatter: (value: number) => formatChartAxisTick(value, "hour")
      }
    ],
    series: [
      ...secondaryWindowLineSeries(
        rows.secondaryRows,
        denseSecondary,
        display.showSecondaryPoints,
        display.valueMode,
        resetBoundaries,
        unavailableRange
      ),
      ...primaryWindowLineSeries(rows.primaryRows, densePrimary, display.showPrimaryPoints, display.valueMode),
      ...(unavailableRows.length ? [fiveHourUnavailableSeries(unavailableRows)] : [])
    ]
  };
}

export function quotaWindowCombinedChartRows(
  primaryRows: UsageWindowChartRow[],
  secondaryRows: UsageWindowChartRow[],
  domainOverride?: TimeDomain
): QuotaWindowCombinedChartRows {
  const secondaryDrawable = drawableUsageWindowRows(secondaryRows);
  const primaryDrawable = drawableUsageWindowRows(primaryRows);
  const domain = domainOverride
    ? normalizedTimeDomain(domainOverride)
    : currentQuotaWindowDomain(primaryDrawable, secondaryDrawable) ?? fallbackQuotaWindowDomain();

  return {
    domain,
    primaryRows: rowsInsideDomain(primaryDrawable, domain),
    secondaryRows: rowsInsideDomain(secondaryDrawable, domain)
  };
}

function normalizedTimeDomain(domain: TimeDomain): TimeDomain {
  const min = Math.min(domain.min, domain.max);
  const max = Math.max(domain.min, domain.max);

  return {
    min,
    max,
    startValue: Math.min(max, Math.max(min, domain.startValue)),
    endValue: Math.min(max, Math.max(min, domain.endValue))
  };
}

export function quotaWindowCombinedChartDomain(
  primaryRows: UsageWindowChartRow[],
  secondaryRows: UsageWindowChartRow[]
): TimeDomain | null {
  const secondaryDrawable = drawableUsageWindowRows(secondaryRows);
  const primaryDrawable = drawableUsageWindowRows(primaryRows);

  return currentQuotaWindowDomain(primaryDrawable, secondaryDrawable);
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
  const boundaries: number[] = [];

  rows.forEach((row) => {
    if (row.resetAtMs === null || !Number.isFinite(row.resetAtMs)) return;
    if (row.resetAtMs <= domain.min || row.resetAtMs >= domain.max) return;
    if (isIdleFiveHourWindow(row)) return;
    addResetBoundary(boundaries, row.resetAtMs);
  });

  return boundaries.sort((left, right) => left - right);
}

function addResetBoundary(boundaries: number[], value: number): void {
  if (boundaries.some((boundary) => Math.abs(boundary - value) <= MINUTE_MS)) return;
  boundaries.push(value);
}

function isIdleFiveHourWindow(row: UsageWindowChartRow): boolean {
  return isIdleFiveHourWindowValue(
    row.usedPercent,
    row.resetAtMs,
    row.sourceCollectedAtMs,
    row.limitWindowSeconds
  );
}

function isIdleFiveHourWindowValue(
  usedPercent: number | null,
  resetAtMs: number | null,
  sourceCollectedAtMs: number,
  limitWindowSeconds: number | null
): boolean {
  if (resetAtMs === null || usedPercent === null || usedPercent > 0) return false;
  const windowMs = limitWindowSeconds && limitWindowSeconds > 0
    ? limitWindowSeconds * 1000
    : FIVE_HOUR_WINDOW_MS;
  const remainingMs = resetAtMs - sourceCollectedAtMs;
  return remainingMs >= windowMs - MINUTE_MS;
}

function currentQuotaWindowDomain(
  primaryRows: UsageWindowChartRow[],
  secondaryRows: UsageWindowChartRow[]
): TimeDomain | null {
  const latestPrimary = latestUsageWindowRow(primaryRows);
  const latestSecondary = latestUsageWindowRow(secondaryRows);
  const currentPrimary = latestPrimary && (
    !latestSecondary
    || latestPrimary.sourceSnapshotId === latestSecondary.sourceSnapshotId
    || latestPrimary.sourceCollectedAtMs >= latestSecondary.sourceCollectedAtMs
  )
    ? latestPrimary
    : undefined;
  const latest = currentPrimary ?? latestSecondary;

  if (!latest) {
    return null;
  }

  if (!currentPrimary && latestSecondary) {
    const sevenDayRange = quotaWindowRange(latestSecondary, SEVEN_DAY_WINDOW_MS, 0);
    return {
      min: sevenDayRange.min,
      max: sevenDayRange.max,
      startValue: sevenDayRange.min,
      endValue: sevenDayRange.max
    };
  }

  const activeRange = quotaWindowRange(
    latest,
    FIVE_HOUR_WINDOW_MS,
    quotaWindowDomainPadding(FIVE_HOUR_WINDOW_MS)
  );
  const fullRange = latestSecondary
    ? quotaWindowRange(latestSecondary, SEVEN_DAY_WINDOW_MS, 0)
    : sevenDayRangeContaining(activeRange);
  const min = Math.min(fullRange.min, activeRange.min);
  const max = Math.max(fullRange.max, activeRange.max);

  return {
    min,
    max,
    startValue: activeRange.min,
    endValue: activeRange.max
  };
}

function fallbackQuotaWindowDomain(): TimeDomain {
  const windowEnd = ceilTime(Date.now(), MINUTE_MS);
  const paddingMs = quotaWindowDomainPadding(FIVE_HOUR_WINDOW_MS);
  const activeRange = {
    min: windowEnd - FIVE_HOUR_WINDOW_MS - paddingMs,
    max: windowEnd + paddingMs
  };
  const fullRange = sevenDayRangeContaining(activeRange);

  return {
    min: fullRange.min,
    max: fullRange.max,
    startValue: activeRange.min,
    endValue: activeRange.max
  };
}

function quotaWindowRange(row: UsageWindowChartRow, fallbackMs: number, paddingMs: number): QuotaWindowRange {
  const windowMs = windowDurationMs(row, fallbackMs);
  return quotaWindowRangeWithDuration(row, windowMs, paddingMs);
}

function quotaWindowRangeWithDuration(row: UsageWindowChartRow, windowMs: number, paddingMs: number): QuotaWindowRange {
  const resetAtMs = row.resetAtMs && row.resetAtMs > row.sourceCollectedAtMs
    ? row.resetAtMs
    : row.sourceCollectedAtMs + windowMs;
  const windowEnd = ceilTime(resetAtMs, MINUTE_MS);

  return {
    min: windowEnd - windowMs - paddingMs,
    max: windowEnd + paddingMs
  };
}

function sevenDayRangeContaining(range: QuotaWindowRange): QuotaWindowRange {
  return {
    min: range.max - SEVEN_DAY_WINDOW_MS,
    max: range.max
  };
}

function quotaWindowDomainPadding(windowMs: number): number {
  return Math.max(5 * MINUTE_MS, Math.round(windowMs * QUOTA_WINDOW_DOMAIN_PADDING_RATIO));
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

function quotaWindowPointValue(row: UsageWindowChartRow, valueMode: QuotaWindowChartValueMode, point?: {
  visible: boolean;
  symbol: string;
  symbolSize: number;
  color?: string;
  opacity?: number;
}): QuotaWindowPointData {
  const usedPercent = clampPercent(row.usedPercent);
  const value: QuotaWindowPointValue = [
    row.sourceCollectedAtMs,
    quotaWindowDisplayValue(usedPercent, valueMode),
    row.sourceSnapshotId,
    row.resetAtMs,
    row.limitWindowSeconds,
    usedPercent
  ];

  if (!point) return value;

  return {
    value,
    symbol: point.visible ? point.symbol : "none",
    symbolSize: point.symbolSize,
    itemStyle: point.visible
      ? {
          color: point.color,
          opacity: point.opacity,
          borderColor: "#ffffff",
          borderWidth: 1
        }
      : undefined
  };
}

function quotaWindowDisplayValue(
  usedPercent: number | null,
  valueMode: QuotaWindowChartValueMode
): number | null {
  if (usedPercent === null) return null;
  return valueMode === "remaining" ? Math.max(0, 100 - usedPercent) : usedPercent;
}

function primaryWindowSegmentResetAtMs(row: UsageWindowChartRow): number {
  return windowSegmentResetAtMs(row, FIVE_HOUR_WINDOW_MS);
}

function secondaryWindowSegmentResetAtMs(row: UsageWindowChartRow): number {
  return windowSegmentResetAtMs(row, SEVEN_DAY_WINDOW_MS);
}

function windowSegmentResetAtMs(row: UsageWindowChartRow, fallbackMs: number): number {
  if (row.resetAtMs !== null && Number.isFinite(row.resetAtMs)) {
    return row.resetAtMs;
  }

  const windowMs = windowDurationMs(row, fallbackMs);
  return Math.floor(row.sourceCollectedAtMs / windowMs + 1) * windowMs;
}

function secondaryWindowLineSeries(
  rows: UsageWindowChartRow[],
  dense: boolean,
  showPoints: boolean,
  valueMode: QuotaWindowChartValueMode,
  resetBoundaries: number[],
  unavailableRange: QuotaWindowRange | null
): Record<string, unknown>[] {
  const pointKeys = sampledPointKeys(rows, showPoints, MAX_SECONDARY_VISIBLE_POINTS, HIDE_SECONDARY_POINTS_ABOVE);

  return secondaryWindowSegments(rows).map((segment, index) =>
    sevenDayWindowSeries(
      segment.rows,
      dense,
      pointKeys,
      valueMode,
      index === 0 ? resetBoundaries : [],
      index === 0 ? unavailableRange : null
    )
  );
}

function primaryWindowLineSeries(
  rows: UsageWindowChartRow[],
  dense: boolean,
  showPoints: boolean,
  valueMode: QuotaWindowChartValueMode
): Record<string, unknown>[] {
  const idleRows = rows.filter(isIdleFiveHourWindow);
  const activeRows = rows.filter((row) => !isIdleFiveHourWindow(row));
  const activePointKeys = sampledPointKeys(activeRows, showPoints, MAX_PRIMARY_VISIBLE_POINTS, HIDE_PRIMARY_POINTS_ABOVE);
  const idlePointKeys = sampledPointKeys(idleRows, showPoints, MAX_IDLE_VISIBLE_POINTS, HIDE_IDLE_POINTS_ABOVE);
  const seriesByColor = new Map<string, { data: QuotaWindowPointData[]; lastAtMs: number | null }>();

  primaryWindowSegments(activeRows).forEach((segment, index) => {
    const color = fiveHourSegmentColor(index);
    const group = seriesByColor.get(color) ?? { data: [], lastAtMs: null };
    const firstAtMs = segment.rows[0]?.sourceCollectedAtMs ?? null;

    if (group.lastAtMs !== null && firstAtMs !== null && firstAtMs > group.lastAtMs) {
      const separatorAtMs = group.lastAtMs + Math.max(1, Math.floor((firstAtMs - group.lastAtMs) / 2));
      group.data.push([separatorAtMs, null, "", null, null, null]);
    }

    group.data.push(...segment.rows.map((row) => quotaWindowPointValue(row, valueMode, {
      visible: isSampledPoint(row, activePointKeys),
      symbol: "circle",
      symbolSize: dense ? 4 : 7,
      color
    })));
    group.lastAtMs = segment.rows.at(-1)?.sourceCollectedAtMs ?? group.lastAtMs;
    seriesByColor.set(color, group);
  });

  const activeSeries = [...seriesByColor.entries()].map(([color, group]) =>
    fiveHourWindowSeries(group.data, color, dense)
  );

  return idleRows.length && idlePointKeys
    ? [...activeSeries, idleFiveHourWindowSeries(idleRows.filter((row) => isSampledPoint(row, idlePointKeys)), dense, valueMode)]
    : activeSeries;
}

function sevenDayWindowSeries(
  rows: UsageWindowChartRow[],
  dense: boolean,
  pointKeys: Set<string> | null,
  valueMode: QuotaWindowChartValueMode,
  resetBoundaries: number[],
  unavailableRange: QuotaWindowRange | null
): Record<string, unknown> {
  return {
    name: "7天额度",
    type: "line",
    smooth: false,
    showSymbol: true,
    symbol: "rect",
    symbolSize: dense ? 3 : 5,
    z: 1,
    lineStyle: {
      width: QUOTA_LINE_WIDTH,
      type: "solid",
      color: CHART_COLORS.secondaryWindow,
      opacity: QUOTA_SECONDARY_LINE_OPACITY
    },
    itemStyle: { color: CHART_COLORS.secondaryWindow, opacity: QUOTA_SECONDARY_LINE_OPACITY },
    emphasis: {
      focus: "series",
      scale: 1.35,
      lineStyle: {
        width: QUOTA_EMPHASIS_LINE_WIDTH,
        opacity: 0.78
      },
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
    markArea: unavailableRange
      ? {
          silent: true,
          z: 0,
          itemStyle: { color: "rgba(16, 185, 129, 0.16)" },
          label: {
            show: true,
            position: "insideTop",
            color: "#047857",
            fontSize: 11,
            formatter: "5h 当前不限制"
          },
          data: [[
            { xAxis: unavailableRange.min },
            { xAxis: unavailableRange.max }
          ]]
        }
      : undefined,
    data: rows.map((row) => quotaWindowPointValue(row, valueMode, {
      visible: isSampledPoint(row, pointKeys),
      symbol: "rect",
      symbolSize: dense ? 5 : 7,
      color: CHART_COLORS.secondaryWindow,
      opacity: QUOTA_SECONDARY_LINE_OPACITY
    }))
  };
}

function fiveHourUnavailableRange(
  domain: TimeDomain,
  unavailableFromMs: number | null
): QuotaWindowRange | null {
  if (unavailableFromMs === null || !Number.isFinite(unavailableFromMs)) return null;

  const min = Math.max(domain.min, unavailableFromMs);
  const max = Math.min(domain.max, Date.now());
  return min < max ? { min, max } : null;
}

function fiveHourUnavailableRows(
  rows: UsageWindowChartRow[],
  unavailableFromMs: number | null
): UsageWindowChartRow[] {
  if (unavailableFromMs === null || !Number.isFinite(unavailableFromMs)) return [];

  const unavailableRows = rows.filter((row) => row.sourceCollectedAtMs >= unavailableFromMs);
  if (unavailableRows.length <= MAX_UNAVAILABLE_VISIBLE_POINTS) return unavailableRows;

  const stride = Math.ceil(unavailableRows.length / MAX_UNAVAILABLE_VISIBLE_POINTS);
  return unavailableRows.filter((_, index) => (
    index === 0
    || index === unavailableRows.length - 1
    || index % stride === 0
  ));
}

function fiveHourUnavailableSeries(rows: UsageWindowChartRow[]): Record<string, unknown> {
  return {
    name: "5小时不限",
    type: "scatter",
    yAxisIndex: 1,
    symbol: "diamond",
    symbolSize: 8,
    z: 5,
    itemStyle: {
      color: "#10b981",
      opacity: 0.92,
      borderColor: "#ffffff",
      borderWidth: 1
    },
    emphasis: {
      focus: "series",
      scale: 1.4,
      itemStyle: {
        color: "#059669",
        borderColor: "#ffffff",
        borderWidth: 2,
        shadowBlur: 8,
        shadowColor: "rgba(5, 150, 105, 0.35)"
      }
    },
    data: rows.map<QuotaWindowStatusPointValue>((row) => [
      row.sourceCollectedAtMs,
      0.96,
      FIVE_HOUR_UNAVAILABLE_STATUS
    ])
  };
}

function fiveHourWindowSeries(
  data: QuotaWindowPointData[],
  color: string,
  dense: boolean
): Record<string, unknown> {
  return {
    name: "5小时额度",
    type: "line",
    smooth: false,
    showSymbol: true,
    symbol: "circle",
    symbolSize: dense ? 4 : 7,
    z: 3,
    lineStyle: { width: QUOTA_LINE_WIDTH, type: "dashed", color, opacity: 0.96 },
    areaStyle: {
      color: chartAlphaColor(color, 0.18),
      opacity: 1,
      origin: "start"
    },
    itemStyle: {
      color,
      borderColor: "#ffffff",
      borderWidth: dense ? 0 : 1
    },
    emphasis: {
      focus: "series",
      scale: 1.35,
      lineStyle: {
        width: QUOTA_EMPHASIS_LINE_WIDTH,
        opacity: 1
      },
      itemStyle: {
        borderColor: "#ffffff",
        borderWidth: 2,
        shadowBlur: 10,
        shadowColor: `${color}55`
      }
    },
    data
  };
}

function idleFiveHourWindowSeries(
  rows: UsageWindowChartRow[],
  dense: boolean,
  valueMode: QuotaWindowChartValueMode
): Record<string, unknown> {
  return {
    name: "空闲点",
    type: "scatter",
    symbol: "circle",
    symbolSize: dense ? 4 : 6,
    z: 2,
    itemStyle: {
      color: "#94a3b8",
      opacity: 0.76,
      borderColor: "#ffffff",
      borderWidth: dense ? 0 : 1
    },
    emphasis: {
      focus: "series",
      scale: 1.45,
      itemStyle: {
        color: "#64748b",
        borderColor: "#ffffff",
        borderWidth: 2,
        shadowBlur: 8,
        shadowColor: "rgba(100, 116, 139, 0.35)"
      }
    },
    data: rows.map((row) => quotaWindowPointValue(row, valueMode))
  };
}

function sampledPointKeys(
  rows: UsageWindowChartRow[],
  enabled: boolean,
  maxVisiblePoints: number,
  hideAbove: number
): Set<string> | null {
  if (!enabled || rows.length === 0 || rows.length > hideAbove) return null;
  const stride = Math.max(1, Math.ceil(rows.length / maxVisiblePoints));
  const keys = new Set<string>();
  rows.forEach((row, index) => {
    if (index % stride === 0 || index === rows.length - 1) {
      keys.add(usageWindowPointKey(row));
    }
  });
  return keys;
}

function isSampledPoint(row: UsageWindowChartRow, keys: Set<string> | null): boolean {
  return keys?.has(usageWindowPointKey(row)) ?? false;
}

function usageWindowPointKey(row: UsageWindowChartRow): string {
  return `${row.sourceSnapshotId}:${row.windowKey}:${row.sourceCollectedAtMs}`;
}

function fiveHourSegmentColor(index: number): string {
  const palette: readonly string[] = FIVE_HOUR_SEGMENT_COLORS;
  const colors = palette.filter((color) => color !== CHART_COLORS.secondaryWindow);
  return colors[index % colors.length] ?? CHART_COLORS.primaryWindow;
}

function primaryWindowSegments(rows: UsageWindowChartRow[]): QuotaWindowSegment[] {
  return quotaWindowSegments(rows, primaryWindowSegmentResetAtMs);
}

function secondaryWindowSegments(rows: UsageWindowChartRow[]): QuotaWindowSegment[] {
  return quotaWindowSegments(rows, secondaryWindowSegmentResetAtMs);
}

function quotaWindowSegments(
  rows: UsageWindowChartRow[],
  resetAt: (row: UsageWindowChartRow) => number
): QuotaWindowSegment[] {
  const segments: QuotaWindowSegment[] = [];

  rows.forEach((row) => {
    const resetAtMs = resetAt(row);
    const current = segments[segments.length - 1];
    if (current && Math.abs(resetAtMs - current.resetAtMs) <= FIVE_HOUR_SEGMENT_RESET_TOLERANCE_MS) {
      current.rows.push(row);
      return;
    }

    segments.push({ resetAtMs, rows: [row] });
  });

  return segments;
}

function uniqueSorted(values: string[]): string[] {
  return [...new Set(values)].sort((left, right) => left.localeCompare(right));
}

function categoryTotals(rows: DailyCategoryChartRow[]): { category: string; total: number }[] {
  const totals = new Map<string, number>();
  rows.forEach((row) => {
    totals.set(row.category, (totals.get(row.category) ?? 0) + row.value);
  });

  return [...totals.entries()].map(([category, total]) => ({ category, total }));
}

function chartTextStyle(fontSize = 12): { color: string; fontSize: number; fontFamily: string } {
  return {
    color: CHART_COLORS.muted,
    fontSize,
    fontFamily: "Inter, Segoe UI, Microsoft YaHei, sans-serif"
  };
}

function chartAlphaColor(hex: string, alpha: number): string {
  const normalized = hex.replace("#", "");
  if (!/^[0-9a-fA-F]{6}$/.test(normalized)) return hex;
  const value = Number.parseInt(normalized, 16);
  const red = (value >> 16) & 255;
  const green = (value >> 8) & 255;
  const blue = value & 255;

  return `rgba(${red}, ${green}, ${blue}, ${alpha})`;
}

function quotaWindowAxisTick(value: number): string {
  const date = new Date(value);
  const day = new Intl.DateTimeFormat("zh-CN", {
    month: "2-digit",
    day: "2-digit"
  }).format(date);
  const time = new Intl.DateTimeFormat("zh-CN", {
    hour: "2-digit",
    minute: "2-digit",
    hour12: false
  }).format(date);

  return `${day}\n${time}`;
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

function dailyActivityTooltip(params: unknown): string {
  const items = tooltipItems(params);
  const first = items[0];
  const date = String(first?.axisValue ?? first?.name ?? "");
  const lines = items
    .map((item) => `${item.marker ?? ""}${escapeHtml(item.seriesName ?? "-")}: <strong>${escapeHtml(formatNumber(tooltipNumber(item.value)))}</strong>`)
    .join("<br/>");

  return `<strong>${escapeHtml(date || "-")}</strong><br/>${lines}`;
}

function dailyCategoryTooltip(params: unknown, valueLabel: string): string {
  const items = tooltipItems(params)
    .map((item) => ({ item, value: tooltipNumber(item.value) }))
    .filter(({ value }) => value > 0);
  const first = items[0]?.item ?? tooltipItems(params)[0];
  const date = String(first?.axisValue ?? first?.name ?? "");
  if (!items.length) {
    return `<strong>${escapeHtml(date || "-")}</strong><br/>没有 ${escapeHtml(valueLabel)} 数据`;
  }
  const lines = items
    .map(({ item, value }) => `${item.marker ?? ""}${escapeHtml(item.seriesName ?? "-")}: <strong>${escapeHtml(formatNumber(value))}</strong>`)
    .join("<br/>");

  return `<strong>${escapeHtml(date || "-")}</strong><br/>${lines}`;
}

function clientUsageDistributionTooltip(params: unknown): string {
  const item = tooltipItems(params)[0];
  if (!item) return "";

  const value = tooltipNumber(item.value);
  const percent = Number(item.percent);
  const percentLabel = Number.isFinite(percent) ? formatNullablePercent(percent) : "-";
  return [
    `${item.marker ?? ""}<strong>${escapeHtml(item.name ?? "-")}</strong>`,
    `${escapeHtml(item.seriesName ?? "用量")}: <strong>${escapeHtml(formatNumber(value))}</strong>`,
    `占比: <strong>${escapeHtml(percentLabel)}</strong>`
  ].join("<br/>");
}

function quotaWindowTooltip(params: unknown, valueMode: QuotaWindowChartValueMode): string {
  const items = tooltipItems(params).filter((item) => {
    const data = tooltipDataValue(item.data);
    return data[1] !== null && data[1] !== undefined;
  });
  if (!items.length) return "";

  const lines = items.map((item) => {
    const data = tooltipDataValue(item.data);
    const collectedAt = Number(data[0] ?? item.axisValue ?? 0);
    if (data[2] === FIVE_HOUR_UNAVAILABLE_STATUS) {
      return [
        `${item.marker ?? ""}<strong>${escapeHtml(item.seriesName ?? "5小时不限")}</strong>`,
        "状态: <strong>5 小时限制未启用</strong>",
        `采集: <strong>${escapeHtml(formatFullDateTime(collectedAt))}</strong>`,
        "本次采集仅返回 7 天额度窗口"
      ].join("<br/>");
    }

    const displayed = data[1] === null || data[1] === undefined ? null : Number(data[1]);
    const used = data[5] === null || data[5] === undefined ? displayed : Number(data[5]);
    const remaining = quotaWindowDisplayValue(used, "remaining");
    const resetAtMs = data[3] === null || data[3] === undefined ? null : Number(data[3]);
    const limitSeconds = data[4] === null || data[4] === undefined ? null : Number(data[4]);
    const resetLabel = formatResetLabel(resetAtMs, isIdleFiveHourWindowValue(used, resetAtMs, collectedAt, limitSeconds));
    const primaryValue = valueMode === "remaining" ? remaining : used;
    const secondaryValue = valueMode === "remaining" ? used : remaining;
    const primaryLabel = valueMode === "remaining" ? "剩余" : "已用";
    const secondaryLabel = valueMode === "remaining" ? "已用" : "剩余";

    return [
      `${item.marker ?? ""}<strong>${escapeHtml(item.seriesName ?? "-")}</strong>`,
      `${primaryLabel}: <strong>${escapeHtml(formatNullablePercent(primaryValue))}</strong>`,
      `${secondaryLabel}: <strong>${escapeHtml(formatNullablePercent(secondaryValue))}</strong>`,
      `采集: <strong>${escapeHtml(formatFullDateTime(collectedAt))}</strong>`,
      `reset: <strong>${escapeHtml(resetLabel)}</strong>`,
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

function formatResetLabel(resetAtMs: number | null, isIdleWindow: boolean): string {
  const value = formatDateTime(resetAtMs);
  return isIdleWindow ? `${value}（空闲点）` : value;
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
