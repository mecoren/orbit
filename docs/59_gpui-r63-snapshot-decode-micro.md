# 59 GPUI R63 切片 3：快照快通道非空列直读微优化（2026-12-24）

> **范围**：`crates/orbit-core/src/db/snapshot_fast.rs`。
> **目的**：在切片 1 的快照快通道基础上，去掉非空列逐列 `sqlite3_column_type` 的
> 重复 FFI 调用，减少 20k 行 × 19 列热路径的解码开销；可空列仍保留 NULL 判定。

## 一、实现

- 迁移 DDL 保证 `id/title/priority/status/done/repeat_mode/percent_done/position/is_favorite/is_deleted/created_at/updated_at`
  为 NOT NULL：`decode_row` 对这些列直接 `sqlite3_column_int64 / sqlite3_column_double / text_value`，
  不再逐列调用 `sqlite3_column_type` + 值读取两次 FFI；可空列（`description/project_id/done_at/due_date/start_date/my_day_date/duration_minutes`）保持
  `is_null` 判定。
- 标签投影同为非空列直读（`task_id/id` 直接 `sqlite3_column_int64`，`title/hex_color` 走 `text_value`）。
- 删除不再使用的 `req_i64 / req_i32 / req_f64 / req_text` 辅助；`text_value` 仍做 UTF-8 校验，
  非法字节返回 `Err` 由调用方回落通用通道；等价性单测（任务 19 列 / 标签投影 / 连接复用）全绿。
- 说明：本机 release 探针两次采样受宿主负载影响（tasks 24–45ms 波动、`load_snapshot` 33–35ms 与
  切片 1 基线同档），**不宣称显著收益**；保留改动因为逻辑更简、FFI 调用更少且语义等价。

## 二、验证

- `cargo test --offline -p orbit-core --lib snapshot_fast`：**3 passed**（等价/连接复用/标签投影）。
- GPUI：`check --bins --examples` 0；`clippy --lib -- -D warnings` 0。
- release 探针（临时 `examples/probe_snapshot3`，已删除）：`tasks_fast` 24–31ms、`labels` 9.8–11.2ms、
  `load_snapshot` 33–35ms（warm；宿主抖动大，仅作记录）。

## 三、边界

1. 依赖迁移 DDL 的 NOT NULL 约束；若未来新增可空列，必须同步将列从直读名单移到 `opt_*`。
2. 本次改动后未重新打 release exe / NSIS（仍为 R62 收口产物 `e257459e` 构建）。
3. 其他既有边界沿用。
