# ADR 0014：CMP 壳数据层的 Rust 核心边界

- 状态：Accepted（2026-12-14）
- 相关：`apps/mobile-cmp`、`crates/orbit-core`、`crates/orbit-flutter`、`apps/mobile-flutter`
- 触发：CMP vs Flutter 对比评估 P0-1「Rust 桥可行性 spike + 契约夹具/ADR」

## 背景

Flutter 移动端通过 `flutter_rust_bridge` 直接调用 `orbit-core`，业务（CRUD、重复规则、
同步、备份、迁移、加密、附件）只有一份 Rust 实现。CMP 壳目前的 `OrbitRepository`
是 Kotlin 本地 JSON 仓库，DTO 语义对齐 Flutter DTO，但字段名、时间单位、序列化形状
并不一致：

| 维度 | Flutter / Rust 核心 | CMP Kotlin 仓库 |
| --- | --- | --- |
| 日期 | 毫秒时间戳（`due_date` 等） | epochDay（`dueDate`） |
| 字段名 | snake_case（`is_favorite`） | camelCase（`favorite`） |
| 重复 | `repeat_after` / `repeat_mode` / 六列扩展 | `repeatDays` / `repeatWeekdays` / `repeatFromDone`（无 mode/结束条件） |
| 软删 | `is_deleted` + `deleted_at` + `version` | `deletedAt`（无 version） |
| 子集合 | 独立表 + 投影 | 任务内嵌 `subtasks/comments/reminders/...` |
| 持久化 | SQLCipher + 迁移链 + 同步白名单 | 单文件 JSON（可加密信封） |

因此 CMP 不能直接消费 `orbit-core` 的 JSON，也不能假装与 Flutter DTO 字节互通。

## 决策

1. **本批不做完整 Rust 桥**。`orbit-core` 是 async SQLx/SQLCipher + FRB 生成的 Dart 桥；
   CMP 要接需要 UniFFI 或 JNI 的独立绑定、Android/iOS 原生库打包、迁移/加密/事件总线
   映射，属独立项目，不在本批强行落地。
2. **CMP 保持独立 Kotlin 仓库**，但必须显式登记边界：
   - 新增/修改同步、备份、合并、加密相关逻辑前，先在
     `fixtures/cross-shell/` 增加共享夹具；
   - 用 `TaskBridgeMapper` 作为未来桥的适配层种子，禁止在页面层直接假设两端 DTO 同形；
   - `docs/PARITY.md` 的「Rust 核心 ⛔」保持可见，不因功能页面补齐而删除。
3. **长期路线**：单独立项评估 UniFFI（Kotlin Multiplatform 绑定）或 JNI + `jni` crate；
   评估通过前，CMP 不进入「与 Flutter 共享 Rust 核心」的完成态。
   后续：[ADR 0017](0017-cmp-ffi-json-jni.md) 已选定 `orbit-cmp-ffi`（JSON-over-JNI + C ABI）并落地探针。

## 后果

- CMP 与 Flutter 的业务实现仍有双份代码，存在漂移风险；本 ADR 用共享夹具 + 映射测试
  把可验证的契约面先钉住。
- CMP 的本地 JSON 仓库在同步/备份协议上只能做到「语义对齐」，不是字节级互通；
  跨端恢复必须走应用内导出/导入或后续 Rust 桥。
- 任何声称「CMP 已全面对齐 Flutter」的结论都必须先关闭本 ADR 的第 3 条路线。
