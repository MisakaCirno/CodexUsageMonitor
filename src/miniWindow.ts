import type {
  MiniQuotaWindow,
  MiniWindowDisplayMode
} from "./types";

export const MINI_WINDOW_DISPLAY_MODES: Array<{
  label: string;
  value: MiniWindowDisplayMode;
}> = [
  { label: "圆环", value: "ring" },
  { label: "横向", value: "horizontal" },
  { label: "竖向", value: "vertical" }
];

export function isMiniWindowDisplayMode(value: string): value is MiniWindowDisplayMode {
  return value === "ring" || value === "horizontal" || value === "vertical";
}

export function visibleMiniQuotaWindows(
  rows: MiniQuotaWindow[],
  quotaMode: string | null | undefined
): MiniQuotaWindow[] {
  const windows = (["5h", "7d"] as const).map((windowKey) => (
    rows.find((row) => row.windowKey === windowKey) ?? emptyWindow(windowKey)
  ));
  const weeklyOnly = quotaMode === "weekly_only";
  return windows.filter((window) => !(
    window.windowKey === "5h"
    && (weeklyOnly || window.availability === "temporarily_unavailable")
  ));
}

export function miniWindowMinimumSize(
  style: MiniWindowDisplayMode,
  visibleCount: number,
  contentPaddingPx: number
): { width: number; height: number } {
  const count = Math.max(1, visibleCount);
  const outerSpacing = contentPaddingPx * 2 + 2;

  if (style === "ring") {
    const diameter = 44;
    const gap = 6;
    return {
      width: diameter * count + gap * (count - 1) + outerSpacing,
      height: diameter + outerSpacing
    };
  }

  if (style === "horizontal") {
    const rowHeight = 16;
    const rowGap = 3;
    return {
      width: 72 + outerSpacing,
      height: rowHeight * count + rowGap * (count - 1) + outerSpacing
    };
  }

  const itemWidth = 28;
  const itemGap = 8;
  return {
    width: itemWidth * count + itemGap * (count - 1) + outerSpacing,
    height: 46 + outerSpacing
  };
}

export function miniWindowRecommendedSize(
  style: MiniWindowDisplayMode,
  visibleCount: number,
  contentPaddingPx = 2
): { width: number; height: number } {
  const singleWindow = visibleCount <= 1;
  const paddingAdjustment = (contentPaddingPx - 2) * 2;
  const baseSize = style === "ring"
    ? (singleWindow ? { width: 84, height: 84 } : { width: 160, height: 84 })
    : style === "horizontal"
      ? (singleWindow ? { width: 128, height: 30 } : { width: 156, height: 52 })
      : (singleWindow ? { width: 48, height: 88 } : { width: 96, height: 88 });
  return {
    width: baseSize.width + paddingAdjustment,
    height: baseSize.height + paddingAdjustment
  };
}

function emptyWindow(windowKey: "5h" | "7d"): MiniQuotaWindow {
  return {
    windowKey,
    label: windowKey === "5h" ? "5 小时" : "7 天",
    usedPercent: null,
    remainingPercent: null,
    resetAtMs: null,
    collectedAtMs: null,
    availability: "unknown",
    lastReset: null
  };
}
