<template>
  <div class="grid gap-4">
    <section class="grid gap-3">
      <section-header
        title="当前账号"
        description="来自 account/read，用于确认当前读取的是哪个 Codex 账号。"
      />

      <n-alert
        v-if="accountError"
        type="warning"
        title="账号信息读取失败"
        :show-icon="false"
      >
        {{ accountError }}
      </n-alert>

      <div
        v-if="accountBusy && !accountResult"
        class="rounded-lg border border-dashed border-slate-300 bg-white/70 px-4 py-8 text-center text-sm text-slate-500"
      >
        正在读取当前账号…
      </div>

      <article v-else-if="accountResult?.account" class="app-surface overflow-hidden">
        <div class="grid gap-3 px-4 py-4 sm:grid-cols-[minmax(0,1fr)_auto] sm:items-start">
          <div class="min-w-0">
            <span class="text-xs font-medium text-slate-400">email</span>
            <strong class="mt-1 block break-all text-base font-semibold text-slate-950">
              {{ accountResult.account.email ?? "未返回" }}
            </strong>
          </div>
          <span class="w-fit rounded-md bg-sky-50 px-2 py-1 text-xs font-semibold text-sky-700">
            Codex App Server
          </span>
        </div>

        <dl class="grid border-t border-slate-200 text-sm sm:grid-cols-2 lg:grid-cols-4">
          <div class="border-b border-slate-200 px-4 py-3 sm:border-r lg:border-b-0">
            <dt class="text-xs text-slate-400">type</dt>
            <dd class="mt-1 break-words font-medium text-slate-800">{{ accountResult.account.type ?? "未返回" }}</dd>
          </div>
          <div class="border-b border-slate-200 px-4 py-3 lg:border-b-0 lg:border-r">
            <dt class="text-xs text-slate-400">planType</dt>
            <dd class="mt-1 break-words font-medium text-slate-800">{{ accountResult.account.planType ?? "未返回" }}</dd>
          </div>
          <div class="border-b border-slate-200 px-4 py-3 sm:border-r sm:border-b-0">
            <dt class="text-xs text-slate-400">credentialSource</dt>
            <dd class="mt-1 break-words font-medium text-slate-800">{{ accountResult.account.credentialSource ?? "未返回" }}</dd>
          </div>
          <div class="px-4 py-3">
            <dt class="text-xs text-slate-400">requiresOpenaiAuth</dt>
            <dd class="mt-1 font-medium text-slate-800">{{ formatBoolean(accountResult.requiresOpenaiAuth) }}</dd>
          </div>
        </dl>
      </article>

      <div
        v-else-if="accountResult"
        class="rounded-lg border border-dashed border-slate-300 bg-white/70 px-4 py-8 text-center text-sm text-slate-500"
      >
        App Server 返回了空的 <code>account</code>。
      </div>
    </section>

    <section class="grid gap-3">
      <section-header
        title="账户 Token 活动"
        description="来自 account/usage/read；与 Backend 的工作区每日分析分开显示。"
      />

      <n-alert
        v-if="activityError"
        type="warning"
        title="账户 Token 活动读取失败"
        :show-icon="false"
      >
        {{ activityError }}
      </n-alert>

      <div
        v-if="activityBusy && !accountActivity"
        class="rounded-lg border border-dashed border-slate-300 bg-white/70 px-4 py-8 text-center text-sm text-slate-500"
      >
        正在读取账户 Token 活动…
      </div>

      <template v-else-if="accountActivity">
        <div v-if="accountActivity.summary" class="grid gap-3 sm:grid-cols-2 xl:grid-cols-5">
          <article class="app-surface px-4 py-3">
            <span class="text-xs text-slate-400">lifetimeTokens</span>
            <strong class="mt-1 block text-lg font-semibold tabular-nums text-slate-950">
              {{ formatInteger(accountActivity.summary.lifetimeTokens) }}
            </strong>
          </article>
          <article class="app-surface px-4 py-3">
            <span class="text-xs text-slate-400">peakDailyTokens</span>
            <strong class="mt-1 block text-lg font-semibold tabular-nums text-slate-950">
              {{ formatInteger(accountActivity.summary.peakDailyTokens) }}
            </strong>
          </article>
          <article class="app-surface px-4 py-3">
            <span class="text-xs text-slate-400">longestRunningTurnSec</span>
            <strong class="mt-1 block text-lg font-semibold tabular-nums text-slate-950">
              {{ formatInteger(accountActivity.summary.longestRunningTurnSec, " 秒") }}
            </strong>
          </article>
          <article class="app-surface px-4 py-3">
            <span class="text-xs text-slate-400">currentStreakDays</span>
            <strong class="mt-1 block text-lg font-semibold tabular-nums text-slate-950">
              {{ formatInteger(accountActivity.summary.currentStreakDays, " 天") }}
            </strong>
          </article>
          <article class="app-surface px-4 py-3">
            <span class="text-xs text-slate-400">longestStreakDays</span>
            <strong class="mt-1 block text-lg font-semibold tabular-nums text-slate-950">
              {{ formatInteger(accountActivity.summary.longestStreakDays, " 天") }}
            </strong>
          </article>
        </div>

        <div
          v-else
          class="rounded-lg border border-dashed border-slate-300 bg-white/70 px-4 py-5 text-sm text-slate-500"
        >
          服务未返回 <code>summary</code>。
        </div>

        <article class="app-surface overflow-hidden">
          <header class="border-b border-slate-200 px-4 py-3">
            <strong class="text-sm font-semibold text-slate-950">dailyUsageBuckets</strong>
            <p class="mt-1 text-xs text-slate-500">保持 App Server 返回顺序，不合并、不补齐日期。</p>
          </header>

          <div v-if="accountActivity.dailyUsageBuckets?.length" class="max-h-[32rem] overflow-auto">
            <table class="w-full border-collapse text-sm">
              <thead class="sticky top-0 bg-slate-50 text-left text-xs font-medium text-slate-500">
                <tr>
                  <th class="px-4 py-2">startDate</th>
                  <th class="px-4 py-2 text-right">tokens</th>
                </tr>
              </thead>
              <tbody>
                <tr
                  v-for="(bucket, index) in accountActivity.dailyUsageBuckets"
                  :key="`${bucket.startDate}:${index}`"
                  class="border-t border-slate-200"
                >
                  <td class="px-4 py-2.5 font-medium text-slate-700">{{ bucket.startDate }}</td>
                  <td class="px-4 py-2.5 text-right font-semibold tabular-nums text-slate-950">
                    {{ formatInteger(bucket.tokens) }}
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
          <div v-else class="px-4 py-6 text-center text-sm text-slate-500">
            {{ accountActivity.dailyUsageBuckets === null ? "服务未返回 dailyUsageBuckets。" : "dailyUsageBuckets 为空。" }}
          </div>
        </article>
      </template>
    </section>
  </div>
</template>

<script setup lang="ts">
import { NAlert } from "naive-ui";
import type { AccountTokenActivity, AppServerAccountReadResult } from "../../types";
import SectionHeader from "./SectionHeader.vue";

defineProps<{
  accountResult: AppServerAccountReadResult | null;
  accountActivity: AccountTokenActivity | null;
  accountError: string | null;
  activityError: string | null;
  accountBusy: boolean;
  activityBusy: boolean;
}>();

const integerFormatter = new Intl.NumberFormat("zh-CN", { maximumFractionDigits: 0 });

function formatInteger(value: number | null, suffix = ""): string {
  return value === null ? "未返回" : `${integerFormatter.format(value)}${suffix}`;
}

function formatBoolean(value: boolean | null): string {
  if (value === null) return "未返回";
  return value ? "true" : "false";
}
</script>
