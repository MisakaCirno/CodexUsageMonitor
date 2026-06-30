import { defineStore } from "pinia";
import type { LocaleCode } from "../types";

type AppStatusTone = "default" | "info" | "success" | "warning" | "error";

export const useAppStore = defineStore("app", {
  state: () => ({
    locale: "zh-CN" as LocaleCode,
    statusText: "就绪",
    statusTone: "default" as AppStatusTone
  }),
  actions: {
    setLocale(locale: string | null | undefined) {
      this.locale = locale === "en-US" ? "en-US" : "zh-CN";
    },
    setStatus(text: string, tone: AppStatusTone = "default") {
      this.statusText = text;
      this.statusTone = tone;
    }
  }
});
