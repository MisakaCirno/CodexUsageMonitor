import { createApp, h, shallowRef } from "vue";
import { NConfigProvider, NGlobalStyle } from "naive-ui";
import OverviewPanel from "./OverviewPanel.vue";
import { naiveThemeOverrides } from "./theme";
import type { DashboardResult } from "../types";

export type OverviewAppHandle = {
  setDashboard(result: DashboardResult): void;
  setFatalError(message: string): void;
  clear(): void;
};

export function mountOverviewApp(target: HTMLElement): OverviewAppHandle {
  const result = shallowRef<DashboardResult | null>(null);
  const fatalError = shallowRef<string | null>(null);
  const app = createApp({
    render: () => h(NConfigProvider, { themeOverrides: naiveThemeOverrides }, () => [
      h(NGlobalStyle),
      h(OverviewPanel, { result: result.value, fatalError: fatalError.value })
    ])
  });

  app.mount(target);

  return {
    setDashboard(nextResult) {
      fatalError.value = null;
      result.value = nextResult;
    },
    setFatalError(message) {
      result.value = null;
      fatalError.value = message;
    },
    clear() {
      result.value = null;
      fatalError.value = null;
    }
  };
}
