# 18g · A8 系统集成（托盘 / 单实例 / 窗口状态 / 关闭到托盘）

> 状态：代码完成，等待编译 + 实机验证（2026-12-03 07:10）。
> 归属：`apps/desktop-gpui/src/{tray,single_instance,window_state}.rs`、`main.rs` 接线；不涉及 `app.rs`。
> 基线：Argus 视觉与窗口行为（`docs/18d` A8），功能对齐 Tauri 桌面壳的 `tray.rs` / `single_instance_guard.rs` / `window-state` 插件。

## 1. 目标与判定标准

| 判定项 | 验收方式 |
| --- | --- |
| 再次启动 exe 不产生第二个窗口，而是激活已有窗口 | 启动两次，`Get-Process orbit-gpui` 只有 1 个；第二进程退出码 0 |
| 托盘常驻，左键恢复/激活窗口，右键菜单可显示/隐藏/退出 | 实机点击托盘图标与菜单项 |
| 退出菜单真正退出（不触发「关闭到托盘」） | 菜单「退出循迹」后进程消失 |
| 关闭按钮默认最小化到托盘，不退出 | 点标题栏关闭，进程仍在、窗口最小化 |
| 窗口位置/大小/最大化状态持久化，重启恢复 | 移动窗口 → 退出 → 启动，位置一致 |
| 单实例与窗口状态迁移自 Tauri 语义 | Tauri 的 `.window-state.json` 不读取、不破坏（GPUI 用 `<data_dir>/gpui/window.json`） |

## 2. 文件与实现

### 2.1 `src/single_instance.rs`
- Windows 命名互斥量 `Local\OrbitGpui.SingleInstance`（`CreateMutexW`，`ERROR_ALREADY_EXISTS` 判定第二实例）。
- 第二实例：`FindWindowW("Zed::Window")` → `ShowWindow(SW_RESTORE)` → `SetForegroundWindow`，随后直接退出（返回 `None`，`main` 提前 `return`）。
- `SingleInstanceGuard` 持有互斥量句柄直到进程结束（`Drop` 时 `CloseHandle`）。
- 非 Windows 编译为 no-op（macOS/Linux 后续接各自单实例机制）。

### 2.2 `src/tray.rs`
- `tray-icon 0.19` + `image 0.25`（仅 png）：从 `assets::APP_ICON_BYTES` 解码 RGBA，`tray_icon::Icon::from_rgba` 建图标（debug 下任务栏可能显示占位图标，release 使用嵌入 PNG 无此问题——已知限制）。
- 菜单：`显示主窗口` / `隐藏主窗口` / 分隔线 / `退出循迹`。
- 100ms 轮询 `TrayIconEvent::receiver()`：左键抬起 → `activate_window`。
- 100ms 轮询 `MenuEvent::receiver()`：显示 → 激活；隐藏 → `minimize_window`；退出 → `ALLOW_CLOSE.store(true)` + `app.quit()`。
- `pub static ALLOW_CLOSE: AtomicBool` 与 `main.rs` 的 `on_window_should_close` 配合：默认关闭=最小化，托盘退出=真退出。

### 2.3 `src/window_state.rs`
- `WindowState { x, y, width, height, maximized }`（serde JSON）。
- `capture(&Window)`：`window.bounds()` + `matches!(window.window_bounds(), WindowBounds::Maximized(_)) || window.is_maximized()`。
- `to_window_bounds()`：宽高 < 600×400 视为无效（防越界/损坏）；`maximized` 时返回 `WindowBounds::Maximized(bounds)`。
- 路径 `<app_data_dir>/gpui/window.json`（Tauri 的 `<data_dir>/.window-state.json` 保持原样不动，双壳共存期互不污染）；临时文件 + rename 原子写。
- `main.rs` 启动恢复：读文件 → `to_window_bounds()`；失败回落 `Bounds::centered(1280×832)`。
- 运行期每 3 秒落盘一次（`cx.background_executor().timer` + 遍历 `app.windows()`），关闭时也由该周期覆盖（gpui-pre 未提供退出钩子，3 秒窗口足够；若断电最多丢 3 秒移动）。

### 2.4 `main.rs` 接线
```rust
let Some(_single_instance) = single_instance::acquire() else { return; };
// ...
let bounds = window_state::load().and_then(|s| s.to_window_bounds())
    .unwrap_or_else(|| WindowBounds::Windowed(Bounds::centered(None, size(px(1280.), px(832.)), cx)));
cx.open_window(options, |window, cx| {
    window.on_window_should_close(cx, |window, _cx| {
        if tray::ALLOW_CLOSE.load(Ordering::SeqCst) { true } else { window.minimize_window(); false }
    });
    let view = cx.new(|cx| OrbitApp::new(window, cx));
    tray::install(&view, cx);
    // 3s 窗口状态落盘循环
    cx.new(|cx| gpui_kit::component::Root::new(view, window, cx))
})
```

## 3. 依赖变更

```toml
image = { version = "0.25", default-features = false, features = ["png"] }
tray-icon = "0.19"
# windows-sys 增加 Win32_System_Threading（CreateMutexW/CloseHandle）
```

## 4. 验证清单（待执行）

| # | 步骤 | 期望 | 证据 |
| --- | --- | --- | --- |
| 1 | `cargo build --bin orbit-gpui` | exit 0 | 日志 |
| 2 | 启动 1 次，再启动第 2 次 | 只有 1 个 orbit-gpui 进程；第 2 个立即退出 | `Get-Process` 输出 |
| 3 | 关闭窗口（点 ×） | 进程仍在、窗口最小化、托盘图标仍在 | 截图 |
| 4 | 托盘菜单「显示主窗口」 | 窗口恢复并前台 | 截图 |
| 5 | 移动/缩放窗口 → 等 4s → 退出 → 启动 | 位置大小恢复 | 两次截图坐标 |
| 6 | 托盘「退出循迹」 | 进程退出、无残留 | `Get-Process` 输出 |

截图输出：`target/gpui-shots/a8-*.png`。

## 5. 已知限制 / 待办

1. **编译未验证**（并发会话占用 cargo；`tray-icon`/`image` 首次编译较慢）。
2. 托盘图标在 debug 下可能因 Windows 要求 ICO 而显示占位——release 前需 `Image::to_icon` 或随包 ICO；当前用 RGBA PNG 走 `Icon::from_rgba`，若托盘不显示需改用 `include_bytes!` 的 `.ico`。
3. 窗口位置在**多显示器拔插**后可能越界：`to_window_bounds()` 只做尺寸下限校验，未做「是否在任一显示器可见区域」校验（Tauri window-state 插件有该逻辑）。后续可遍历 `cx.displays()` 校正。
4. 开机自启（Tauri 的 autostart 插件）与全局快捷键未在 A8 范围；A8 只做 Tauri 壳的托盘/单实例/窗口状态/关闭到托盘。
5. 退出前未 flush 窗口状态（依赖 3s 轮询）；「退出」菜单路径可补一次同步保存。
6. 双实例激活依赖窗口类名 `Zed::Window`（gpui/pre 常量）；若上游改名需同步。

## 6. 与 18f 批次的关系

18f 把「系统集成」列为 **B8**；A8 只完成其中四项（托盘/单实例/窗口状态/关闭到托盘），其余（自启、全局快捷键、通知、更新检查、单实例传参）仍属 B8/B9。
