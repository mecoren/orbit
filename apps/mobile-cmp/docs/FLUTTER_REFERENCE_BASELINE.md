# Flutter 只读参考基线清单（2026-12-26 固化）

> 口径：`apps/mobile-flutter` 自 2026-12-21 起为**只读参考实现**（见根 `AGENTS.md`
> 「Flutter 移动端参考项目定位」）；不新增功能、不修复缺陷、不跟进发布。本清单固化其代码/
> 测试/设计/性能基线，供 CMP 的 `token-parity.mjs`、`parity-check.mjs`、FRB 夹具与性能对照复跑。

## 一、代码与依赖基线

| 项 | 值 | 证据 |
| --- | --- | --- |
| 最后源码提交 | `5eb8984`（2026-12-21 更名并转只读） | `git log -1 -- apps/mobile-flutter/lib apps/mobile-flutter/pubspec.yaml` |
| 版本 | `0.1.5+11`（与 `apps/desktop-tauri/package.json` 真值同步） | `apps/mobile-flutter/pubspec.yaml` |
| Flutter SDK | CI 锁 `3.44.2` stable；本机 A/B 构建为 `3.50.2` | `.github/workflows/ci.yml`、`perf-metrics/cmp-mobile-baselines.json#$ab` |
| UI 组件 | `flutter_miuix 1.3.0`（精确锁版）；`shadcn_flutter 0.0.53` 仅 LucideIcons 图标源 | `pubspec.yaml` |
| 其它关键依赖 | `table_calendar 3.2.1`、`flutter_slidable ^4.0.3`、`flutter_riverpod ^3.3.0`、`go_router ^17.3.0`、FRB codegen 2.12.0 | `pubspec.yaml`、CI |
| 代码规模 | `lib` 非生成 Dart **71,480 行**（218 文件）；`test` **28,951 行** | 本机统计 |
| FRB 桥 | `crates/orbit-flutter/src/api` **32 文件 / 8,121 行 / 约 200 个 pub 函数**，复用 `orbit-core` | 源码 |
| 页面/入口 | 35 条 GoRoute / 35 个页面文件 / 6 弹层 / 4 列表视图（第四十二轮 S3-1 复核口径）；21 个设置页 | `PARITY.md` 第四十二轮 / 源码 |
| 原语层 | `lib/shared/widgets/shadcn/orbit_*.dart` **57 文件 / 12,848 行** | 源码 |

## 二、测试与门禁基线

| 项 | 值 | 复跑 |
| --- | --- | --- |
| 测试规模 | **162 个 `*_test.dart` 文件 / 556 个 `test`/`testWidgets` 声明** | `find test -name "*_test.dart"` |
| CI 步骤 | `flutter analyze` + `flutter test` + FRB codegen 一致性 diff + `mobile-jank --gate`（无设备 exit 2 SKIP） | `.github/workflows/ci.yml` `flutter-mobile` |
| token 对拍 | **85/85**（CMP `token-parity.mjs` 以 Flutter 主题/几何为真值） | `cd apps/mobile-cmp && node scripts/token-parity.mjs` |
| jank 基线 | 2026-11-08（x64 模拟器，5 场景 missedBuild 0–1.2%、p99 build ≤15.13ms < 16.67/18.91ms 阈值） | `perf-metrics/mobile-jank-baselines.json` |
| FRB 夹具 | `crates/orbit-flutter/flutter_rust_bridge.yaml` + `lib/src/rust` 生成物；改动桥层须 `pnpm frb` | CI diff 门禁 |

## 三、性能对照基线（2026-12-26 同机同脚本补测）

> 完整 runs/设备指纹/校验和见 `perf-metrics/cmp-mobile-baselines.json#$ab.sameDeviceAB`。
> 设备：`Pixel_9_Pro_XL` → `sdk_gphone16k_x86_64`（API 37 / 16KB / x86_64 / SwiftShader），空库，
> `node perf-metrics/cmp-mobile.mjs --label flutter --pkg cn.wait.orbit --activity .MainActivity`。

| 指标 | Flutter 参照 | CMP（对照） |
| --- | --- | --- |
| Release 产物 | x86_64 split **39,968,863 B**（sha256 `8903fb72…`，Flutter 3.50.2；`pub get` 解析后 `pubspec.lock` 已还原） | 4,131,997 B（unsigned）；4,174,512 B（debug 签名） |
| 冷启动 p50 / p95 | **1369ms / 1777ms** | **546ms / 917ms** |
| 热启动 p50 / p95 | **502ms / 2213ms** | **235ms / 882ms** |
| PSS 中位 | **89.9MB** | **34.4MB** |
| jank 5 场景 | `null`（software-gpu 无有效帧 SKIP） | `null`（同） |

- 原锁版构建（39,884,904 B）在同 16KB/SwiftShader 模拟器启动即 `libflutter.so` SIGSEGV；
  经 `flutter pub get` 解析后的构建成功启动并完成测量——16KB 模拟器对依赖/构建环境敏感，
  该差异登记为环境边界，真机仍需复测（不伪造读数）。
- 历史 universal **95,658,288 B** / per-ABI 30.9–38.0MB 与手动 A/B「2.31–4.59s / 90–97MB」
  保留在 `perf-metrics/cmp-mobile-baselines.json#$ab` 作为历史旁证，不再作为同口径结论。

## 四、只读维护规则

- 不修改 `apps/mobile-flutter` 功能代码/依赖/发布配置；仅允许为 parity/token 夹具与 CI
  路径做必要维护（不改变行为）。
- `token-parity.mjs`、`parity-check.mjs`、`perf-metrics/oss-parity.mjs` 等以该源码为真值；
  改路径引用时须同步本清单与相关门禁。
- 每次 CMP 大轮次复评，先核对本清单基线是否仍与远端一致（`git log -1 -- apps/mobile-flutter/lib`）。
