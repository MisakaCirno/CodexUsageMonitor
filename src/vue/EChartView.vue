<template>
  <div class="echart-shell">
    <div ref="host" class="echart-host" role="img" :aria-label="chartLabel"></div>
  </div>
</template>

<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { EChartsType } from "echarts/core";
import type { EChartsOption } from "echarts/types/dist/shared";
import { loadECharts } from "../charting";

const props = defineProps<{
  option: EChartsOption | null;
  chartLabel: string;
}>();

const host = ref<HTMLElement | null>(null);
let chart: EChartsType | null = null;
let mountVersion = 0;
let resizeObserver: ResizeObserver | null = null;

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
    chart.setOption(option, true);
    requestAnimationFrame(() => {
      if (version === mountVersion) chart?.resize();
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
}
</script>

<style scoped>
.echart-shell {
  background: #fff;
  border: 1px solid rgba(152, 162, 179, 0.28);
  border-radius: 8px;
  min-height: 340px;
  padding: 12px;
}

.echart-host {
  height: 320px;
  width: 100%;
}
</style>
