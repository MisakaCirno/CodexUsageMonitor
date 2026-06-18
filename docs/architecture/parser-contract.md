# Parser 契约

parser 层负责把端点原始 JSON 转换为稳定的领域数据。它不负责 UI 文案、图表几何、
价格换算或额度估算。

带注释的原始响应示例和字段含义说明见
[`wham-response-bodies.md`](wham-response-bodies.md)。

## 职责

- 读取已知端点的响应体形状。
- 将字段名归一化为前端/Rust API 模型使用的 camelCase。
- 将直接来自 API 的值保留为解析字段。
- 在有用时归一化时间戳，例如 `reset_at_ms`。
- 当关键高层字段缺失或类型不对时发出 parser 警告。
- 给每个端点样本绑定 parser 名称和 parser 版本。

## 非职责

- 计算 30 天合计。
- 通过 `100 - used_percent` 计算剩余百分比。
- 估算每周 token 额度。
- 将 Codex 用量换算为 API 等价成本。
- 选择 UI 文案、卡片分组、图表颜色或图表尺寸。

这些逻辑属于 `DerivedMetricEngine` 或 UI/view-model 层。

## 当前解析模型

### `wham_usage@1`

```text
ParsedEndpointData::WhamUsage
  windows[]
    window_key
    used_percent
    limit_window_seconds
    reset_at
    reset_at_ms
    reset_after_seconds
```

### `daily_workspace_usage@1`

```text
ParsedEndpointData::DailyWorkspaceUsage
  rows[]
    date
    totals
      users
      threads
      turns
      credits
      uncached_text_input_tokens
      cached_text_input_tokens
      text_output_tokens
      text_total_tokens
    clients[]
      client_id
      totals
    models[]
      model
      totals
        users
        threads
        turns
        credits
```

## 警告策略

parser 警告是可恢复信号，不应该阻止原始响应存储。

例子：

- `missing_data`：daily workspace 响应没有 `data` 数组。
- `data_not_array`：`data` 存在，但不是数组。
- `missing_rate_limit`：wham usage 响应没有 `rate_limit` 对象。
- `missing_rate_limit_window`：某个预期的额度窗口缺失。
- `missing_daily_date`：每日行没有可作为键的 date，因此会被跳过。

历史数据库应该把警告持久化到 `parser_warnings`。

`SnapshotProjector` 负责持久化警告。parser 只负责发出警告；
它不打开数据库，也不选择存储 key。
