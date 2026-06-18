# WHAM 响应体说明

最后核对日期：2026-06-18

这篇文档说明 Codex Usage Monitor 当前使用的两个 ChatGPT/Codex WHAM 响应体：

- `wham_usage`：`GET https://chatgpt.com/backend-api/wham/usage`
- `daily_workspace_usage`：`GET https://chatgpt.com/backend-api/wham/analytics/daily-workspace-usage-counts`

OpenAI 目前没有公开发布这些 ChatGPT `/backend-api/wham/...` 端点的响应体结构。
所以本文解释字段含义时会明确标注证据来源：

- **官方资料**：可以直接由 OpenAI 公开文档支持。
- **页面观测**：可以直接从用户提供的 Codex 分析页面截图中看到。
- **项目观测**：由本项目的探测记录、parser 或已存响应体形状确认，但不是 OpenAI 公开结构。
- **推断**：基于相邻字段、页面行为和产品语义做出的谨慎解释。

不要把“推断”字段当成稳定 API 契约。如果 parser 开始产生响应漂移警告，
需要同时更新本文和 `src-tauri/src/parsers.rs`。

## 官方资料参考

- [Codex 定价](https://developers.openai.com/codex/pricing)：Codex 包含在 ChatGPT
  计划内；本地消息和云任务共享 5 小时用量窗口；某些计划也可能有每周用量限制；
  Codex 用量仪表盘会显示当前限制；credits 可以在已包含额度
  之后扩展使用量，并按每百万 input、cached input、output token 价格计算。同一页面还说明了
  代码审查用量和累积的 rate-limit reset 机会。
- [OpenAI token 计数说明](https://help.openai.com/en/articles/4936856-what-are-tokens-and-how-do-i-count-them)：
  input tokens 是请求中的 token，output tokens 是模型生成响应中的 token，cached tokens
  是复用过的对话历史 token。
- [OpenAI usage API 参考](https://platform.openai.com/docs/api-reference/usage)：
  OpenAI 公开 usage API 里也有用量桶、`input_tokens`、`num_model_requests`、
  model 分组和 `group_by` 等概念。WHAM analytics 端点不是这个公开 API，
  但它的数据形状使用了相近的用量桶思路。
- [OpenAI prompt caching 说明](https://platform.openai.com/docs/guides/prompt-caching)：
  当 prompt caching 生效时，API 响应可以在用量元数据中暴露 cached token 数量。
- [OpenAI API rate limits 说明](https://platform.openai.com/docs/guides/rate-limits)：
  rate limits 是使用限制，被触发后需要等待再重试。WHAM 字段表示的是 ChatGPT/Codex
  产品额度，不是公开 API 的 RPM/TPM 限制，但 `allowed`、`limit_reached` 和 reset
  字段遵循同类 quota window 思路。

## Codex 分析页面截图交叉验证

用户提供的 Codex 分析页面截图截取于 2026-06-18，能看到这些和 WHAM 数据对应的产品层文案：

- 页面标题是 `Codex 分析`，包含 `使用情况` 和 `代码审查` 两个 tab。
- 顶部筛选包含 `7天`、`1个月`、`自定义`、`分组方式：天`。
- `余额` 区域说明 Codex 使用量会从共享 agent 使用限额中扣除，并展示：
  - `5 小时使用限额`
  - `每周使用限额`
  - 模型专属 `GPT-5.3-Codex-Spark 5 小时使用限额`
  - 模型专属 `GPT-5.3-Codex-Spark 每周使用限额`
  - `剩余额度`
  - `自动充值额度`
- `使用详情` 区域展示 `个人使用`，并按使用端/client 标签分组：
  `Desktop App`、`CLI`、`Extension`、`Uncategorized`。
- 同一使用页面还展示 `额度使用记录`，列名为 `日期`、`服务`、`已使用的额度`。
- `轮次` 图表可以在 `By model` / `By surface` 之间切换，并显示
  `gpt-5.4`、`gpt-5.5`、`gpt-5.4-mini` 这类 model label。
- `代码审查` tab 展示 code review 分析内容，例如 `问题数量`、`已审查的 PR 数量`、
  `按优先级划分的问题`、`Daily code review reactions`、
  `Daily code review feedback sentiment`。

这些截图加强了响应体字段和 UI 概念之间的映射：

- `rate_limit.primary_window` 对应 UI 中的 `5 小时使用限额`。
- `rate_limit.secondary_window` 对应 UI 中的 `每周使用限额`。
- `credits.balance` 对应 `剩余额度`。
- `clients[].client_id` 对应用量按使用端/client 分组的标签。
- `models[].model` 对应用量按模型分组的标签。
- `code_review_rate_limit` 属于 `代码审查` 产品区域。

## `wham_usage`

### 用途

`wham_usage` 是当前额度快照端点。应用用它驱动首页的 5h/7d 额度卡片、reset 时间，
以及周期采样形成的额度窗口趋势图。

官方 Codex 定价页说明：本地消息和云任务共享一个每 5 小时重置的用量窗口；
部分计划也可能存在每周用量限制。Codex 分析页面截图中能看到
`5 小时使用限额` 和 `每周使用限额`。在本项目观测到的响应体中，它们对应：

- `rate_limit.primary_window`：短窗口，通常 `limit_window_seconds = 18000`，即 5 小时。
- `rate_limit.secondary_window`：长窗口，通常 `limit_window_seconds = 604800`，即 7 天。

`primary` / `secondary` 是项目 parser 使用的标签，不是 OpenAI 公开文档里的字段名。

### 观测到的响应体形状

```jsonc
{
  "user_id": "user-...",             // 项目观测。用户标识；敏感。
  "account_id": "account-...",       // 项目观测。ChatGPT 账号/工作区 id；敏感。
  "email": "user@example.com",       // 项目观测。账号邮箱；敏感。
  "plan_type": "plus",               // 项目观测。ChatGPT/Codex 订阅计划标签。

  "rate_limit": {
    "allowed": true,                 // 项目观测。当前账号是否仍允许使用被计量的功能。
    "limit_reached": false,          // 项目观测。是否已有某个额度窗口耗尽。
    "primary_window": {
      "used_percent": 42.5,          // 项目观测。短窗口已消耗百分比。
      "limit_window_seconds": 18000, // 与官方 5 小时 Codex 用量窗口概念一致。
      "reset_after_seconds": 1234,   // 项目观测。从响应时间起，到窗口 reset 的剩余秒数。
      "reset_at": 1800000000         // 项目观测。reset 时间戳；parser 接受秒或毫秒。
    },
    "secondary_window": {
      "used_percent": 18.75,         // 项目观测。长窗口已消耗百分比。
      "limit_window_seconds": 604800,// 与官方每周 Codex limit 概念一致。
      "reset_after_seconds": 345600, // 项目观测。从响应时间起，到窗口 reset 的剩余秒数。
      "reset_at": 1800000000000      // 项目观测。reset 时间戳；parser 会归一化为毫秒。
    }
  },

  "code_review_rate_limit": {
    "...": "..."
  },

  "additional_rate_limits": [
    {
      "limit_name": "some_limit",    // 项目观测。服务端额度名称。
      "metered_feature": "feature",  // 项目观测。该额度对应的被计量功能。
      "rate_limit": {
        "...": "..."                 // 项目观测。和 `rate_limit` 同族的额度窗口对象。
      }
    }
  ],

  "credits": {
    "has_credits": true,             // 项目观测。账号是否有 credit 余额或 entitlement。
    "unlimited": false,              // 项目观测。credit entitlement 是否不受余额上限约束。
    "overage_limit_reached": false,  // 项目观测。spending/overage credit cap 是否已触达。
    "balance": 123.45,               // 项目观测。数值型剩余额度。
    "approx_local_messages": 10,     // 项目观测。估算剩余本地 Codex messages。
    "approx_cloud_messages": 3       // 项目观测。估算剩余云端 Codex tasks。
  },

  "spend_control": {
    "reached": false,                // 项目观测。spend control 是否已触达。
    "individual_limit": 100          // 项目观测。服务端配置的 individual spending limit。
  },

  "rate_limit_reached_type": null,   // 项目观测。当前阻塞使用的 limit 类型。
  "promo": null,                     // 项目观测。促销 entitlement 状态；应用未解析。
  "referral_beacon": null,           // 项目观测。推荐计划状态；应用未解析。
  "rate_limit_reset_credits": {
    "available_count": 0             // 项目观测。可用的 reset credits 数量。
  }
}
```

### 字段说明

| JSON 路径 | 含义 | 证据 | 应用行为 |
| --- | --- | --- | --- |
| `user_id` | 服务端用户标识。敏感；只适合多账号身份调试。 | 项目观测 | 当前不解析。除非明确调试，否则避免存储原始值。 |
| `account_id` | ChatGPT 账号/工作区标识。敏感。 | 项目观测 | 当前不解析。如果后续需要身份信息，应优先存本地 hash。 |
| `email` | 账号邮箱。属于敏感 PII。 | 项目观测 | 当前不解析。避免存储原始值。 |
| `plan_type` | ChatGPT/Codex 计划类型，例如 Free/Plus/Pro/Business/Edu/Enterprise。 | 计划名称来自官方资料；字段来自项目观测 | 当前不解析。可用于诊断。 |
| `rate_limit` | 当前 Codex 主用量额度状态。 | 官方概念；项目观测结构 | 解析为额度窗口。 |
| `rate_limit.allowed` | 服务端额度决策是否允许继续使用。 | 根据字段名和相邻额度字段推断 | 当前不解析。未来可用于阻塞状态 UI。 |
| `rate_limit.limit_reached` | 是否已有主额度窗口耗尽。 | 官方概念；项目观测字段 | 当前不解析。现有 UI 从 `used_percent` 推导剩余量。 |
| `rate_limit.primary_window` | 短额度窗口；当 `limit_window_seconds` 为 `18000` 时表示 5h；UI 显示为 `5 小时使用限额`。 | 官方 5h window 概念；页面观测；项目观测映射 | 解析为 `window_key = "primary"`。 |
| `rate_limit.secondary_window` | 长额度窗口；当 `limit_window_seconds` 为 `604800` 时表示 7d；UI 显示为 `每周使用限额`。 | 官方 weekly limit 概念；页面观测；项目观测映射 | 解析为 `window_key = "secondary"`。 |
| `*.used_percent` | 该额度窗口已消耗百分比。应用用 `100 - used_percent` 计算剩余百分比，并做 clamp。 | 项目观测 | 直接解析并用于图表。 |
| `*.limit_window_seconds` | 窗口持续时间，单位秒。`18000` = 5 小时；`604800` = 7 天。 | 官方 5h/每周概念；项目观测值 | 解析后用于标签和窗口时间域。 |
| `*.reset_after_seconds` | 相对响应时间的 reset 倒计时，单位秒。 | 项目观测 | 解析后用于展示。 |
| `*.reset_at` | 绝对 reset 时间戳。观测中可能是 Unix 秒或毫秒；parser 会归一化为 `reset_at_ms`。 | 项目观测 | 解析并归一化。 |
| `code_review_rate_limit` | Codex 代码审查功能的额度对象。官方资料说明了代码审查用量；截图中也有单独的 `代码审查` tab。具体嵌套结构还不是应用当前拥有的契约。 | 官方概念；页面观测；项目观测字段 | 当前不解析。 |
| `additional_rate_limits[]` | 其他被计量功能的额度列表，每一项带功能名和额度对象。 | 项目观测 | 当前不解析。 |
| `additional_rate_limits[].limit_name` | 服务端额度名称。 | 项目观测 | 当前不解析。 |
| `additional_rate_limits[].metered_feature` | 该额度约束的功能。 | 项目观测 | 当前不解析。 |
| `additional_rate_limits[].rate_limit` | 该功能的额度状态。 | 项目观测 | 当前不解析。 |
| `credits` | Codex 使用的 credit 余额/权益状态。UI 显示 `剩余额度`；官方 Codex 定价说明部分使用量可通过 credits 扩展，但没有公开这个响应体结构。 | 官方概念；页面观测；项目观测结构 | 当前不解析。 |
| `credits.has_credits` | 账号是否有 credit 权益或余额。 | 推断 | 当前不解析。 |
| `credits.unlimited` | credit 权益是否近似无限。 | 推断 | 当前不解析。 |
| `credits.overage_limit_reached` | overage/spend cap 是否阻止更多使用。 | 推断 | 当前不解析。 |
| `credits.balance` | 数值型剩余额度；UI 标签是 `剩余额度`。该端点没有公开说明单位。 | 页面观测；项目观测字段 | 当前不解析。 |
| `credits.approx_local_messages` | 估算剩余本地 Codex messages。官方资料区分本地消息和云任务。 | 官方概念；项目观测字段 | 当前不解析。 |
| `credits.approx_cloud_messages` | 估算剩余 Codex 云任务。 | 官方概念；项目观测字段 | 当前不解析。 |
| `spend_control` | 账号 spend-control 状态。 | 项目观测 | 当前不解析。 |
| `spend_control.reached` | spend control 是否已经阻止更多使用。 | 推断 | 当前不解析。 |
| `spend_control.individual_limit` | 单用户 spending/control 限制。该端点未公开说明单位。 | 推断 | 当前不解析。 |
| `rate_limit_reached_type` | 达到额度时服务端返回的原因/类型。 | 项目观测 | 当前不解析。 |
| `promo` | 促销权益状态。具体形状不是应用当前拥有的契约。 | 项目观测 | 当前不解析。 |
| `referral_beacon` | 推荐计划状态。具体形状不是应用当前拥有的契约。 | 项目观测 | 当前不解析。 |
| `rate_limit_reset_credits.available_count` | 可用的累积 reset credits 数量。官方资料提到累积的 rate-limit reset 机会，但没有公开这个响应体结构。 | 官方概念；项目观测字段 | 当前不解析。 |

## `daily_workspace_usage`

### 用途

`daily_workspace_usage` 是每日分析数据端点。应用用它生成 API 原生范围 daily 图、报表、
client 拆分、model 活动，以及本地 token/cost 估算。

Codex 分析页面截图把这类数据展示在 `使用详情` 区域：个人每日用量可以按
使用端/client 分组（`Desktop App`、`CLI`、`Extension`、`Uncategorized`），
`轮次` 图也可以在 `By model` 和 `By surface` 之间切换。

该端点接受：

```text
start_date=YYYY-MM-DD
end_date=YYYY-MM-DD
```

项目探测显示：`end_date` 表现得像已完成每日行的排他上界；
364 天范围请求成功；365 天日期差会返回
`400 {"detail":"Date range must be between 1 and 365 days."}`。
这些范围行为是项目观测，不是 OpenAI 公开契约。

### 观测到的响应体形状

```jsonc
{
  "data": [
    {
      "date": "2026-06-17",          // 项目观测。该每日行对应的 usage date。
      "totals": {
        "users": 1,                  // 项目观测。该聚合中包含的去重用户数。
        "threads": 2,                // 项目观测。conversation/thread 数量。
        "turns": 3,                  // 项目观测。user/model interaction turns 数量。
        "credits": 4.5,              // 项目观测。Codex credit 消耗，不是公开 API dollar cost。
        "uncached_text_input_tokens": 100,
        "cached_text_input_tokens": 50,
        "text_output_tokens": 25,
        "text_total_tokens": 175
      },
      "clients": [
        {
          "client_id": "codex",      // 项目观测。产生用量的产品/client/使用端。
          "users": 1,
          "threads": 2,
          "turns": 3,
          "credits": 4,
          "uncached_text_input_tokens": 10,
          "cached_text_input_tokens": 5,
          "text_output_tokens": 2,
          "text_total_tokens": 17
        }
      ],
      "models": [
        {
          "model": "gpt-5.5",        // 项目观测。该 row 使用的 model label。
          "users": 1,
          "threads": 2,
          "turns": 3,
          "credits": 4
        }
      ]
    }
  ],
  "group_by": ["date"]               // 项目观测。服务端分组元数据；应用当前不解析。
}
```

### 字段说明

| JSON 路径 | 含义 | 证据 | 应用行为 |
| --- | --- | --- | --- |
| `data` | daily usage rows 数组。 | 项目观测 | parser 要求存在；缺失或不是数组会发 warning 并返回空 rows。 |
| `data[].date` | 每日行的日期键，格式为 `YYYY-MM-DD`。 | 项目观测 | 必需；没有 date 的行会被跳过。 |
| `data[].totals` | 当天整体聚合计数。 | 项目观测 | 会解析；如果缺失，parser 会 fallback 到 row-level fields。 |
| `data[].totals.users` | 该聚合中计入的去重用户数。 | 项目观测/基于 analytics 惯例推断 | 解析为整数。 |
| `data[].totals.threads` | 该聚合中计入的 conversation threads 数量。 | 项目观测/推断 | 解析为整数。 |
| `data[].totals.turns` | 该聚合中计入的 interaction turns 数量。 | 项目观测/推断 | 解析为整数。 |
| `data[].totals.credits` | 该聚合消耗的 Codex credits。它不是公开 API dollar cost。 | 官方 Codex credit 概念；项目观测字段 | 解析为浮点数；应用可用本地设置另行换算 API-equivalent cost。 |
| `data[].totals.uncached_text_input_tokens` | 未从 prompt cache 命中的 input text tokens。官方资料把 input tokens 定义为请求里的 token。 | 官方 token 概念；项目观测字段 | 解析为整数。 |
| `data[].totals.cached_text_input_tokens` | 从 cache 复用的 input text tokens。官方资料把 cached tokens 定义为复用 token。 | 官方 token 概念；项目观测字段 | 解析为整数。 |
| `data[].totals.text_output_tokens` | 响应生成出的 text tokens。 | 官方 token 概念；项目观测字段 | 解析为整数。 |
| `data[].totals.text_total_tokens` | 该 row 的 text token 总量。parser 测试中的观测关系是 `100 + 50 + 25 = 175`。 | 项目观测 | 解析为整数，并作为主要 chart/report token total。 |
| `data[].clients` | 同一每日行中按 client 或使用端拆分的数据。UI 中展示 `Desktop App`、`CLI`、`Extension`、`Uncategorized` 等使用端标签。 | 页面观测；项目观测字段 | 可选；不是数组会发警告。 |
| `data[].clients[].client_id` | 产生用量的产品/client/使用端标签。 | 页面观测；项目观测字段 | client row 必需；缺失会归一化为 `unknown`。 |
| `data[].clients[].users` | 该 client/date 下的去重用户数。 | 项目观测/推断 | 解析为整数。 |
| `data[].clients[].threads` | 该 client/date 下的 thread 数量。 | 项目观测/推断 | 解析为整数。 |
| `data[].clients[].turns` | 该 client/date 下的 turn 数量。 | 项目观测/推断 | 解析为整数。 |
| `data[].clients[].credits` | 该 client/date 下消耗的 credits。 | 项目观测 | 解析为浮点数。 |
| `data[].clients[].uncached_text_input_tokens` | 该 client/date 下的 uncached input tokens。 | 官方 token 概念；项目观测字段 | 解析为整数。 |
| `data[].clients[].cached_text_input_tokens` | 该 client/date 下的 cached input tokens。 | 官方 token 概念；项目观测字段 | 解析为整数。 |
| `data[].clients[].text_output_tokens` | 该 client/date 下的 output tokens。 | 官方 token 概念；项目观测字段 | 解析为整数。 |
| `data[].clients[].text_total_tokens` | 该 client/date 下的 text token 总量。 | 项目观测 | 解析为整数。 |
| `data[].models` | 同一每日行中按模型拆分的数据。UI 的 `轮次` 图有 `By model` 模式。 | 页面观测；项目观测字段 | 可选；不是数组会发警告。 |
| `data[].models[].model` | 该 model 聚合的 model label，例如截图中的 `gpt-5.4`、`gpt-5.5`、`gpt-5.4-mini`。 | 官方概念；页面观测；项目观测字段 | model row 必需；缺失会归一化为 `unknown`。 |
| `data[].models[].users` | 该 model/date 下的去重用户数。 | 项目观测/推断 | 解析为整数。 |
| `data[].models[].threads` | 该 model/date 下的 thread 数量。 | 项目观测/推断 | 解析为整数。 |
| `data[].models[].turns` | 该 model/date 下的 turn 数量。 | 项目观测/推断 | 解析为整数。 |
| `data[].models[].credits` | 该 model/date 下消耗的 credits。 | 项目观测 | 解析为浮点数。 |
| `group_by` | 服务端用于该响应的分组维度。OpenAI 公开 usage API 也有类似的 `group_by` 概念。 | 官方概念；项目观测字段 | 当前不解析。 |

## Parser 拥有的归一化

原始响应会和归一化字段分开存储。parser v1 目前只归一化应用需要的字段：

```text
wham_usage@1
  windows[]
    window_key
    used_percent
    limit_window_seconds
    reset_at
    reset_at_ms
    reset_after_seconds

daily_workspace_usage@1
  rows[]
    date
    totals
    clients[]
    models[]
```

需要注意的 parser 行为：

- `reset_at` 可能以秒或毫秒返回。parser 会把小于 `10_000_000_000` 的正值按秒处理并转成毫秒。
- `daily_workspace_usage.data[]` rows 会按 `date` 排序。
- daily `totals` 缺失时会 fallback 到 row-level fields，增强兼容性。
- `client_id` 或 `model` 缺失时会归一化为 `unknown`。
- 高层结构缺失会产生 parser 警告，但不会阻止原始响应存储。

## 敏感性

`wham_usage` 可能包含身份数据（`user_id`、`account_id`、`email`）以及当前 quota/credit
状态。`daily_workspace_usage` 包含按日期、client、model 拆分的详细使用历史。raw body
应当被视为仅限本地诊断的数据；如果要复制到 issue、日志或遥测中，必须先做脱敏。
