<template>
  <div class="history-page">
    <page-toolbar eyebrow="采集概况" :summary="toolbarDescription">
      <template #actions>
        <n-space>
          <n-button secondary :loading="historyBusy" @click="refreshHistory">
            <template #icon><n-icon :component="RefreshCw" /></template>
            刷新
          </n-button>
          <n-button secondary :loading="backfillMutation.isPending.value" @click="runBackfill">
            <template #icon><n-icon :component="CalendarClock" /></template>
            回填
          </n-button>
          <n-button secondary :loading="reprojectAllMutation.isPending.value" @click="reprojectRecent">
            <template #icon><n-icon :component="Repeat2" /></template>
            批量重解析
          </n-button>
        </n-space>
      </template>
    </page-toolbar>

    <n-alert v-if="pageError" type="error" :show-icon="false" class="history-error">
      <template #header>历史读取失败</template>
      {{ pageError }}
    </n-alert>

    <section class="history-workbench">
      <n-card :bordered="false" class="surface-card sample-browser">
        <template #header>采集列表</template>
        <template #header-extra>
          <n-tag size="small" round :bordered="false">{{ formatNumber(runGroups.length) }}</n-tag>
        </template>

        <n-empty
          v-if="!runGroups.length && !samplesQuery.isFetching.value"
          description="还没有符合条件的采集。"
        />
        <div v-else class="sample-scroll">
          <button
            v-for="group in runGroups"
            :key="group.id"
            class="sample-row"
            :class="{ selected: group.id === selectedRunId }"
            type="button"
            @click="selectGroup(group)"
          >
            <div class="sample-row-main">
              <span class="endpoint-name">{{ formatFullDateTime(group.collectedAtMs) }}</span>
              <n-tag size="small" :type="runStatusType(group)">
                {{ runStatusText(group) }}
              </n-tag>
            </div>
            <div class="sample-row-time">
              <span>{{ triggerLabel(group.run?.trigger ?? null) }}</span>
              <span>{{ formatDuration(group.durationMs) }}</span>
            </div>
            <div class="endpoint-chip-row">
              <n-tag
                v-for="sample in group.samples"
                :key="sample.id"
                size="small"
                round
                :type="sample.ok ? 'success' : 'error'"
                :bordered="false"
              >
                {{ endpointLabel(sample.endpointKey) }}
              </n-tag>
            </div>
            <p>{{ groupSummary(group) }}</p>
          </button>
        </div>
      </n-card>

      <div class="detail-column">
        <n-card :bordered="false" class="surface-card run-card">
          <template #header>采集详情</template>

          <n-empty
            v-if="!selectedGroup"
            description="左侧选择一次采集后，这里会显示采集详情。"
          />
          <section v-else class="batch-section">
            <div class="section-title">
              <strong>本次采集</strong>
              <span>{{ formatFullDateTime(selectedGroup.collectedAtMs) }} · {{ triggerLabel(selectedGroup.run?.trigger ?? null) }}</span>
            </div>
            <div class="run-meta-strip">
              <span>
                <em>状态</em>
                <n-tag size="small" :type="runStatusType(selectedGroup)">
                  {{ runStatusText(selectedGroup) }}
                </n-tag>
              </span>
              <span>
                <em>请求</em>
                <strong>{{ formatNumber(selectedGroup.samples.length) }}</strong>
              </span>
              <span>
                <em>成功 / 失败</em>
                <strong>{{ formatNumber(selectedGroup.success) }} / {{ formatNumber(selectedGroup.failure) }}</strong>
              </span>
              <span>
                <em>耗时</em>
                <strong>{{ formatDuration(selectedGroup.durationMs) }}</strong>
              </span>
            </div>
            <div v-if="selectedGroup.samples.length" class="run-request-list">
              <button
                v-for="sample in selectedGroup.samples"
                :key="sample.id"
                class="run-request-row"
                :class="{ selected: sample.id === selectedSampleId }"
                type="button"
                @click="selectSample(sample)"
              >
                <div class="run-request-main">
                  <div class="run-request-title">
                    <strong>{{ endpointLabel(sample.endpointKey) }}</strong>
                    <span>{{ sample.method }}</span>
                  </div>
                  <span class="run-request-url" :title="sample.url">{{ sample.url }}</span>
                  <span>{{ sampleSummary(sample) }}</span>
                </div>
                <div class="run-request-meta">
                  <n-tag size="small" :type="sample.ok ? 'success' : 'error'">
                    {{ statusText(sample) }}
                  </n-tag>
                  <em>{{ formatDuration(sample.durationMs) }}</em>
                </div>
              </button>
            </div>
            <n-empty v-else description="这次采集没有落库的 API 请求。" />
          </section>
        </n-card>

        <n-card :bordered="false" class="surface-card request-card">
          <template #header>请求详情</template>
          <template #header-extra>
            <n-button
              size="small"
              secondary
              :disabled="!selectedSample"
              :loading="reprojectCurrentMutation.isPending.value"
              @click="reprojectCurrent"
            >
              <template #icon><n-icon :component="RefreshCcw" /></template>
              重解析
            </n-button>
          </template>

          <n-empty
            v-if="!selectedGroup"
            description="左侧选择一次采集后，这里会显示请求详情。"
          />
          <n-empty
            v-else-if="!selectedSample"
            description="从上方请求列表选择一个 API 后，这里会显示请求详情。"
          />
          <n-spin v-else :show="detailQuery.isFetching.value">
            <n-alert v-if="detailError" type="error" :show-icon="false">{{ detailError }}</n-alert>
            <div v-else class="request-detail-scroll">
              <section class="request-detail-section">
                <header class="request-compact-head">
                  <div>
                    <strong>{{ endpointLabel(selectedSample.endpointKey) }}</strong>
                    <span>{{ sampleSummary(selectedSample) }}</span>
                  </div>
                  <n-tag size="small" :type="selectedSample.ok ? 'success' : 'error'">
                    {{ statusText(selectedSample) }}
                  </n-tag>
                </header>

                <div class="request-fact-row">
                  <span>
                    <em>采集时间</em>
                    <strong>{{ formatFullDateTime(selectedSample.collectedAtMs) }}</strong>
                  </span>
                  <span>
                    <em>耗时</em>
                    <strong>{{ formatDuration(selectedSample.durationMs) }}</strong>
                  </span>
                  <span>
                    <em>响应大小</em>
                    <strong>{{ formatRawSize(selectedSample.rawJson) }}</strong>
                  </span>
                  <span>
                    <em>解析器</em>
                    <strong>{{ selectedSample.parserName }}@{{ selectedSample.parserVersion }}</strong>
                  </span>
                </div>

                <section class="content-section">
                  <div class="section-title">
                    <strong>采集摘要</strong>
                    <span>{{ sampleSummary(selectedSample) }}</span>
                  </div>
                  <dl class="summary-list">
                    <div
                      v-for="item in selectedSummaryMetrics"
                      :key="item.label"
                      class="summary-list-row"
                    >
                      <dt>{{ item.label }}</dt>
                      <dd>
                        <strong>{{ item.value }}</strong>
                        <span>{{ item.detail }}</span>
                      </dd>
                    </div>
                  </dl>
                </section>

                <n-collapse v-model:expanded-names="expandedDetailPanels">
                  <n-collapse-item name="parsed" title="解析结果">
                    <div class="parsed-stack">
                      <usage-window-table v-if="selectedUsageWindows.length" :rows="selectedUsageWindows" />
                      <daily-usage-table v-if="selectedDailyRows.length" :rows="selectedDailyRows" />
                      <reset-credit-table v-if="selectedResetCredits.length" :credits="selectedResetCredits" />
                      <n-empty
                        v-if="!selectedUsageWindows.length && !selectedDailyRows.length && !selectedResetCredits.length"
                        description="这条采集没有结构化投影。"
                      />
                    </div>
                  </n-collapse-item>

                  <n-collapse-item name="breakdown" title="构成明细">
                    <div class="parsed-stack">
                      <daily-client-table v-if="selectedClientRows.length" :rows="selectedClientRows" />
                      <daily-model-table v-if="selectedModelRows.length" :rows="selectedModelRows" />
                      <n-empty
                        v-if="!selectedClientRows.length && !selectedModelRows.length"
                        description="没有 client 或 model 维度的明细。"
                      />
                    </div>
                  </n-collapse-item>

                  <n-collapse-item name="warnings" title="解析警告">
                    <div v-if="selectedWarnings.length" class="warning-list">
                      <article v-for="warning in selectedWarnings" :key="warning.id" class="warning-card">
                        <strong>{{ warning.warningKey }}</strong>
                        <span>{{ warning.jsonPath ?? "-" }}</span>
                        <p>{{ warning.message }}</p>
                      </article>
                    </div>
                    <n-alert v-else type="success" :show-icon="false">这条采集没有解析警告。</n-alert>
                  </n-collapse-item>

                  <n-collapse-item name="raw" title="原始响应">
                    <pre class="raw-json">{{ formatRawJson(selectedSample.rawJson) }}</pre>
                  </n-collapse-item>

                  <n-collapse-item name="maintenance" title="维护信息">
                    <div class="maintenance-grid">
                      <article class="maintenance-id-cell">
                        <span>快照 ID</span>
                        <strong>{{ selectedSample.snapshotId }}</strong>
                        <em>{{ selectedSample.schemaHash ?? "no schema hash" }}</em>
                      </article>
                      <metric-cell label="同步行数" :value="formatNumber(syncStatus?.rowCount ?? 0)" :detail="formatSyncRange" />
                      <metric-cell label="采集日志" :value="formatNumber(collectionRuns.length)" :detail="latestRunText" />
                      <metric-cell label="数据库" :value="syncStatus ? '已连接' : '未加载'" :detail="syncStatus?.databasePath ?? '-'" />
                    </div>
                  </n-collapse-item>
                </n-collapse>
              </section>
            </div>
          </n-spin>
        </n-card>
      </div>
    </section>
  </div>
</template>

<script setup lang="ts">
import { computed, defineComponent, h, ref, watch, watchEffect, type VNode } from "vue";
import { useMutation, useQuery, useQueryClient } from "@tanstack/vue-query";
import {
  CalendarClock,
  RefreshCcw,
  RefreshCw,
  Repeat2
} from "lucide-vue-next";
import {
  NAlert,
  NButton,
  NCard,
  NCollapse,
  NCollapseItem,
  NEmpty,
  NIcon,
  NSpace,
  NSpin,
  NTable,
  NTag,
  useMessage
} from "naive-ui";
import * as backend from "../backend";
import {
  formatDateTime,
  formatDecimal,
  formatDurationSeconds,
  formatError,
  formatFullDateTime,
  formatNullablePercent,
  formatNumber,
  formatRawJson,
  formatRawSize,
  formatWindowSeconds
} from "../formatters";
import { useAppStore } from "../stores/app";
import PageToolbar from "../vue/layout/PageToolbar.vue";
import { arrayOf, oneOf, usePersistentUiState } from "../vue/persistentUiState";
import type {
  CollectionRunRecord,
  DailyClientRowRecord,
  DailyModelRowRecord,
  DailyUsageRowRecord,
  EndpointSampleRecord,
  ParserWarningRecord,
  SnapshotDetail,
  UsageWindowRecord
} from "../types";

type RunGroup = {
  id: string;
  run: CollectionRunRecord | null;
  snapshotId: string | null;
  collectedAtMs: number;
  durationMs: number;
  samples: EndpointSampleRecord[];
  success: number;
  failure: number;
};

type SummaryMetric = {
  label: string;
  value: string;
  detail: string;
};

type ResetCreditSummary = {
  title: string;
  status: string;
  grantedAt: string | null;
  expiresAt: string | null;
};

type JsonRecord = Record<string, unknown>;
type HistoryDetailPanel = "parsed" | "breakdown" | "warnings" | "raw" | "maintenance";

const ENDPOINT_ORDER = [
  "app_server_rate_limits",
  "wham_usage",
  "daily_workspace_usage",
  "app_server_rate_limit_reset_credits",
  "rate_limit_reset_credits"
];
const expandedDetailPanels = usePersistentUiState<HistoryDetailPanel[]>(
  "codex-usage-monitor:history:expanded-detail-panels",
  ["parsed", "raw"],
  arrayOf(oneOf<HistoryDetailPanel>(["parsed", "breakdown", "warnings", "raw", "maintenance"]))
);

const appStore = useAppStore();
const message = useMessage();
const queryClient = useQueryClient();
const selectedRunId = ref<string | null>(null);
const selectedSampleId = ref<string | null>(null);

const samplesQuery = useQuery({
  queryKey: ["history", "endpoint-samples"],
  queryFn: () => backend.listEndpointSamples(500)
});

const collectionRunsQuery = useQuery({
  queryKey: ["history", "collection-runs"],
  queryFn: () => backend.listCollectionRuns(50)
});

const syncStatusQuery = useQuery({
  queryKey: ["history", "sync-status"],
  queryFn: backend.getHistorySyncStatus
});

const samples = computed(() => samplesQuery.data.value ?? []);
const collectionRuns = computed(() => collectionRunsQuery.data.value ?? []);
const syncStatus = computed(() => syncStatusQuery.data.value ?? null);
const runGroups = computed(() => buildRunGroups(collectionRuns.value, samples.value));
const selectedGroup = computed(() =>
  runGroups.value.find((group) => group.id === selectedRunId.value) ?? null
);
const selectedSample = computed(() =>
  samples.value.find((sample) => sample.id === selectedSampleId.value) ?? null
);

const detailQuery = useQuery({
  queryKey: computed(() => ["history", "snapshot-detail", selectedSample.value?.snapshotId ?? null]),
  queryFn: () => backend.getSnapshotDetail(selectedSample.value?.snapshotId ?? ""),
  enabled: computed(() => Boolean(selectedSample.value?.snapshotId))
});

const snapshotDetail = computed(() => detailQuery.data.value ?? null);
const detailError = computed(() => detailQuery.error.value ? formatError(detailQuery.error.value) : null);
const pageError = computed(() => {
  const error = samplesQuery.error.value ?? collectionRunsQuery.error.value ?? syncStatusQuery.error.value;
  return error ? formatError(error) : null;
});
const historyBusy = computed(() =>
  samplesQuery.isFetching.value
  || collectionRunsQuery.isFetching.value
  || syncStatusQuery.isFetching.value
);

const toolbarDescription = computed(() => {
  if (historyBusy.value) return "正在读取 API sample、采集日志和同步状态";
  if (pageError.value) return pageError.value;
  return `${formatNumber(runGroups.value.length)} 次采集 · ${formatNumber(samples.value.length)} 次 API 请求 · 最近 ${formatDateTime(samples.value[0]?.collectedAtMs ?? null)}`;
});

const selectedUsageWindows = computed(() =>
  rowsForSelectedSample(snapshotDetail.value?.usageWindows ?? [])
);
const selectedDailyRows = computed(() =>
  rowsForSelectedSample(snapshotDetail.value?.dailyUsageRows ?? [])
);
const selectedClientRows = computed(() =>
  rowsForSelectedSample(snapshotDetail.value?.dailyClientRows ?? [])
);
const selectedModelRows = computed(() =>
  rowsForSelectedSample(snapshotDetail.value?.dailyModelRows ?? [])
);
const selectedWarnings = computed(() =>
  rowsForSelectedSample(snapshotDetail.value?.parserWarnings ?? [])
);
const selectedResetCredits = computed(() => parseResetCredits(selectedSample.value?.rawJson ?? null));
const selectedSummaryMetrics = computed(() => buildSummaryMetrics(
  selectedSample.value,
  snapshotDetail.value,
  selectedUsageWindows.value,
  selectedDailyRows.value,
  selectedClientRows.value,
  selectedModelRows.value,
  selectedResetCredits.value,
  selectedWarnings.value
));
const formatSyncRange = computed(() => {
  const status = syncStatus.value;
  if (!status) return "-";
  return `${status.firstUsageDate ?? "-"} - ${status.latestUsageDate ?? "-"}`;
});
const latestRunText = computed(() => {
  const run = collectionRuns.value[0];
  if (!run) return "暂无采集日志";
  return `${formatDateTime(run.startedAtMs)} · ${run.success === false ? "失败" : run.success === true ? "成功" : "运行中"}`;
});

const backfillMutation = useMutation({
  mutationFn: () => backend.runHistoryBackfill(4),
  onSuccess: async (result) => {
    message[result.success ? "success" : "warning"](
      result.success
        ? `回填完成：${result.requestedWindowCount} windows`
        : `回填部分失败：${result.error ?? "unknown error"}`
    );
    await refreshHistoryData();
  },
  onError: (error) => {
    message.error(`历史回填失败：${formatError(error)}`);
  }
});

const reprojectCurrentMutation = useMutation({
  mutationFn: () => backend.reprojectSnapshot(selectedSample.value?.snapshotId ?? ""),
  onSuccess: async (result) => {
    if (!result) {
      message.warning("当前快照不存在。");
      return;
    }
    if (result.projectionReplaced) {
      message.success(`已重解析快照 ${result.snapshotId}`);
    } else {
      message.warning(`未替换原投影：${result.replacementReason ?? "重放输入不完整"}`);
    }
    await refreshHistoryData();
  },
  onError: (error) => {
    message.error(`重解析失败：${formatError(error)}`);
  }
});

const reprojectAllMutation = useMutation({
  mutationFn: () => backend.reprojectAllSnapshots(500),
  onSuccess: async (result) => {
    const summary = `已重解析 ${result.reprojectedSnapshotCount}/${result.foundSnapshotCount} 个快照`;
    if (result.preservedSnapshotCount > 0) {
      message.warning(`${summary}，另有 ${result.preservedSnapshotCount} 个因重放输入不完整而保留原投影`);
    } else {
      message.success(summary);
    }
    await refreshHistoryData();
  },
  onError: (error) => {
    message.error(`批量重解析失败：${formatError(error)}`);
  }
});

watch(
  runGroups,
  (groups) => {
    if (!groups.length) {
      selectedRunId.value = null;
      selectedSampleId.value = null;
      return;
    }

    const currentGroup = groups.find((group) => group.id === selectedRunId.value) ?? groups[0];
    selectedRunId.value = currentGroup.id;

    const sampleStillVisible = currentGroup.samples.some((sample) =>
      sample.id === selectedSampleId.value
    );
    if (!sampleStillVisible) {
      selectedSampleId.value = preferredSample(currentGroup)?.id ?? null;
    }
  },
  { immediate: true }
);

watchEffect(() => {
  if (pageError.value || detailError.value) {
    appStore.setStatus("历史异常", "error");
    return;
  }
  if (historyBusy.value || detailQuery.isFetching.value || backfillMutation.isPending.value || reprojectCurrentMutation.isPending.value || reprojectAllMutation.isPending.value) {
    appStore.setStatus("正在读取历史", "info");
    return;
  }
  appStore.setStatus(samples.value.length ? "历史已就绪" : "无历史采集", samples.value.length ? "success" : "warning");
});

async function refreshHistoryData(): Promise<void> {
  await Promise.all([
    queryClient.invalidateQueries({ queryKey: ["history"] }),
    queryClient.invalidateQueries({ queryKey: ["dashboard"] }),
    queryClient.invalidateQueries({ queryKey: ["report"] })
  ]);
}

function refreshHistory(): void {
  void refreshHistoryData();
}

function runBackfill(): void {
  backfillMutation.mutate();
}

function reprojectCurrent(): void {
  if (!selectedSample.value) return;
  reprojectCurrentMutation.mutate();
}

function reprojectRecent(): void {
  reprojectAllMutation.mutate();
}

function selectGroup(group: RunGroup): void {
  selectedRunId.value = group.id;
  selectedSampleId.value = preferredSample(group)?.id ?? null;
}

function selectSample(sample: EndpointSampleRecord): void {
  const group = runGroups.value.find((candidate) =>
    candidate.samples.some((groupSample) => groupSample.id === sample.id)
  );
  selectedRunId.value = group?.id ?? selectedRunId.value;
  selectedSampleId.value = sample.id;
}

function preferredSample(group: RunGroup): EndpointSampleRecord | null {
  return group.samples[0] ?? null;
}

function buildRunGroups(runs: CollectionRunRecord[], rows: EndpointSampleRecord[]): RunGroup[] {
  const groups = new Map<string, EndpointSampleRecord[]>();
  for (const row of rows) {
    const group = groups.get(row.snapshotId) ?? [];
    group.push(row);
    groups.set(row.snapshotId, group);
  }

  const runGroups: RunGroup[] = [];
  const seenSnapshots = new Set<string>();

  for (const run of runs) {
    const groupRows = run.snapshotId ? groups.get(run.snapshotId) ?? [] : [];
    if (run.snapshotId) seenSnapshots.add(run.snapshotId);
    const sortedRows = [...groupRows].sort((a, b) => endpointOrder(a.endpointKey) - endpointOrder(b.endpointKey));
    runGroups.push({
      id: run.id,
      run,
      snapshotId: run.snapshotId,
      collectedAtMs: sortedRows.length ? Math.max(...sortedRows.map((sample) => sample.collectedAtMs)) : run.startedAtMs,
      durationMs: run.finishedAtMs ? Math.max(0, run.finishedAtMs - run.startedAtMs) : maxSampleDuration(sortedRows),
      samples: sortedRows,
      success: sortedRows.filter((sample) => sample.ok).length,
      failure: sortedRows.filter((sample) => !sample.ok).length
    });
  }

  for (const [snapshotId, groupRows] of groups.entries()) {
    if (seenSnapshots.has(snapshotId)) continue;
    const sortedRows = [...groupRows].sort((a, b) => endpointOrder(a.endpointKey) - endpointOrder(b.endpointKey));
    runGroups.push({
      id: `snapshot:${snapshotId}`,
      run: null,
      snapshotId,
      collectedAtMs: Math.max(...sortedRows.map((sample) => sample.collectedAtMs)),
      durationMs: maxSampleDuration(sortedRows),
      samples: sortedRows,
      success: sortedRows.filter((sample) => sample.ok).length,
      failure: sortedRows.filter((sample) => !sample.ok).length
    });
  }

  return runGroups.sort((a, b) => b.collectedAtMs - a.collectedAtMs);
}

function maxSampleDuration(rows: EndpointSampleRecord[]): number {
  return rows.length ? Math.max(...rows.map((sample) => sample.durationMs)) : 0;
}

function endpointOrder(key: string): number {
  const index = ENDPOINT_ORDER.indexOf(key);
  return index >= 0 ? index : ENDPOINT_ORDER.length;
}

function endpointLabel(key: string): string {
  switch (key) {
    case "app_server_rate_limits":
      return "App Server 额度";
    case "wham_usage":
      return "Backend 额度";
    case "daily_workspace_usage":
      return "每日用量";
    case "app_server_rate_limit_reset_credits":
      return "App Server 重置额度";
    case "rate_limit_reset_credits":
      return "Backend 重置额度";
    default:
      return key;
  }
}

function statusText(sample: EndpointSampleRecord): string {
  if (!sample.ok) return sample.statusCode === null ? "请求失败" : `HTTP ${sample.statusCode}`;
  return sample.statusCode === null ? "成功" : `HTTP ${sample.statusCode}`;
}

function runStatusText(group: RunGroup): string {
  if (group.run?.success === null) return "运行中";
  if (group.run?.success === false) return "采集失败";
  if (!group.samples.length) return group.run ? "无请求" : "无采集";
  if (group.failure > 0) return "部分失败";
  return "成功";
}

function runStatusType(group: RunGroup): "default" | "error" | "info" | "success" | "warning" {
  if (group.run?.success === null) return "info";
  if (group.run?.success === false || group.failure > 0) return "error";
  if (!group.samples.length) return "warning";
  return "success";
}

function triggerLabel(trigger: string | null): string {
  switch (trigger) {
    case "manual":
      return "手动采集";
    case "manual_start":
      return "手动启动";
    case "startup":
      return "启动采集";
    case "scheduled":
      return "定时采集";
    case "history_backfill":
      return "历史回填";
    case null:
      return "历史快照";
    default:
      return trigger;
  }
}

function formatDuration(durationMs: number): string {
  if (durationMs < 1000) return `${formatNumber(durationMs)} ms`;
  return formatDurationSeconds(Math.round(durationMs / 1000));
}

function usageWindowName(windowKey: string, windowSeconds: number | null): string {
  if (windowSeconds === 18_000) return "5小时";
  if (windowSeconds === 604_800) return "7天";
  if (windowSeconds) return formatWindowSeconds(windowSeconds);
  if (windowKey === "primary") return "主窗口";
  if (windowKey === "secondary") return "次窗口";
  return windowKey;
}

function sampleSummary(sample: EndpointSampleRecord): string {
  if (!sample.ok) return sample.error ?? "请求失败，未写入可解析响应。";
  if (!sample.rawJson) {
    return `请求成功 · 原始响应未保存 · ${sample.parserName}@${sample.parserVersion}`;
  }

  const raw = parseRawObject(sample.rawJson);
  if (sample.endpointKey === "wham_usage") {
    const primary = objectField(objectField(raw, "rate_limit"), "primary_window");
    const secondary = objectField(objectField(raw, "rate_limit"), "secondary_window");
    const windows = [
      { key: "primary", value: primary },
      { key: "secondary", value: secondary }
    ].filter((window) => Object.keys(window.value).length > 0);
    const summary = windows.map((window) => {
      const seconds = nullableNumberField(window.value, "limit_window_seconds");
      const used = nullableNumberField(window.value, "used_percent");
      return `${usageWindowName(window.key, seconds)} ${formatNullablePercent(used)}`;
    });
    const planType = stringField(raw, "plan_type");
    if (planType) summary.unshift(planType === "free" ? "Free" : planType);
    return summary.length ? summary.join(" · ") : "没有返回额度窗口";
  }

  if (sample.endpointKey === "daily_workspace_usage") {
    const rows = arrayField(raw, "data");
    const tokenTotal = rows.reduce((sum, row) => sum + numberField(objectField(row, "totals"), "text_total_tokens", 0), 0);
    const turns = rows.reduce((sum, row) => sum + numberField(objectField(row, "totals"), "turns", 0), 0);
    const dates = rows.map((row) => stringField(row, "date")).filter(Boolean);
    const range = dates.length ? `${dates[0]} - ${dates[dates.length - 1]}` : "无日期";
    return `${formatNumber(rows.length)} 天 · ${formatNumber(tokenTotal)} tokens · ${formatNumber(turns)} turns · ${range}`;
  }

  if (sample.endpointKey === "rate_limit_reset_credits" || sample.endpointKey === "app_server_rate_limit_reset_credits") {
    const available = nullableNumberField(raw, "available_count");
    const earned = nullableNumberField(raw, "total_earned_count");
    const credits = arrayField(raw, "credits");
    return `可用 ${formatOptionalCount(available)} · 累计 ${formatOptionalCount(earned)} · 明细 ${formatNumber(credits.length)} 张`;
  }

  return `${formatRawSize(sample.rawJson)} · ${sample.parserName}@${sample.parserVersion}`;
}

function groupSummary(group: RunGroup): string {
  if (!group.samples.length) return group.run?.error ?? "没有落库的 API 请求。";
  const apiNames = group.samples.map((sample) => endpointLabel(sample.endpointKey)).join("、");
  return `${apiNames} · 成功 ${formatNumber(group.success)} / 失败 ${formatNumber(group.failure)}`;
}

function rowsForSelectedSample<T extends { endpointSampleId: string }>(rows: T[]): T[] {
  const sampleId = selectedSample.value?.id;
  if (!sampleId) return [];
  return rows.filter((row) => row.endpointSampleId === sampleId);
}

function buildSummaryMetrics(
  sample: EndpointSampleRecord | null,
  detail: SnapshotDetail | null,
  usageWindows: UsageWindowRecord[],
  dailyRows: DailyUsageRowRecord[],
  clientRows: DailyClientRowRecord[],
  modelRows: DailyModelRowRecord[],
  resetCredits: ResetCreditSummary[],
  warnings: ParserWarningRecord[]
): SummaryMetric[] {
  if (!sample) return [];

  if (usageWindows.length) {
    return usageWindows.map((row) => ({
      label: `${usageWindowName(row.windowKey, row.limitWindowSeconds)}额度`,
      value: formatNullablePercent(row.usedPercent),
      detail: `${formatWindowSeconds(row.limitWindowSeconds)} · reset ${formatDateTime(row.resetAtMs)}`
    }));
  }

  if (dailyRows.length) {
    const tokenTotal = dailyRows.reduce((sum, row) => sum + row.textTotalTokens, 0);
    const turns = dailyRows.reduce((sum, row) => sum + row.turns, 0);
    const firstDate = dailyRows[0]?.usageDate ?? "-";
    const lastDate = dailyRows[dailyRows.length - 1]?.usageDate ?? "-";
    return [
      { label: "日期范围", value: `${firstDate} - ${lastDate}`, detail: `${formatNumber(dailyRows.length)} 天` },
      { label: "Token 总计", value: formatNumber(tokenTotal), detail: `${formatNumber(turns)} turns` },
      { label: "Client / Model", value: `${formatNumber(clientRows.length)} / ${formatNumber(modelRows.length)}`, detail: "解析出的明细行" }
    ];
  }

  if (resetCredits.length) {
    const raw = parseRawObject(sample.rawJson);
    const available = nullableNumberField(raw, "available_count");
    const earned = nullableNumberField(raw, "total_earned_count");
    return [
      { label: "可用重置卡", value: formatOptionalCount(available), detail: "available" },
      { label: "累计获得", value: formatOptionalCount(earned), detail: "total earned" },
      { label: "明细数量", value: formatNumber(resetCredits.length), detail: "credits" }
    ];
  }

  return [
    { label: "响应大小", value: formatRawSize(sample.rawJson), detail: `${sample.parserName}@${sample.parserVersion}` },
    { label: "解析警告", value: formatNumber(warnings.length), detail: detail ? detail.snapshot.overallStatus : "快照加载中" },
    { label: "状态", value: sample.ok ? "成功" : "失败", detail: statusText(sample) }
  ];
}

function parseResetCredits(rawJson: string | null): ResetCreditSummary[] {
  const raw = parseRawObject(rawJson);
  return arrayField(raw, "credits").map((item) => ({
    title: stringField(item, "title") || "未命名重置卡",
    status: localizeResetCreditStatus(stringField(item, "status")),
    grantedAt: stringField(item, "granted_at") || formatOptionalTimestamp(nullableNumberField(item, "granted_at_ms")),
    expiresAt: stringField(item, "expires_at") || formatOptionalTimestamp(nullableNumberField(item, "expires_at_ms"))
  }));
}

function formatOptionalTimestamp(value: number | null): string | null {
  return value === null ? null : formatDateTime(value);
}

function formatOptionalCount(value: number | null): string {
  return value === null ? "未知" : formatNumber(value);
}

function localizeResetCreditStatus(status: string): string {
  switch (status) {
    case "available":
      return "可用";
    case "granted":
      return "已发放";
    case "expires":
      return "过期";
    default:
      return status || "-";
  }
}

function parseRawObject(rawJson: string | null): JsonRecord {
  if (!rawJson) return {};
  try {
    const value = JSON.parse(rawJson);
    return isRecord(value) ? value : {};
  } catch {
    return {};
  }
}

function objectField(value: unknown, key: string): JsonRecord {
  if (key === "") return isRecord(value) ? value : {};
  if (!isRecord(value)) return {};
  const child = value[key];
  return isRecord(child) ? child : {};
}

function arrayField(value: unknown, key: string): JsonRecord[] {
  if (!isRecord(value)) return [];
  const child = value[key];
  return Array.isArray(child) ? child.filter(isRecord) : [];
}

function numberField(value: unknown, key: string, fallback = 0): number {
  if (!isRecord(value)) return fallback;
  const child = value[key];
  return typeof child === "number" && Number.isFinite(child) ? child : fallback;
}

function nullableNumberField(value: unknown, key: string): number | null {
  if (!isRecord(value)) return null;
  const child = value[key];
  return typeof child === "number" && Number.isFinite(child) ? child : null;
}

function stringField(value: unknown, key: string): string {
  if (!isRecord(value)) return "";
  const child = value[key];
  return typeof child === "string" ? child : "";
}

function isRecord(value: unknown): value is JsonRecord {
  return Boolean(value) && typeof value === "object" && !Array.isArray(value);
}

const MetricCell = defineComponent({
  props: {
    label: { type: String, required: true },
    value: { type: String, required: true },
    detail: { type: String, required: true }
  },
  setup(props) {
    return () => h("article", { class: "metric-cell" }, [
      h("span", props.label),
      h("strong", props.value),
      h("em", props.detail)
    ]);
  }
});

const UsageWindowTable = defineComponent({
  props: {
    rows: { type: Array as () => UsageWindowRecord[], required: true }
  },
  setup(props) {
    return () => tableScroll([
      h(NTable, { size: "small", singleLine: false }, () => [
        h("thead", [h("tr", ["窗口", "已用", "周期", "重置时间", "倒计时"].map((title) => h("th", title)))]),
        h("tbody", props.rows.map((row) => h("tr", [
          h("td", usageWindowName(row.windowKey, row.limitWindowSeconds)),
          h("td", formatNullablePercent(row.usedPercent)),
          h("td", formatWindowSeconds(row.limitWindowSeconds)),
          h("td", formatDateTime(row.resetAtMs)),
          h("td", formatDurationSeconds(row.resetAfterSeconds))
        ])))
      ])
    ]);
  }
});

const DailyUsageTable = defineComponent({
  props: {
    rows: { type: Array as () => DailyUsageRowRecord[], required: true }
  },
  setup(props) {
    return () => tableScroll([
      h(NTable, { size: "small", singleLine: false }, () => [
        h("thead", [h("tr", ["日期", "Tokens", "Input", "Cached", "Output", "Turns", "Threads"].map((title) => h("th", title)))]),
        h("tbody", props.rows.slice(-14).map((row) => h("tr", [
          h("td", row.usageDate),
          h("td", formatNumber(row.textTotalTokens)),
          h("td", formatNumber(row.uncachedTextInputTokens)),
          h("td", formatNumber(row.cachedTextInputTokens)),
          h("td", formatNumber(row.textOutputTokens)),
          h("td", formatNumber(row.turns)),
          h("td", formatNumber(row.threads))
        ])))
      ])
    ]);
  }
});

const DailyClientTable = defineComponent({
  props: {
    rows: { type: Array as () => DailyClientRowRecord[], required: true }
  },
  setup(props) {
    return () => h("div", { class: "mini-table-block" }, [
      h("strong", "Client 明细"),
      tableScroll([
        h(NTable, { size: "small", singleLine: false }, () => [
          h("thead", [h("tr", ["Client", "日期", "Tokens", "Turns"].map((title) => h("th", title)))]),
          h("tbody", [...props.rows].sort((a, b) => b.textTotalTokens - a.textTotalTokens).slice(0, 10).map((row) => h("tr", [
            h("td", row.clientId),
            h("td", row.usageDate),
            h("td", formatNumber(row.textTotalTokens)),
            h("td", formatNumber(row.turns))
          ])))
        ])
      ])
    ]);
  }
});

const DailyModelTable = defineComponent({
  props: {
    rows: { type: Array as () => DailyModelRowRecord[], required: true }
  },
  setup(props) {
    return () => h("div", { class: "mini-table-block" }, [
      h("strong", "Model 明细"),
      tableScroll([
        h(NTable, { size: "small", singleLine: false }, () => [
          h("thead", [h("tr", ["Model", "日期", "Turns", "Credits"].map((title) => h("th", title)))]),
          h("tbody", [...props.rows].sort((a, b) => b.turns - a.turns).slice(0, 10).map((row) => h("tr", [
            h("td", row.model),
            h("td", row.usageDate),
            h("td", formatNumber(row.turns)),
            h("td", formatDecimal(row.credits))
          ])))
        ])
      ])
    ]);
  }
});

const ResetCreditTable = defineComponent({
  props: {
    credits: { type: Array as () => ResetCreditSummary[], required: true }
  },
  setup(props) {
    return () => tableScroll([
      h(NTable, { size: "small", singleLine: false }, () => [
        h("thead", [h("tr", ["名称", "状态", "发放时间", "过期时间"].map((title) => h("th", title)))]),
        h("tbody", props.credits.map((credit) => h("tr", [
          h("td", credit.title),
          h("td", credit.status),
          h("td", credit.grantedAt ?? "-"),
          h("td", credit.expiresAt ?? "-")
        ])))
      ])
    ]);
  }
});

function tableScroll(children: VNode[]) {
  return h("div", { class: "table-scroll" }, children);
}
</script>

<style scoped>
.history-page {
  display: flex;
  flex-direction: column;
  gap: 16px;
  height: calc(100dvh - 146px);
  min-height: 0;
  overflow: hidden;
}

.history-error {
  border: 1px solid var(--color-border);
  min-width: 0;
}

.history-error {
  flex: 0 0 auto;
}

.surface-card {
  min-width: 0;
}

.history-workbench {
  display: grid;
  flex: 1 1 auto;
  gap: 16px;
  grid-template-columns: minmax(320px, 390px) minmax(0, 1fr);
  height: auto;
  max-width: 100%;
  min-height: 0;
  min-width: 0;
  overflow: hidden;
}

.history-workbench > * {
  min-width: 0;
}

.sample-browser,
.run-card,
.request-card {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
  min-width: 0;
  overflow: hidden;
}

.run-card {
  height: auto;
}

.sample-browser :deep(.n-card-content),
.run-card :deep(.n-card-content),
.request-card :deep(.n-card-content),
.request-card :deep(.n-collapse),
.request-card :deep(.n-collapse-item),
.request-card :deep(.n-collapse-item__content),
.request-card :deep(.n-collapse-item__content-inner) {
  max-width: 100%;
  min-width: 0;
}

.sample-browser :deep(.n-card-content),
.run-card :deep(.n-card-content),
.request-card :deep(.n-card-content) {
  display: flex;
  flex: 1 1 auto;
  flex-direction: column;
  min-height: 0;
  overflow: hidden;
}

.request-card :deep(.n-spin-container),
.request-card :deep(.n-spin-content) {
  display: flex;
  flex: 1 1 auto;
  flex-direction: column;
  min-height: 0;
  overflow: hidden;
}

.detail-column {
  display: grid;
  gap: 16px;
  grid-template-rows: auto minmax(0, 1fr);
  height: 100%;
  min-height: 0;
  min-width: 0;
  overflow: hidden;
}

.maintenance-grid {
  display: grid;
  gap: 10px;
}

.metric-cell,
.maintenance-id-cell {
  background: #f7f9fc;
  border: 1px solid rgba(152, 162, 179, 0.28);
  border-radius: 8px;
  display: grid;
  gap: 5px;
  min-width: 0;
  padding: 10px;
}

.metric-cell span,
.metric-cell em,
.maintenance-id-cell span,
.maintenance-id-cell em,
.sample-row-time,
.sample-row p,
.run-request-main span,
.run-request-meta em,
.run-meta-strip em,
.request-compact-head span,
.request-fact-row em,
.summary-list-row dt,
.summary-list-row span,
.section-title span,
.warning-card span {
  color: #667085;
  font-size: 0.78rem;
  font-style: normal;
}

.metric-cell strong,
.maintenance-id-cell strong,
.endpoint-name,
.run-meta-strip strong,
.request-compact-head strong,
.request-fact-row strong,
.summary-list-row strong,
.section-title strong,
.warning-card strong,
.mini-table-block > strong {
  color: #1f2937;
}

.sample-scroll {
  flex: 1 1 auto;
  height: auto;
  max-height: none;
  min-height: 0;
  overflow-y: auto;
  padding-right: 4px;
  scrollbar-gutter: stable;
}

.sample-row {
  background: #ffffff;
  border: 1px solid rgba(152, 162, 179, 0.28);
  border-radius: 8px;
  cursor: pointer;
  display: grid;
  gap: 7px;
  margin-bottom: 10px;
  padding: 12px;
  text-align: left;
  transition: border-color 0.16s ease, box-shadow 0.16s ease, background 0.16s ease;
  width: 100%;
}

.sample-row:hover {
  border-color: rgba(37, 99, 235, 0.45);
  box-shadow: 0 8px 18px rgba(15, 23, 42, 0.07);
}

.sample-row.selected {
  background: #f3f7ff;
  border-color: rgba(37, 99, 235, 0.72);
}

.sample-row-main,
.sample-row-time,
.section-title {
  align-items: center;
  display: flex;
  gap: 10px;
  justify-content: space-between;
}

.sample-row p,
.warning-card p {
  margin: 0;
}

.endpoint-name,
.metric-cell strong,
.run-request-main > span,
.run-request-meta em,
.metric-cell em,
.run-request-row {
  overflow: hidden;
  text-overflow: ellipsis;
}

.maintenance-id-cell strong {
  overflow: visible;
  overflow-wrap: anywhere;
  text-overflow: clip;
}

.request-detail-scroll {
  flex: 1 1 auto;
  height: auto;
  min-height: 0;
  overflow-y: auto;
  padding-right: 4px;
  scrollbar-gutter: stable;
}

.batch-section {
  display: grid;
  gap: 10px;
  max-width: 100%;
  min-width: 0;
}

.request-detail-section {
  display: grid;
  gap: 12px;
  max-width: 100%;
  min-width: 0;
}

.endpoint-chip-row {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.run-meta-strip {
  align-items: center;
  background: #f7f9fc;
  border: 1px solid rgba(152, 162, 179, 0.28);
  border-radius: 8px;
  display: flex;
  flex-wrap: wrap;
  gap: 8px 16px;
  min-width: 0;
  padding: 8px 10px;
}

.run-meta-strip span {
  align-items: center;
  display: inline-flex;
  gap: 6px;
  min-width: 0;
}

.run-meta-strip em {
  font-style: normal;
}

.run-request-list {
  border: 1px solid rgba(152, 162, 179, 0.28);
  border-radius: 8px;
  display: grid;
  max-width: 100%;
  min-width: 0;
  overflow: hidden;
}

.run-request-row {
  background: #ffffff;
  border: 0;
  border-bottom: 1px solid rgba(152, 162, 179, 0.22);
  cursor: pointer;
  display: flex;
  gap: 12px;
  justify-content: space-between;
  min-width: 0;
  padding: 10px 12px;
  text-align: left;
  transition: border-color 0.16s ease, box-shadow 0.16s ease, background 0.16s ease;
  width: 100%;
}

.run-request-row:last-child {
  border-bottom: 0;
}

.run-request-row:hover {
  background: #f8fbff;
}

.run-request-row.selected {
  background: #f3f7ff;
  box-shadow: inset 3px 0 0 #2563eb;
}

.run-request-main {
  display: grid;
  gap: 4px;
  min-width: 0;
}

.run-request-title {
  align-items: center;
  display: flex;
  gap: 8px;
  min-width: 0;
}

.run-request-title strong {
  color: #1f2937;
  font-weight: 700;
}

.run-request-title span {
  background: #eef2f7;
  border-radius: 999px;
  color: #475467;
  flex: 0 0 auto;
  font-size: 0.72rem;
  font-weight: 700;
  line-height: 1;
  padding: 4px 6px;
}

.run-request-main > span,
.run-request-meta em {
  color: #667085;
  font-size: 0.78rem;
  font-style: normal;
  white-space: nowrap;
}

.run-request-url {
  direction: rtl;
  max-width: 100%;
  overflow: hidden;
  text-align: left;
  text-overflow: ellipsis;
}

.run-request-meta {
  align-items: flex-end;
  display: grid;
  flex: 0 0 auto;
  gap: 5px;
  justify-items: end;
}

.maintenance-grid {
  grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
}

.content-section {
  display: grid;
  gap: 8px;
  max-width: 100%;
  min-width: 0;
}

.request-compact-head {
  align-items: flex-start;
  border-bottom: 1px solid rgba(152, 162, 179, 0.22);
  display: flex;
  gap: 12px;
  justify-content: space-between;
  min-width: 0;
  padding-bottom: 8px;
}

.request-compact-head div {
  display: grid;
  gap: 3px;
  min-width: 0;
}

.request-compact-head span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.request-fact-row {
  align-items: center;
  background: #f7f9fc;
  border: 1px solid rgba(152, 162, 179, 0.26);
  border-radius: 8px;
  display: flex;
  flex-wrap: wrap;
  gap: 8px 16px;
  min-width: 0;
  padding: 8px 10px;
}

.request-fact-row span {
  align-items: baseline;
  display: inline-flex;
  gap: 6px;
  min-width: 0;
}

.request-fact-row em {
  flex: 0 0 auto;
  font-style: normal;
}

.request-fact-row strong {
  min-width: 0;
}

.summary-list {
  border: 1px solid rgba(152, 162, 179, 0.26);
  border-radius: 8px;
  margin: 0;
  overflow: hidden;
}

.summary-list-row {
  align-items: center;
  display: grid;
  gap: 12px;
  grid-template-columns: minmax(110px, 0.34fr) minmax(0, 1fr);
  min-width: 0;
  padding: 8px 10px;
}

.summary-list-row + .summary-list-row {
  border-top: 1px solid rgba(152, 162, 179, 0.18);
}

.summary-list-row:nth-child(even) {
  background: #f8fafc;
}

.summary-list-row dt,
.summary-list-row dd {
  margin: 0;
  min-width: 0;
}

.summary-list-row dd {
  align-items: baseline;
  display: flex;
  gap: 8px;
}

.summary-list-row strong,
.summary-list-row span {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}

.summary-list-row span {
  white-space: nowrap;
}

.parsed-stack,
.warning-list {
  display: grid;
  gap: 12px;
  max-width: 100%;
  min-width: 0;
}

.mini-table-block {
  display: grid;
  gap: 8px;
  min-width: 0;
}

.table-scroll {
  max-width: 100%;
  min-width: 0;
  overflow-x: auto;
  width: 100%;
}

.table-scroll :deep(.n-table) {
  min-width: max-content;
}

.table-scroll :deep(th),
.table-scroll :deep(td) {
  white-space: nowrap;
}

.warning-card {
  border: 1px solid rgba(218, 30, 40, 0.24);
  border-left: 4px solid #da1e28;
  border-radius: 8px;
  display: grid;
  gap: 6px;
  padding: 12px;
}

.raw-json {
  background: #111827;
  border-radius: 8px;
  color: #eef2ff;
  margin: 0;
  max-height: 520px;
  overflow: auto;
  padding: 12px;
  white-space: pre-wrap;
  word-break: break-word;
}

@media (max-width: 1100px) {
  .history-page {
    height: auto;
    overflow: visible;
  }

  .history-workbench {
    grid-template-columns: 1fr;
    height: auto;
    overflow: visible;
  }

  .sample-browser,
  .run-card,
  .request-card {
    height: auto;
    min-height: auto;
  }

  .detail-column {
    height: auto;
    overflow: visible;
  }

  .sample-scroll {
    max-height: 420px;
  }

  .request-detail-scroll {
    max-height: none;
    overflow: visible;
    padding-right: 0;
  }
}

@media (max-width: 760px) {
  .section-title {
    align-items: flex-start;
    flex-direction: column;
  }

  .maintenance-grid {
    grid-template-columns: 1fr;
  }

  .summary-list-row {
    align-items: flex-start;
    grid-template-columns: 1fr;
  }

  .request-compact-head,
  .summary-list-row dd {
    align-items: flex-start;
    flex-direction: column;
  }

  .request-fact-row span {
    align-items: flex-start;
    flex-direction: column;
  }

  .request-compact-head span,
  .summary-list-row span {
    white-space: normal;
  }
}
</style>
