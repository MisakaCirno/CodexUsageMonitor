import { invoke } from "@tauri-apps/api/core";
import "./styles.css";

type CredentialStatus = "valid" | "expired" | "not_found" | "parse_error" | "unsupported";

type EndpointResult = {
  key: string;
  endpoint: string;
  ok: boolean;
  status: number | null;
  durationMs: number;
  rawResponse: unknown | null;
  error: string | null;
};

type DashboardResult = {
  success: boolean;
  queriedAt: number;
  credentialStatus: CredentialStatus;
  credentialMessage: string | null;
  authPath: string;
  authMode: string | null;
  accountId: string | null;
  lastRefresh: string | null;
  usage: EndpointResult;
  dailyWorkspace: EndpointResult;
  error: string | null;
};

type QuotaWindow = {
  key: "primary" | "secondary";
  label: string;
  usedPercent: number | null;
  remainingPercent: number | null;
  resetAtMs: number | null;
  resetAfterSeconds: number | null;
  windowSeconds: number | null;
};

type DailyRow = {
  date: string;
  users: number;
  threads: number;
  turns: number;
  credits: number;
  uncachedInputTokens: number;
  cachedInputTokens: number;
  outputTokens: number;
  totalTokens: number;
  clients: ClientRow[];
  models: ModelRow[];
};

type ClientRow = {
  clientId: string;
  users: number;
  threads: number;
  turns: number;
  credits: number;
  uncachedInputTokens: number;
  cachedInputTokens: number;
  outputTokens: number;
  totalTokens: number;
};

type ModelRow = {
  model: string;
  credits: number;
  users: number;
  threads: number;
  turns: number;
};

type Totals = {
  users: number;
  threads: number;
  turns: number;
  credits: number;
  uncachedInputTokens: number;
  cachedInputTokens: number;
  outputTokens: number;
  totalTokens: number;
};

type PriceProfile = {
  id: string;
  label: string;
  inputPerMillion: number;
  cachedInputPerMillion: number;
  outputPerMillion: number;
};

const priceProfiles: PriceProfile[] = [
  { id: "gpt-5.5", label: "GPT-5.5", inputPerMillion: 5, cachedInputPerMillion: 0.5, outputPerMillion: 30 },
  { id: "gpt-5.4", label: "GPT-5.4", inputPerMillion: 2.5, cachedInputPerMillion: 0.25, outputPerMillion: 15 },
  { id: "gpt-5.4-mini", label: "GPT-5.4 mini", inputPerMillion: 0.75, cachedInputPerMillion: 0.075, outputPerMillion: 4.5 }
];

const app = document.querySelector<HTMLDivElement>("#app");
if (!app) throw new Error("App mount node not found.");

app.innerHTML = `
  <section class="app-shell">
    <header class="app-header">
      <div>
        <p class="eyebrow">Codex Usage Monitor</p>
        <h1>用量仪表盘</h1>
      </div>
      <div class="header-actions">
        <span id="refresh-status" class="refresh-status">等待刷新</span>
        <button id="refresh" type="button">刷新</button>
      </div>
    </header>

    <section class="data-group">
      <div class="group-title">
        <div>
          ${sourceBadge("api", "API 直接返回")}
          <h2>接口返回字段</h2>
          <p>usage 与 daily workspace usage 的原始字段，仅做单位与时间格式化。</p>
        </div>
      </div>

      <section id="endpoint-health" class="endpoint-health"></section>
      <section id="quota-section" class="quota-grid"></section>
      <section id="api-daily-section" class="api-daily-grid"></section>
    </section>

    <section class="data-group">
      <div class="group-title">
        <div>
          ${sourceBadge("computed", "本地计算")}
          <h2>聚合、换算与推测</h2>
          <p>基于 API 返回字段生成统计、图表、余量估算与 API 价格折算。</p>
        </div>
      </div>

      <section id="metrics-section" class="metric-grid"></section>

      <section class="layout-grid">
        <article class="panel panel-wide">
          <div class="panel-title">
            <div>
              <h2>每日 Token</h2>
              <p id="daily-subtitle"></p>
            </div>
            <div class="panel-meta">
              ${sourceBadge("computed", "本地可视化")}
              <span id="daily-range"></span>
            </div>
          </div>
          <div id="daily-chart" class="chart-wrap"></div>
        </article>

        <article class="panel">
          <div class="panel-title">
            <div>
              <h2>API 等价成本</h2>
              <p>按当前 API 公开价格估算</p>
            </div>
            ${sourceBadge("estimate", "估算")}
          </div>
          <div id="cost-panel"></div>
        </article>

        <article class="panel">
          <div class="panel-title">
            <div>
              <h2>使用来源</h2>
              <p>按 client 聚合最近数据</p>
            </div>
            ${sourceBadge("computed", "本地聚合")}
          </div>
          <div id="client-panel"></div>
        </article>

        <article class="panel">
          <div class="panel-title">
            <div>
              <h2>模型活动</h2>
              <p>按 turns 聚合</p>
            </div>
            ${sourceBadge("computed", "本地聚合")}
          </div>
          <div id="model-panel"></div>
        </article>

        <article class="panel">
          <div class="panel-title">
            <div>
              <h2>余量推测</h2>
              <p>百分比来自额度接口，token 为估算</p>
            </div>
            ${sourceBadge("estimate", "估算")}
          </div>
          <div id="remaining-panel"></div>
        </article>
      </section>
    </section>
  </section>
`;

const refreshButton = document.querySelector<HTMLButtonElement>("#refresh")!;
const refreshStatusNode = document.querySelector<HTMLElement>("#refresh-status")!;
const endpointHealthNode = document.querySelector<HTMLElement>("#endpoint-health")!;
const quotaSectionNode = document.querySelector<HTMLElement>("#quota-section")!;
const apiDailySectionNode = document.querySelector<HTMLElement>("#api-daily-section")!;
const metricsSectionNode = document.querySelector<HTMLElement>("#metrics-section")!;
const dailySubtitleNode = document.querySelector<HTMLElement>("#daily-subtitle")!;
const dailyRangeNode = document.querySelector<HTMLElement>("#daily-range")!;
const dailyChartNode = document.querySelector<HTMLElement>("#daily-chart")!;
const costPanelNode = document.querySelector<HTMLElement>("#cost-panel")!;
const clientPanelNode = document.querySelector<HTMLElement>("#client-panel")!;
const modelPanelNode = document.querySelector<HTMLElement>("#model-panel")!;
const remainingPanelNode = document.querySelector<HTMLElement>("#remaining-panel")!;

refreshButton.addEventListener("click", () => {
  void refreshDashboard();
});

void refreshDashboard();

async function refreshDashboard(): Promise<void> {
  setLoading(true);

  try {
    const result = await invoke<DashboardResult>("refresh_dashboard");
    renderDashboard(result);
  } catch (error) {
    renderFatalError(error);
  } finally {
    setLoading(false);
  }
}

function setLoading(loading: boolean): void {
  refreshButton.disabled = loading;
  refreshButton.textContent = loading ? "刷新中..." : "刷新";
  refreshStatusNode.textContent = loading ? "正在请求两个接口" : "就绪";
}

function renderDashboard(result: DashboardResult): void {
  const usagePayload = asRecord(result.usage.rawResponse);
  const dailyPayload = asRecord(result.dailyWorkspace.rawResponse);
  const quotaWindows = parseQuotaWindows(usagePayload);
  const dailyRows = parseDailyRows(dailyPayload);
  const recentRows = dailyRows.slice(-30);
  const totals = sumDailyRows(recentRows);
  const allTotals = sumDailyRows(dailyRows);
  const clientRows = aggregateClients(recentRows);
  const modelRows = aggregateModels(recentRows);
  const weeklyEstimate = estimateWeeklyRemaining(quotaWindows, dailyRows);

  refreshStatusNode.textContent = `${formatDateTime(result.queriedAt)} · ${result.success ? "请求成功" : "部分失败"}`;
  endpointHealthNode.innerHTML = renderEndpointHealth(result);
  quotaSectionNode.innerHTML = quotaWindows.length
    ? quotaWindows.map((window) => renderQuotaCard(window)).join("")
    : renderEmpty("没有解析到额度窗口。");
  apiDailySectionNode.innerHTML = renderApiDailyMetrics(dailyRows[dailyRows.length - 1]);
  metricsSectionNode.innerHTML = renderMetrics(totals, allTotals, dailyRows);

  dailySubtitleNode.textContent = dailyRows.length
    ? `${dailyRows.length} 天数据 · 最近 30 天合计 ${formatCompact(totals.totalTokens)} tokens`
    : "没有 daily workspace 数据";
  dailyRangeNode.textContent = formatDateRange(recentRows);
  dailyChartNode.innerHTML = renderDailyChart(recentRows);
  costPanelNode.innerHTML = renderCostPanel(totals);
  clientPanelNode.innerHTML = renderRankList(clientRows, "totalTokens", (row) => row.clientId, renderClientDetail);
  modelPanelNode.innerHTML = renderRankList(modelRows, "turns", (row) => row.model, renderModelDetail);
  remainingPanelNode.innerHTML = renderRemainingPanel(quotaWindows, weeklyEstimate);
}

function renderEndpointHealth(result: DashboardResult): string {
  return [result.usage, result.dailyWorkspace].map((endpoint) => `
    <article class="endpoint-card ${endpoint.ok ? "ok" : "error"}">
      <div class="endpoint-copy">
        ${sourceBadge("meta", "请求状态")}
        <span>${escapeHtml(endpoint.key)}</span>
      </div>
      <strong>${endpoint.status ?? "ERR"}</strong>
      <em>${escapeHtml(endpoint.ok ? `${endpoint.durationMs} ms` : endpoint.error ?? "请求失败")}</em>
    </article>
  `).join("");
}

function renderQuotaCard(window: QuotaWindow): string {
  const used = clampPercent(window.usedPercent);

  return `
    <article class="quota-card">
      <div class="quota-copy">
        <div class="card-title-row">
          ${sourceBadge("api", "API")}
          <span>${escapeHtml(window.label)}</span>
        </div>
        <strong>${formatNullablePercent(used)}</strong>
        <p>字段 used_percent · ${escapeHtml(formatWindowSeconds(window.windowSeconds))}</p>
      </div>
      <div class="gauge" style="--value: ${used ?? 0}">
        <div>
          <strong>${formatNullablePercent(used)}</strong>
          <span>已用</span>
        </div>
      </div>
      <dl class="quota-meta">
        <div>
          <dt>limit_window_seconds</dt>
          <dd>${escapeHtml(formatWindowSeconds(window.windowSeconds))}</dd>
        </div>
        <div>
          <dt>reset_at</dt>
          <dd>${escapeHtml(formatDateTime(window.resetAtMs))}</dd>
        </div>
        <div>
          <dt>reset_after_seconds</dt>
          <dd>${escapeHtml(formatDurationSeconds(window.resetAfterSeconds))}</dd>
        </div>
      </dl>
    </article>
  `;
}

function renderApiDailyMetrics(latest: DailyRow | undefined): string {
  if (!latest) return renderEmpty("没有 latest daily workspace usage 字段。");

  return [
    apiMetricCard("date", latest.date, "data[].date"),
    apiMetricCard("users", formatNumber(latest.users), "data[].totals.users"),
    apiMetricCard("threads", formatNumber(latest.threads), "data[].totals.threads"),
    apiMetricCard("turns", formatNumber(latest.turns), "data[].totals.turns"),
    apiMetricCard("credits", formatNumber(latest.credits), "data[].totals.credits"),
    apiMetricCard("text_total_tokens", formatNumber(latest.totalTokens), "data[].totals.text_total_tokens"),
    apiMetricCard("uncached_text_input_tokens", formatNumber(latest.uncachedInputTokens), "data[].totals.uncached_text_input_tokens"),
    apiMetricCard("cached_text_input_tokens", formatNumber(latest.cachedInputTokens), "data[].totals.cached_text_input_tokens"),
    apiMetricCard("text_output_tokens", formatNumber(latest.outputTokens), "data[].totals.text_output_tokens")
  ].join("");
}

function apiMetricCard(label: string, value: string, detail: string): string {
  return `
    <article class="metric-card api-metric-card">
      <div class="card-title-row">
        ${sourceBadge("api", "API")}
        <span>${escapeHtml(label)}</span>
      </div>
      <strong>${escapeHtml(value)}</strong>
      <em>${escapeHtml(detail)}</em>
    </article>
  `;
}

function renderMetrics(totals: Totals, allTotals: Totals, dailyRows: DailyRow[]): string {
  const cacheShare = totals.totalTokens > 0 ? (totals.cachedInputTokens / totals.totalTokens) * 100 : null;
  const outputShare = totals.totalTokens > 0 ? (totals.outputTokens / totals.totalTokens) * 100 : null;

  return [
    metricCard("30 天 Token 合计", formatCompact(totals.totalTokens), `${formatCompact(totals.uncachedInputTokens)} 非缓存输入`),
    metricCard("输出占比", formatNullablePercent(outputShare), `${formatCompact(totals.outputTokens)} output tokens`),
    metricCard("缓存输入占比", formatNullablePercent(cacheShare), `${formatCompact(totals.cachedInputTokens)} cached input`),
    metricCard("30 天轮次合计", formatCompact(totals.turns), `${formatCompact(totals.threads)} threads`),
    metricCard("返回区间累计", formatCompact(allTotals.totalTokens), `${dailyRows.length} 天样本`),
    metricCard("30 天 credits", formatCompact(totals.credits), "daily rows 聚合")
  ].join("");
}

function metricCard(label: string, value: string, detail: string): string {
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

function renderDailyChart(rows: DailyRow[]): string {
  if (!rows.length) return renderEmpty("等待 daily workspace usage。");

  const chartRows = rows.slice(-30);
  const maxTokens = Math.max(...chartRows.map((row) => row.totalTokens), 1);
  const width = Math.max(760, chartRows.length * 34);
  const height = 280;
  const top = 22;
  const bottom = 42;
  const left = 48;
  const right = 16;
  const plotHeight = height - top - bottom;
  const barGap = 8;
  const barWidth = Math.max(12, (width - left - right) / chartRows.length - barGap);

  const bars = chartRows.map((row, index) => {
    const x = left + index * (barWidth + barGap);
    const uncachedHeight = valueHeight(row.uncachedInputTokens, maxTokens, plotHeight);
    const cachedHeight = valueHeight(row.cachedInputTokens, maxTokens, plotHeight);
    const outputHeight = valueHeight(row.outputTokens, maxTokens, plotHeight);
    const base = top + plotHeight;
    const yOutput = base - outputHeight;
    const yCached = yOutput - cachedHeight;
    const yUncached = yCached - uncachedHeight;
    const label = row.date.slice(5);
    const title = `${row.date}\n总量 ${formatNumber(row.totalTokens)}\n非缓存输入 ${formatNumber(row.uncachedInputTokens)}\n缓存输入 ${formatNumber(row.cachedInputTokens)}\n输出 ${formatNumber(row.outputTokens)}`;

    return `
      <g>
        <title>${escapeHtml(title)}</title>
        <rect x="${x}" y="${yUncached}" width="${barWidth}" height="${uncachedHeight}" rx="3" fill="#28666e"></rect>
        <rect x="${x}" y="${yCached}" width="${barWidth}" height="${cachedHeight}" rx="3" fill="#7c6a0a"></rect>
        <rect x="${x}" y="${yOutput}" width="${barWidth}" height="${outputHeight}" rx="3" fill="#b24c3f"></rect>
        <text x="${x + barWidth / 2}" y="${height - 18}" text-anchor="middle">${escapeHtml(label)}</text>
      </g>
    `;
  }).join("");

  const grid = [0, 0.25, 0.5, 0.75, 1].map((ratio) => {
    const y = top + plotHeight - plotHeight * ratio;
    return `
      <line x1="${left}" x2="${width - right}" y1="${y}" y2="${y}" class="grid-line"></line>
      <text x="${left - 10}" y="${y + 4}" text-anchor="end">${escapeHtml(formatCompact(maxTokens * ratio))}</text>
    `;
  }).join("");

  return `
    <div class="legend">
      <span><i class="dot uncached"></i>非缓存输入</span>
      <span><i class="dot cached"></i>缓存输入</span>
      <span><i class="dot output"></i>输出</span>
    </div>
    <div class="chart-scroll">
      <svg class="daily-chart" viewBox="0 0 ${width} ${height}" role="img" aria-label="每日 Token 使用柱状图">
        ${grid}
        ${bars}
      </svg>
    </div>
  `;
}

function valueHeight(value: number, max: number, plotHeight: number): number {
  return Math.max(0, (value / max) * plotHeight);
}

function renderCostPanel(totals: Totals): string {
  if (totals.totalTokens <= 0) return renderEmpty("没有可换算的 token 数据。");

  return `
    <div class="cost-list">
      ${priceProfiles.map((profile) => {
        const cost = estimateCost(totals, profile);
        return `
          <article class="cost-row">
            <div>
              <strong>${escapeHtml(profile.label)}</strong>
              <span>输入 $${profile.inputPerMillion}/M · 缓存 $${profile.cachedInputPerMillion}/M · 输出 $${profile.outputPerMillion}/M</span>
            </div>
            <em>${formatCurrency(cost.total)}</em>
          </article>
        `;
      }).join("")}
    </div>
    <p class="muted">这是把 Codex token 用量按 API 价格表折算的估算，不代表 Codex plan 真实扣费。</p>
  `;
}

function renderRankList<T extends Record<string, unknown>>(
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

function renderClientDetail(row: ClientRow): string {
  return `${formatCompact(row.turns)} turns · ${formatCompact(row.outputTokens)} output`;
}

function renderModelDetail(row: ModelRow): string {
  return `${formatCompact(row.credits)} credits · ${formatCompact(row.threads)} threads`;
}

function renderRemainingPanel(windows: QuotaWindow[], weeklyEstimate: WeeklyEstimate | null): string {
  const primary = windows.find((window) => window.key === "primary");
  const secondary = windows.find((window) => window.key === "secondary");

  return `
    <div class="remaining-list">
      <article class="remaining-row">
        <span>5 小时窗口</span>
        <strong>${formatNullablePercent(primary?.remainingPercent ?? null)}</strong>
        <em>百分比可靠；token 余量需要后续积累 5 小时快照后推测。</em>
      </article>
      <article class="remaining-row">
        <span>每周窗口</span>
        <strong>${formatNullablePercent(secondary?.remainingPercent ?? null)}</strong>
        <em>${weeklyEstimate ? `估算剩余 ${formatCompact(weeklyEstimate.remainingTokens)} tokens` : "当前样本不足以估算 token 余量。"}</em>
      </article>
      ${weeklyEstimate ? `
        <article class="estimate-box">
          <span>周额度推测</span>
          <strong>${formatCompact(weeklyEstimate.totalQuotaTokens)} tokens</strong>
          <em>基于本周已用 ${formatCompact(weeklyEstimate.usedTokens)} tokens / ${formatNullablePercent(weeklyEstimate.usedPercent)}。</em>
        </article>
      ` : ""}
    </div>
  `;
}

function renderEmpty(text: string): string {
  return `<div class="empty">${escapeHtml(text)}</div>`;
}

function sourceBadge(kind: "api" | "computed" | "estimate" | "meta", label: string): string {
  return `<span class="source-badge ${kind}">${escapeHtml(label)}</span>`;
}

function renderFatalError(error: unknown): void {
  refreshStatusNode.textContent = "刷新失败";
  endpointHealthNode.innerHTML = "";
  quotaSectionNode.innerHTML = renderEmpty(error instanceof Error ? error.message : String(error));
  apiDailySectionNode.innerHTML = "";
  metricsSectionNode.innerHTML = "";
  dailyChartNode.innerHTML = "";
  costPanelNode.innerHTML = "";
  clientPanelNode.innerHTML = "";
  modelPanelNode.innerHTML = "";
  remainingPanelNode.innerHTML = "";
}

function parseQuotaWindows(payload: Record<string, unknown> | null): QuotaWindow[] {
  const rateLimit = asRecord(payload?.rate_limit);
  if (!rateLimit) return [];

  return [
    parseQuotaWindow("primary", "5 小时窗口", asRecord(rateLimit.primary_window)),
    parseQuotaWindow("secondary", "每周窗口", asRecord(rateLimit.secondary_window))
  ].filter((window): window is QuotaWindow => Boolean(window));
}

function parseQuotaWindow(
  key: "primary" | "secondary",
  fallbackLabel: string,
  payload: Record<string, unknown> | null
): QuotaWindow | null {
  if (!payload) return null;
  const usedPercent = toNumberOrNull(payload.used_percent);
  const windowSeconds = toNumberOrNull(payload.limit_window_seconds);
  const resetAt = toNumberOrNull(payload.reset_at);
  return {
    key,
    label: windowSeconds ? formatWindowLabel(windowSeconds, fallbackLabel) : fallbackLabel,
    usedPercent,
    remainingPercent: usedPercent === null ? null : Math.max(0, 100 - usedPercent),
    resetAtMs: epochToMs(resetAt),
    resetAfterSeconds: toNumberOrNull(payload.reset_after_seconds),
    windowSeconds
  };
}

function parseDailyRows(payload: Record<string, unknown> | null): DailyRow[] {
  const rows = Array.isArray(payload?.data) ? payload.data : [];
  return rows
    .map((item) => asRecord(item))
    .filter((item): item is Record<string, unknown> => Boolean(item))
    .map((item) => {
      const totals = asRecord(item.totals) ?? item;
      return {
        date: String(item.date ?? ""),
        users: toNumber(totals.users),
        threads: toNumber(totals.threads),
        turns: toNumber(totals.turns),
        credits: toNumber(totals.credits),
        uncachedInputTokens: toNumber(totals.uncached_text_input_tokens),
        cachedInputTokens: toNumber(totals.cached_text_input_tokens),
        outputTokens: toNumber(totals.text_output_tokens),
        totalTokens: toNumber(totals.text_total_tokens),
        clients: parseClients(item.clients),
        models: parseModels(item.models)
      };
    })
    .filter((row) => row.date)
    .sort((a, b) => a.date.localeCompare(b.date));
}

function parseClients(value: unknown): ClientRow[] {
  if (!Array.isArray(value)) return [];
  return value.map((item) => asRecord(item)).filter(Boolean).map((item) => ({
    clientId: String(item?.client_id ?? "unknown"),
    users: toNumber(item?.users),
    threads: toNumber(item?.threads),
    turns: toNumber(item?.turns),
    credits: toNumber(item?.credits),
    uncachedInputTokens: toNumber(item?.uncached_text_input_tokens),
    cachedInputTokens: toNumber(item?.cached_text_input_tokens),
    outputTokens: toNumber(item?.text_output_tokens),
    totalTokens: toNumber(item?.text_total_tokens)
  }));
}

function parseModels(value: unknown): ModelRow[] {
  if (!Array.isArray(value)) return [];
  return value.map((item) => asRecord(item)).filter(Boolean).map((item) => ({
    model: String(item?.model ?? "unknown"),
    credits: toNumber(item?.credits),
    users: toNumber(item?.users),
    threads: toNumber(item?.threads),
    turns: toNumber(item?.turns)
  }));
}

function sumDailyRows(rows: DailyRow[]): Totals {
  return rows.reduce<Totals>((sum, row) => ({
    users: sum.users + row.users,
    threads: sum.threads + row.threads,
    turns: sum.turns + row.turns,
    credits: sum.credits + row.credits,
    uncachedInputTokens: sum.uncachedInputTokens + row.uncachedInputTokens,
    cachedInputTokens: sum.cachedInputTokens + row.cachedInputTokens,
    outputTokens: sum.outputTokens + row.outputTokens,
    totalTokens: sum.totalTokens + row.totalTokens
  }), emptyTotals());
}

function emptyTotals(): Totals {
  return {
    users: 0,
    threads: 0,
    turns: 0,
    credits: 0,
    uncachedInputTokens: 0,
    cachedInputTokens: 0,
    outputTokens: 0,
    totalTokens: 0
  };
}

function aggregateClients(rows: DailyRow[]): ClientRow[] {
  const map = new Map<string, ClientRow>();
  for (const row of rows) {
    for (const client of row.clients) {
      const current = map.get(client.clientId) ?? {
        clientId: client.clientId,
        users: 0,
        threads: 0,
        turns: 0,
        credits: 0,
        uncachedInputTokens: 0,
        cachedInputTokens: 0,
        outputTokens: 0,
        totalTokens: 0
      };
      current.users += client.users;
      current.threads += client.threads;
      current.turns += client.turns;
      current.credits += client.credits;
      current.uncachedInputTokens += client.uncachedInputTokens;
      current.cachedInputTokens += client.cachedInputTokens;
      current.outputTokens += client.outputTokens;
      current.totalTokens += client.totalTokens;
      map.set(client.clientId, current);
    }
  }
  return Array.from(map.values()).sort((a, b) => b.totalTokens - a.totalTokens);
}

function aggregateModels(rows: DailyRow[]): ModelRow[] {
  const map = new Map<string, ModelRow>();
  for (const row of rows) {
    for (const model of row.models) {
      const current = map.get(model.model) ?? {
        model: model.model,
        credits: 0,
        users: 0,
        threads: 0,
        turns: 0
      };
      current.credits += model.credits;
      current.users += model.users;
      current.threads += model.threads;
      current.turns += model.turns;
      map.set(model.model, current);
    }
  }
  return Array.from(map.values()).sort((a, b) => b.turns - a.turns);
}

type WeeklyEstimate = {
  usedTokens: number;
  usedPercent: number;
  totalQuotaTokens: number;
  remainingTokens: number;
};

function estimateWeeklyRemaining(windows: QuotaWindow[], rows: DailyRow[]): WeeklyEstimate | null {
  const weekly = windows.find((window) => window.key === "secondary");
  if (!weekly?.resetAtMs || !weekly.windowSeconds || !weekly.usedPercent || weekly.usedPercent <= 0) {
    return null;
  }

  const startMs = weekly.resetAtMs - weekly.windowSeconds * 1000;
  const endMs = weekly.resetAtMs;
  const usedTokens = rows
    .filter((row) => {
      const dayMs = new Date(`${row.date}T00:00:00`).getTime();
      return Number.isFinite(dayMs) && dayMs >= startMs && dayMs < endMs;
    })
    .reduce((sum, row) => sum + row.totalTokens, 0);

  if (usedTokens <= 0) return null;

  const totalQuotaTokens = usedTokens / (weekly.usedPercent / 100);
  return {
    usedTokens,
    usedPercent: weekly.usedPercent,
    totalQuotaTokens,
    remainingTokens: Math.max(0, totalQuotaTokens - usedTokens)
  };
}

function estimateCost(totals: Totals, profile: PriceProfile): { total: number } {
  const total = (
    totals.uncachedInputTokens * profile.inputPerMillion
    + totals.cachedInputTokens * profile.cachedInputPerMillion
    + totals.outputTokens * profile.outputPerMillion
  ) / 1_000_000;
  return { total };
}

function asRecord(value: unknown): Record<string, unknown> | null {
  return value && typeof value === "object" && !Array.isArray(value)
    ? value as Record<string, unknown>
    : null;
}

function toNumber(value: unknown): number {
  const number = Number(value);
  return Number.isFinite(number) ? number : 0;
}

function toNumberOrNull(value: unknown): number | null {
  const number = Number(value);
  return Number.isFinite(number) ? number : null;
}

function epochToMs(value: number | null): number | null {
  if (!value) return null;
  return value > 0 && value < 10_000_000_000 ? value * 1000 : value;
}

function clampPercent(value: number | null | undefined): number | null {
  if (value === null || value === undefined || !Number.isFinite(value)) return null;
  return Math.max(0, Math.min(100, value));
}

function formatWindowLabel(seconds: number, fallback: string): string {
  if (seconds === 18_000) return "5 小时窗口";
  if (seconds === 604_800) return "每周窗口";
  return fallback;
}

function formatWindowSeconds(seconds: number | null): string {
  if (!seconds) return "-";
  if (seconds % 86400 === 0) return `${seconds / 86400} 天`;
  if (seconds % 3600 === 0) return `${seconds / 3600} 小时`;
  return `${seconds} 秒`;
}

function formatDurationSeconds(seconds: number | null): string {
  if (!seconds) return "-";
  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  if (days > 0) return `${days} 天 ${hours} 小时`;
  if (hours > 0) return `${hours} 小时 ${minutes} 分钟`;
  return `${minutes} 分钟`;
}

function formatDateTime(value: number | null): string {
  if (!value) return "-";
  return new Intl.DateTimeFormat("zh-CN", {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit"
  }).format(new Date(value));
}

function formatDateRange(rows: DailyRow[]): string {
  if (!rows.length) return "-";
  return `${rows[0].date} - ${rows[rows.length - 1].date}`;
}

function formatNullablePercent(value: number | null): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return "-";
  return `${value.toLocaleString("zh-CN", { maximumFractionDigits: 1 })}%`;
}

function formatCompact(value: number): string {
  return Intl.NumberFormat("zh-CN", {
    notation: "compact",
    maximumFractionDigits: 1
  }).format(value);
}

function formatNumber(value: number): string {
  return Intl.NumberFormat("zh-CN").format(Math.round(value));
}

function formatCurrency(value: number): string {
  return Intl.NumberFormat("en-US", {
    style: "currency",
    currency: "USD",
    minimumFractionDigits: value < 1 ? 4 : 2,
    maximumFractionDigits: value < 1 ? 4 : 2
  }).format(value);
}

function escapeHtml(value: string): string {
  return value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}
