import { createRouter, createWebHashHistory, type RouteRecordRaw } from "vue-router";
import HistoryView from "../views/HistoryView.vue";
import OverviewView from "../views/OverviewView.vue";
import ReportView from "../views/ReportView.vue";
import SettingsView from "../views/SettingsView.vue";

export const routes: RouteRecordRaw[] = [
  {
    path: "/",
    redirect: "/overview"
  },
  {
    path: "/overview",
    name: "overview",
    component: OverviewView,
    meta: {
      label: "用量概览",
      description: "当前额度、近期消耗、接口状态"
    }
  },
  {
    path: "/report",
    name: "report",
    component: ReportView,
    meta: {
      label: "每日分析",
      description: "按天汇总、趋势和导出"
    }
  },
  {
    path: "/history",
    name: "history",
    component: HistoryView,
    meta: {
      label: "采集历史",
      description: "快照、采集日志和重放"
    }
  },
  {
    path: "/settings",
    name: "settings",
    component: SettingsView,
    meta: {
      label: "设置",
      description: "采集、通知、路径和套餐"
    }
  }
];

export const router = createRouter({
  history: createWebHashHistory(),
  routes
});
