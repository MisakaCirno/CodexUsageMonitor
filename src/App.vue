<template>
  <n-config-provider :theme-overrides="naiveThemeOverrides">
    <n-global-style />
    <n-message-provider>
      <div class="min-h-screen bg-[var(--color-bg)] text-[var(--color-text)]">
        <div class="flex min-h-screen flex-col lg:flex-row">
          <aside class="border-b border-[var(--color-border)] bg-white/90 backdrop-blur lg:sticky lg:top-0 lg:flex lg:h-screen lg:w-64 lg:flex-col lg:border-b-0 lg:border-r">
            <div class="flex min-h-16 items-center gap-3 px-4 lg:min-h-20 lg:px-5">
              <div class="flex size-10 items-center justify-center rounded-lg bg-blue-600 text-sm font-black text-white shadow-sm shadow-blue-600/20">
                CU
              </div>
              <div class="min-w-0">
                <strong class="block truncate text-sm font-semibold text-slate-950">Codex Usage</strong>
                <span class="block truncate text-xs text-slate-500">Portable Monitor</span>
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

            <div class="mt-auto hidden border-t border-[var(--color-border)] p-4 lg:block">
              <div class="rounded-lg bg-slate-50 p-3">
                <p class="text-xs font-semibold text-slate-500">运行状态</p>
                <p class="mt-1 text-sm font-semibold text-slate-950">{{ appStore.statusText }}</p>
              </div>
            </div>
          </aside>

          <main class="min-w-0 flex-1">
            <header class="sticky top-0 z-10 border-b border-[var(--color-border)] bg-[var(--color-bg)]/86 px-4 py-4 backdrop-blur lg:px-6">
              <div
                class="mx-auto flex items-center justify-between gap-4"
                :class="isFullWidthPage ? 'max-w-none' : 'max-w-7xl'"
              >
                <div class="min-w-0">
                  <p class="text-xs font-semibold uppercase text-slate-500">Portable Desktop Tool</p>
                  <h1 class="mt-1 truncate text-xl font-semibold text-slate-950">{{ pageTitle }}</h1>
                  <p class="mt-1 truncate text-sm text-slate-500">{{ pageDescription }}</p>
                </div>
                <div class="flex shrink-0 items-center gap-2">
                  <span
                    class="inline-flex items-center rounded-md border px-2.5 py-1 text-sm font-medium"
                    :class="statusBadgeClass"
                  >
                    {{ appStore.statusText }}
                  </span>
                  <button
                    type="button"
                    class="inline-flex size-9 items-center justify-center rounded-lg border border-[var(--color-border)] bg-white text-slate-600 shadow-sm transition hover:border-slate-300 hover:text-slate-950"
                    title="刷新当前数据"
                    @click="reloadCurrentRoute"
                  >
                    <RefreshCw class="size-4" aria-hidden="true" />
                  </button>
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
  MessagesSquare,
  RefreshCw,
  Settings
} from "lucide-vue-next";
import {
  NConfigProvider,
  NGlobalStyle,
  NMessageProvider
} from "naive-ui";
import { naiveThemeOverrides } from "./vue/theme";
import { routes } from "./router";
import { useAppStore } from "./stores/app";
import { COLLECTION_RUN_FINISHED_EVENT } from "./backend";
import type { CollectionRunFinishedEvent } from "./types";

const route = useRoute();
const router = useRouter();
const queryClient = useQueryClient();
const appStore = useAppStore();
const routeRenderError = ref<string | null>(null);
const routeViewVersion = ref(0);
let unlistenCollectionRunFinished: (() => void) | null = null;

const iconByRouteName = {
  overview: LayoutDashboard,
  report: BarChart3,
  history: History,
  codexSessions: MessagesSquare,
  settings: Settings
} as const;

const navItems = computed(() => routes
  .filter((item) => item.name)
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
const routeViewKey = computed(() => `${route.fullPath}:${routeViewVersion.value}`);
const statusBadgeClass = computed(() => {
  if (appStore.statusTone === "success") return "border-blue-100 bg-blue-50 text-blue-700";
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

function reloadCurrentRoute(): void {
  void queryClient.invalidateQueries();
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
    queryClient.invalidateQueries({ queryKey: ["notification-status"] })
  ];
  void Promise.all(refreshes);
  appStore.setStatus(event.run.success ? "后台采集完成" : "后台采集失败", event.run.success ? "success" : "warning");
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
