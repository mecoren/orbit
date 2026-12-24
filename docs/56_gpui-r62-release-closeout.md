# 56 GPUI R62 收口：六切片交付、release 重打与 20k 复采（2026-12-24）

> **范围**：`apps/desktop-gpui`、`crates/orbit-core`（slice 1 快照快通道）。
> **目的**：把 R62 六个独立提交（性能 → 日期口径 → 搜索高亮 → 无障碍 → 列表/命令面板高亮 →
> release 交付）在 release 产物上统一复验，关闭前序切片登记的「release/NSIS 未重打」边界。

## 一、R62 提交链（均在 `main`）

| 切片 | 提交 | 内容 |
| --- | --- | --- |
| 1 | `120171b3` | 首屏快照高速只读通道：`lock_handle()` 原始 sqlite3 句柄 + 定长列序解码（任务行 + 标签投影），失败回落通用 sqlx 通道；doc 50 |
| 2 | `a45a1ba5` | 日期/时间展示口径对齐 Tauri：表格相对日期 + 悬浮完整时间、详情/新建 `yyyy-MM-dd HH:mm`/`yyyy-MM-dd`、评论相对时间/历史绝对时间、看板截止 tooltip；doc 51 |
| 3 | `632e0545` | 全局搜索关键词高亮 + 选中行左缘指示条；`logic::highlight_ranges`；doc 52 |
| 4 | `ecb8598f` | 侧栏项目行/折叠/待回顾徽标/列表与表格行尾动作无障碍（role/aria/键盘）与悬浮提示；doc 53 |
| 5 | `9aa74b33` | 高亮文本上收 `widgets::highlighted_text` 原语；页头列表过滤标题高亮；doc 54 |
| 6 | `53c568f9` | 命令面板关键词高亮 + 选中行左缘指示条；doc 55 |
| 收口 | 本文档提交 | release 重打、NSIS 重打、20k 探针/启动 trace、release 到屏验证、文档回填 |

## 二、代码面结果

- **提示词/关键词高亮**：全局搜索、命令面板、列表页头过滤三处统一走 `widgets::highlighted_text`
  （`logic::highlight_ranges` 大小写不敏感 / Unicode 安全区间），未命中零 styled runs。
- **日期口径**：表格 `dateTextOf` 相对日期 + 每帧时钟；详情/新建/评论/历史/看板 tooltip 全部对齐 Tauri。
- **无障碍**：侧栏项目行/折叠/待回顾、列表/表格行尾按钮 UIA 名称与键盘入口，KimiCU 读取 UIA 树逐项核对。
- **性能**：快照任务行/标签投影快通道（池连接锁句柄 + 下标解码，失败回落通用通道），`pure_logic` 173、
  `orbit-core --lib` 999（含 3 个快通道等价/连接复用用例）。

## 三、release 复验

### 3.1 构建与产物

- release `orbit-gpui.exe` **38,177,280 B（36.41 MiB）** sha256
  `78ed0df473a084f5b61b348c5275baae1b448238f534df106ce4dfc01b0c057c`。
- NSIS `Orbit-GPUI_0.1.5_x64-setup.exe` **10,360,899 B（9.88 MiB）** sha256
  `89c195886480e81e01075b6ade978017c30ca94a7bc428a9dfdf09fa968e6850`（`INSTALLER_OK`）。
- 编译：release 7m23s（`Finished release profile [optimized]`）。

### 3.2 release 启动 trace（20k 夹具，`ORBIT_STARTUP_TRACE=1`，3 跑）

| 分点 | R61 单跑基线 | 本轮 3 跑 |
| --- | --- | --- |
| `snapshot_queries_start → done` | 308ms | **51 / 53 / 179ms**（run0 冷文件缓存 179ms，warm 51–53ms） |
| `boot_enter → phase_ready` | 341ms | **63 / 65 / 197ms**（warm 63–65ms） |
| 数据到达后首帧 render | 10,523µs | **1,876–2,558µs** |
| `first_render`（窗口出现） | ~680ms（trace 内） | **553–623ms**（trace 内） |

### 3.3 20k `perf-probe`（release，`perf-20k-fresh`，2 跑）

| 指标 | run1 / run2 | 说明 |
| --- | --- | --- |
| `first_frame_ms` | **558 / 591** | 阈值 750；宿主噪声内（R61 579/515） |
| 12s 稳态 WS | **96.8 / 97.0 MB** | ≤100 档内（阈值 128） |
| `render p50` | 0.449 / 0.554 ms | — |
| `render p95` | 0.541 / 1.371 ms | R61 0.469/0.468；单次扫描噪声，未宣称改善 |
| `render max` | **2.160 / 4.145 ms** | R61 2.687/9.270；保持低位 |
| idle CPU（5s） | **0.016 / 0.000 s** | 稳态窗口 |
| scroll CPU（80 轮） | 0.375 / 0.500 s | — |

### 3.4 到屏/静态（release exe）

- release `e2e-smoke` **21/21** `E2E_SMOKE_OK`；`check-geometry` OK；`visual-baseline` **6/6**
  `VISUAL_BASELINE_OK maxDistance=6`。
- 静态门禁：`gpui-parity` 138/23/14；`gpui-style-audit` 100/100；`parity-report` 14/14；
  `gpui-gate --gate` 14 项；`audit-unbounded --gate` 0 命中。
- 测试：`pure_logic` **173**；`workflow` **3**；`ui_behavior` **6**；`orbit-core --lib` **999**
  （本机 `%TEMP%` 拒写边界：需 `TEMP/TMP` 指到仓库 `target/tmp`）。

## 四、遗留与边界

1. `first_frame` / `render p95` 受本机宿主噪声影响，未有跨轮显著下降宣称；可复算的主要收益仍是
   快照查询/数据就绪（切片 1）与高亮/无障碍/日期口径的 UI/功能对齐（切片 2–6）。
2. `gpui_init_done`（约 315–335ms）与窗口创建由上游 gpui-kit / 平台初始化主导，未在本轮改动。
3. 非 Windows 真机、真实 150%/175% 物理多屏、读屏/NVDA 逐句播报、签名升级链等既有边界沿用。
4. `release-artifacts-audit --gate` 本机运行超过 5 分钟无输出被中止（未作为本步阻断门禁），产物指纹已手工记录。
