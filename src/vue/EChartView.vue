<template>
  <div class="echart-shell" :class="{ 'echart-shell--framed': props.framed }" :style="shellStyle">
    <div ref="host" class="echart-host" role="img" :aria-label="chartLabel" :style="hostStyle"></div>
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { EChartsType } from "echarts/core";
import type { EChartsOption } from "echarts/types/dist/shared";
import { loadECharts } from "../charting";

const props = withDefaults(defineProps<{
  option: EChartsOption | null;
  chartLabel: string;
  group?: string | null;
  chartHeight?: number;
  framed?: boolean;
  seriesDensityRules?: readonly SeriesDensityRule[];
}>(), {
  framed: true
});

const emit = defineEmits<{
  dataZoom: [range: DataZoomRange];
  chartClick: [point: ChartClickPoint];
}>();

type DataZoomRange = {
  startValue: number;
  endValue: number;
};

type SeriesDensityRule = {
  seriesName: string;
  intervalMs: number;
  hideBelowPixels: number;
  showAbovePixels: number;
};

type ChartClickPoint = {
  name: string | null;
  seriesName: string | null;
  dataIndex: number | null;
  value: unknown;
};

type DataZoomState = {
  startValue?: unknown;
  endValue?: unknown;
  start?: unknown;
  end?: unknown;
};

type AxisState = {
  min?: unknown;
  max?: unknown;
};

const host = ref<HTMLElement | null>(null);
let chart: EChartsType | null = null;
let mountVersion = 0;
let resizeObserver: ResizeObserver | null = null;
const densityVisibility = new Map<string, boolean>();

const resolvedChartHeight = computed(() => Math.max(180, props.chartHeight ?? 320));
const hostStyle = computed(() => ({
  height: `${resolvedChartHeight.value}px`
}));
const shellStyle = computed(() => ({
  minHeight: `${resolvedChartHeight.value + (props.framed ? 20 : 0)}px`
}));

watch(
  () => props.option,
  (option) => {
    void scheduleMount(option);
  },
  { immediate: true }
);

onMounted(() => {
  resizeObserver = new ResizeObserver(() => {
    chart?.resize();
    syncSeriesDensityVisibility();
  });
  if (host.value) resizeObserver.observe(host.value);
  void scheduleMount(props.option);
});

onBeforeUnmount(() => {
  mountVersion += 1;
  resizeObserver?.disconnect();
  resizeObserver = null;
  disposeChart();
});

async function scheduleMount(option: EChartsOption | null): Promise<void> {
  mountVersion += 1;
  const version = mountVersion;
  if (!option) {
    disposeChart();
    return;
  }
  await nextTick();
  await mountChart(option, version);
}

async function mountChart(option: EChartsOption, version: number): Promise<void> {
  const element = host.value;
  if (!element) return;
  disposeChart();
  try {
    const echartsCore = await loadECharts();
    if (version !== mountVersion || !element.isConnected) return;
    chart = echartsCore.init(element, undefined, { renderer: "canvas" });
    if (props.group) {
      (chart as EChartsType & { group?: string }).group = props.group;
      echartsCore.connect(props.group);
    }
    chart.setOption(option, true);
    chart.on("datazoom", emitDataZoomRange);
    chart.on("click", emitChartClick);
    syncSeriesDensityVisibility();
    requestAnimationFrame(() => {
      if (version === mountVersion) {
        chart?.resize();
        syncSeriesDensityVisibility();
      }
    });
  } catch (error) {
    if (version === mountVersion) {
      element.textContent = "图表加载失败，请稍后重试。";
      console.error("Failed to load chart module", error);
    }
  }
}

function disposeChart(): void {
  chart?.dispose();
  chart = null;
  densityVisibility.clear();
}

function emitDataZoomRange(): void {
  const range = currentDataZoomRange();
  if (range) emit("dataZoom", range);
  syncSeriesDensityVisibility(range);
}

function syncSeriesDensityVisibility(range = currentDataZoomRange()): void {
  if (!chart || !range || !props.seriesDensityRules?.length) return;

  const visibleSpanMs = range.endValue - range.startValue;
  const chartWidth = chart.getWidth();
  if (!Number.isFinite(visibleSpanMs) || visibleSpanMs <= 0 || !Number.isFinite(chartWidth) || chartWidth <= 0) return;

  props.seriesDensityRules.forEach((rule) => {
    if (!Number.isFinite(rule.intervalMs) || rule.intervalMs <= 0) return;

    const pixelsPerInterval = chartWidth * rule.intervalMs / visibleSpanMs;
    const previousVisible = densityVisibility.get(rule.seriesName);
    const visible = previousVisible === false
      ? pixelsPerInterval >= rule.showAbovePixels
      : pixelsPerInterval >= rule.hideBelowPixels;

    if (previousVisible === visible) return;
    densityVisibility.set(rule.seriesName, visible);
    chart?.dispatchAction({
      type: visible ? "legendSelect" : "legendUnSelect",
      name: rule.seriesName
    });
  });
}

function emitChartClick(params: unknown): void {
  const point = params as {
    name?: unknown;
    seriesName?: unknown;
    dataIndex?: unknown;
    value?: unknown;
  };

  emit("chartClick", {
    name: typeof point.name === "string" ? point.name : null,
    seriesName: typeof point.seriesName === "string" ? point.seriesName : null,
    dataIndex: finiteNumber(point.dataIndex),
    value: point.value
  });
}

function currentDataZoomRange(): DataZoomRange | null {
  if (!chart) return null;
  const option = chart.getOption() as { dataZoom?: DataZoomState | DataZoomState[]; xAxis?: AxisState | AxisState[] };
  const dataZoom = normalizeArray(option.dataZoom).find((zoom) => {
    return zoom.startValue !== undefined
      || zoom.endValue !== undefined
      || zoom.start !== undefined
      || zoom.end !== undefined;
  });
  if (!dataZoom) return null;

  const startValue = finiteNumber(dataZoom.startValue);
  const endValue = finiteNumber(dataZoom.endValue);
  if (startValue !== null && endValue !== null) return orderedRange(startValue, endValue);

  const startPercent = finiteNumber(dataZoom.start);
  const endPercent = finiteNumber(dataZoom.end);
  const axis = normalizeArray(option.xAxis)[0];
  const axisMin = finiteNumber(axis?.min);
  const axisMax = finiteNumber(axis?.max);
  if (startPercent === null || endPercent === null || axisMin === null || axisMax === null) return null;

  const span = axisMax - axisMin;
  if (!Number.isFinite(span) || span <= 0) return null;
  return orderedRange(
    axisMin + span * startPercent / 100,
    axisMin + span * endPercent / 100
  );
}

function orderedRange(startValue: number, endValue: number): DataZoomRange {
  return startValue <= endValue
    ? { startValue, endValue }
    : { startValue: endValue, endValue: startValue };
}

function normalizeArray<T>(value: T | T[] | undefined): T[] {
  if (value === undefined) return [];
  return Array.isArray(value) ? value : [value];
}

function finiteNumber(value: unknown): number | null {
  const numberValue = Number(value);
  return Number.isFinite(numberValue) ? numberValue : null;
}
</script>

<style scoped>
.echart-shell {
  min-width: 0;
}

.echart-shell--framed {
  background: #fff;
  border: 1px solid var(--color-border);
  border-radius: 8px;
  box-shadow: var(--shadow-panel);
  padding: 12px;
}

.echart-host {
  height: 320px;
  width: 100%;
}
</style>
