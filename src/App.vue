<template>
  <n-config-provider :theme-overrides="naiveThemeOverrides">
    <n-global-style />
    <n-message-provider>
      <RouterView v-if="isMiniRoute" v-slot="{ Component }">
        <component :is="Component" :key="routeViewKey" />
      </RouterView>
      <div v-else class="min-h-screen bg-[var(--color-bg)] text-[var(--color-text)]">
        <div class="flex min-h-screen flex-col lg:flex-row">
          <aside class="border-b border-[var(--color-border)] bg-white lg:sticky lg:top-0 lg:flex lg:h-screen lg:w-64 lg:flex-col lg:border-b-0 lg:border-r">
            <div class="flex min-h-16 items-center gap-3 px-4 lg:min-h-20 lg:px-5">
              <div class="flex size-10 items-center justify-center rounded-lg bg-blue-600 text-sm font-black text-white shadow-sm shadow-blue-600/20">
                CU
              </div>
              <div class="min-w-0">
                <strong class="block truncate text-sm font-semibold text-slate-950">Codex 用量</strong>
                <span class="block truncate text-xs text-slate-500">本地监控工具</span>
              </div>
            </div>

            <nav class="flex gap-1 overflow-x-auto px-3 pb-3 lg:grid lg:overflow-visible lg:px-3 lg:pb-0">
              <button
                v-for="item in navItems"
                :key="item.key"
                type="button"
                class="group flex min-w-max items-center gap-2 rounded-lg px-3 py-2 text-sm font-medium transition lg:min-w-0"
                :class="item.key === selectedMenuKey
                  ? 'bg-slate-950 text-white shadow-sm'
                  : 'text-slate-600 hover:bg-slate-100 hover:text-slate-950'"
                :aria-current="item.key === selectedMenuKey ? 'page' : undefined"
                @click="handleMenuUpdate(item.key)"
              >
                <component
                  :is="item.icon"
                  class="size-4 shrink-0"
                  :class="item.key === selectedMenuKey ? 'text-white' : 'text-slate-400 group-hover:text-slate-700'"
                  aria-hidden="true"
                />
                <span>{{ item.label }}</span>
              </button>
            </nav>

          </aside>

          <main class="min-w-0 flex-1">
            <header class="sticky top-0 z-10 border-b border-[var(--color-border)] bg-[var(--color-bg)]/86 px-4 py-4 backdrop-blur lg:px-6">
              <div
                class="mx-auto flex items-center justify-between gap-4"
                :class="isFullWidthPage ? 'max-w-none' : 'max-w-7xl'"
              >
                <div class="min-w-0">
                  <p class="text-xs font-semibold text-slate-500">本地数据工作台</p>
                  <h1 class="mt-1 truncate text-xl font-semibold text-slate-950">{{ pageTitle }}</h1>
                  <p class="mt-1 truncate text-sm text-slate-500">{{ pageDescription }}</p>
                </div>
                <div class="flex shrink-0 items-center gap-2">
                  <n-tooltip trigger="hover">
                    <template #trigger>
                      <button
                        type="button"
                        class="inline-flex size-8 items-center justify-center rounded-md border border-slate-200 bg-white text-slate-500 transition hover:border-slate-300 hover:bg-slate-50 hover:text-slate-950 disabled:cursor-wait disabled:opacity-60"
                        aria-label="显示或隐藏迷你额度窗"
                        :disabled="togglingMiniWindow"
                        @click="toggleMiniWindowVisibility"
                      >
                        <PictureInPicture2 class="size-4" aria-hidden="true" />
                      </button>
                    </template>
                    显示/隐藏迷你额度窗
                  </n-tooltip>
                  <n-tooltip trigger="hover">
                    <template #trigger>
                      <button
                        type="button"
                        class="inline-flex size-8 items-center justify-center rounded-md border border-slate-200 bg-white text-slate-500 transition hover:border-slate-300 hover:bg-slate-50 hover:text-slate-950 disabled:cursor-wait disabled:opacity-60"
                        aria-label="重置迷你窗位置"
                        :disabled="resettingMiniWindowPosition"
                        @click="resetMiniWindowPosition"
                      >
                        <LocateFixed class="size-4" aria-hidden="true" />
                      </button>
                    </template>
                    重置迷你窗位置
                  </n-tooltip>
                  <span
                    class="inline-flex h-8 items-center gap-2 rounded-md border px-2.5 text-xs font-semibold"
                    :class="statusBadgeClass"
                  >
                    <span class="size-1.5 rounded-full bg-current opacity-80" aria-hidden="true"></span>
                    {{ appStore.statusText }}
                  </span>
                </div>
              </div>
            </header>

            <section
              class="mx-auto px-4 py-4 lg:px-6"
              :class="isFullWidthPage ? 'max-w-none' : 'max-w-7xl'"
            >
              <div
                v-if="routeRenderError"
                class="rounded-lg border border-red-100 bg-red-50 p-4 text-sm text-red-700"
              >
                <strong class="block text-sm font-semibold">页面渲染失败</strong>
                <p class="mt-1 break-words">{{ routeRenderError }}</p>
                <button
                  type="button"
                  class="mt-3 inline-flex h-8 items-center rounded-md border border-red-200 bg-white px-3 text-sm font-medium text-red-700 transition hover:border-red-300"
                  @click="recoverRouteView"
                >
                  重新加载当前页
                </button>
              </div>
              <RouterView v-else v-slot="{ Component }">
                <component :is="Component" :key="routeViewKey" />
              </RouterView>
            </section>
          </main>
        </div>
      </div>
    </n-message-provider>
  </n-config-provider>
</template>

<script setup lang="ts">
import { computed, onErrorCaptured, onMounted, onUnmounted, ref, watch } from "vue";
import { RouterView, useRoute, useRouter } from "vue-router";
import { listen } from "@tauri-apps/api/event";
import { useQueryClient } from "@tanstack/vue-query";
import {
  BarChart3,
  Database,
  History,
  LayoutDashboard,
  LocateFixed,
  MessagesSquare,
  PictureInPicture2,
  Settings
} from "lucide-vue-next";
import {
  NConfigProvider,
  NGlobalStyle,
  NMessageProvider,
  NTooltip
} from "naive-ui";
import { naiveThemeOverrides } from "./vue/theme";
import { routes } from "./router";
import { useAppStore } from "./stores/app";
import { COLLECTION_RUN_FINISHED_EVENT, recenterMiniWindow, toggleMiniWindow } from "./backend";
import type { CollectionRunFinishedEvent } from "./types";

const route = useRoute();
const router = useRouter();
const queryClient = useQueryClient();
const appStore = useAppStore();
const routeRenderError = ref<string | null>(null);
const routeViewVersion = ref(0);
const togglingMiniWindow = ref(false);
const resettingMiniWindowPosition = ref(false);
let unlistenCollectionRunFinished: (() => void) | null = null;

const iconByRouteName = {
  overview: LayoutDashboard,
  report: BarChart3,
  history: History,
  codexSessions: MessagesSquare,
  settings: Settings
} as const;

const navItems = computed(() => routes
  .filter((item) => item.name && item.meta?.navigation !== false)
  .map((item) => {
    const name = String(item.name);
    return {
      key: name,
      label: String(item.meta?.label ?? name),
      icon: iconByRouteName[name as keyof typeof iconByRouteName] ?? Database
    };
  }));

const selectedMenuKey = computed(() => String(route.name ?? "overview"));
const pageTitle = computed(() => String(route.meta.label ?? "Codex Usage Monitor"));
const pageDescription = computed(() => String(route.meta.description ?? "用量监测与本地分析"));
const isFullWidthPage = computed(() => route.meta.contentWidth === "full");
const isMiniRoute = computed(() => route.meta.layout === "mini");
const routeViewKey = computed(() => `${route.fullPath}:${routeViewVersion.value}`);
const statusBadgeClass = computed(() => {
  if (appStore.statusTone === "success") return "border-emerald-100 bg-emerald-50 text-emerald-700";
  if (appStore.statusTone === "warning") return "border-amber-100 bg-amber-50 text-amber-700";
  if (appStore.statusTone === "error") return "border-red-100 bg-red-50 text-red-700";
  if (appStore.statusTone === "info") return "border-sky-100 bg-sky-50 text-sky-700";
  return "border-slate-200 bg-slate-50 text-slate-600";
});

watch(
  () => route.fullPath,
  () => {
    routeRenderError.value = null;
  }
);

onErrorCaptured((error) => {
  routeRenderError.value = formatUnknownError(error);
  console.error("Route view render failed", error);
  return false;
});

onMounted(() => {
  void listen<CollectionRunFinishedEvent>(COLLECTION_RUN_FINISHED_EVENT, (event) => {
    handleCollectionRunFinished(event.payload);
  }).then((unlisten) => {
    unlistenCollectionRunFinished = unlisten;
  }).catch((error: unknown) => {
    console.error("Failed to listen for collection run events", error);
  });
});

onUnmounted(() => {
  unlistenCollectionRunFinished?.();
  unlistenCollectionRunFinished = null;
});

function handleMenuUpdate(key: string): void {
  if (key === route.name) return;
  routeRenderError.value = null;
  void router.push({ name: key }).catch((error: unknown) => {
    routeRenderError.value = formatUnknownError(error);
    console.error("Route navigation failed", error);
  });
}

function recoverRouteView(): void {
  routeRenderError.value = null;
  routeViewVersion.value += 1;
  void queryClient.invalidateQueries();
}

function handleCollectionRunFinished(event: CollectionRunFinishedEvent): void {
  queryClient.setQueryData(["dashboard"], event.dashboard);
  const refreshes = [
    queryClient.invalidateQueries({ queryKey: ["overview"] }),
    queryClient.invalidateQueries({ queryKey: ["report"] }),
    queryClient.invalidateQueries({ queryKey: ["history"] }),
    queryClient.invalidateQueries({ queryKey: ["scheduler-status"] }),
    queryClient.invalidateQueries({ queryKey: ["storage-maintenance-status"] }),
    queryClient.invalidateQueries({ queryKey: ["notification-status"] }),
    queryClient.invalidateQueries({ queryKey: ["mini-usage"] })
  ];
  void Promise.all(refreshes);
  appStore.setStatus(event.run.success ? "后台采集完成" : "后台采集失败", event.run.success ? "success" : "warning");
}

async function toggleMiniWindowVisibility(): Promise<void> {
  togglingMiniWindow.value = true;
  try {
    await toggleMiniWindow();
  } catch (error: unknown) {
    appStore.setStatus("迷你窗显示状态切换失败", "error");
    console.error("Failed to toggle mini usage window", error);
  } finally {
    togglingMiniWindow.value = false;
  }
}

async function resetMiniWindowPosition(): Promise<void> {
  resettingMiniWindowPosition.value = true;
  try {
    await recenterMiniWindow();
  } catch (error: unknown) {
    appStore.setStatus("迷你窗位置重置失败", "error");
    console.error("Failed to reset mini window position", error);
  } finally {
    resettingMiniWindowPosition.value = false;
  }
}

function formatUnknownError(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  try {
    return JSON.stringify(error);
  } catch {
    return String(error);
  }
}
</script>
