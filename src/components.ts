import {
  escapeHtml,
  formatCompact,
  formatNumber
} from "./formatters";
import type { GuidanceAction } from "./types";

type SourceKind = "api" | "computed" | "estimate" | "meta";

export function summaryCard(
  kind: SourceKind,
  label: string,
  value: string,
  detail: string,
  tone: "ok" | "warning" | "error" | "neutral"
): string {
  return `
    <article class="summary-card ${tone}">
      <div class="card-title-row">
        ${sourceBadge(kind, kind === "api" ? "API" : kind === "computed" ? "本地计算" : kind === "estimate" ? "估算" : "状态")}
        <span>${escapeHtml(label)}</span>
      </div>
      <strong>${escapeHtml(value)}</strong>
      <em>${escapeHtml(detail)}</em>
    </article>
  `;
}

export function metricCard(label: string, value: string, detail: string): string {
  return `
    <article class="metric-card">
      <div class="card-title-row">
        ${sourceBadge("computed", "本地计算")}
        <span>${escapeHtml(label)}</span>
      </div>
      <strong>${escapeHtml(value)}</strong>
      <em>${escapeHtml(detail)}</em>
    </article>
  `;
}

export function renderRankList<T extends Record<string, unknown>>(
  rows: T[],
  valueKey: keyof T,
  labelOf: (row: T) => string,
  detailOf: (row: T) => string
): string {
  if (!rows.length) return renderEmpty("没有可展示的数据。");

  const max = Math.max(...rows.map((row) => Number(row[valueKey]) || 0), 1);
  return `
    <div class="rank-list">
      ${rows.slice(0, 7).map((row) => {
        const value = Number(row[valueKey]) || 0;
        return `
          <article class="rank-row">
            <div class="rank-head">
              <strong>${escapeHtml(labelOf(row))}</strong>
              <span>${escapeHtml(formatCompact(value))}</span>
            </div>
            <div class="rank-bar"><span style="width:${(value / max) * 100}%"></span></div>
            <em>${escapeHtml(detailOf(row))}</em>
          </article>
        `;
      }).join("")}
    </div>
  `;
}

export function projectionMetric(label: string, value: number | string, detail: string): string {
  return `
    <article class="projection-card">
      <span>${escapeHtml(label)}</span>
      <strong>${escapeHtml(typeof value === "number" ? formatNumber(value) : value)}</strong>
      <em>${escapeHtml(detail)}</em>
    </article>
  `;
}

export function historySubsection(title: string, meta: string, content: string): string {
  return `
    <details class="history-subsection" open>
      <summary>
        <strong>${escapeHtml(title)}</strong>
        <span>${escapeHtml(meta)}</span>
      </summary>
      ${content}
    </details>
  `;
}

export function renderStatusPill(label: string, ok: boolean): string {
  return `<span class="status-pill ${ok ? "ok" : "error"}">${escapeHtml(label)}</span>`;
}

export function renderEmpty(text: string): string {
  return `<div class="empty">${escapeHtml(text)}</div>`;
}

export function renderGuidancePanel(
  title: string,
  message: string,
  items: string[],
  variant: "info" | "warning" | "error" = "info",
  actions: GuidanceAction[] = []
): string {
  return `
    <article class="guidance-panel ${variant}">
      <div>
        <strong>${escapeHtml(title)}</strong>
        <p>${escapeHtml(message)}</p>
        ${items.length ? `
          <ul>
            ${items.map((item) => `<li>${escapeHtml(item)}</li>`).join("")}
          </ul>
        ` : ""}
      </div>
      ${actions.length ? `
        <div class="guidance-actions">
          ${actions.map((action) => `
            <button type="button" class="secondary-button" data-switch-view="${escapeHtml(action.view)}">
              ${escapeHtml(action.label)}
            </button>
          `).join("")}
        </div>
      ` : ""}
    </article>
  `;
}

export function sourceBadge(kind: SourceKind, label: string): string {
  return `<span class="source-badge ${kind}">${escapeHtml(label)}</span>`;
}
