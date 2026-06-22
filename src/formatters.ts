type DatedRow = {
  date: string;
};

type ReportRangeLike = {
  fromDate: string | null;
  toDate: string | null;
  topN: number;
};

const DAY_MS = 24 * 60 * 60 * 1000;

export function clampPercent(value: number | null | undefined): number | null {
  if (value === null || value === undefined || !Number.isFinite(value)) return null;
  return Math.max(0, Math.min(100, value));
}

export function formatWindowLabel(seconds: number | null, fallback: string): string {
  if (seconds === 18_000) return "5 小时窗口";
  if (seconds === 604_800) return "每周窗口";
  return fallback;
}

export function formatWindowSeconds(seconds: number | null): string {
  if (!seconds) return "-";
  if (seconds % 86400 === 0) return `${seconds / 86400} 天`;
  if (seconds % 3600 === 0) return `${seconds / 3600} 小时`;
  return `${seconds} 秒`;
}

export function formatDurationSeconds(seconds: number | null): string {
  if (!seconds) return "-";
  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  if (days > 0) return `${days} 天 ${hours} 小时`;
  if (hours > 0) return `${hours} 小时 ${minutes} 分钟`;
  return `${minutes} 分钟`;
}

export function formatDurationMs(startedAtMs: number, finishedAtMs: number | null): string {
  if (!finishedAtMs) return "running";
  const durationMs = Math.max(0, finishedAtMs - startedAtMs);
  if (durationMs < 1000) return `${durationMs} ms`;
  const seconds = Math.floor(durationMs / 1000);
  if (seconds < 60) return `${seconds} 秒`;
  return formatDurationSeconds(seconds);
}

export function formatDateTime(value: number | null): string {
  if (!value) return "-";
  return new Intl.DateTimeFormat("zh-CN", {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit"
  }).format(new Date(value));
}

export function formatChartAxisTick(value: number, granularity: "minute" | "hour"): string {
  if (granularity === "minute") {
    return new Intl.DateTimeFormat("zh-CN", {
      hour: "2-digit",
      minute: "2-digit",
      hour12: false
    }).format(new Date(value));
  }

  return new Intl.DateTimeFormat("zh-CN", {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false
  }).format(new Date(value));
}

export function formatFullDateTime(value: number | null): string {
  if (!value) return "-";
  return new Intl.DateTimeFormat("zh-CN", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hour12: false
  }).format(new Date(value));
}

export function formatDateRange(rows: DatedRow[]): string {
  if (!rows.length) return "-";
  return `${rows[0].date} - ${rows[rows.length - 1].date}`;
}

export function formatNullableDateRange(firstDate: string | null, lastDate: string | null): string {
  if (!firstDate || !lastDate) return "-";
  return `${firstDate} - ${lastDate}`;
}

export function formatReportRange(range: ReportRangeLike): string {
  const from = range.fromDate ?? "begin";
  const to = range.toDate ?? "latest";
  return `${from} - ${to} · top ${range.topN}`;
}

export function formatNullablePercent(value: number | null): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return "-";
  return `${value.toLocaleString("zh-CN", { maximumFractionDigits: 1 })}%`;
}

export function formatCompact(value: number): string {
  return Intl.NumberFormat("zh-CN", {
    notation: "compact",
    maximumFractionDigits: 1
  }).format(value);
}

export function formatNullableCompact(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return "-";
  return formatCompact(value);
}

export function formatDays(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return "-";
  if (value < 1) {
    return `${Math.max(0, value * 24).toLocaleString("zh-CN", { maximumFractionDigits: 1 })} 小时`;
  }
  return `${value.toLocaleString("zh-CN", { maximumFractionDigits: 1 })} 天`;
}

export function dateDiffDays(fromDate: string | null, toDate: string | null): number | null {
  if (!fromDate || !toDate) return null;
  const from = new Date(`${fromDate}T00:00:00`);
  const to = new Date(`${toDate}T00:00:00`);
  if (Number.isNaN(from.getTime()) || Number.isNaN(to.getTime())) return null;
  return Math.max(0, Math.round((to.getTime() - from.getTime()) / DAY_MS));
}

export function lastItem<T>(items: T[]): T | undefined {
  return items.length ? items[items.length - 1] : undefined;
}

export function formatTrendStatus(status: string): string {
  switch (status) {
    case "depleted":
      return "可能已耗尽";
    case "may_deplete_before_reset":
      return "可能早于 reset 耗尽";
    case "likely_safe_until_reset":
      return "预计可撑到 reset";
    case "projected":
      return "已估算";
    default:
      return status;
  }
}

export function formatNumber(value: number): string {
  return Intl.NumberFormat("zh-CN").format(Math.round(value));
}

export function formatDecimal(value: number): string {
  return Intl.NumberFormat("zh-CN", {
    maximumFractionDigits: 2
  }).format(value);
}

export function formatCurrency(value: number): string {
  return Intl.NumberFormat("en-US", {
    style: "currency",
    currency: "USD",
    minimumFractionDigits: value < 1 ? 4 : 2,
    maximumFractionDigits: value < 1 ? 4 : 2
  }).format(value);
}

export function formatRawJson(rawJson: string | null): string {
  if (!rawJson) return "(empty)";

  try {
    return JSON.stringify(JSON.parse(rawJson), null, 2);
  } catch {
    return rawJson;
  }
}

export function formatRawSize(rawJson: string | null): string {
  if (!rawJson) return "0 chars";
  return `${formatNumber(rawJson.length)} chars`;
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let value = bytes;
  let unitIndex = 0;

  while (value >= 1024 && unitIndex < units.length - 1) {
    value /= 1024;
    unitIndex += 1;
  }

  return `${value.toLocaleString("zh-CN", {
    maximumFractionDigits: unitIndex === 0 ? 0 : 1
  })} ${units[unitIndex]}`;
}

export function formatError(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}

export function escapeHtml(value: string): string {
  return value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}
