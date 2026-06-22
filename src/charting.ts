import type { EChartsType } from "echarts/core";
import type { EChartsOption } from "echarts/types/dist/shared";

type EChartsCoreModule = typeof import("echarts/core");

const chartInstances = new Map<string, EChartsType>();
const chartMountVersions = new Map<string, number>();
let echartsCorePromise: Promise<EChartsCoreModule> | null = null;

export async function loadECharts(): Promise<EChartsCoreModule> {
  if (!echartsCorePromise) {
    echartsCorePromise = Promise.all([
      import("echarts/core"),
      import("echarts/charts"),
      import("echarts/components"),
      import("echarts/renderers")
    ]).then(([echartsCore, charts, components, renderers]) => {
      echartsCore.use([
        components.AriaComponent,
        charts.BarChart,
        renderers.CanvasRenderer,
        components.DataZoomComponent,
        components.GridComponent,
        components.LegendComponent,
        charts.LineChart,
        components.MarkLineComponent,
        charts.ScatterChart,
        components.TooltipComponent
      ]);
      return echartsCore;
    }).catch((error: unknown) => {
      echartsCorePromise = null;
      throw error;
    });
  }

  return echartsCorePromise;
}

export function chartHost(chartId: string, ariaLabel: string, className = ""): string {
  return `
    <div class="echart-shell">
      <div
        id="${escapeHtml(chartId)}"
        class="echart-host ${escapeHtml(className)}"
        role="img"
        aria-label="${escapeHtml(ariaLabel)}"
      ></div>
    </div>
  `;
}

export function chartHostElement(container: HTMLElement, chartId: string): HTMLElement | null {
  return container.querySelector<HTMLElement>(`#${cssEscape(chartId)}`);
}

export function clearChart(chartId: string, container: HTMLElement, content = ""): void {
  disposeChart(chartId);
  container.innerHTML = content;
}

export function mountChart(chartId: string, host: HTMLElement, option: EChartsOption): void {
  const mountVersion = nextChartMountVersion(chartId);
  disposeChartInstance(chartId);

  void loadECharts()
    .then((echartsCore) => {
      if (!isCurrentChartMount(chartId, mountVersion, host)) return;

      const chart = echartsCore.init(host, undefined, { renderer: "canvas" });
      chart.setOption(option, true);

      if (!isCurrentChartMount(chartId, mountVersion, host)) {
        chart.dispose();
        return;
      }

      chartInstances.set(chartId, chart);

      requestAnimationFrame(() => {
        if (chartInstances.get(chartId) === chart && chartMountVersions.get(chartId) === mountVersion) {
          chart.resize();
        }
      });
    })
    .catch((error: unknown) => {
      if (!isCurrentChartMount(chartId, mountVersion, host)) return;

      host.textContent = "图表加载失败，请稍后重试。";
      console.error("Failed to load chart module", error);
    });
}

export function disposeChart(chartId: string): void {
  nextChartMountVersion(chartId);
  disposeChartInstance(chartId);
}

export function resizeCharts(): void {
  chartInstances.forEach((chart) => {
    chart.resize();
  });
}

function nextChartMountVersion(chartId: string): number {
  const nextVersion = (chartMountVersions.get(chartId) ?? 0) + 1;
  chartMountVersions.set(chartId, nextVersion);
  return nextVersion;
}

function isCurrentChartMount(chartId: string, mountVersion: number, host: HTMLElement): boolean {
  return chartMountVersions.get(chartId) === mountVersion && host.isConnected;
}

function disposeChartInstance(chartId: string): void {
  const chart = chartInstances.get(chartId);
  if (!chart) return;

  chart.dispose();
  chartInstances.delete(chartId);
}

function cssEscape(value: string): string {
  if (typeof CSS !== "undefined" && CSS.escape) {
    return CSS.escape(value);
  }

  return value.replace(/[^a-zA-Z0-9_-]/g, "\\$&");
}

function escapeHtml(value: string): string {
  return value.replace(/[&<>"']/g, (char) => {
    switch (char) {
      case "&":
        return "&amp;";
      case "<":
        return "&lt;";
      case ">":
        return "&gt;";
      case "\"":
        return "&quot;";
      case "'":
        return "&#39;";
      default:
        return char;
    }
  });
}
