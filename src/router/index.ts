import { createRouter, createWebHashHistory, type RouteRecordRaw } from "vue-router";

export const routes: RouteRecordRaw[] = [
  {
    path: "/",
    redirect: "/overview"
  },
  {
    path: "/overview",
    name: "overview",
    component: () => import("../views/OverviewView.vue"),
    meta: {
      label: "用量概览",
      description: "当前账号、额度与 Token 活动"
    }
  },
  {
    path: "/report",
    name: "report",
    component: () => import("../views/ReportView.vue"),
    meta: {
      label: "每日分析",
      description: "按天汇总、趋势和导出"
    }
  },
  {
    path: "/history",
    name: "history",
    component: () => import("../views/HistoryView.vue"),
    meta: {
      label: "采集历史",
      description: "快照、采集日志和重放"
    }
  },
  {
    path: "/codex-sessions",
    name: "codexSessions",
    component: () => import("../views/CodexSessionsView.vue"),
    meta: {
      label: "本地对话",
      description: "Codex 会话、token 与工具/API 调用",
      contentWidth: "full"
    }
  },
  {
    path: "/settings",
    name: "settings",
    component: () => import("../views/SettingsView.vue"),
    meta: {
      label: "设置",
      description: "采集、通知、路径和套餐"
    }
  },
  {
    path: "/mini",
    name: "mini",
    component: () => import("../views/MiniWindowView.vue"),
    meta: {
      label: "迷你额度",
      description: "5h 与 7d 当前额度",
      navigation: false,
      layout: "mini"
    }
  }
];

export const router = createRouter({
  history: createWebHashHistory(),
  routes
});
