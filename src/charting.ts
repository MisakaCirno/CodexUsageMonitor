type EChartsCoreModule = typeof import("echarts/core");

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
        charts.PieChart,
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
