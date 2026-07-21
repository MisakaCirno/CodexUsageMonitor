<template>
  <main
    class="mini-window"
    data-tauri-drag-region
    aria-label="Codex 当前额度"
    @contextmenu="handleContextMenu"
  >
    <mini-quota-display
      class="mini-window-display"
      :display-mode="displayStyle"
      :windows="visibleWindowCards"
      :content-padding-px="miniWindowSettings.contentPaddingPx"
      :border-radius-px="miniWindowSettings.borderRadiusPx"
    />

    <span
      v-for="handle in resizeHandles"
      :key="handle.direction"
      class="resize-handle"
      :class="`resize-handle--${handle.edge}`"
      aria-hidden="true"
      @mousedown.left.stop.prevent="startResize(handle.direction)"
    ></span>
  </main>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useQuery } from "@tanstack/vue-query";
import { isTauri } from "@tauri-apps/api/core";
import { LogicalSize } from "@tauri-apps/api/dpi";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { CheckMenuItem, Menu, MenuItem, PredefinedMenuItem } from "@tauri-apps/api/menu";
import { getCurrentWindow } from "@tauri-apps/api/window";
import * as backend from "../backend";
import {
  miniWindowMinimumSize,
  miniWindowRecommendedSize,
  visibleMiniQuotaWindows
} from "../miniWindow";
import MiniQuotaDisplay from "../vue/MiniQuotaDisplay.vue";
import type {
  AppSettings,
  MiniWindowDisplayMode,
  MiniWindowSettings
} from "../types";

type ResizeDirection =
  | "East"
  | "North"
  | "NorthEast"
  | "NorthWest"
  | "South"
  | "SouthEast"
  | "SouthWest"
  | "West";

const STYLE_STORAGE_KEY = "codex-usage-monitor:mini-window:display-style";
const SETTINGS_UPDATED_EVENT = "settings-updated";
const DEFAULT_MINI_WINDOW_SETTINGS: MiniWindowSettings = {
  enabled: false,
  displayMode: "ring",
  contentPaddingPx: 2,
  borderRadiusPx: 6,
  positionX: null,
  positionY: null,
  width: null,
  height: null
};

const resizeHandles: Array<{ direction: ResizeDirection; edge: string }> = [
  { direction: "North", edge: "north" },
  { direction: "NorthEast", edge: "north-east" },
  { direction: "East", edge: "east" },
  { direction: "SouthEast", edge: "south-east" },
  { direction: "South", edge: "south" },
  { direction: "SouthWest", edge: "south-west" },
  { direction: "West", edge: "west" },
  { direction: "NorthWest", edge: "north-west" }
];

const legacyDisplayStyle = readLegacyDisplayStyle();
const displayStyle = ref<MiniWindowDisplayMode>(legacyDisplayStyle ?? "ring");
const miniWindowSettings = ref<MiniWindowSettings>({
  ...DEFAULT_MINI_WINDOW_SETTINGS,
  displayMode: displayStyle.value
});
let contextMenu: Menu | null = null;
let contextMenuPromise: Promise<void> | null = null;
let styleMenuItems: Record<MiniWindowDisplayMode, CheckMenuItem> | null = null;
let unlistenSettings: UnlistenFn | null = null;
let disposed = false;

const summaryQuery = useQuery({
  queryKey: ["mini-usage"],
  queryFn: backend.getMiniUsage,
  staleTime: 10_000,
  refetchOnWindowFocus: true
});

const visibleWindowCards = computed(() => visibleMiniQuotaWindows(
  summaryQuery.data.value?.windows ?? [],
  summaryQuery.data.value?.quotaMode
));

watch(
  [
    displayStyle,
    () => visibleWindowCards.value.length,
    () => miniWindowSettings.value.contentPaddingPx
  ],
  () => void updateMinimumSize().catch((error: unknown) => {
    console.error("Failed to update mini window minimum size", error);
  }),
  { immediate: true }
);

onMounted(() => {
  document.documentElement.classList.add("mini-window-html");
  document.body.classList.add("mini-window-body");
  document.addEventListener("contextmenu", suppressDefaultContextMenu);

  if (isTauri()) {
    void listen<AppSettings>(SETTINGS_UPDATED_EVENT, (event) => {
      void applyMiniWindowSettings(event.payload.miniWindow, true, false).catch((error: unknown) => {
        console.error("Failed to apply mini window settings", error);
      });
    }).then((unlisten) => {
      if (disposed) {
        unlisten();
      } else {
        unlistenSettings = unlisten;
      }
    }).catch((error: unknown) => {
      console.error("Failed to listen for mini window settings", error);
    });
    void createContextMenu().catch((error: unknown) => {
      console.error("Failed to create mini window context menu", error);
    });
    void loadMiniWindowSettings();
  }
});

onBeforeUnmount(() => {
  disposed = true;
  document.documentElement.classList.remove("mini-window-html");
  document.body.classList.remove("mini-window-body");
  document.removeEventListener("contextmenu", suppressDefaultContextMenu);
  unlistenSettings?.();
  if (contextMenu) void contextMenu.close();
});

function readLegacyDisplayStyle(): MiniWindowDisplayMode | null {
  const stored = window.localStorage.getItem(STYLE_STORAGE_KEY);
  return stored === "ring" || stored === "horizontal" || stored === "vertical" ? stored : null;
}

async function loadMiniWindowSettings(): Promise<void> {
  try {
    const state = await backend.getSettings();
    if (legacyDisplayStyle) {
      const migrated = await backend.saveMiniWindowMode(legacyDisplayStyle);
      window.localStorage.removeItem(STYLE_STORAGE_KEY);
      await applyMiniWindowSettings(migrated, true, true);
      return;
    }
    await applyMiniWindowSettings(
      state.settings.miniWindow,
      true,
      state.settings.miniWindow.width === null || state.settings.miniWindow.height === null
    );
  } catch (error) {
    console.error("Failed to load mini window settings", error);
  }
}

async function applyMiniWindowSettings(
  settings: MiniWindowSettings,
  resizeWhenModeChanges: boolean,
  forceRecommendedSize: boolean
): Promise<void> {
  const modeChanged = displayStyle.value !== settings.displayMode;
  const paddingDelta = settings.contentPaddingPx - miniWindowSettings.value.contentPaddingPx;
  miniWindowSettings.value = { ...settings };
  displayStyle.value = settings.displayMode;
  await syncStyleMenuChecks();
  if (forceRecommendedSize || (modeChanged && resizeWhenModeChanges)) {
    await resizeForStyle(settings.displayMode);
  } else if (paddingDelta !== 0) {
    await resizeForPaddingDelta(paddingDelta);
  }
}

function suppressDefaultContextMenu(event: MouseEvent): void {
  event.preventDefault();
}

function createContextMenu(): Promise<void> {
  if (contextMenu) return Promise.resolve();
  if (!contextMenuPromise) {
    contextMenuPromise = buildContextMenu().finally(() => {
      contextMenuPromise = null;
    });
  }
  return contextMenuPromise;
}

async function buildContextMenu(): Promise<void> {
  const ring = await CheckMenuItem.new({
    id: "mini-style-ring",
    text: "圆环",
    checked: displayStyle.value === "ring",
    action: () => void selectDisplayStyle("ring")
  });
  const horizontal = await CheckMenuItem.new({
    id: "mini-style-horizontal",
    text: "横向迷你条",
    checked: displayStyle.value === "horizontal",
    action: () => void selectDisplayStyle("horizontal")
  });
  const vertical = await CheckMenuItem.new({
    id: "mini-style-vertical",
    text: "竖向迷你条",
    checked: displayStyle.value === "vertical",
    action: () => void selectDisplayStyle("vertical")
  });
  const separator = await PredefinedMenuItem.new({ item: "Separator" });
  const resetSize = await MenuItem.new({
    id: "mini-reset-size",
    text: "恢复推荐大小",
    action: () => void resizeForStyle(displayStyle.value)
  });
  const hide = await MenuItem.new({
    id: "mini-hide",
    text: "隐藏悬浮窗",
    action: () => void backend.hideMiniWindow()
  });

  styleMenuItems = { ring, horizontal, vertical };
  contextMenu = await Menu.new({ items: [ring, horizontal, vertical, separator, resetSize, hide] });
}

async function handleContextMenu(event: MouseEvent): Promise<void> {
  event.preventDefault();
  if (!isTauri()) return;
  try {
    await createContextMenu();
    await syncStyleMenuChecks();
    await contextMenu?.popup(undefined, getCurrentWindow());
  } catch (error) {
    console.error("Failed to open mini window context menu", error);
  }
}

async function syncStyleMenuChecks(): Promise<void> {
  if (!styleMenuItems) return;
  await Promise.all((Object.entries(styleMenuItems) as Array<[MiniWindowDisplayMode, CheckMenuItem]>).map(
    ([style, item]) => item.setChecked(style === displayStyle.value)
  ));
}

async function selectDisplayStyle(style: MiniWindowDisplayMode): Promise<void> {
  displayStyle.value = style;
  miniWindowSettings.value = { ...miniWindowSettings.value, displayMode: style };
  await syncStyleMenuChecks();
  await resizeForStyle(style);
  try {
    const settings = await backend.saveMiniWindowMode(style);
    miniWindowSettings.value = settings;
    window.localStorage.removeItem(STYLE_STORAGE_KEY);
  } catch (error) {
    console.error("Failed to save mini window mode", error);
  }
}

async function resizeForStyle(style: MiniWindowDisplayMode): Promise<void> {
  if (!isTauri()) return;
  const size = miniWindowRecommendedSize(
    style,
    visibleWindowCards.value.length,
    miniWindowSettings.value.contentPaddingPx
  );
  await getCurrentWindow().setSize(new LogicalSize(size.width, size.height));
}

async function resizeForPaddingDelta(paddingDelta: number): Promise<void> {
  if (!isTauri()) return;
  const miniWindow = getCurrentWindow();
  const [physicalSize, scaleFactor] = await Promise.all([
    miniWindow.innerSize(),
    miniWindow.scaleFactor()
  ]);
  const logicalWidth = physicalSize.width / scaleFactor;
  const logicalHeight = physicalSize.height / scaleFactor;
  const sizeDelta = paddingDelta * 2;
  await miniWindow.setSize(new LogicalSize(
    Math.round(logicalWidth + sizeDelta),
    Math.round(logicalHeight + sizeDelta)
  ));
}

async function updateMinimumSize(): Promise<void> {
  if (!isTauri()) return;
  const size = miniWindowMinimumSize(
    displayStyle.value,
    visibleWindowCards.value.length,
    miniWindowSettings.value.contentPaddingPx
  );
  await getCurrentWindow().setMinSize(new LogicalSize(size.width, size.height));
}

function startResize(direction: ResizeDirection): void {
  if (!isTauri()) return;
  void getCurrentWindow().startResizeDragging(direction);
}

</script>

<style scoped>
.mini-window {
  cursor: move;
  height: 100vh;
  position: relative;
  width: 100vw;
}

.mini-window-display {
  height: 100%;
  pointer-events: none;
  width: 100%;
}

.resize-handle {
  position: absolute;
  z-index: 2;
}

.resize-handle--north,
.resize-handle--south {
  cursor: ns-resize;
  height: 5px;
  left: 9px;
  right: 9px;
}

.resize-handle--north { top: 0; }
.resize-handle--south { bottom: 0; }

.resize-handle--east,
.resize-handle--west {
  bottom: 9px;
  cursor: ew-resize;
  top: 9px;
  width: 5px;
}

.resize-handle--east { right: 0; }
.resize-handle--west { left: 0; }

.resize-handle--north-east,
.resize-handle--north-west,
.resize-handle--south-east,
.resize-handle--south-west {
  height: 10px;
  width: 10px;
}

.resize-handle--north-east { cursor: nesw-resize; right: 0; top: 0; }
.resize-handle--north-west { cursor: nwse-resize; left: 0; top: 0; }
.resize-handle--south-east { bottom: 0; cursor: nwse-resize; right: 0; }
.resize-handle--south-west { bottom: 0; cursor: nesw-resize; left: 0; }
</style>
