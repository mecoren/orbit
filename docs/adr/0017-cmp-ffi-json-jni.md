# ADR 0017：CMP 端 FFI 层选型与命名（orbit-cmp-ffi）

- 状态：Accepted（2026-12-16）
- 相关：ADR 0014、`crates/orbit-cmp-ffi`、`apps/mobile-cmp/.../core/ffi/OrbitCoreNative.kt`
- 触发：关闭 ADR 0014 第 3 条「长期路线」第一步——建立 KMP 可用的 Rust 核心 FFI 层

## 背景

`orbit-core` 目前只有 `orbit-flutter` 的 flutter_rust_bridge（FRB）Dart 绑定，骨架
类型是 Dart 专属生成物，不能给 Kotlin/JVM／Kotlin/Native 使用。CMP 需要同时覆盖：

- Android（Kotlin/JVM，JNI 动态库 `.so`）
- 桌面（Compose Desktop JVM：Windows `.dll` / macOS `.dylib` / Linux `.so`）
- iOS（Kotlin/Native，无法用 JNI；需 C ABI + cinterop 静态库）

候选方案：

| 方案 | 评价 |
| --- | --- |
| flutter_rust_bridge（FRB） | ❌ Dart 专属。CMP 不是 Flutter，无法复用生成物与运行时 |
| UniFFI | 🟡 成熟（Mozilla），但 Kotlin 绑定走 JVM/JNA、iOS 走 Swift；Kotlin/Native 仍要 C header/cinterop。引入 codegen 版本锁与 JNA 运行时依赖，对 KMP 三端不统一 |
| 手写 JNI + C ABI（JSON 入/出） | ✅ 零第三方 Kotlin 运行时依赖；Android 与桌面 JVM 共用同一 JNI 符号；iOS 走 staticlib C ABI 供 cinterop；契约是稳定 UTF-8 JSON，DTO 演进不动符号表；与 `orbit-flutter` 薄壳结构同构（每个 op 一行委托 core） |

## 决策

1. **命名**：新增 crate `crates/orbit-cmp-ffi`（包名/目录 kebab-case `orbit-cmp-ffi`，
   lib 名 `orbit_cmp_ffi`，C 符号前缀 `orbit_cmp_ffi_`），与 `crates/orbit-flutter`
   （包 `orbit-flutter` / lib `orbit_flutter`）一一对应。
   - 不叫 `orbit-cmp`：与壳/品牌同名，易与 `apps/mobile-cmp` 混淆，也无法区分「壳」与「FFI 桥」；
   - 不叫 `orbit-cmpffi`：无分隔符、Rust crate 命名不符合可读惯例。
2. **FFI 层**：JSON-over-JNI + C ABI 双入口，单一实现 `dispatch(op, payload) -> JSON`：
   - JNI（Android + 桌面 JVM 同符号）：
     `Java_cn_wait_orbit_cmp_core_ffi_OrbitCoreNativeJni_nativeCall`
     （Kotlin `OrbitCoreNativeJni` 封装为 `OrbitCoreNative.call(op, payload)`）；
   - C ABI（iOS/任意 C 宿主）：`orbit_cmp_ffi_call(op, payload)` +
     `orbit_cmp_ffi_free(ptr)`，NUL 结尾 UTF-8 JSON。
3. **探针范围（本轮）**：`ping` / `init`（明文库初始化，与 Flutter `db_init_plaintext`
   同口径）/ `create_task` / `get_task` / `list_tasks` —— 验证 Rust 读取写入 + JSON
   回传 + Android/桌面构建矩阵；Kotlin `OrbitRepository` 仍为主路径，不动 222 个既有
   测试口径。
4. **后续迁移路线**：按域扩展 ops（todo 全量 → 同步/备份 → 加密/迁移），Kotlin 侧按
   `TaskBridgeMapper` 做 DTO 适配后逐域切到 FFI；iOS 在 macOS 上补 cinterop def 与
   staticlib 链接；切换前保留 Kotlin 仓库回退开关。

## 后果

- 正向：三端统一一套 JSON 契约与构建脚本（`apps/mobile-cmp/scripts/build-ffi.mjs`）；
  无额外 Kotlin 依赖；Rust 核心成为唯一业务真源的行为与 `orbit-flutter` 对齐。
- 代价/边界：JNI 符号名与类名强绑定；加密库（SQLCipher/OpenSSL）在 Android（走
  明文 sqlite）与桌面（vendored openssl）的构建差异、事件总线订阅、迁移链需要后续
  分阶段处理；探针阶段 iOS 实际实现返回 `[ios_ffi_pending]`，待 macOS 验证。
