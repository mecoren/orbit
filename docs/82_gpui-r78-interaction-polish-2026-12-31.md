# 82 GPUI R78：剩余异步操作在途态与悬停反馈补齐（2026-12-31）

> 范围：GPUI 桌面壳核心交互路径复核（点击 / 悬停 / 滚动 / 切换 / 表单 / 加载 / 弹窗 / 响应式 / 过渡）。本轮延续
> R74–R77 的动效与响应式收口，聚焦两类仍不一致的细节：数据区异步操作缺在途反馈与重入守卫、少量可点控件缺悬停反馈；
> 不改静态布局几何、配色与动效常量。同批移动端 `apps/mobile-cmp` 交互打磨见
> `apps/mobile-cmp/docs/PLAN-2026-12-31-round49.md`。

## 一、测试环境

| 项 | 说明 |
| --- | --- |
| 构建 | Windows 11；`apps/desktop-gpui` 目录级 Rust 1.100.1 + MSVC 14.51；debug 构建（复用 `target/tmp/r77_env.sh` 环境） |
| 测试运行 | PowerShell 直跑测试 exe，`TEMP/TMP/TMPDIR` 指向预建 `target/tmp/r77-temp`（Git Bash 直跑 cargo test 时 TEMP 环境差异会触发 SQLite 2570，属既有环境边界，见 §四） |
| 真窗冒烟 | `target/tmp/r75drv.py` + UIA dump / PrintWindow（`target/tmp/r77_base.py`，数据目录为夹具副本 `target/tmp/...`） |
| 数据隔离 | 所有运行使用 `ORBIT_DATA_DIR` 指向的测试副本，不触碰正式数据目录 |

## 二、发现与修正

### A1（加载状态，中）设置数据区剩余异步操作无在途态与重入守卫

- **现象**：R77 已为同步/备份按钮接入 `button_busy`，但同属异步落库/文件 IO 的「明文导出 JSON / CSV」「ICS 导出」
  「未引用附件扫描 / 清理选中 / 全部清理」仍无按钮级忙碌标记与入口重入守卫；快速连点可并发启动多次导出/扫描/清理，
  在途期间按钮文案无反馈。
- **修正**（`src/views/settings.rs`）：
  - 新增 `plaintext_exporting: Option<bool>`、`ics_exporting`、`unused_scanning`、`unused_cleaning` 状态；
  - `export_plaintext` / `export_ics` / `scan_unused_attachments` / `clean_unused_attachments` 加在途重入守卫，异步回调收口时清标记；
  - 对应 6 枚按钮改走 `widgets::button_busy`（复用 R77 原语：同按钮外观 + 14px 主题前景转圈 + 忙文案 + aria 标签同步），
    导出选中档 (`Some(csv)`) 只让当前档转圈，另一档由共享守卫拦截。

### A2（悬停反馈，低）剩余可点控件缺悬停视觉变化

- **扫描方式**：对 `src/**/*.rs` 全部 `.cursor_pointer()` 做邻近上下文扫描（±35 行含 `hover`/button 原语排除），
  复核 R77 补齐后的剩余缺口。
- **修正**：统一按现有色阶补悬停反馈，不改静态布局/默认像素：
  - 看板多选态勾选框：未选中悬停描边转强调色（选中态不动）；
  - 表格多选/单选勾选框：悬停描边转强调色；
  - 四象限勾选框：悬停描边转强调色；
  - 详情标题（点击进入编辑）：悬停浅底，负水平外边距抵消内边距保持文字左沿不变；
  - 详情「为父任务添加子级」清除 chip：悬停浅底。

### 已复核无需改动

- 点击/切换/弹窗/滚动/响应式/过渡：沿用 R74–R77 结论（单次弹簧时钟、线性错峰揭示、浮层/二级模态退场、撤销条退场、
  Toast 栈连续让位、日历矮窗自适应），本轮抽查源码与既有 `ui_behavior` / `pure_logic` / `workflow` 用例未发现回退；
- 关于页更新检查/下载已有 `update_checking` / `update_downloading` 在途守卫与文案切换，本轮未改。

## 三、改动清单

| 文件 | 改动 |
| --- | --- |
| `apps/desktop-gpui/src/views/settings.rs` | 4 个在途状态字段与初始化、4 个异步入口重入守卫与回调清标记、6 枚按钮接入 `button_busy` |
| `apps/desktop-gpui/src/app/kanban_view.rs` | 看板多选勾选框悬停描边 |
| `apps/desktop-gpui/src/views/table.rs` | 表格多选/单选勾选框悬停描边 |
| `apps/desktop-gpui/src/views/matrix.rs` | 四象限勾选框悬停描边 |
| `apps/desktop-gpui/src/views/detail.rs` | 详情标题、父任务清除 chip 悬停底 |
| `perf-metrics/gpui-style-audit.mjs` | R78 两项守卫（在途态/重入守卫、剩余悬停反馈），146 → 148 项 |

## 四、验证结果

| 检查 | 结果 |
| --- | --- |
| `cargo fmt -- --check` | 0 |
| `cargo clippy --offline --lib -- -D warnings` | 0 |
| `cargo check --offline --bins --examples` | 0 |
| `pure_logic` | **242 passed / 0 failed** |
| `ui_behavior --features ui-test` | **33 passed / 0 failed** |
| `workflow` | **4 passed / 0 failed** |
| `node perf-metrics/gpui-style-audit.mjs` | **148/148** |
| `gpui-gate --gate` / `gpui-parity` / `ui-entry-parity` / `parity-report` / `audit-unbounded --gate` | 14 项 OK / OK / OK / 14/14 OK / 0 命中 |
| debug 构建 | `cargo build --offline --bins` 0；`target/debug/orbit-gpui.exe` 89,435,648 B |
| 真窗冒烟 | 新 exe + 夹具副本启动成功，UIA dump 116 个控件、主界面截图捕获正常（`target/tmp/r77_shots/base_main.png`） |
| 几何探针 | debug exe 首帧日志输出 `window=1280pxx832px first_frame_ms=836 titlebar=48 tabs=44 status=24 nav=248 details=348 row=32 group_header=30 table_header=30 scale=1.75`（与基线逐项一致；debug 启动耗时超过 `check-geometry.mjs` 的 10s 等待窗，属脚本超时口径，非几何差异） |

## 五、环境边界（如实登记）

- 测试 exe 需要由 PowerShell 以 Windows 风格 `TEMP/TMP/TMPDIR` 直跑；Git Bash 直接 `cargo test` 时 `master_password_setup_unlock_and_clear_roundtrip`
  与 4 条 `workflow` 会在首次建库报 SQLite `code 2570`（改动前基线一致，环境项）。
- 本轮为 debug 构建验证，未重跑 release 构建 / 安装包 / release 到屏几何 / 20k 探针；未在 macOS / Linux 真机验收。
- 未新增或修改 GPUI 动效曲线、布局尺寸与静态颜色；悬停样式仅改变悬停态绘制，默认像素不变。
- CMP 侧验证见 `apps/mobile-cmp/docs/PLAN-2026-12-31-round49.md`；本轮未做 Android/iOS 真机安装与真机 GPU 帧采样。
