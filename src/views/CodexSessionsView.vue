<template>
  <div class="codex-sessions-page">
    <page-toolbar eyebrow="本地数据源" :summary="workspaceTab === 'statistics' ? 'JSONL 用量 · 模型费用 · 子代理统计' : toolbarDescription">
      <template #actions>
        <n-space v-if="workspaceTab === 'sessions'">
          <n-button
            secondary
            :loading="threadsQuery.isFetching.value || detailQuery.isFetching.value || enrichmentLoading || settingsQuery.isFetching.value"
            @click="refreshAll"
          >
            <template #icon><n-icon :component="RefreshCw" /></template>
            刷新
          </n-button>
        </n-space>
      </template>
      <div v-if="loadProgressVisible && workspaceTab === 'sessions'" class="load-progress">
        <div class="load-progress-copy">
          <span>{{ loadProgressText }}</span>
          <strong v-if="!loadProgressIndeterminate">{{ loadProgressPercent }}%</strong>
        </div>
        <div class="load-progress-track" :class="{ indeterminate: loadProgressIndeterminate }">
          <span :style="loadProgressBarStyle" />
        </div>
      </div>
    </page-toolbar>

    <n-tabs v-model:value="workspaceTab" type="segment">
      <n-tab-pane name="statistics" tab="Token 与开销统计" display-directive="show">
        <codex-statistics-panel />
      </n-tab-pane>
      <n-tab-pane name="sessions" tab="本地对话" display-directive="show">
    <n-alert v-if="pageError" type="error" :show-icon="false" class="codex-error">
      <template #header>本地对话读取失败</template>
      {{ pageError }}
    </n-alert>
    <n-alert v-if="enrichmentError" type="warning" :show-icon="false" class="codex-error">
      <template #header>对话缓存读取不完整</template>
      {{ enrichmentError }}
    </n-alert>

    <section class="codex-workbench">
      <n-card :bordered="false" class="surface-card thread-browser">
        <template #header>对话列表</template>
        <template #header-extra>
          <n-tag size="small" round :bordered="false">
            {{ formatNumber(filteredThreads.length) }}
          </n-tag>
        </template>

        <div class="thread-filters">
          <n-input v-model:value="searchText" clearable placeholder="搜索标题、目录或预览">
            <template #prefix>
              <n-icon :component="Search" />
            </template>
          </n-input>
          <n-select
            v-model:value="threadScope"
            :options="threadScopeOptions"
            class="scope-select"
            size="small"
          />
          <n-select
            v-model:value="sortMode"
            :options="sortOptions"
            class="sort-select"
            size="small"
          />
          <label class="archive-toggle">
            <n-switch v-model:value="includeArchived" size="small" />
            <span>归档</span>
          </label>
        </div>

        <div v-if="threadsResult" class="thread-stats">
          <span>
            <em>主对话</em>
            <strong>{{ formatNumber(threadsResult.mainThreads) }}</strong>
          </span>
          <span>
            <em>SubAgent</em>
            <strong>{{ formatNumber(threadsResult.subagentThreads) }}</strong>
          </span>
          <span>
            <em>归档</em>
            <strong>{{ formatNumber(threadsResult.archivedThreads) }}</strong>
          </span>
          <span>
            <em>状态库</em>
            <strong :title="threadsResult.stateDatabasePath">{{ shortPath(threadsResult.stateDatabasePath) }}</strong>
          </span>
        </div>

        <n-empty
          v-if="!filteredThreads.length && !threadsQuery.isFetching.value"
          description="没有匹配的本地 Codex 对话。"
        />
        <div v-else class="thread-scroll">
          <button
            v-for="thread in displayedThreads"
            :key="thread.id"
            type="button"
            class="thread-row"
            :class="{ selected: thread.id === selectedThreadId }"
            @click="selectThread(thread.id)"
          >
            <div class="thread-row-title">
              <strong>{{ thread.title || "未命名对话" }}</strong>
              <span class="thread-row-tags">
                <n-tag v-if="thread.threadKind === 'subagent'" size="small" round :bordered="false">SubAgent</n-tag>
                <n-tag v-else-if="thread.threadKind === 'other'" size="small" round :bordered="false">其它</n-tag>
                <n-tag v-if="thread.archived" size="small" round :bordered="false">归档</n-tag>
              </span>
            </div>
            <div class="thread-row-meta">
              <span>{{ formatFullDateTime(thread.recencyAtMs ?? thread.updatedAtMs) }}</span>
              <span>{{ formatNumber(thread.tokensUsed) }} tokens</span>
              <span>{{ threadCostLabel(thread) }}</span>
            </div>
            <p>{{ threadPreviewText(thread) }}</p>
            <div class="thread-row-footer">
              <span :title="thread.cwd">{{ shortPath(thread.cwd) }}</span>
              <span>{{ modelLabel(thread) }}</span>
            </div>
          </button>
          <div v-if="displayedThreads.length < filteredThreads.length" class="thread-load-row">
            正在渲染列表 {{ formatNumber(displayedThreads.length) }} / {{ formatNumber(filteredThreads.length) }}
          </div>
        </div>
      </n-card>

      <n-card :bordered="false" class="surface-card detail-card">
        <template #header>对话详情</template>

        <n-empty
          v-if="!selectedThreadId && !threadsQuery.isFetching.value"
          description="从左侧选择一个本地 Codex 对话。"
        />
        <n-spin v-else :show="detailQuery.isFetching.value">
          <n-alert v-if="detailError" type="error" :show-icon="false">{{ detailError }}</n-alert>
          <div v-else-if="selectedThread" ref="detailScrollRef" class="detail-scroll">
            <section class="detail-heading">
              <div>
                <strong>{{ detailThread.title || selectedThread.title || "未命名对话" }}</strong>
                <p>{{ detailThread.id }}</p>
                <code :title="detailThread.rolloutPath">{{ detailThread.rolloutPath }}</code>
              </div>
            </section>

            <n-tabs v-model:value="activeDetailTab" type="segment" class="detail-tabs">
              <n-tab-pane name="summary" tab="摘要">
                <div class="summary-pane">
                  <section class="metric-grid">
                    <article class="metric-cell">
                      <span>Codex 记录 token</span>
                      <strong>{{ formatNumber(detailThread.tokensUsed) }}</strong>
                      <em>threads.tokens_used</em>
                    </article>
                    <article class="metric-cell">
                      <span>rollout 汇总 token</span>
                      <strong>{{ aggregatedTokenTotal }}</strong>
                      <em>{{ tokenSourceText }}</em>
                    </article>
                    <article class="metric-cell">
                      <span>模型</span>
                      <strong>{{ modelLabel(detailThread) }}</strong>
                      <em>{{ modelSummaryText }}</em>
                    </article>
                    <article class="metric-cell">
                      <span>消息 / 调用</span>
                      <strong>{{ formatNumber(summaryMessageCount) }} / {{ formatNumber(summaryCallCount) }}</strong>
                      <em>{{ omittedText }}</em>
                    </article>
                    <article class="metric-cell">
                      <span>统一单价参考</span>
                      <strong>{{ detailCostLabel }}</strong>
                      <em>{{ activePriceLabel }}</em>
                    </article>
                  </section>

                  <section v-if="aggregatedTokenUsage" class="content-section">
                    <div class="section-title">
                      <strong>Token 细分</strong>
                      <span>按 token_count 增量汇总；Reasoning 已包含在 Output 中</span>
                    </div>
                    <div class="token-breakdown">
                      <span>
                        <em>Input</em>
                        <strong>{{ formatNumber(aggregatedTokenUsage.inputTokens) }}</strong>
                      </span>
                      <span>
                        <em>缓存读取</em>
                        <strong>{{ formatNumber(aggregatedTokenUsage.cachedInputTokens) }}</strong>
                      </span>
                      <span>
                        <em>缓存写入</em>
                        <strong>{{ formatNumber(aggregatedTokenUsage.cacheWriteInputTokens) }}</strong>
                      </span>
                      <span>
                        <em>Output</em>
                        <strong>{{ formatNumber(aggregatedTokenUsage.outputTokens) }}</strong>
                      </span>
                      <span>
                        <em>Reasoning</em>
                        <strong>{{ formatNumber(aggregatedTokenUsage.reasoningOutputTokens) }}</strong>
                      </span>
                      <span>
                        <em>缓存命中率</em>
                        <strong>{{ cacheHitRate }}</strong>
                      </span>
                    </div>
                  </section>

                  <section v-if="detailCostBreakdown" class="content-section">
                    <div class="section-title">
                      <strong>费用细分</strong>
                      <span>{{ activePriceLabel }}</span>
                    </div>
                    <div class="cost-breakdown">
                      <div class="cost-total-row">
                        <span>统一单价参考（按模型费用见统计页）</span>
                        <strong>{{ formatCurrency(detailCostBreakdown.total) }}</strong>
                      </div>
                      <div class="cost-segment-bar" aria-hidden="true">
                        <span
                          v-for="segment in detailCostSegments"
                          :key="segment.key"
                          :style="costSegmentStyle(segment)"
                        />
                      </div>
                      <div class="cost-component-grid">
                        <span v-for="segment in detailCostSegments" :key="segment.key">
                          <em>
                            <i :style="{ background: segment.color }" />
                            {{ segment.label }}
                          </em>
                          <strong>{{ formatCurrency(segment.value) }}</strong>
                        </span>
                      </div>
                    </div>
                  </section>

                  <section v-if="detailModelSummaries.length" class="content-section">
                    <div class="section-title">
                      <strong>模型消耗</strong>
                      <span>{{ formatNumber(detailModelSummaries.length) }} 种模型上下文</span>
                    </div>
                    <div class="model-summary-list">
                      <article
                        v-for="summary in detailModelSummaries"
                        :key="modelSummaryKey(summary)"
                        class="model-summary-row"
                      >
                        <div>
                          <strong>{{ summary.model }}</strong>
                          <span>{{ modelEffortLabel(summary.reasoningEffort) }}</span>
                        </div>
                        <span>{{ formatNumber(summary.eventCount) }} 次 token_count</span>
                        <strong>{{ formatNumber(summary.tokenUsage.totalTokens) }} tokens</strong>
                        <em v-if="summary.isFallbackModel">回退推断</em>
                      </article>
                    </div>
                  </section>

                  <section class="content-section">
                    <div class="section-title">
                      <strong>工具 / API 调用</strong>
                      <span>{{ formatNumber(detailCallSummaries.length) }} 种 · {{ formatNumber(summaryCallCount) }} 次</span>
                    </div>
                    <div v-if="detailCallSummaries.length" class="call-overview">
                      <span>
                        <em>调用种类</em>
                        <strong>{{ formatNumber(detailCallSummaries.length) }}</strong>
                      </span>
                      <span>
                        <em>调用总数</em>
                        <strong>{{ formatNumber(summaryCallCount) }}</strong>
                      </span>
                      <span v-if="topCallSummary">
                        <em>最高频</em>
                        <strong>{{ callLabel(topCallSummary) }}</strong>
                      </span>
                    </div>
                    <n-empty v-else description="这条对话没有记录到工具/API 调用。" />
                  </section>

                  <n-alert v-if="detail?.parseWarningCount" type="warning" :show-icon="false">
                    <template #header>解析提示</template>
                    读取 rollout 时有 {{ formatNumber(detail.parseWarningCount) }} 条记录未能解析。
                    <p v-for="warning in detail.parseWarnings" :key="warning">{{ warning }}</p>
                  </n-alert>
                </div>
              </n-tab-pane>

              <n-tab-pane name="conversation" tab="对话内容">
                <section class="conversation-pane">
                  <div class="conversation-toolbar">
                    <div class="section-title">
                      <strong>对话内容</strong>
                      <span>{{ conversationStatusText }}</span>
                    </div>
                    <n-select
                      v-if="conversationThreadOptions.length > 1"
                      v-model:value="conversationThreadId"
                      :options="conversationThreadOptions"
                      class="conversation-thread-select"
                      size="small"
                    />
                  </div>
                  <n-alert v-if="conversationError" type="error" :show-icon="false">{{ conversationError }}</n-alert>
                  <n-spin :show="conversationLoading && !conversationItems.length">
                    <div v-if="conversationItems.length" class="timeline-list">
                      <template
                        v-for="(item, index) in conversationItems"
                        :key="timelineItemKey(item, index)"
                      >
                        <article
                          v-if="item.message"
                          class="message-card"
                          :class="item.message.role"
                        >
                          <header>
                            <span>
                              <n-icon :component="roleIcon(item.message.role)" />
                              <strong>{{ roleLabel(item.message.role) }}</strong>
                            </span>
                            <em>{{ item.message.phase ?? formatFullDateTime(item.message.timestampMs) }}</em>
                          </header>
                          <pre>{{ item.message.text }}</pre>
                          <footer>
                            <span>{{ formatNumber(item.message.charCount) }} chars</span>
                            <span v-if="item.message.truncated">已截断</span>
                          </footer>
                        </article>
                        <article
                          v-else-if="item.call"
                          class="tool-call-bubble"
                        >
                          <header>
                            <span>
                              <n-icon :component="Wrench" />
                              <strong>{{ callLabel(item.call) }}</strong>
                            </span>
                            <em>{{ item.call.kind }} · {{ formatFullDateTime(item.call.timestampMs) }}</em>
                          </header>
                          <code v-if="item.call.callId">{{ item.call.callId }}</code>
                          <pre>{{ item.call.argumentsPreview }}</pre>
                        </article>
                      </template>
                    </div>
                    <n-empty v-else-if="!conversationLoading" description="这条对话没有可显示的消息或调用。" />
                  </n-spin>

                  <n-alert v-if="conversationParseWarningCount" type="warning" :show-icon="false">
                    <template #header>解析提示</template>
                    读取对话内容时有 {{ formatNumber(conversationParseWarningCount) }} 条记录未能解析。
                    <p v-for="warning in conversationParseWarnings" :key="warning">{{ warning }}</p>
                  </n-alert>

                  <div v-if="conversationItems.length || conversationHasMore" class="conversation-actions">
                    <n-button
                      secondary
                      block
                      :disabled="!conversationHasMore"
                      :loading="conversationLoading"
                      @click="loadMoreConversationMessages"
                    >
                      {{ conversationHasMore ? "加载更多消息" : "已加载全部消息" }}
                    </n-button>
                  </div>
                  <div
                    v-if="conversationHasMore"
                    ref="conversationLoadSentinel"
                    class="conversation-load-sentinel"
                    aria-hidden="true"
                  />
                </section>
              </n-tab-pane>
            </n-tabs>
          </div>
        </n-spin>
      </n-card>
    </section>
      </n-tab-pane>
    </n-tabs>
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch, watchEffect } from "vue";
import { useQuery, useQueryClient } from "@tanstack/vue-query";
import {
  Bot,
  RefreshCw,
  Search,
  User,
  Wrench
} from "lucide-vue-next";
import {
  NAlert,
  NButton,
  NCard,
  NEmpty,
  NIcon,
  NInput,
  NSelect,
  NSpace,
  NSpin,
  NSwitch,
  NTabPane,
  NTabs,
  NTag
} from "naive-ui";
import * as backend from "../backend";
import {
  formatError,
  formatCurrency,
  formatFullDateTime,
  formatNumber,
  formatNullablePercent
} from "../formatters";
import { useAppStore } from "../stores/app";
import PageToolbar from "../vue/layout/PageToolbar.vue";
import CodexStatisticsPanel from "../vue/CodexStatisticsPanel.vue";
import { oneOf, usePersistentUiState } from "../vue/persistentUiState";
import type {
  CodexConversationTimelineItem,
  CodexModelUsageSummary,
  CodexThreadDetail,
  CodexThreadListResult,
  CodexThreadTimelinePage,
  CodexThreadSummary,
  CodexTokenUsage,
  PriceProfileSetting,
  SettingsState
} from "../types";

const THREAD_LIMIT = 1_000;
const THREAD_ENRICH_BATCH_SIZE = 80;
const THREAD_RENDER_BATCH_SIZE = 80;
const THREAD_RENDER_DELAY_MS = 24;
const DETAIL_MESSAGE_LIMIT = 1;
const DETAIL_CALL_LIMIT = 220;
const CONVERSATION_PAGE_LIMIT = 80;

type ConversationSortMode = "recent" | "tokens" | "cost";
type ConversationThreadScope = "main" | "all" | "subagent";

type CostBreakdown = {
  input: number;
  cachedInput: number;
  output: number;
  total: number;
};

type CostSegment = {
  key: keyof Omit<CostBreakdown, "total">;
  label: string;
  value: number;
  percent: number;
  color: string;
};

const queryClient = useQueryClient();
const workspaceTab = ref("statistics");
const appStore = useAppStore();
const searchText = ref("");
const includeArchived = ref(false);
const sortMode = usePersistentUiState<ConversationSortMode>(
  "codex-usage-monitor:codex-sessions:sort-mode",
  "recent",
  oneOf<ConversationSortMode>(["recent", "tokens", "cost"])
);
const threadScope = usePersistentUiState<ConversationThreadScope>(
  "codex-usage-monitor:codex-sessions:thread-scope",
  "main",
  oneOf<ConversationThreadScope>(["main", "all", "subagent"])
);
const selectedThreadId = ref<string | null>(null);
const conversationThreadId = ref<string | null>(null);
const detailScrollRef = ref<HTMLElement | null>(null);
const conversationLoadSentinel = ref<HTMLElement | null>(null);
const activeDetailTab = ref<"summary" | "conversation">("summary");
const conversationItems = ref<CodexConversationTimelineItem[]>([]);
const conversationNextOffset = ref(0);
const conversationHasMore = ref(false);
const conversationLoading = ref(false);
const conversationError = ref<string | null>(null);
const conversationLoadedThreadId = ref<string | null>(null);
const conversationParseWarningCount = ref(0);
const conversationParseWarnings = ref<string[]>([]);
const enrichedThreadsById = ref<Map<string, CodexThreadSummary>>(new Map());
const enrichmentLoading = ref(false);
const enrichmentTotal = ref(0);
const enrichmentCompleted = ref(0);
const enrichmentError = ref<string | null>(null);
const renderedThreadLimit = ref(THREAD_RENDER_BATCH_SIZE);
let conversationAutoLoadObserver: IntersectionObserver | null = null;
let threadEnrichmentRunId = 0;
let threadRenderTimer: ReturnType<typeof window.setTimeout> | null = null;

const sortOptions: Array<{ label: string; value: ConversationSortMode }> = [
  { label: "按活跃时间", value: "recent" },
  { label: "按记录 token", value: "tokens" },
  { label: "按缓存费用", value: "cost" }
];

const threadScopeOptions: Array<{ label: string; value: ConversationThreadScope }> = [
  { label: "主对话", value: "main" },
  { label: "全部线程", value: "all" },
  { label: "SubAgent", value: "subagent" }
];

const threadsQuery = useQuery<CodexThreadListResult>({
  queryKey: computed(() => ["codex-threads", includeArchived.value]),
  queryFn: () => backend.listCodexThreads(THREAD_LIMIT, includeArchived.value)
});

const settingsQuery = useQuery<SettingsState>({
  queryKey: ["settings"],
  queryFn: backend.getSettings
});

const detailQuery = useQuery<CodexThreadDetail>({
  queryKey: computed(() => ["codex-thread-detail", selectedThreadId.value]),
  queryFn: () => backend.getCodexThreadDetail(selectedThreadId.value ?? "", DETAIL_MESSAGE_LIMIT, DETAIL_CALL_LIMIT),
  enabled: computed(() => Boolean(selectedThreadId.value))
});

const threadsResult = computed(() => threadsQuery.data.value ?? null);
const baseThreads = computed(() => threadsResult.value?.threads ?? []);
const allThreads = computed(() =>
  baseThreads.value.map((thread) => ({
    ...thread,
    ...(enrichedThreadsById.value.get(thread.id) ?? {})
  }))
);
const activePriceProfile = computed<PriceProfileSetting | null>(() => {
  const settings = settingsQuery.data.value?.settings;
  if (!settings) return null;
  return settings.priceProfiles.find((profile) => profile.id === settings.activePriceProfileId)
    ?? settings.priceProfiles[0]
    ?? null;
});
const activePriceLabel = computed(() =>
  activePriceProfile.value ? activePriceProfile.value.label : "未加载价格配置"
);
const filteredThreads = computed(() => {
  const query = searchText.value.trim().toLowerCase();
  const scopedThreads = allThreads.value.filter(threadMatchesScope);
  const threads = query
    ? scopedThreads.filter((thread) => {
        return [
          thread.title,
          thread.preview,
          thread.cwd,
          thread.rolloutPath,
          thread.agentNickname ?? "",
          thread.agentRole ?? "",
          thread.model ?? "",
          thread.modelProvider
        ].some((value) => value.toLowerCase().includes(query));
      })
    : scopedThreads;
  return [...threads].sort(compareThreads);
});
const enrichmentTargetThreads = computed(() => baseThreads.value.filter(threadMatchesScope));
const displayedThreads = computed(() => filteredThreads.value.slice(0, renderedThreadLimit.value));
const selectedThread = computed(() =>
  allThreads.value.find((thread) => thread.id === selectedThreadId.value) ?? null
);
const conversationRootThread = computed(() => {
  const thread = selectedThread.value;
  if (!thread) return null;
  if (!thread.parentThreadId) return thread;
  return allThreads.value.find((candidate) => candidate.id === thread.parentThreadId) ?? thread;
});
const conversationThreadOptions = computed(() => {
  const selected = selectedThread.value;
  if (!selected) return [];
  const root = conversationRootThread.value ?? selected;
  const rootId = root.parentThreadId ?? root.id;
  const threads = uniqueThreads([
    root,
    ...allThreads.value.filter((thread) => thread.parentThreadId === rootId),
    selected
  ]);
  return threads
    .sort((left, right) => {
      if (left.id === rootId) return -1;
      if (right.id === rootId) return 1;
      return threadRecencyValue(right) - threadRecencyValue(left);
    })
    .map((thread) => ({
      label: conversationThreadLabel(thread, rootId),
      value: thread.id
    }));
});
const detail = computed(() => detailQuery.data.value ?? null);
const detailThread = computed(() => detail.value?.thread ?? selectedThread.value ?? emptyThread());
const detailMessages = computed(() => detail.value?.messages ?? []);
const detailCalls = computed(() => detail.value?.calls ?? []);
const detailCallSummaries = computed(() => detail.value?.callSummaries ?? []);
const topCallSummary = computed(() => detailCallSummaries.value[0] ?? null);
const detailModelSummaries = computed(() => detail.value?.modelSummaries ?? []);
const tokenAggregation = computed(() => detail.value?.tokenAggregation ?? null);
const aggregatedTokenUsage = computed<CodexTokenUsage | null>(() =>
  tokenAggregation.value?.usage ?? detail.value?.latestTotalTokenUsage ?? null
);
const aggregatedTokenTotal = computed(() =>
  aggregatedTokenUsage.value ? formatNumber(aggregatedTokenUsage.value.totalTokens) : "-"
);
const tokenSourceText = computed(() =>
  tokenAggregation.value?.eventCount
    ? `${formatNumber(tokenAggregation.value.eventCount)} 次事件 · ${formatNumber(tokenAggregation.value.lastUsageEventCount)} 次直接 · ${formatNumber(tokenAggregation.value.derivedUsageEventCount)} 次差值 · 去重 ${formatNumber(tokenAggregation.value.quality.duplicateEvents)} · 继承 ${formatNumber(tokenAggregation.value.quality.inheritedEvents)}`
    : "rollout 未记录 token_count"
);
const modelSummaryText = computed(() => {
  if (!detailModelSummaries.value.length) return detailThread.value.modelProvider || "unknown provider";
  const fallbackCount = detailModelSummaries.value.filter((summary) => summary.isFallbackModel).length;
  if (fallbackCount) {
    return `${formatNumber(detailModelSummaries.value.length)} 种上下文 · ${formatNumber(fallbackCount)} 种回退推断`;
  }
  return `${formatNumber(detailModelSummaries.value.length)} 种上下文`;
});
const cacheHitRate = computed(() => {
  const usage = aggregatedTokenUsage.value;
  if (!usage || usage.inputTokens <= 0) return "-";
  return formatNullablePercent((usage.cachedInputTokens / usage.inputTokens) * 100);
});
const detailCostBreakdown = computed(() =>
  estimateCodexCost(aggregatedTokenUsage.value, activePriceProfile.value)
);
const detailCostLabel = computed(() =>
  detailCostBreakdown.value ? formatCurrency(detailCostBreakdown.value.total) : "-"
);
const detailCostSegments = computed(() =>
  costSegments(detailCostBreakdown.value)
);
const summaryMessageCount = computed(() => detailMessages.value.length + (detail.value?.omittedMessageCount ?? 0));
const summaryCallCount = computed(() => detailCalls.value.length + (detail.value?.omittedCallCount ?? 0));
const omittedText = computed(() => {
  const omittedMessages = detail.value?.omittedMessageCount ?? 0;
  const omittedCalls = detail.value?.omittedCallCount ?? 0;
  if (!omittedMessages && !omittedCalls) return "未截断";
  return `省略 ${formatNumber(omittedMessages)} 条消息 / ${formatNumber(omittedCalls)} 次调用`;
});
const conversationStatusText = computed(() => {
  if (conversationLoading.value && !conversationItems.value.length) return "正在加载";
  if (!conversationItems.value.length) return "未加载内容";
  return `${formatNumber(conversationItems.value.length)} 条已加载`;
});
const codexHomeText = computed(() => threadsResult.value?.codexHome ?? "读取默认 CODEX_HOME / ~/.codex");
const pageError = computed(() => threadsQuery.error.value ? formatError(threadsQuery.error.value) : null);
const detailError = computed(() => detailQuery.error.value ? formatError(detailQuery.error.value) : null);
const toolbarDescription = computed(() => {
  const parts = [codexHomeText.value];
  if (threadsResult.value) {
    parts.push(`${formatNumber(threadsResult.value.totalThreads)} 条线程`);
    parts.push(`${formatNumber(threadsResult.value.mainThreads)} 个主对话`);
    parts.push(`${formatNumber(threadsResult.value.subagentThreads)} 个 SubAgent`);
    parts.push(`${formatNumber(threadsResult.value.totalTokens)} tokens`);
  }
  return parts.join(" · ");
});
const listRenderTotal = computed(() => filteredThreads.value.length);
const listRenderCompleted = computed(() => Math.min(displayedThreads.value.length, listRenderTotal.value));
const listRenderActive = computed(() => listRenderCompleted.value < listRenderTotal.value);
const loadProgressIndeterminate = computed(() => threadsQuery.isFetching.value && !threadsResult.value);
const loadProgressVisible = computed(() =>
  loadProgressIndeterminate.value
  || listRenderActive.value
  || enrichmentLoading.value
  || Boolean(enrichmentError.value)
);
const loadProgressPercent = computed(() => {
  if (loadProgressIndeterminate.value) return 0;
  const renderRatio = listRenderTotal.value > 0
    ? listRenderCompleted.value / listRenderTotal.value
    : threadsResult.value ? 1 : 0;
  const enrichmentRatio = enrichmentTotal.value > 0
    ? enrichmentCompleted.value / enrichmentTotal.value
    : threadsResult.value ? 1 : 0;
  return Math.round(Math.max(0, Math.min(1, (renderRatio + enrichmentRatio) / 2)) * 100);
});
const loadProgressText = computed(() => {
  if (loadProgressIndeterminate.value) return "正在读取对话索引";
  const parts: string[] = [];
  if (listRenderTotal.value) {
    parts.push(`列表 ${formatNumber(listRenderCompleted.value)} / ${formatNumber(listRenderTotal.value)}`);
  }
  if (enrichmentTotal.value) {
    parts.push(`缓存 ${formatNumber(enrichmentCompleted.value)} / ${formatNumber(enrichmentTotal.value)}`);
  }
  if (enrichmentError.value) parts.push("部分缓存读取失败");
  return parts.length ? parts.join(" · ") : "本地对话已加载";
});
const loadProgressBarStyle = computed(() => ({
  width: loadProgressIndeterminate.value ? "32%" : `${loadProgressPercent.value}%`
}));

watch(
  threadsResult,
  () => {
    cancelThreadEnrichment();
    enrichedThreadsById.value = new Map();
  },
  { immediate: false }
);

watch(
  enrichmentTargetThreads,
  (threads) => {
    void startThreadEnrichment(threads);
    resetThreadRenderProgress();
  },
  { immediate: true }
);

watch(
  [searchText, sortMode, includeArchived],
  () => {
    resetThreadRenderProgress();
  }
);

watch(
  filteredThreads,
  (threads) => {
    if (!threads.length) {
      selectedThreadId.value = null;
      return;
    }
    if (selectedThreadId.value && !threads.some((thread) => thread.id === selectedThreadId.value)) {
      selectedThreadId.value = null;
    }
    scheduleThreadRenderProgress();
  },
  { immediate: true }
);

watch(
  selectedThreadId,
  (threadId) => {
    conversationThreadId.value = threadId;
    resetConversationMessages();
    if (threadId && activeDetailTab.value === "conversation") {
      void loadConversationMessages(true);
    }
  }
);

watch(
  conversationThreadId,
  (threadId, previousThreadId) => {
    if (threadId === previousThreadId) return;
    resetConversationMessages();
    if (threadId && activeDetailTab.value === "conversation") {
      void loadConversationMessages(true);
    }
  }
);

watch(
  activeDetailTab,
  (tab) => {
    if (tab === "conversation" && conversationThreadId.value && conversationLoadedThreadId.value !== conversationThreadId.value) {
      void loadConversationMessages(true);
    }
  }
);

watch(
  detail,
  (value) => {
    if (!value?.thread.id) return;
    const next = new Map(enrichedThreadsById.value);
    next.set(value.thread.id, value.thread);
    enrichedThreadsById.value = next;
  }
);

watch(
  [
    activeDetailTab,
    selectedThreadId,
    conversationHasMore,
    () => conversationItems.value.length
  ],
  () => {
    void syncConversationAutoLoadObserver();
  },
  { flush: "post" }
);

watchEffect(() => {
  if (pageError.value || detailError.value || conversationError.value) {
    appStore.setStatus("本地对话异常", "error");
    return;
  }
  if (threadsQuery.isFetching.value || detailQuery.isFetching.value || conversationLoading.value || enrichmentLoading.value) {
    appStore.setStatus("正在读取本地对话", "info");
    return;
  }
  if (threadsResult.value) {
    appStore.setStatus("本地对话已就绪", "success");
  }
});

onBeforeUnmount(() => {
  cancelThreadEnrichment();
  clearThreadRenderTimer();
  disconnectConversationAutoLoadObserver();
});

function selectThread(threadId: string): void {
  selectedThreadId.value = threadId;
}

async function refreshAll(): Promise<void> {
  cancelThreadEnrichment();
  enrichedThreadsById.value = new Map();
  resetConversationMessages();
  await Promise.all([
    queryClient.invalidateQueries({ queryKey: ["codex-threads"] }),
    queryClient.invalidateQueries({ queryKey: ["codex-thread-detail"] }),
    queryClient.invalidateQueries({ queryKey: ["settings"] })
  ]);
  if (conversationThreadId.value && activeDetailTab.value === "conversation") {
    await loadConversationMessages(true);
  }
}

function resetConversationMessages(): void {
  disconnectConversationAutoLoadObserver();
  conversationItems.value = [];
  conversationNextOffset.value = 0;
  conversationHasMore.value = false;
  conversationLoading.value = false;
  conversationError.value = null;
  conversationLoadedThreadId.value = null;
  conversationParseWarningCount.value = 0;
  conversationParseWarnings.value = [];
}

function cancelThreadEnrichment(): void {
  threadEnrichmentRunId += 1;
  enrichmentLoading.value = false;
}

async function startThreadEnrichment(threads: CodexThreadSummary[]): Promise<void> {
  const runId = ++threadEnrichmentRunId;
  enrichedThreadsById.value = new Map();
  enrichmentError.value = null;
  enrichmentTotal.value = threads.length;
  enrichmentCompleted.value = 0;

  if (!threads.length) {
    enrichmentLoading.value = false;
    return;
  }

  enrichmentLoading.value = true;
  const threadIds = threads.map((thread) => thread.id);

  try {
    for (let index = 0; index < threadIds.length; index += THREAD_ENRICH_BATCH_SIZE) {
      if (runId !== threadEnrichmentRunId) return;

      const batchIds = threadIds.slice(index, index + THREAD_ENRICH_BATCH_SIZE);
      const enriched = await backend.enrichCodexThreads(batchIds);

      if (runId !== threadEnrichmentRunId) return;

      const next = new Map(enrichedThreadsById.value);
      for (const thread of enriched) {
        next.set(thread.id, thread);
      }
      enrichedThreadsById.value = next;
      enrichmentCompleted.value = Math.min(threadIds.length, index + batchIds.length);
      await nextTick();
    }
  } catch (error) {
    if (runId === threadEnrichmentRunId) {
      enrichmentError.value = formatError(error);
    }
  } finally {
    if (runId === threadEnrichmentRunId) {
      enrichmentLoading.value = false;
    }
  }
}

function resetThreadRenderProgress(): void {
  clearThreadRenderTimer();
  renderedThreadLimit.value = Math.min(THREAD_RENDER_BATCH_SIZE, filteredThreads.value.length);
  scheduleThreadRenderProgress();
}

function scheduleThreadRenderProgress(): void {
  if (threadRenderTimer || renderedThreadLimit.value >= filteredThreads.value.length) return;
  threadRenderTimer = window.setTimeout(() => {
    threadRenderTimer = null;
    renderedThreadLimit.value = Math.min(
      filteredThreads.value.length,
      renderedThreadLimit.value + THREAD_RENDER_BATCH_SIZE
    );
    scheduleThreadRenderProgress();
  }, THREAD_RENDER_DELAY_MS);
}

function clearThreadRenderTimer(): void {
  if (!threadRenderTimer) return;
  window.clearTimeout(threadRenderTimer);
  threadRenderTimer = null;
}

function loadMoreConversationMessages(): void {
  void loadConversationMessages(false);
}

function uniqueThreads(threads: CodexThreadSummary[]): CodexThreadSummary[] {
  const seen = new Set<string>();
  return threads.filter((thread) => {
    if (seen.has(thread.id)) return false;
    seen.add(thread.id);
    return true;
  });
}

function conversationThreadLabel(thread: CodexThreadSummary, rootThreadId: string): string {
  if (thread.id === rootThreadId) return `主对话 · ${thread.title || "未命名对话"}`;
  const name = thread.agentNickname || thread.title || "SubAgent";
  const role = thread.agentRole ? ` · ${thread.agentRole}` : "";
  return `SubAgent · ${name}${role}`;
}

async function syncConversationAutoLoadObserver(): Promise<void> {
  disconnectConversationAutoLoadObserver();
  if (
    activeDetailTab.value !== "conversation" ||
    !conversationThreadId.value ||
    !conversationHasMore.value
  ) {
    return;
  }

  await nextTick();
  const root = detailScrollRef.value;
  const sentinel = conversationLoadSentinel.value;
  if (!root || !sentinel) return;

  conversationAutoLoadObserver = new IntersectionObserver(
    (entries) => {
      if (!entries.some((entry) => entry.isIntersecting)) return;
      void loadConversationMessages(false);
    },
    {
      root,
      rootMargin: "0px 0px 360px 0px",
      threshold: 0
    }
  );
  conversationAutoLoadObserver.observe(sentinel);
}

function disconnectConversationAutoLoadObserver(): void {
  conversationAutoLoadObserver?.disconnect();
  conversationAutoLoadObserver = null;
}

async function loadConversationMessages(reset: boolean): Promise<void> {
  const threadId = conversationThreadId.value;
  if (!threadId || conversationLoading.value) return;
  const offset = reset ? 0 : conversationNextOffset.value;
  conversationLoading.value = true;
  conversationError.value = null;
  try {
    const page: CodexThreadTimelinePage = await backend.getCodexThreadTimeline(
      threadId,
      offset,
      CONVERSATION_PAGE_LIMIT
    );
    if (conversationThreadId.value !== threadId) return;
    conversationItems.value = reset
      ? page.items
      : [...conversationItems.value, ...page.items];
    conversationNextOffset.value = page.nextOffset;
    conversationHasMore.value = page.hasMore;
    conversationLoadedThreadId.value = threadId;
    conversationParseWarningCount.value = page.parseWarningCount;
    conversationParseWarnings.value = page.parseWarnings;
  } catch (error) {
    if (conversationThreadId.value === threadId) {
      conversationError.value = formatError(error);
    }
  } finally {
    if (conversationThreadId.value === threadId) {
      conversationLoading.value = false;
    }
  }
}

function compareThreads(left: CodexThreadSummary, right: CodexThreadSummary): number {
  if (sortMode.value === "cost") {
    const rightCost = threadCostValue(right);
    const leftCost = threadCostValue(left);
    if (rightCost !== leftCost) return rightCost - leftCost;
  }
  if (sortMode.value === "tokens") {
    const tokenDiff = right.tokensUsed - left.tokensUsed;
    if (tokenDiff !== 0) return tokenDiff;
  }

  return threadRecencyValue(right) - threadRecencyValue(left);
}

function threadMatchesScope(thread: CodexThreadSummary): boolean {
  if (threadScope.value === "all") return true;
  if (threadScope.value === "subagent") return thread.threadKind === "subagent";
  return thread.threadKind !== "subagent";
}

function threadRecencyValue(thread: CodexThreadSummary): number {
  return thread.recencyAtMs ?? thread.updatedAtMs ?? thread.createdAtMs ?? 0;
}

function threadCostValue(thread: CodexThreadSummary): number {
  return threadCost(thread)?.total ?? 0;
}

function threadCost(thread: CodexThreadSummary): CostBreakdown | null {
  return estimateCodexCost(thread.tokenUsage, activePriceProfile.value);
}

function threadCostLabel(thread: CodexThreadSummary): string {
  const cost = threadCost(thread);
  if (!cost && enrichmentLoading.value && !enrichedThreadsById.value.has(thread.id)) return "查缓存中";
  return cost ? `统一单价 ${formatCurrency(cost.total)}` : "未统计";
}

function estimateCodexCost(
  usage: CodexTokenUsage | null,
  price: PriceProfileSetting | null
): CostBreakdown | null {
  if (!usage || !price || usage.totalTokens <= 0) return null;
  if (usage.cacheWriteInputTokens > 0) return null;
  const cachedInputTokens = Math.max(0, usage.cachedInputTokens);
  const inputTokens = Math.max(0, usage.inputTokens - cachedInputTokens);
  const input = inputTokens * price.inputPerMillion / 1_000_000;
  const cachedInput = cachedInputTokens * price.cachedInputPerMillion / 1_000_000;
  const output = Math.max(0, usage.outputTokens) * price.outputPerMillion / 1_000_000;
  return {
    input,
    cachedInput,
    output,
    total: input + cachedInput + output
  };
}

function costSegments(cost: CostBreakdown | null): CostSegment[] {
  if (!cost || cost.total <= 0) return [];
  return [
    {
      key: "input",
      label: "Input",
      value: cost.input,
      percent: cost.input / cost.total * 100,
      color: "#2563eb"
    },
    {
      key: "cachedInput",
      label: "Cached",
      value: cost.cachedInput,
      percent: cost.cachedInput / cost.total * 100,
      color: "#16a34a"
    },
    {
      key: "output",
      label: "Output",
      value: cost.output,
      percent: cost.output / cost.total * 100,
      color: "#d97706"
    }
  ];
}

function costSegmentStyle(segment: CostSegment): Record<string, string> {
  return {
    background: segment.color,
    flexBasis: `${Math.max(0, segment.percent)}%`
  };
}

function modelLabel(thread: CodexThreadSummary): string {
  if (thread.model) return `${thread.modelProvider} · ${thread.model}`;
  return thread.modelProvider || "unknown";
}

function roleLabel(role: string): string {
  if (role === "user") return "用户";
  if (role === "assistant") return "Codex";
  return role;
}

function roleIcon(role: string): typeof User {
  if (role === "assistant") return Bot;
  if (role === "user") return User;
  return Wrench;
}

function callLabel(call: { namespace: string | null; name: string }): string {
  return call.namespace ? `${call.namespace}.${call.name}` : call.name;
}

function modelSummaryKey(summary: CodexModelUsageSummary): string {
  return `${summary.model}:${summary.reasoningEffort ?? ""}:${summary.isFallbackModel}`;
}

function modelEffortLabel(reasoningEffort: string | null): string {
  return reasoningEffort ? `reasoning ${reasoningEffort}` : "未记录 reasoning";
}

function threadPreviewText(thread: CodexThreadSummary): string {
  return thread.preview || "没有首条用户内容";
}

function timelineItemKey(item: CodexConversationTimelineItem, index: number): string {
  if (item.message) {
    return `message:${item.message.role}:${item.message.timestampMs ?? index}:${index}`;
  }
  if (item.call) {
    return `call:${item.call.callId ?? callLabel(item.call)}:${item.call.timestampMs ?? index}:${index}`;
  }
  return `${item.itemType}:${item.timestampMs ?? index}:${index}`;
}

function shortPath(path: string): string {
  if (!path) return "-";
  const normalized = path.replaceAll("\\", "/");
  const parts = normalized.split("/").filter(Boolean);
  if (parts.length <= 2) return path;
  return `${parts.at(-2)}/${parts.at(-1)}`;
}

function emptyThread(): CodexThreadSummary {
  return {
    id: "",
    title: "",
    preview: "",
    cwd: "",
    rolloutPath: "",
    source: "",
    threadSource: "",
    threadKind: "main",
    parentThreadId: null,
    agentNickname: null,
    agentRole: null,
    modelProvider: "",
    model: null,
    reasoningEffort: null,
    tokensUsed: 0,
    hasUserEvent: false,
    archived: false,
    createdAtMs: null,
    updatedAtMs: null,
    recencyAtMs: null,
    rolloutFileSizeBytes: null,
    tokenUsage: null,
    tokenEventCount: 0
  };
}
</script>

<style scoped>
.codex-sessions-page {
  display: flex;
  flex-direction: column;
  gap: 16px;
  height: calc(100dvh - 146px);
  min-height: 0;
  overflow: hidden;
}

.codex-error {
  border: 1px solid var(--color-border);
  min-width: 0;
}

.codex-sessions-page :deep(> .n-tabs) {
  flex: 1 1 auto;
  min-height: 0;
}

.codex-sessions-page :deep(> .n-tabs > .n-tab-pane) {
  display: flex;
  flex: 1 1 auto;
  flex-direction: column;
  gap: 16px;
  min-height: 0;
  overflow: auto;
}

.codex-error {
  flex: 0 0 auto;
}

.surface-card {
  min-width: 0;
}

.load-progress {
  display: grid;
  gap: 7px;
  margin-top: 12px;
}

.load-progress-copy {
  align-items: center;
  color: #667085;
  display: flex;
  font-size: 0.78rem;
  gap: 12px;
  justify-content: space-between;
  min-width: 0;
}

.load-progress-copy span {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.load-progress-copy strong {
  color: #344054;
  font-variant-numeric: tabular-nums;
}

.load-progress-track {
  background: #e4e7ec;
  border-radius: 999px;
  height: 7px;
  overflow: hidden;
  position: relative;
}

.load-progress-track span {
  background: var(--color-primary);
  border-radius: inherit;
  display: block;
  height: 100%;
  min-width: 18px;
  transition: width 0.2s ease;
}

.load-progress-track.indeterminate span {
  animation: load-progress-slide 1.1s ease-in-out infinite;
  left: -32%;
  position: absolute;
}

@keyframes load-progress-slide {
  from {
    transform: translateX(0);
  }

  to {
    transform: translateX(412%);
  }
}

.codex-workbench {
  display: grid;
  flex: 1 1 auto;
  gap: 16px;
  grid-template-columns: minmax(320px, 390px) minmax(0, 1fr);
  min-height: 0;
  min-width: 0;
  overflow: hidden;
}

.thread-browser,
.detail-card {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
  min-width: 0;
  overflow: hidden;
}

.thread-browser :deep(.n-card-content),
.detail-card :deep(.n-card-content),
.detail-card :deep(.n-spin-container),
.detail-card :deep(.n-spin-content) {
  display: flex;
  flex: 1 1 auto;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
  overflow: hidden;
}

.thread-filters {
  align-items: center;
  display: flex;
  flex: 0 0 auto;
  gap: 10px;
}

.scope-select {
  flex: 0 0 112px;
}

.sort-select {
  flex: 0 0 122px;
}

.archive-toggle {
  align-items: center;
  color: #667085;
  display: inline-flex;
  flex: 0 0 auto;
  gap: 6px;
  white-space: nowrap;
}

.thread-stats,
.token-breakdown,
.cost-breakdown {
  background: #f7f9fc;
  border: 1px solid rgba(152, 162, 179, 0.28);
  border-radius: 8px;
  display: grid;
  gap: 8px;
  margin-top: 10px;
  padding: 10px;
}

.thread-stats {
  grid-template-columns: repeat(4, minmax(0, 1fr));
}

.thread-stats span,
.token-breakdown span {
  display: grid;
  gap: 3px;
  min-width: 0;
}

.thread-stats em,
.token-breakdown em,
.cost-component-grid em,
.metric-cell span,
.metric-cell em,
.thread-row-meta,
.thread-row p,
.thread-row-footer,
.section-title span,
.model-summary-row span,
.model-summary-row em,
.call-overview em,
.tool-call-bubble header em,
.message-card footer,
.message-card header em {
  color: #667085;
  font-size: 0.78rem;
  font-style: normal;
}

.thread-stats strong,
.token-breakdown strong,
.cost-breakdown strong,
.metric-cell strong,
.section-title strong,
.detail-heading strong,
.thread-row-title strong,
.model-summary-row strong,
.call-overview strong,
.tool-call-bubble header strong,
.message-card header strong {
  color: #1f2937;
}

.thread-stats strong {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.thread-scroll,
.detail-scroll {
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
  padding-right: 4px;
  scrollbar-gutter: stable;
}

.thread-scroll {
  margin-top: 12px;
}

.thread-row {
  background: #ffffff;
  border: 1px solid rgba(152, 162, 179, 0.28);
  border-radius: 8px;
  cursor: pointer;
  display: grid;
  gap: 7px;
  margin-bottom: 10px;
  padding: 12px;
  text-align: left;
  transition: background 0.16s ease, border-color 0.16s ease, box-shadow 0.16s ease;
  width: 100%;
}

.thread-row:hover {
  border-color: rgba(37, 99, 235, 0.45);
  box-shadow: 0 8px 18px rgba(15, 23, 42, 0.07);
}

.thread-row.selected {
  background: #f3f7ff;
  border-color: rgba(37, 99, 235, 0.72);
}

.thread-row-title,
.thread-row-meta,
.thread-row-footer,
.section-title {
  align-items: center;
  display: flex;
  gap: 10px;
  justify-content: space-between;
  min-width: 0;
}

.thread-row-title strong,
.thread-row-footer span,
.thread-row-meta span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.thread-row-tags {
  align-items: center;
  display: inline-flex;
  flex: 0 0 auto;
  gap: 6px;
}

.thread-row p {
  display: -webkit-box;
  line-clamp: 2;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  margin: 0;
  overflow: hidden;
}

.thread-load-row {
  border: 1px dashed rgba(152, 162, 179, 0.42);
  border-radius: 8px;
  color: #667085;
  font-size: 0.8rem;
  margin-bottom: 10px;
  padding: 10px 12px;
  text-align: center;
}

.detail-scroll {
  align-content: start;
  display: grid;
  gap: 14px;
  grid-auto-rows: max-content;
}

.detail-tabs {
  min-width: 0;
}

.detail-tabs :deep(.n-tabs-pane-wrapper),
.detail-tabs :deep(.n-tab-pane) {
  min-width: 0;
}

.summary-pane,
.conversation-pane {
  display: grid;
  gap: 14px;
  min-width: 0;
}

.conversation-toolbar {
  align-items: center;
  display: flex;
  gap: 12px;
  justify-content: space-between;
  min-width: 0;
}

.conversation-toolbar .section-title {
  flex: 1 1 auto;
}

.conversation-thread-select {
  flex: 0 0 min(360px, 45%);
  min-width: 220px;
}

.detail-heading {
  align-items: flex-start;
  border-bottom: 1px solid rgba(152, 162, 179, 0.22);
  display: flex;
  gap: 12px;
  justify-content: space-between;
  min-width: 0;
  padding-bottom: 12px;
}

.detail-heading > div {
  min-width: 0;
}

.detail-heading strong {
  display: block;
  font-size: 1rem;
}

.detail-heading p {
  color: #667085;
  margin: 4px 0 0;
  overflow-wrap: anywhere;
}

.detail-heading code {
  background: #f7f9fc;
  border: 1px solid rgba(152, 162, 179, 0.22);
  border-radius: 6px;
  color: #475467;
  display: block;
  font-size: 0.76rem;
  line-height: 1.5;
  margin-top: 8px;
  min-width: 0;
  overflow-wrap: anywhere;
  padding: 6px 8px;
  white-space: pre-wrap;
}

.metric-grid {
  display: grid;
  gap: 10px;
  grid-template-columns: repeat(auto-fit, minmax(160px, 1fr));
}

.metric-cell {
  background: #f7f9fc;
  border: 1px solid rgba(152, 162, 179, 0.28);
  border-radius: 8px;
  display: grid;
  gap: 5px;
  min-width: 0;
  padding: 10px;
}

.metric-cell strong,
.metric-cell em {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.content-section {
  display: grid;
  gap: 8px;
  min-width: 0;
}

.call-overview {
  background: #f7f9fc;
  border: 1px solid rgba(152, 162, 179, 0.28);
  border-radius: 8px;
  display: grid;
  gap: 8px;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  padding: 10px;
}

.call-overview span {
  display: grid;
  gap: 3px;
  min-width: 0;
}

.call-overview strong {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.conversation-actions {
  display: grid;
  min-width: 0;
}

.conversation-load-sentinel {
  height: 1px;
}

.token-breakdown {
  grid-template-columns: repeat(5, minmax(0, 1fr));
  margin-top: 0;
}

.cost-breakdown {
  margin-top: 0;
}

.cost-total-row,
.cost-component-grid,
.cost-component-grid span,
.cost-component-grid em {
  align-items: center;
  display: flex;
  min-width: 0;
}

.cost-total-row {
  justify-content: space-between;
}

.cost-total-row span {
  color: #667085;
  font-size: 0.82rem;
}

.cost-segment-bar {
  background: #e4e7ec;
  border-radius: 999px;
  display: flex;
  height: 9px;
  overflow: hidden;
  width: 100%;
}

.cost-segment-bar span {
  min-width: 0;
}

.cost-component-grid {
  gap: 10px;
  justify-content: space-between;
}

.cost-component-grid span {
  gap: 6px;
}

.cost-component-grid em {
  color: #667085;
  font-size: 0.78rem;
  font-style: normal;
  gap: 5px;
}

.cost-component-grid i {
  border-radius: 999px;
  display: inline-block;
  height: 7px;
  width: 7px;
}

.model-summary-list,
.timeline-list {
  display: grid;
  gap: 8px;
}

.model-summary-row,
.tool-call-bubble {
  background: #ffffff;
  border: 1px solid rgba(152, 162, 179, 0.24);
  border-radius: 8px;
  display: grid;
  gap: 8px;
  min-width: 0;
  padding: 10px;
}

.model-summary-row {
  align-items: center;
  grid-template-columns: minmax(160px, 1fr) auto auto auto;
}

.model-summary-row > div {
  display: grid;
  gap: 3px;
  min-width: 0;
}

.model-summary-row strong,
.model-summary-row span,
.model-summary-row em {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.message-card {
  border: 1px solid rgba(152, 162, 179, 0.24);
  border-radius: 8px;
  display: grid;
  gap: 8px;
  min-width: 0;
  padding: 10px;
}

.message-card.user {
  background: #eff6ff;
  border-color: rgba(37, 99, 235, 0.26);
}

.message-card.assistant {
  background: #ffffff;
}

.tool-call-bubble {
  background: #f0fdf4;
  border-color: rgba(22, 163, 74, 0.26);
}

.message-card header,
.message-card footer,
.tool-call-bubble header {
  align-items: center;
  display: flex;
  gap: 8px;
  justify-content: space-between;
  min-width: 0;
}

.message-card header span,
.tool-call-bubble header span {
  align-items: center;
  display: inline-flex;
  gap: 6px;
  min-width: 0;
}

.message-card pre,
.tool-call-bubble pre {
  color: #344054;
  font-family: inherit;
  font-size: 0.86rem;
  line-height: 1.58;
  margin: 0;
  white-space: pre-wrap;
  word-break: break-word;
}

.tool-call-bubble code {
  color: #15803d;
  font-size: 0.76rem;
  overflow-wrap: anywhere;
}

.tool-call-bubble pre {
  background: rgba(255, 255, 255, 0.72);
  border: 1px solid rgba(22, 163, 74, 0.16);
  border-radius: 6px;
  padding: 7px 8px;
}

@media (max-width: 1100px) {
  .codex-workbench {
    grid-template-columns: 1fr;
    overflow-y: auto;
  }

  .thread-browser,
  .detail-card {
    min-height: 420px;
  }

  .metric-grid,
  .token-breakdown {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

@media (max-width: 720px) {
  .codex-sessions-page {
    height: auto;
    overflow: visible;
  }

  .thread-filters,
  .detail-heading,
  .conversation-toolbar {
    align-items: stretch;
    flex-direction: column;
  }

  .thread-stats,
  .metric-grid,
  .token-breakdown,
  .call-overview {
    grid-template-columns: 1fr;
  }

  .sort-select {
    flex-basis: auto;
    width: 100%;
  }

  .conversation-thread-select {
    flex-basis: auto;
    min-width: 0;
    width: 100%;
  }

  .cost-component-grid {
    align-items: stretch;
    flex-direction: column;
  }
}
</style>
