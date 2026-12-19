# 18b GPUI Kit 0.11 API 手册（React/Tailwind → GPUI 施工图）

> 状态：**初版**（2026-12-02）。配套 [`18`](18-gpui-full-plan.md) 总计划、[`18a-1/2/3`](18a-1-ui-parity-inventory-shell.md) UI 台账、[`18c`](18c-backend-service-map.md) 服务层映射。
> 定位：**只讲 API 怎么用、坑在哪**，不重复业务与像素规格；每个结论带 `路径:行号` 证据，可被 `grep` 复核。未确认点见 §9。

## 0. 怎么用这份文档

### 0.1 证据约定

| 前缀 | 展开 |
| --- | --- |
| `$REG` | `C:\Users\wait\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f`（本机 cargo 注册表） |
| `$OMNI` | `C:\Develop\project\00_AI\omnipass\apps\desktop-gpui`（已验收复刻范本，37,581 行） |
| `$ARGUS` | `C:\Develop\project\00_AI\Argus\src-gpui`（GPUI 实现范式参考） |
| 裸路径 | 本仓库 `C:\Develop\project\00_AI\orbit\...` |

三条纪律：

1. **以本机源码为准**。网络文档、Argus/omnipass 里抄来的 API 都可能与 0.11 有差（`docs/18-gpui-full-plan.md:254` 已登记该风险）。
2. **依赖只写 `gpui-kit = "=0.11.0"`**，不直接依赖 `gpui`/`gpui-component`/`gpui-base`（18 计划 A2）；平台对接用 `gpui-pre = "=0.3.14"` 按 target 启用。
3. **测试模块禁止 `use gpui_kit::*`**：glob 会带进 gpui 的 `#[test]` 属性宏，`#[gpui_kit::test]` 展开时递归到自身（`$OMNI/src/ui_shell_tests.rs:9-10`；`$REG/gpui-kit-0.11.0/src/lib.rs:98-99` 同警告）。

### 0.2 版本锚

| 名义 | 真实 crate | 版本 | 证据 |
| --- | --- | --- | --- |
| gpui-kit / base / component | 同名 | 0.11.0 | `$REG/gpui-kit-0.11.0/Cargo.toml` |
| **gpui 本体** | **`gpui-pre`**（改名依赖） | 0.3.14 | 同文件：`gpui = { version = "=0.3.14", package = "gpui-pre" }` |
| 资源 | `gpui-kit-assets` | 0.11.0 | 内置 **1830 个** lucide SVG（`ls $REG/gpui-kit-assets-0.11.0/assets/icons \| wc -l`） |
| 宏 / 加速层 | `gpui-pre-macros` 0.3.14 / `gpui-fast` 0.1.19 | — | optional，omnipass 未启用；`$OMNI/Cargo.lock` 两者都锁 |

> ⚠️ 注册表里还有 `gpui-base-0.9.1/0.10.0` 等旧目录，先 `ls | grep gpui` 认准带 0.11 的那个。

### 0.3 层与导出（`$REG/gpui-kit-0.11.0/src/lib.rs`）

| 导出 | 内容 | 证据 |
| --- | --- | --- |
| `pub use ::gpui::*` / `crate as gpui` | gpui 0.3.14 全部；让 `gpui::Action` 宏在 kit 内可解析 | `:101`；`actions!` :52-81 |
| `base` / `component` / `assets` / `platform` | gpui-base / gpui-component / 资源 / `application` | `:130/:170/:173/:196-198` |
| `open_window` / `init` / `TestSupportExt` | 建窗口+`Root` / 初始化各层（默认=`gpui_component::init`，含 base）/ 测试观测（feature 关时 no-op） | `:181/:207-213/:215` |

## 1. 启动骨架（可直接抄）

### 1.1 最小 main

```rust
// apps/desktop-gpui/src/main.rs —— 结构照 $OMNI/src/main.rs:25-224
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use gpui_kit::component::TitleBar;
use gpui_kit::{WindowBackgroundAppearance, WindowOptions, px, size};
fn main() {
    if single_instance::acquire().is_none() { return; }   // 单实例；$OMNI/src/main.rs:29 附近
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)          // 缺资源时 Icon 渲染空白且不报错
        .run(|cx: &mut gpui_kit::App| {
            gpui_kit::init(cx);
            theme::apply(&theme::palette::OBSIDIAN, None, cx);
            let options = WindowOptions {
                window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds {
                    origin: Default::default(), size: size(px(1280.), px(832.)),
                })),
                window_min_size: Some(size(px(900.), px(600.))),
                app_id: Some("cn.wait.orbit.gpui".into()),
                show: true, focus: true,
                window_background: WindowBackgroundAppearance::MicaBackdrop, // 非 Windows 用 Opaque
                ..TitleBar::window_options()                    // app_owns_titlebar_drag: true + 标题栏声明
            };
            cx.open_window(options, |window, cx| {
                window.set_window_title("循迹");
                let view = cx.new(|cx| app::OrbitApp::new(window, cx));
                cx.new(|cx| gpui_kit::component::Root::new(view, window, cx))
            }).expect("open main window");
        });
}
```

要点：`application()` 来自 `gpui_kit::platform`（`lib.rs:196-198`）；`init(cx)` 必须先于任何组件创建；`theme::apply(.., None, cx)` 在开窗前 `window = None`（`$OMNI/src/main.rs:36-40`）；**窗口 content 必须包 `Root`**——它提供 dialog 栈、通知列表、tooltip/popover 的全局 owner（`$REG/gpui-base-0.11.0/src/root.rs:180` 构造，`$OMNI/src/main.rs:222`）；`open_window` 返回 `Result<(AnyWindowHandle, Entity<V>)>`，生产路径别 `unwrap`。

### 1.2 `WindowOptions` 关键字段（`$REG/gpui-pre-0.3.14/src/platform.rs:2691`）

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `window_bounds` | `Option<WindowBounds>` | `Windowed(Bounds)` / `Maximized` / `Fullscreen` |
| `titlebar` | `Option<TitlebarOptions>` | 自绘标题栏用 `TitleBar::window_options()` 给 |
| `app_owns_titlebar_drag` | `bool` | **true 时平台不再把标题栏当系统拖拽区**，自己 `start_window_move` |
| `window_background` | `WindowBackgroundAppearance` | `Opaque` / `Transparent` / `MicaBackdrop` / `Blur` |
| `window_min_size` / `app_id` / `kind` / `is_resizable` / `is_minimizable` / `icon` | — | `kind: PopUp` 有 7px 不可见边框坑（§7.1 #3） |

`TitleBar::window_options()` 在 `$REG/gpui-component-0.11.0/src/title_bar.rs:86`（= `titlebar: Some(title_bar_options())` + `app_owns_titlebar_drag: true`）；`title_bar_options()` 在 `:64`（透明标题栏 + macOS 红绿灯 `point(px(9),px(9))`）。**只借 `window_options()`，不要用 `TitleBar` 本体**——按钮写死 34px，与 orbit 36px/46px 命中区不符（`$OMNI/src/app.rs:12539-12541`）。

## 2. 自绘 36px 标题栏

### 2.1 `WindowControlArea`

| 事实 | 证据 |
| --- | --- |
| `pub enum WindowControlArea { Drag, Close, Max, Min }`（Copy + Eq） | `$REG/gpui-pre-0.3.14/src/window.rs:764` |
| `Div::window_control_area(&mut self, area)` | `$REG/gpui-pre-0.3.14/src/elements/div.rs:581` |
| trait 版（自定义元素）：`InteractiveElement::window_control_area` | `div.rs:1004` |
| 语义：注册为**原生**窗控区，由 Windows 自己命中，**不需要 `.on_click`**；最大化钮保留贴靠布局；双击 Drag 区走系统最大化 | `$OMNI/src/app.rs:12576-12580` 注释、`:12542` 用法 |
| 配 `window.is_maximized()` 切「最大化/还原」图标 | `window.rs:2839`；`$OMNI/src/app.rs:12623-12631` |

### 2.2 36px 结构（对齐 React）

React 几何：`apps/desktop-tauri/src/components/layout/title-bar.tsx:79-117`、`components/ui/window-controls.tsx:101-140`、`apps/desktop-tauri/src/index.css:559-607`。

- 整条高 `--title-bar-height: 2.25rem` = **36px**（`index.css:12`），底 1px `border-b`；三段：品牌/图标导航 → 中段 drag（`flex-1`）→ 右侧三键容器 `self-stretch`。
- 单键 **46px 宽 × 撑满 36px 高**、图标 16、hover 提 alpha（12%/20%）、关闭 hover 反色 `var(--destructive)` 白图标、`focus-visible` 内缩 2px ring（`index.css:568-607`）。
- 三键 aria-label：最小化 / 还原|最大化 / 关闭（`window-controls.tsx:110-140`）。窗口圆角取 `window_corner_radii`（`$OMNI/src/app.rs:12520` 同款；Win11 客户区圆角约 8px，最大化自动归零，不要硬写 8px）。

### 2.3 可编译骨架（36px + 三键 + Drag 命中区）

```rust
use gpui_kit::component::{ActiveTheme, GlobalState, Icon, IconName, Sizable as _, window_corner_radii};
use gpui_kit::*;
const TITLE_BAR_HEIGHT: f32 = 36.;      // index.css:12
const CAPTION_BUTTON_WIDTH: f32 = 46.;  // index.css:574（Win11 规范）
fn title_bar(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
    let theme = cx.theme().clone();
    let radii = window_corner_radii(window, cx);   // 最大化时四角归零
    div()
        .id("title-bar").flex().flex_shrink_0().items_center()
        .h(px(TITLE_BAR_HEIGHT))
        .rounded_tl(radii.top_left).rounded_tr(radii.top_right)
        .border_b_1().border_color(theme.border).bg(theme.background)
        // 标题栏按下只移动窗口，不开文本选择（Argus 同款保险丝）
        .on_mouse_down(MouseButton::Left, |_, _, cx| GlobalState::suppress_text_selection(cx))
        .child(brand(self, cx))
        // 中段：Drag 区。w_0 + grow 是最稳的「剩余空间全拖拽」写法
        .child(div().h_full().w_0().flex_grow(1.).min_w_0()
            .window_control_area(WindowControlArea::Drag))
        .child(caption_buttons(self, window, theme.foreground, theme.muted, cx))
}
fn caption_buttons(this: &Self, window: &mut Window, ink: Hsla, hover: Hsla,
                   cx: &mut Context<Self>) -> impl IntoElement {
    let maximized = window.is_maximized();
    let mut row = div().flex().h_full().flex_shrink_0();
    for (id, area, icon, label) in [
        ("win-min", WindowControlArea::Min, IconName::WindowMinimize, "最小化"),
        ("win-max", WindowControlArea::Max,
         if maximized { IconName::WindowRestore } else { IconName::WindowMaximize },
         if maximized { "还原" } else { "最大化" }),
        ("win-close", WindowControlArea::Close, IconName::WindowClose, "关闭"),
    ] {
        let destructive = matches!(area, WindowControlArea::Close);
        row = row.child(
            div().id(id).test_support()             // 无头测试可 find("win-close")
                .w(px(CAPTION_BUTTON_WIDTH)).h_full().flex().items_center().justify_center()
                .text_color(ink)
                .when(destructive, |d| d.hover(|s| s.bg(cx.theme().danger).text_color(cx.theme().danger_foreground)))
                .when(!destructive, |d| d.hover(|s| s.bg(hover).text_color(ink)))
                .window_control_area(area)          // 原生命中；不需要 on_click
                .aria_label(label)
                .child(Icon::new(icon).size(px(16.))),
        );
    }
    row
}
```

编译注意（`window_control_area` 在 `Div` 上、`div.rs:581`，不需要 `&mut Window`；`is_maximized()` 需要，所以从外层传入）：
- `Icon::new(IconName::X)` 成立：`impl<T: IconNamed> From<T> for Icon`（`$REG/gpui-component-0.11.0/src/icon.rs:59`；`Icon::new(icon: impl Into<Icon>)` 同文件），组件 `IconName` 枚举由 `gpui_kit_assets::__component_icon_names!` 生成（`:18`）；备份写法 `Icon::empty().path("icons/x.svg")`；四个窗控图标 `WindowMinimize / WindowRestore / WindowMaximize / WindowClose` 都在（`title_bar.rs:186-190`）。
- 圆角：`window_corner_radii(window, cx)`（`window_border.rs:28`；`$OMNI/src/app.rs:12520`）。
- 品牌区也要挂 `.window_control_area(WindowControlArea::Drag)`（`title-bar.tsx:99-101` 可拖）；**交互子树必须在 Drag 区之外**（React 对应 `data-tauri-drag-region={false}`，`title-bar.tsx:84-85` 注释：否则点击被 drag region/双击最大化吞掉）。

### 2.4 尺寸映射（React → GPUI）

| React | 值 | GPUI |
| --- | --- | --- |
| `h-[var(--title-bar-height)]` | 36px | `.h(px(36.))` |
| `border-b` | 1px `--border` | `.border_b_1().border_color(theme.border)` |
| `bg-background/60 dark:bg-background/85` | 半透明 | `.bg(theme.background.opacity(0.6))`（Mica 下会透出） |
| 三键容器 `self-stretch` | 36 高 | `.h_full()` + 父 `.items_center()` |
| `.window-control` | 46×36 | `.w(px(46.)).h_full()` |
| hover 12%/20% | 灰底 | `.hover(\|s\| s.bg(theme.muted))`（或 accent 12% alpha） |
| close hover | destructive 底 + 白字 | `.bg(theme.danger).text_color(theme.danger_foreground)` |

### 2.5 macOS

React 侧 macOS 不渲染自绘三键（`window-controls.tsx:106` 的 `useCustomWindowControls` 为 false，用系统红绿灯）。GPUI 侧 `TitleBar::title_bar_options()` 已给 `traffic_light_position`（`title_bar.rs:64`）；自绘标题栏保留品牌+拖拽，三键 `#[cfg(not(target_os = "macos"))]`。最大化/还原只依赖 `window.is_maximized()`，不要自己记账（平台最大化不一定经过你的代码）。

## 3. 主题系统（`$REG/gpui-component-0.11.0/src/theme/mod.rs`）

### 3.1 入口

| 项 | 签名 | 证据 |
| --- | --- | --- |
| 主题对象 | `pub struct Theme { colors: ThemeColor, tokens: ThemeTokens, mode: ThemeMode, font_family, font_size, mono_font_family, mono_font_size, radius, radius_lg, window_radius, shadow, focus_ring, transparent, scrollbar_mode, notification, list, sheet, motion, cursor_blink, .. }` | `:162` |
| 读 | `pub trait ActiveTheme { fn theme(&self) -> &Theme; }`，`impl ActiveTheme for App` → `cx.theme()` | `:44-51` |
| 全局读/写 | `Theme::global(&App)` `:259`；`Theme::global_mut(&mut App)` `:271`（doc：**只改字段**，`tokens`/Base 投影不更新）；推荐 `Theme::update<R>(cx, impl FnOnce(&mut Theme)->R)` `:308` | — |
| token 快照 / 应用 | `theme.semantic_tokens() -> SemanticThemeTokens` `:523`；`theme.apply_semantic_tokens(&tokens)` `:630` | — |
| 同步 base / 切模式 / 判暗 | `Theme::sync_base(&mut App)` `:491`；`Theme::change(mode: impl Into<ThemeMode>, window: Option<&mut Window>, cx: &mut App)` `:408`；`theme.is_dark()` `:360` | — |
| 模式枚举 | `enum ThemeMode { Light, Dark }`（`From<WindowAppearance>`），`ThemeMode::is_dark()` / `name()` | `:835/:843/:848` |
| 字段直读 | `impl Deref for Theme { type Target = ThemeColor }` → `theme.background` | `:162` 下方 |

### 3.2 语义 token 与 `apply_semantic_tokens`（`$REG/gpui-base-0.11.0/src/theme_tokens.rs`）

```rust
pub struct SemanticThemeTokens {        // :12
    pub colors: ColorTokens,            // :22（background foreground surface surface_foreground
                                        //   primary/secondary/muted/accent* destructive* border input ring selection）
    pub radius: RadiusTokens,           // :112  none/sm/md/lg/xl/full = 0/3/6/8/12/9999
    pub spacing: SpacingTokens,         // :136  xxs..xxl
    pub typography: TypographyTokens,   // :177 sans/mono/xs..xl/mono_md（TextStyleToken{size,line_height,weight} :162）
    pub shadow: ShadowTokens,           // :205  sm/md/lg: Vec<BoxShadow>（空 = 关闭阴影）
}
```

`apply_semantic_tokens`（`theme/mod.rs:630-667`）的精确语义：

```text
background→background  foreground→foreground  surface→popover ⚠️不是card  surface_foreground→popover_foreground
primary/secondary/muted/accent*→同名  destructive→danger ⚠️不是destructive  destructive_foreground→danger_foreground
border/input/ring/selection→同名；再回写 legacy tokens.background/popover/primary/secondary/muted/accent/danger
再：radius=tokens.radius.md  radius_lg=tokens.radius.lg  font_family=typography.sans  mono_font_family=typography.mono
    font_size=typography.md.size  mono_font_size=typography.mono_md.size  shadow=(sm/md/lg 任一非空)
```

**顺序坑**：它会覆盖 `font_family/font_size`。安全写法二选一：① 先 `apply_semantic_tokens` 再设 `theme.font_family`；② 先设 `theme.font_family`，再 `semantic_tokens()`（此时 `typography.sans` 取自 `font_family`，`:610`），改 size 后 apply。omnipass 用 ②：`let mut tokens = theme.semantic_tokens(); tokens.typography.md.size = px(BASE_FONT); theme.apply_semantic_tokens(&tokens);`（`$OMNI/src/theme.rs:448-468`）。

### 3.3 `ThemeColor` 可直写的扩展字段

`$REG/gpui-component-0.11.0/src/theme/theme_color.rs` 约 149 个字段。orbit 要用、但**没有 token** 的必须直写：

```text
sidebar sidebar_foreground sidebar_primary sidebar_primary_foreground
sidebar_accent sidebar_accent_foreground sidebar_border sidebar_ring
chart_1..chart_5 chart_bullish chart_bearish
title_bar title_bar_border status_bar status_bar_border
list list_hover list_active list_active_border list_head list_highlight_foreground
table table_head table_head_foreground table_hover table_row_border table_active table_active_border
tab_bar tab_active tab_active_foreground tab_foreground tab_bar_segmented
scrollbar scrollbar_thumb scrollbar_thumb_hover switch switch_thumb caret
button button_foreground button_hover button_active
button_primary* button_secondary* button_danger* primary_hover primary_active secondary_hover secondary_active
danger danger_hover danger_active danger_foreground warning* success* info*
overlay popover popover_foreground group_box group_box_foreground
```

这些字段不经过 token，`Theme::sync_base(cx)` 之后组件才看得到（Base 侧另有一份投影）。

### 3.4 orbit 5 套 oklch 色板

现状（CSS 是单一来源）：

- 5 套预设：`obsidian`（黑曜石 264）/ `deep-sea`（深海 220）/ `twilight`（暮光 25）/ `emerald-night`（翡翠夜 162）/ `daylight`（日光 light）——`apps/desktop-tauri/src/lib/design-tokens.ts:90-138`；生效色值在 `apps/desktop-tauri/src/index.css:60-238`（`[data-palette="..."]` 块）。
- custom 由 accent 派生：`deriveCustomPalette(accent, mode)`（`design-tokens.ts:171-236`），规则 `primary = ring = sidebarPrimary = accent`、`accentBg = color-mix(accent 15%, transparent)`，其余同 obsidian 深基底。
- 持久化 `color_palette` / `custom_palette_accent` / `theme_mode`（`apps/desktop-tauri/src/lib/color-theme.ts:32-39`），切换时给 `<html>` 设 `data-palette` 或 inline override（`:260-310`）。
- 侧栏/图表另有一组 `--sidebar-*`、`--chart-*`（`index.css:84-91` 等）。

GPUI 落点：`apps/desktop-gpui/src/theme/palette.rs`（5 套常量）+ `theme/mod.rs::apply`。

```rust
// palette.rs —— 由 CSS 生成的常量；生产代码不解析 oklch 字符串
pub struct Palette {
    pub id: &'static str, pub mode: PaletteMode, pub chart: [u32; 5],
    pub background: u32, pub foreground: u32, pub card: u32, pub card_foreground: u32,
    pub popover: u32, pub popover_foreground: u32, pub primary: u32, pub primary_foreground: u32,
    pub secondary: u32, pub secondary_foreground: u32, pub muted: u32, pub muted_foreground: u32,
    pub accent: u32, pub accent_foreground: u32, pub destructive: u32, pub destructive_foreground: u32,
    pub border: u32, pub input: u32, pub ring: u32, pub sidebar: u32, pub sidebar_foreground: u32,
    pub sidebar_primary: u32, pub sidebar_primary_foreground: u32,
    pub sidebar_accent: u32, pub sidebar_border: u32,
}
pub const OBSIDIAN: Palette = Palette { id: "obsidian", mode: PaletteMode::Dark,
    background: 0x101318, foreground: 0xEDEFF4, primary: 0x4E8CFF /* oklch(0.62 0.19 264) 近似 */,
    /* ... */ ..Palette::EMPTY };
```

**推荐**：写一次性脚本（Node/Rust）把 `index.css` 每个 `[data-palette]` 块的 `oklch(...)` 转 sRGB hex，生成 `palette.rs`（`color-mix` 在 GPUI 侧无法求值，构建期生成最稳、可 diff、可 CI 校验）。custom accent 需运行期派生时再留一个转换函数：

```rust
/// CSS Color 4：oklch → OKLab → linear sRGB → HSL。仅 custom accent 派生用。
pub fn oklch(l: f32, c: f32, h_deg: f32, alpha: f32) -> Hsla {
    let (a, b) = (c * h_deg.to_radians().cos(), c * h_deg.to_radians().sin());
    let (l_, m_, s_) = (l + 0.396_337_777_4 * a + 0.215_803_757_3 * b,
                        l - 0.105_561_345_8 * a - 0.063_854_172_8 * b,
                        l - 0.089_484_177_5 * a - 1.291_485_548_0 * b);
    let (l3, m3, s3) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    let lin = [4.076_741_662_1 * l3 - 3.307_711_591_3 * m3 + 0.230_969_929_2 * s3,
               -1.268_438_004_6 * l3 + 2.609_757_401_1 * m3 - 0.341_319_396_5 * s3,
               -0.004_196_086_3 * l3 - 0.703_418_614_7 * m3 + 1.707_614_701_0 * s3];
    let srgb = lin.map(|x| { let v = if x <= 0.003_130_8 { 12.92 * x }
        else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }; v.clamp(0., 1.) });
    let (max, min) = (srgb[0].max(srgb[1]).max(srgb[2]), srgb[0].min(srgb[1]).min(srgb[2]));
    let (l2, d) = ((max + min) / 2., max - min);
    let s2 = if d == 0. { 0. } else { d / (1. - (2. * l2 - 1.).abs()) };
    let h2 = if d == 0. { 0. } else if max == srgb[0] { ((srgb[1] - srgb[2]) / d).rem_euclid(6.) / 6. }
        else if max == srgb[1] { ((srgb[2] - srgb[0]) / d + 2.) / 6. }
        else { ((srgb[0] - srgb[1]) / d + 4.) / 6. };
    hsla(h2, s2, l2, alpha)
}
```

### 3.5 token 映射表（orbit CSS → GPUI）

| orbit CSS（`index.css`） | 语义 token | `ThemeColor` 直写 / 备注 |
| --- | --- | --- |
| `--background` / `--foreground` | `colors.background` / `foreground` | 同名｜窗口/页面底、主文字 |
| `--card` / `--card-foreground` | `colors.surface` / `surface_foreground` | `theme.popover` / `popover_foreground`（apply 后按需补写） |
| `--popover` / `--popover-foreground` | 同上 | 同上｜浮层 |
| `--primary` / `--primary-foreground` | `colors.primary*` | 同名｜全局强调（Spinner/FAB） |
| `--secondary` / `--secondary-foreground` | `colors.secondary*` | 同名｜次要面 |
| `--muted` / `--muted-foreground` | `colors.muted*` | 同名｜弱面/hover、次要文字 |
| `--accent` / `--accent-foreground` | `colors.accent*` | 同名｜**hover/选中背景，不是强调色** |
| `--destructive` / `--destructive-foreground` | `colors.destructive*` | `theme.danger` / `danger_foreground` |
| `--border` / `--input` / `--ring` | `colors.border/input/ring` | 同名｜1px 描边、输入框、focus ring |
| （无）/ `--sidebar-*` / `--chart-1..5` | `colors.selection` / 无 token | `theme.selection`（primary 30% alpha）；`theme.colors.sidebar*`；`theme.colors.chart_1..5` |
| `--radius` `0.625rem`=10px、字体、正文 13px、滚动条 | `radius.md/lg`、`typography.sans`、`typography.md.size`、无 token | md=8（控件）/lg=10（卡片）；Segoe UI Variable Text + 中文 fallback；`theme.font_size=13`；`theme.colors.scrollbar*`（10px 圆角滑块） |

### 3.6 `apply` 函数骨架（含 5 主题切换）

```rust
// theme/mod.rs
use gpui_kit::component::{ActiveTheme, Theme, ThemeMode};
use gpui_kit::*;
fn c(hex: u32) -> Hsla { rgb(hex).into() }   // token 字段是 Hsla
pub fn apply(p: &Palette, window: Option<&mut Window>, cx: &mut App) {
    // 1) 明暗：唯一入口（不传 window 时下次按窗口 appearance 生效）
    Theme::change(if p.mode == PaletteMode::Dark { ThemeMode::Dark } else { ThemeMode::Light }, window, cx);
    // 2) 语义 token（17 组一次写全）
    let theme = Theme::global_mut(cx);
    let mut tokens = theme.semantic_tokens();
    tokens.colors.background = c(p.background);   tokens.colors.foreground = c(p.foreground);
    tokens.colors.surface = c(p.card);            tokens.colors.surface_foreground = c(p.card_foreground);
    tokens.colors.primary = c(p.primary);         tokens.colors.primary_foreground = c(p.primary_foreground);
    tokens.colors.secondary = c(p.secondary);     tokens.colors.secondary_foreground = c(p.secondary_foreground);
    tokens.colors.muted = c(p.muted);             tokens.colors.muted_foreground = c(p.muted_foreground);
    tokens.colors.accent = c(p.accent);           tokens.colors.accent_foreground = c(p.accent_foreground);
    tokens.colors.destructive = c(p.destructive); tokens.colors.destructive_foreground = c(p.destructive_foreground);
    tokens.colors.border = c(p.border);           tokens.colors.input = c(p.input);
    tokens.colors.ring = c(p.ring);               tokens.colors.selection = c(p.primary).opacity(0.3);
    // 3) 圆角 / 字号 / 字体（sans 此刻取自当前 font_family，见 §3.2 顺序坑）
    tokens.radius.sm = px(4.);  tokens.radius.md = px(8.);  tokens.radius.lg = px(10.);
    tokens.typography.md.size = px(13.);  tokens.typography.md.line_height = px(20.);
    tokens.typography.sans = fonts::sans();  tokens.typography.mono = fonts::mono();
    theme.apply_semantic_tokens(&tokens);
    // 4) 无 token 的扩展字段（必须在 apply 之后）
    let theme = Theme::global_mut(cx);
    theme.radius = px(8.);  theme.radius_lg = px(10.);
    theme.font_family = fonts::sans();  theme.font_size = px(13.);
    let colors = &mut theme.colors;
    colors.sidebar = c(p.sidebar);  colors.sidebar_foreground = c(p.sidebar_foreground);
    colors.sidebar_primary = c(p.sidebar_primary);  colors.sidebar_accent = c(p.sidebar_accent);
    colors.sidebar_primary_foreground = c(p.sidebar_primary_foreground);  colors.sidebar_border = c(p.sidebar_border);
    colors.sidebar_ring = c(p.ring);
    colors.title_bar = c(p.background);  colors.title_bar_border = c(p.border);
    colors.status_bar = c(p.card);       colors.status_bar_border = c(p.border);
    colors.chart_1 = c(p.chart[0]);      /* chart_2..5 同理 */
    colors.scrollbar = c(p.background);  colors.scrollbar_thumb = c(p.border);  colors.scrollbar_thumb_hover = c(p.muted_foreground);
    // 5) 同步 gpui-base（组件与 base 装饰器读两套投影）
    Theme::sync_base(cx);
}
```

调用链与 omnipass 一致（`$OMNI/src/theme.rs:435-535`：`Theme::change` → `semantic_tokens` → 改 → `apply_semantic_tokens` → 直写 `theme.colors.*` → `radius_lg` → `sync_base`）。5 套 → 模式：obsidian/deep-sea/twilight/emerald-night = Dark、daylight = Light（`design-tokens.ts:90-138`）；custom 的 accent 派生、模式由 `theme_mode` 决定（`:171`）。切换入口：改内存 `Palette` → `apply(p, Some(window), cx)` → 写 `settings.json`（对应 React 三键，`color-theme.ts:32-39`）。

### 3.7 双强调色

- React 事实：`TODO_ACCENT = "#3B82F6"` 硬编码（`apps/desktop-tauri/src/features/todo/shared/constants.ts:17`，04 §5.1 决策），用于 checkbox/选中态/图表；全局主题色走 `--primary`（`index.css:67` = oklch(0.62 0.19 264)）。
- GPUI：`ui/tokens.rs` 加 `pub const TODO_ACCENT: u32 = 0x3B82F6;` + `todo_accent(cx)`（不随主题变）；`theme.primary` 只给 Spinner/FAB/全局强调。**两条路径不互相覆盖**。
- `#4E8CFF`（AGENTS.md 的 themeAccent）桌面 src 中**无独立常量**，只出现在测试夹具 `kanban-group.test.ts:57`——见 §9 未确认点 2。

## 4. 组件清单（以 `gpui-component 0.11` 实际导出为准）

模块全集在 `$REG/gpui-component-0.11.0/src/lib.rs:29-97`（38 个 `pub mod`，`:102-124` 逐个再导出）。下表逐组件给最小构造与受控写法；**没有的明确写「无，需自绘」**（§4.18）。

### 4.1 Button（含 IconButton、DropdownButton）

```rust
let btn = Button::new("save").label("保存").primary()      // primary()/secondary()/danger()/ghost()/link() 来自 ButtonVariants
    .icon(Icon::new(IconName::Save))                      // 图标位；也可 ButtonIcon::new(Spinner)
    .rounded(ButtonRounded::Small)                         // Small/Medium/Large/Size(px)/None
    .loading(self.saving)                                  // 内置 spinners
    .on_click(cx.listener(|this, _e, window, cx| { this.save(window, cx); cx.notify(); }));
let icon_btn = Button::new("more").ghost().w(px(32.)).h(px(32.)).p(px(0.))
    .rounded(px(8.)).child(Icon::new(IconName::Ellipsis).size(px(16.)));   // 图标钮：自拼 child 最稳
```

| API | 证据（`$REG/gpui-component-0.11.0/src/`） |
| --- | --- |
| `Button::new(id)`、`.label`、`.icon(impl Into<ButtonIcon>)`、`.outline()`、`.rounded`、`.tooltip`、`.loading`、`.on_click`、`.on_hover`、`.track_focus`、`.toggled` | `button/button.rs:251/384/410/345/351/416/456/468/477/495/538` |
| `ButtonVariants`（primary/secondary/danger/ghost/link/text/with_variant）、`ButtonVariant`、`ButtonRounded`、`ButtonIcon`、`DropdownButton` | `button/button.rs:50/153`；`button/button.rs:26`（Rounded）；`button/button_icon.rs:25`；`button/dropdown_button.rs:46` |
| 尺寸档来自 `Sizable`（`XSmall/Small/Medium/Large`），默认 Medium；`Toggle`/`ToggleGroup` 另有 | `toggle.rs:51/245` |

### 4.2 Input / Textarea / InputState（受控状态）

```rust
let state = cx.new(|cx| InputState::new(window, cx).placeholder("新任务标题"));
Input::new(&state).appearance(true).h(px(32.)).rounded(px(4.))     // 外观贴近 React 输入框
    .suffix(Icon::new(IconName::Search).size(px(14.)));
// 读：state.read(cx).value() -> SharedString / .text() -> &Rope
// 写：state.update(cx, |s, cx| s.set_value("…", window, cx));   // 清 undo、不发 Change
cx.subscribe(&state, |this, _s, ev: &InputEvent, cx| if matches!(ev, InputEvent::Change) { … });
```

| 事实 | 证据 |
| --- | --- |
| `Input::new(&Entity<InputState>)`；`.appearance(bool)`、`.bordered`、`.focus_bordered`、`.cleanable`、`.mask_toggle`、`.disabled`、`.prefix/.suffix` | `input/input.rs:241/357/363/369/375/381/404/334/339` |
| `InputState = InputBaseState<InputMode>`；`new(window, cx)` | `$REG/gpui-base-0.11.0/src/input/input/mod.rs:10` |
| `set_value` :1312、`value()->SharedString` :1683、`text()->&Rope` :1713、`focus` :1766、`select_all` :3788、`set_placeholder` :1257、`set_disabled` :1465、`set_readonly` :1491、`InputEvent` :141 | `$REG/gpui-base-0.11.0/src/input/base/state.rs` |
| `TextareaState = InputBaseState<TextareaMode>`；`Textarea`（`.auto_grow(min,max)`、`.rows(n)`） | `input/textarea.rs:14`；`$REG/gpui-base-0.11.0/src/input/textarea/mod.rs` |

### 4.3 Checkbox / Switch（受控）

```rust
Checkbox::new("done").label("完成").checked(self.done)
    .on_change(cx.listener(|this, &v, _w, cx| { this.done = v; cx.notify(); }));
Switch::new("notify").checked(self.notify_on).label("提醒").on_change(|&v, _w, cx| { /* 同上 */ });
```

`Checkbox::new` `checkbox.rs:40`、`.label(Text)` :82、`.checked(bool)` :98、`.indeterminate` :109、`.on_change(Fn(&bool,&mut Window,&mut App))` :125；`Switch::new` `switch.rs:37`、`.checked` :58、`.label` :64、`.color(Hsla)` :105、`.on_change` :95。

### 4.4 Select / DropdownMenu

```rust
let state = cx.new(|cx| SelectState::new(ProjectDelegate::default(), None, window, cx));
Select::new(&state).placeholder("选择项目").cleanable(true).menu_width(px(240.)).searchable(true)
    .disabled(self.readonly);
// 自定义选项类型实现 ListDelegate + SearchableListDelegate 后即可用；选中回调走 delegate 的 set_selected
Button::new("sort").label("排序").dropdown_menu(|menu, _w, _cx| menu
    .item(PopupMenuItem::new("按优先级").on_click(|_, _, _| {}))
    .separator().item(PopupMenuItem::new("按截止日期")));
```

`SelectState<D: SearchableListDelegate>` `select.rs:127/158`；`Select::new` :697、`.placeholder` :725、`.menu_width` :713、`.menu_max_h` :719、`.cleanable` :754、`.searchable` :310、`.disabled` :783；`DropdownMenu` 是 **trait**（`menu/dropdown_menu.rs:14`），`.dropdown_menu(f)` :15 / `.dropdown_menu_with_anchor(anchor,f)` :22，`impl DropdownMenu for Button` :44，返回 `DropdownMenuPopover`（`.on_open_change` :72）。**无独立 DropdownSelect 控件**：Select 即下拉选择。

### 4.5 ContextMenu / PopupMenu（实测签名）

```rust
div().id("task-row").child(label)
    .context_menu(cx.listener(|this, menu: PopupMenu, _w, cx| menu
        .item(PopupMenuItem::new("编辑").icon(IconName::Pencil).on_click(…))
        .separator()
        .item(PopupMenuItem::new("删除").icon(IconName::Trash).on_click(…))));
```

`ContextMenu::new(id, element)` `menu/context_menu.rs:57` + `ContextMenuExt::context_menu(closure)` :17；`PopupMenu::item(impl Into<PopupMenuItem>)` `menu/popup_menu.rs:748`、`.separator(mut self)` :700、`.menu(label, Box<dyn Action>)` :483、`.build` :372；`PopupMenuItem::new(label)` :77、`.element` :91、`.submenu(label, Entity<PopupMenu>)` :108、`.icon` :132、`.action(Box<dyn Action>)` :151、`.disabled` :167、`.checked` :186、`.on_click` :202。**右键菜单内联确认**（React 的归档/删除防误触）需自绘：菜单项点击后不改菜单状态，转而在原位置显示确认行。

### 4.6 Popover / Tooltip

```rust
Popover::new("filter-pop").anchor(Anchor::TopLeft).offset(px(4.)).arrow(true)
    .trigger(|_, _, _| Button::new("filter").label("筛选").into_any_element())
    .content(|_, _, _| v_flex().child("内容").into_any_element());
// 富文本 tooltip：Tooltip::element(|w, cx| ...).build(w, cx) 再挂到元素上
```

`Popover::new` `popover.rs:136`、`.anchor(Anchor)` :162、`.offset` :169、`.arrow(bool)` :177、`.trigger` :189、`.default_open` :205、`.open(bool)` :215、`.on_open_change` :225、`.content(Fn(&mut Window,&mut App)->impl IntoElement)` :253、`.overlay_closable` :244；`Tooltip::new(text)` `tooltip.rs:49`、`Tooltip::element` :59、`.action` :75、`.key_binding` :81、`.build` :87、`ManagedTooltipExt::apply` :286。

### 4.7 Dialog / AlertDialog / Sheet（对话框栈与抽屉）

```rust
window.open_dialog(cx, |dialog, _w, _cx| dialog
    .title("删除任务").child("确认删除？")
    .button_props(DialogButtonProps::default().ok_text("删除").ok_variant(ButtonVariant::Danger))
    .on_ok(|_, window, cx| { …; true })            // 返回 bool：true 关闭
    .on_close(|_, _, _| {}));
window.open_sheet(cx, |sheet, _w, _cx| sheet.title("任务详情").size(DefiniteLength::Fraction(0.4)));
```

| 事实 | 证据 |
| --- | --- |
| `Dialog::new(cx)` builder：`.title`/`.content`/`.footer`/`.button_props`/`.on_ok`/`.on_cancel`/`.on_close`/`.close_button`/`.w/.max_w`/`.overlay_closable` | `dialog/dialog.rs:375/414/405/433/47/463/485` |
| `DialogButtonProps` 是 `#[derive(Clone, Default)]`，`.ok_text` :60、`.ok_variant` :66；未设字段用默认 | `dialog/dialog.rs:46-103` |
| `AlertDialog::new(cx)`、`.confirm()`、`.title/.description`、`.ok_text/.cancel_text` | `dialog/alert_dialog.rs:81/97/170/178` |
| `WindowExt::open_dialog`（builder 是**渲染闭包**，重建会重跑：`InputState` 等持久 entity 必须在 open 前建好，勿在闭包里 `cx.new`）、`open_sheet`/`open_sheet_at`/`has_active_sheet`/`close_sheet` | `window_ext.rs:52/20/30/35/38` |
| `Root::open_dialog` / `open_sheet_at`（多对话框用编号栈，关闭后恢复前一个焦点） | `$REG/gpui-base-0.11.0/src/root.rs:180`；`root.rs:392/531` |
| `Sheet::new(window, cx)`、`.title`、`.footer`、`.size(DefiniteLength)`、`.on_close` | `sheet.rs:58/75/93/99/105/131` |

### 4.8 Notification（**无 Toast/Snackbar 组件**）

```rust
window.push_notification(Notification::new().success("已保存").autohide(true), cx);   // 右下角队列
// 需要自定义样式/位置：自绘 toast 队列（omnipass 即自绘 $OMNI/src/app.rs:324-782）
```

`Notification::new()` `notification.rs:174`、`.info/.success/.warning/.error` :203-224、`.title` :250、`.icon` :258、`.placement(Anchor)` :273、`.delivery(NotificationDelivery)` :297、`.autohide(bool)` :321、`.on_click` :327、`.action` :347；`NotificationList::new(window,cx)` :722、`.push` :832、`.clear` :999；`Root::push_notification` `root.rs:577`。**Toast/Snackbar 无组件**：短提示用 Notification+autohide，或自绘（orbit 需「动作按钮恒贴最右」的卡面，建议自绘）。

### 4.9 Table / DataTable

`Table` `table/table.rs:42`、`TableHeader` :161、`TableBody` :233、`TableFooter` :301、`TableRow` :374、`TableHead` :466、`TableCell` :559；`TableDelegate`（`columns_count`/`rows_count`/`column`/`perform_sort`）`table/delegate.rs:16`；`DataTable<D: TableDelegate>::new(&Entity<TableState<D>>)` `table/data_table.rs:101/113`。静态表格用 `<table>` 家族即可，虚拟长表用 §4.10。

### 4.10 VirtualList（任务列表的正解）

```rust
// 只在可见范围渲染 row；item_sizes 由 row 高度预计算（可先全量估高，滚动中测量修正）
let list = v_virtual_list(
    cx.entity(), "tasks", Rc::new(self.row_sizes()),   // Rc<Vec<Size<Pixels>>>
    |this, range: Range<usize>, _window, cx| range.map(|ix| this.render_row(ix, cx)).collect(),
).track_scroll(&self.scroll_handle);
// 跳转：self.scroll_handle.scroll_to_item(ix, ScrollStrategy::Top);
```

`v_virtual_list` `$REG/gpui-base-0.11.0/src/virtual_list.rs:139`、`h_virtual_list` :160、`VirtualListScrollHandle` :42、`scroll_to_item(ix, ScrollStrategy)` :107；`VirtualList` :216（`.with_item_to_measure_index`）。内部 base = `div().id().size_full().overflow_scroll().lock_scroll_axis().track_scroll(&handle)`。

### 4.11 List / ListState

`ListState<D: ListDelegate>::new(delegate, window, cx)` `list/list.rs:84/110`、`.selected_index()->Option<IndexPath>` :219；`List<D>::new(&Entity<ListState<D>>)` :838/849、`.search_placeholder` :871；`ListEvent` :46。适合**几百行以内**的列表；上万任务用 §4.10。

### 4.12 Tabs / Segmented（**无独立 Segmented 组件**）

```rust
TabBar::new("view-tabs").segmented().selected_index(self.view_ix)   // 分段控件 = TabVariant::Segmented
    .children([Tab::new().label("列表"), Tab::new().label("看板")])
    .on_click(cx.listener(|this, &ix: &usize, _w, cx| { this.view_ix = ix; cx.notify(); }));
```

`TabVariant::{Tab,Outline,Pill,Segmented,Underline,Folder}` `tab/tab.rs:50`；`Tab::new()` **无参** :623、`.label(impl Into<SharedString>)` :628、`.icon(impl Into<Icon>)` :644、`.segmented()` :668、`.with_variant` :650、`.on_click` :704、`.aria_label` :634；`TabBar::new(id)` `tab/tab_bar.rs:68`、`.segmented()` :107、`.selected_index(usize)` :173、`.children(...)` :161、`.on_click(Fn(&usize,&mut Window,&mut App))` :187（设置后子 Tab 的 on_click 被忽略）、`.prefix/.suffix` :149/155。

### 4.13 Progress / Spinner / Skeleton

```rust
Progress::new("progress").value(self.pct * 100.).color(cx.theme().primary).h(px(6.)).rounded(px(999.));
Spinner::new();                                    // 颜色：.color(cx.theme().primary)
Progress::new("indet").loading(true);              // 不确定态（忽略 value）
Skeleton::new().secondary();                       // 或 .w()/.h()
```

`Progress::new(id)` `progress/progress.rs:15/27`、`.value(f32)` :57（**0–100，不是 0–1**）、`.color` :49；`ProgressCircle` :17/30/53/61；`Spinner::new()` `spinner.rs:20`、`.color` :41、`.icon` :35；`Skeleton::new()` `skeleton.rs:17`、`.secondary()` :25。

### 4.14 Calendar / DatePicker / TimeField（日期相关都在 `time/`，有）

```rust
let cal = cx.new(|cx| CalendarState::new(window, cx));    // 选中/月份状态在 state
Calendar::new(&cal).number_of_months(1);
let pick = cx.new(|cx| DatePickerState::new(window, cx));
DatePicker::new(&pick).placeholder("选择日期").cleanable(true).appearance(true);
```

`Calendar::new(&Entity<CalendarState>)` `time/calendar.rs:38/48`、`.number_of_months` :58；`DatePickerState::new` `time/date_picker.rs:153/186`、`.date_format` :256、`.date()` :308；`DatePicker::new` :542/600、`.cleanable` :623、`.appearance` :641；`TimeField` `time/time_field.rs:43/53`。**农历/节气/节假日着色需自绘日格**（CalendarState 无自定义 cell hook，见 §9 未确认点 4）。

### 4.15 Form / Field

`Form::new()/horizontal()/vertical()` `form/form.rs:30/40/45`、`.child(Field)`、`.columns(n)`、`.footer`；`Field::new()` `form/field.rs:101`、`.label`、`.description`、`.required`、`.col_span`；便捷 `v_form()/h_form()/field()` `form/mod.rs:8-18`。**无校验框架**，错误信息自行拼 `description`。

### 4.16 Scrollable

`Scrollable<E>` `scroll/scrollable.rs:67`、`ScrollableElement` trait（`.id` :92、`impl for Div` :231）；`v_scrollable()/h_scrollable()` 便捷构造在 `scroll/mod.rs`。常规滚动直接 `div().overflow_y_scroll()` 即可。

### 4.17 其余可用（照需查）

accordion / alert / avatar / badge / breadcrumb / bubble / carousel / chart / clipboard / collapsible / color_picker / combobox / command / description_list / diff / dock / empty / grid_layout / group_box / highlighter / history / hover_card / kbd / label / link / marker / message / message_scroller / native_menu / pagination / plot / questionnaire / radio / rating / resizable / searchable_list / separator / setting / shimmer / slider / speech / status_bar / stepper / tag / text / toolbar / tree（`src/lib.rs:29-97`）。

### 4.18 无组件 → 必须自绘（附建议）

| 需求 | 结论 | 自绘建议 |
| --- | --- | --- |
| Toast/Snackbar（带 action、贴最右） | 无 | 自绘队列 + `Notification` 风格卡面；`root.push_notification` 只做兜底 |
| Segmented 分段控件 | 无独立件 | 用 `TabBar::segmented()`；需 React 那种滑块 indicator 时自绘 div + `with_animation` |
| 36px 标题栏（品牌+图标导航+三键） | 组件 `TitleBar` 是 48 档且带菜单 | 自绘（§2），只用 `WindowControlArea` |
| 侧栏（224↔48、分组、折叠） | 组件 `Sidebar` 需实现 `SidebarItem`、默认宽度不同 | 自绘 div（§8.2）；`SidebarCollapsible` 可参考 |
| 右键菜单内联确认 | 无 | 菜单项点击后切换到自绘确认行（保持菜单展开） |
| 主题色底白字 Tooltip（orbit 口径） | 组件 tooltip 默认 popover 色 | 配 token 或自绘浮层（`bg=primary, text=primary_foreground`） |
| 农历/节假日日历格 | 无 | 自绘月格 + 复用 `Calendar` 的日期语义 |
| 命令面板 ⌘K | 有 `command` 模块 | 直接可用，样式按 orbit 调 |

### 4.19 布局 / 文本原语（Tailwind → GPUI 对照）

| Tailwind / React | GPUI | 说明 |
| --- | --- | --- |
| `flex` / `flex-col` / `items-center` / `justify-between` / `gap-2` | `div().flex()` / `.flex_col()` / `.items_center()` / `.justify_between()` / `.gap_2()` | `div`/`h_flex()`/`v_flex()` 自带 Flex 上下文；`gap_N` = N×4px |
| `w-full` / `h-full` / `flex-1` / `min-w-0` / `shrink-0` | `.w_full()` / `.h_full()` / `.flex_1()` / `.min_w_0()` / `.flex_shrink_0()` | 文本溢出裁剪必须配 `overflow_hidden` |
| `p-2` / `px-3` / `py-1.5` / `m-*` | `.p_2()` / `.px_3()` / `.py_1p5()` / `.m_2()` | 数字即 0.25rem 刻度（1 = 4px）；orbit 走 `ui/tokens.rs` 常量 |
| `rounded-md` / `rounded-lg` / `rounded-full` | `.rounded(px(6.))` / `.rounded(px(8.))` / `.rounded_full()` | orbit 半径 4/6/8/10/12/999（§3.5） |
| `border` / `border-b` / `border-border` | `.border_1()` / `.border_b_1()` / `.border_color(cx.theme().border)` | `border_t/b/l/r` 同族 |
| `overflow-auto` / `overflow-hidden` | `.overflow_y_scroll()` / `.overflow_hidden()` | 程序滚动/读位置需 `.id("x").track_scroll(&handle)` |
| `absolute inset-0` / `relative` | `.absolute().inset_0()` / 父 `.relative()`；盖层加 `.occlude()` | 遮罩、浮层、prepaint 探针 |
| `grid grid-cols-3` | `.grid().grid_cols(3)`，或 `grid_layout` 模块的 `Grid` | 复杂九宫格优先 grid |
| `text-sm` / `text-xs` / `font-medium` / `truncate` | `.text_sm()` / `.text_xs()` / `.font_weight(FontWeight::MEDIUM)` / `.text_ellipsis().whitespace_nowrap()` | 字号由 typography token 定（orbit 正文 13px/20px）；多行省略无内置，需 `overflow_hidden` + 手动计高 |
| 富文本 `Text.rich` | `StyledText` / 文本 run（`gpui-pre` text_system）、`TextAlign` | 内联代码/链接拆 run 拼；`text` 模块见 §4.17 |

## 5. 状态 / 事件 / 异步

### 5.1 Entity 模型

视图 = `Entity<T>`；`cx.new(|cx| T::new(window, cx))` 创建，`entity.read(cx)` 只读，`entity.update(cx, |t, cx| ...)` 写。跨层持有用 `WeakEntity<T>`（避免所有权循环），渲染里 `weak.upgrade()` 处理 `None`。大状态拆分：`AppState`（会话/设置/缓存）+ 各页面 `Entity`，页面持 `WeakEntity<AppState>`。

### 5.2 事件（父子通信，`$REG/gpui-pre-0.3.14/src/app/context.rs`）

| API | 证据 |
| --- | --- |
| `impl EventEmitter<Evt> for T`；`Context::emit<Evt>(&mut self, event: Evt)`（要求 `T: EventEmitter<Evt>`） | 同文件；`:739` |
| `Context::subscribe<T2,Evt>(&mut self, entity: &Entity<T2>, on_event: impl FnMut(&mut T, Entity<T2>, &Evt, &mut Context<T>)) -> Subscription`；`Context::listener<E>(&self, impl Fn(&mut T,&E,&mut Window,&mut Context<T>)) -> impl Fn(&E,&mut Window,&mut App)` | `:93`；`:241` |

```rust
impl EventEmitter<TaskEvent> for TaskRow {}
cx.emit(TaskEvent::Toggled { id, done: true });                     // 子组件触发
self._subs.push(cx.subscribe(&row, |this, _row, ev: &TaskEvent, cx| { this.apply(ev); cx.notify(); }));
// Subscription 必须存字段：drop 即退订（事件收不到的常见根因）
```

### 5.3 异步 / 定时器 / 后台

| API | 证据 |
| --- | --- |
| `Context::spawn<AsyncFn,R>(&self, f) -> Task<R>`，`f: AsyncFnOnce(WeakEntity<T>, &mut AsyncApp) -> R` | `app/context.rs:225` |
| `App::background_executor() -> BackgroundExecutor`；`BackgroundExecutor::timer(duration) -> Task<()>`（0 立即 ready） | `app.rs:383`；`executor.rs:200` |
| `AsyncApp::spawn` / `AsyncWindowContext::spawn` | `app/async_context.rs:218 / :365` |
| `WeakEntity::update(cx, f) -> Result<R>` / `update_in`（需 `VisualContext`）；`Entity::update` / `update_in` | `app/entity_map.rs:883/899`；`:577/603` |

```rust
// 防抖保存（150ms）：Task 存字段，避免被 drop 取消
self._save_task = Some(cx.spawn(async move |this, cx| {
    cx.background_executor().timer(Duration::from_millis(150)).await;
    let _ = this.update(cx, |this, cx| { this.save_service.flush(); cx.notify(); });
}));
// 首帧后再恢复状态
cx.spawn(async move |this, cx| {
    cx.background_executor().timer(Duration::from_millis(0)).await;
    let _ = this.update_in(cx, |this, window, cx| this.restore(window, cx));
}).detach();
```

铁律（`$OMNI/src/main.rs:199-220` 注释与实现）：**后台线程不能碰 Entity**——`background_executor().spawn` 只做纯 `Send` 计算，结果回前台用 `cx.spawn` + `weak.update`；`Task` 不 `detach()` 会在 drop 时取消（常驻循环要么 detach 要么存字段）；`open_window` 闭包里输入框还没布局，需要焦点/尺寸的初始化要等一帧（omnipass 用 `timer(0/1500ms)`）。

### 5.4 服务层 → UI（orbit 的 db-change 链）

```text
core eventbus（tokio broadcast）
  └─ ServiceRuntime（background thread，持有 orbit-core handle）
       └─ 每个事件 → 通过 gpui::AsyncApp（或 channel）回到前台
            └─ AppState::apply_change(ev) → cx.emit(AppEvent::DbChanged{keys})
                 └─ 各页面 subscribe → 重新 query core → cx.notify()
```

GPUI 侧不要让 core 直接持有 `Entity`：用 `std::sync::mpsc`/`tokio::sync::broadcast` + 常驻 `cx.spawn` 转前台更新。「事件队列 + `timer` 轮询」是最简单且事件量级足够的方案（`background_executor` 不能 await 任意 future）。

### 5.5 快捷键 / Action

| API | 证据 |
| --- | --- |
| `gpui_kit::actions!` 宏 | `$REG/gpui-kit-0.11.0/src/lib.rs:52-81` |
| `Div::on_action<A: Action>` / `on_key_down` / `on_key_up` | `$REG/gpui-pre-0.3.14/src/elements/div.rs:482/520/552` |
| `Window::on_action` / `on_action_when` | `window.rs:7429/7449` |

```rust
gpui_kit::actions!(orbit, [NewTask, ToggleSidebar, QuickAdd]);
div().on_action(cx.listener(|this, _: &NewTask, window, cx| this.new_task(window, cx)))
     .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| { /* Esc 关弹层 */ }))
```

### 5.6 动画 / 页面入场

```rust
// 入场：把「进度」当 0→1 状态，with_animation 只负责逐帧插值（250ms + 32px，对齐 omnipass）
div().with_animation("page-enter", Animation::new(Duration::from_millis(250)).with_easing(ease_in_out),
    move |el, delta| el.opacity(delta).mt(px(32.) * (1. - delta)));
```

| 事实 | 证据 |
| --- | --- |
| `with_animation(id, Animation, impl Fn(El, f32)->El)`、`Animation::new(duration).with_easing(..)` | `$REG/gpui-pre-0.3.14/src/elements/animation.rs:84`、`Animation` :15 |
| `ease_in_out(f32)->f32`；`cubic_bezier(x1,y1,x2,y2)` / `ease_in_out_cubic` | `animation.rs:500`；`$REG/gpui-base-0.11.0/src/animation.rs:14/88` |

### 5.7 桌面集成（单实例 / 托盘 / 全局热键 / 文件对话框）

- **单实例**：`single_instance::acquire()`，拿不到锁直接 `return`（`$OMNI/src/main.rs:25-33`；crate `single_instance` 0.3）。
- **托盘**：`tray-icon` 0.19 + `raw-window-handle` 0.6（`$OMNI/Cargo.toml`）；GPUI 无内置，菜单回调只做 `weak.update(cx, |this, cx| cx.emit(AppEvent::Tray(..)))`。
- **全局热键**：`global-hotkey` 0.6（同上），回调同样经 `weak.update` 回前台——**热键线程里不要直接碰 Entity/Window**。
- **文件对话框**：`rfd` 0.17（`rfd::FileDialog::new().pick_file()`），阻塞 API 放 `cx.background_executor().spawn`，结果回前台再更新（omnipass `$OMNI/src/app.rs` 搜 `rfd::`）。
- **剪贴板**：`cx.write_to_clipboard(ClipboardItem::new_string("…"))` / `cx.read_from_clipboard()`（`app.rs:1972/1938`）。

## 6. 测试

### 6.1 开关

- dev-dependencies：`gpui-kit = { version = "=0.11.0", features = ["test-support"] }`（`$OMNI/Cargo.toml` 实证）。
- 属性宏：`#[gpui_kit::test] fn case(cx: &mut TestAppContext)`。
- 导入（**不要 glob**）：`use gpui_kit::test::TestWindowExt as _; use gpui_kit::{App, AppContext as _, TestAppContext, Window, WindowOptions, px, size};`

### 6.2 工具表

| 工具 | 用法 | 证据 |
| --- | --- | --- |
| `TestWindowExt` | `find(id) -> ElementSnapshot`、`try_find`、`find_all`、`within(id)`、`render_frame(&mut App)`、`click`、`click_at(id, offset, cx)`、`click_with_options`、`click_with_modifiers`、`right_click`、`double_click`、`hover`、`scroll(id, delta, cx)`、`drag(from,to,cx)`、`drag_to`、`press(key, cx)`、`input(text, cx)` | `$REG/gpui-kit-0.11.0/src/test.rs:33-75` |
| `ClickOptions` / `TestQueryExt` / `TestEventExt` / `TestInput` | `new().with_offset(Point).with_button/count/modifiers`；`elements()/find_by_label/find_all_by_role`；`pointer_*/key_*/change_modifiers`；IME `commit_text/compose_text/marked_text_range/unmark_text` | `test.rs:80-135`；`test/query.rs:7`；`test/events.rs:12`；`test/input.rs:11` |
| `TestAppContextExt::wait_for` | `cx.wait_for(handle, timeout, \|window, cx\| bool).await`：每 10ms（测试时钟）刷帧，超时 panic 并打印已注册路径；**必须在 window update 之外调用** | `test.rs:572-590` |
| `TestAppContext` / `VisualTestContext` | `single()`、`add_window(build)`、`open_window`、`add_empty_window() -> &mut VisualTestContext`、`update/read`、`update_window(AnyWindowHandle, f)`、`write_to_clipboard/read_from_clipboard`；VC 另有 `update(\|window,cx\| ..)`、`from_window`、`run_until_parked()` | `test_context.rs:220/298/321/345/285/94/400/406`；`:882/892/901/909` |
| `ElementSnapshot` | `role/path/checked/indeterminate/selected/expanded/value/bounds/visible/focused/disabled/label/description/placeholder`；**不可变**，交互后重查；`None` = 未上报 ≠ false | `$REG/gpui-base-0.11.0/src/test_support.rs:25-120` |
| `.test_support()` | `TestSupportExt::test_support()` 把元素注册进观测树（feature 关时 no-op）；**必须在 `.track_focus(&handle)` 之前** | `$REG/gpui-base-0.11.0/src/observe.rs:20`；`TESTING.md` |

### 6.3 可跑回归用例骨架

```rust
// apps/desktop-gpui/src/ui_shell_tests.rs（结构照 $OMNI/src/ui_shell_tests.rs:31-100）
use gpui_kit::test::{TestAppContextExt as _, TestWindowExt as _};
use gpui_kit::{App, AppContext as _, TestAppContext, WindowOptions, px, size};
fn open_app(cx: &mut TestAppContext)
    -> (gpui_kit::AnyWindowHandle, gpui_kit::Entity<OrbitApp>, gpui_kit::Entity<Root>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::apply(&theme::palette::OBSIDIAN, None, cx);
        let (window, view) = gpui_kit::open_window(WindowOptions {
            window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds {
                origin: Default::default(), size: size(px(1280.), px(832.)) })),
            ..Default::default()
        }, cx, |window, cx| cx.new(|cx| OrbitApp::new(window, cx))).expect("headless window");
        (window, view, view.read(cx).root.clone())
    })
}
#[gpui_kit::test]
fn sidebar_collapse_toggles_geometry(cx: &mut TestAppContext) {
    let (handle, view, _root) = open_app(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.draw(cx).clear(cx);                                    // 首帧
        assert!(window.try_find("sidebar-toggle").is_some(), "toggle rendered");
        assert_eq!(window.find("sidebar").bounds().size.width, px(224.));   // 展开态
        window.click("sidebar-toggle", cx);                           // 真实命中测试
        assert!(view.read(cx).sidebar_collapsed);
        window.render_frame(cx);                                      // 改状态后重排一帧
        assert_eq!(window.find("sidebar").bounds().size.width, px(48.));
    }).unwrap();
}
```

补充：改状态后要 `window.render_frame(cx)` 才看到新几何（`test.rs:44`）；异步断言用 `wait_for`（window update 之外）；`press("enter")` 发原生 key 事件（不能靠注入 IME 换行模拟），`input()` 只给当前焦点；动画是墙钟——几何断言用 reduced motion 或等真实入场；Windows 上 `--test rendering` 目标被跳过（pinned gpui 无 headless renderer，`TESTING.md` 末段），像素回归只能在 macOS/Linux CI 或真机截图。

## 7. 已知坑表（现象 / 原因 / 规避 / 出处）

### 7.1 Argus `AGENTS.md`（`$ARGUS/AGENTS.md`，逐条）

| # | 现象 | 原因 | 规避 |
| --- | --- | --- | --- |
| 1 | `recursion limit reached while expanding #[test]` | 测试模块 `use super::*` 带进 GPUI 的 `test` 属性宏，与标准 `#[test]` 同名递归 | 测试模块逐项导入；`Duration` 歧义写 `std::time::Duration`（`AGENTS.md:53`；`$OMNI/src/ui_shell_tests.rs:9-10`） |
| 2 | 开发构建断言 `hover style already set` 并中止 | 一个元素只能设一次悬停样式 | 共用辅助函数把颜色作参数，只在一处 `.hover()`（`:54`） |
| 3 | `WindowKind::PopUp` 内容窄 14px、底部被裁 | PopUp 四周各 7px 不可见边框 | 按客户区（GetClientRect/ClientToScreen）算尺寸（`:55`） |
| 4 | 固定高方框里图片溢出 | `img()` 用百分比宽时按原图比例取高 | 图片给绝对宽高（`:56`） |
| 5 | 出现「不存在的滚动范围」 | `overflow_y_scroll` 里的 `absolute().inset_0()` 探针让末尾内边距算作溢出 | 读 `ScrollHandle::bounds()`（`:57`） |
| 6 | 量出的边界比实际低一个行高 | `on_prepaint` 探针是无定位绝对子元素、落在文字流之后 | 测试锚点改 `canvas(...).absolute().inset_0()`（`:58`） |
| 7 | 定时器晚数百毫秒 | `background_executor().timer` 在界面线程繁忙时被推迟 | 延迟敏感计时用原生 `SetTimer`（`:59`） |
| 8 | 子视图不刷新 | 被通知的**未缓存**视图不会刷新它内部的缓存视图 | `ViewElement::following` 或让被通知视图进缓存（`:60`） |
| 9 | 分组覆盖层差一个设备像素 | 从表格框架顶部排版、按到原点距离取整 | 从同一原点排版（`:61`） |
| 10 | 提示区域无法监听点击 | `plain()`/`plain_text()` 方框不接受监听/id/透明度 | 交互用 `div`；提示用 `on_prepainted` 上报（`:49`） |
| 11 | 浮层有莫名投影 | 组件库默认给菜单/下拉/提示/通知加阴影 | 显式 `.shadow_none()`；对话框才保留遮罩与投影（`:33`） |
| 12 | 内置文案是英文/意大利文 | locales 只有 en/zh_CN/zh_TW/it | Dialog 默认按钮、Select placeholder 等显式传文案（`:32`） |
| 13 | 图标空白 | 资源里没有该 SVG；`github` 是实心标志、`history`/`trash-2` 等旧名已改 | 先 `ls assets/icons`；只用随附 Lucide，不新增自绘 SVG；图标动效只做一次性整体变换（`:30`） |

### 7.2 本次核对的 GPUI Kit 坑

| 现象 | 原因 | 规避 | 证据 |
| --- | --- | --- | --- |
| 设了 `theme.font_family` 不生效 | `apply_semantic_tokens` 用 `tokens.typography.sans` 覆盖 | 先设 font 再 `semantic_tokens()`，或 apply 后再设 | `theme/mod.rs:630-667`、`:610` |
| 改 `theme.colors` 组件不变 | `global_mut` 不更新 `tokens`/Base 投影 | `Theme::update` 或改完 `apply_semantic_tokens` + `sync_base` | `theme/mod.rs:271`、`:491` |
| `destructive` 设了还是默认色 | token 名 `destructive`，Theme 字段是 `danger` | 按 §3.5 映射 | `theme/mod.rs:648` |
| 输入框每次重建丢焦点 | `open_dialog` builder 是渲染闭包，每次重建都 `cx.new` | entity 在 open 前建好，闭包里只用 | `window_ext.rs:52` doc |
| Progress 一直满/空 | `.value()` 是 0–100 不是 0–1 | `value * 100.` | `progress/progress.rs:57`、`$OMNI/src/ui/widgets.rs:543` |
| 图标空白且不报错 | 路径不存在时静默 | 启动前校验图标清单，或统一走 `IconName` | `$OMNI/src/main.rs:31-32` |
| 标题栏拖不动 / 点按钮顺便拖窗 | 交互子树落在 `WindowControlArea::Drag` 内 | 三键/品牌交互单独分区，Drag 只放中间空白 | `title-bar.tsx:84-85`、`$OMNI/src/app.rs:12542` |
| 最大化后四角有缝 | 未按最大化归零圆角 | `window_corner_radii(window, cx)` | `window_border.rs:28`、`$OMNI/src/app.rs:12520` |
| 子组件收不到事件 | `Subscription` 没存字段，更新里被 drop | 存 `Vec<Subscription>` | `app/context.rs:93` |

### 7.3 omnipass 文档记过的复刻坑（`$OMNI/docs/38*`）

| 现象 | 规避 |
| --- | --- |
| Tauri `32px` 控件高 vs Argus `48px` 范式；`--primary` 与 `TODO_ACCENT` 混用 | 一律按 React 尺寸（`theme.rs:26` `TOOLBAR_HEIGHT=32`），不抄 Argus 视觉规格；两套强调色分开（§3.7） |
| 组件库 `TitleBar`/`Sidebar`/`Dialog` 默认外观与 shadcn 不一致 | 只借 API 不借默认样式，统一在 `ui/widgets.rs` 原语层收口 |
| 中文字体回退顺序错出现日文字形 | 中文族（Microsoft YaHei UI）必须排在日文族（Yu Gothic UI）之前（`$OMNI/src/theme.rs:148-176`） |
| 等宽数字抖动（计数、时间） | `FontFeatures` 开 `tnum`（`theme.rs:176` 附近） |

## 8. orbit 专用施工建议

### 8.1 36px 标题栏

- 尺寸：高 36、三键 46×36、图标 16、border-b 1px（§2.4）；三段结构 = 品牌 + `drag`（`w_0().flex_grow(1.)`）+ 三键，品牌区也 Drag。
- 状态：只依赖 `window.is_maximized()` 切图标，不自记「是否最大化」。
- hover/active：非关闭键 `theme.muted`（≈12%/20% alpha），关闭键 `theme.danger` 反色；`focus-visible` 用 `theme.ring` 内缩 2px。 无头测试 id：`title-bar` / `win-min` / `win-max` / `win-close`，断言三键 bounds（46×36）且 `window_control_area` 不参与布局。
- macOS：三键 `#[cfg(not(target_os = "macos"))]`，用系统红绿灯（`title_bar.rs:64` 已给位置）。

### 8.2 侧栏折叠（224 ↔ 48）

React：展开 `w-56`=224、折叠 `w-12`=48（`project-sidebar.tsx:393/563`）；决策 `resolveSidebarCollapsed({isNarrow, manual})`，`<1024px` 自动折叠、手动优先，键 `orbit.sidebar.manualCollapsed`（`features/todo/shared/sidebar-collapsed.ts`）。

```rust
const SIDEBAR_EXPANDED: f32 = 224.;
const SIDEBAR_COLLAPSED: f32 = 48.;
div().id("sidebar").test_support().h_full().flex_shrink_0()
    .w(px(if self.collapsed { SIDEBAR_COLLAPSED } else { SIDEBAR_EXPANDED }))
    .border_r_1().border_color(theme.border).bg(theme.colors.sidebar)
    .flex().flex_col().overflow_hidden()
```

- 动画：`with_animation("sidebar", Animation::new(dur).ease_in_out(), |el, t| el.w(px(lerp(...))))`（`$REG/gpui-pre-0.3.14/src/elements/animation.rs:84`）或首版不做动画；动画期 `overflow_hidden` 防文字溢出。
- 折叠态图标列对齐：React「图标 left 24、文字 left 48」由 px-3 行容器（12+12）推导（`project-sidebar.tsx:1180`）；GPUI 折叠态 `w(48) + justify_center`，展开态每行 `px(12.)` + 图标 `w(16.)` + `gap(12.)`。
- 断点：resize 时读 `window.viewport_size().width < px(1024.)`（`window.rs:3320`），在 `Root` 层统一更新 `collapsed`；折叠态 hover 出主题色 tooltip。

### 8.3 列表虚拟化

- 主列表（今天/项目任务）用 `v_virtual_list`（§4.10）；行高固定档（32 单行 / 56 双行 / 分组头 28），`item_sizes` 预算、数据变后重建。
- 分组（逾期/今天/收藏）：两条虚拟列表，或把分组头算进行尺寸；**不要**指望 CSS sticky（GPUI 无 sticky，需自绘吸顶）。
- 选中/拖拽：行 `div().id(("task", uuid))`，`on_click` 用 uuid 不用 idx。
- 性能验收：`docs/09` 的内存门禁在 GPUI 侧重跑（1k/5k/10k 任务滚动后 RSS），别只测帧率。

### 8.4 抽屉 / 对话框栈

- 对话框：`Root::open_dialog` 自带栈（编号递增、关闭恢复前焦点），确认类统一走它 + `DialogButtonProps`。
- 表单抽屉：`WindowExt::open_sheet`；`Sheet` 无栈（`has_active_sheet` 只有一个）→ **多层抽屉自管 `Vec<SheetKind>`**。
- 右键确认内联：`PopupMenu::build` 保菜单不关（§4.5），不要先关再开 dialog。
- Esc：`Root` 层按「栈顶优先」统一分派，别让每个组件各监听（重复响应）。 遮罩：`div().absolute().inset_0().bg(theme.overlay).occlude()`（`$OMNI/src/ui/widgets.rs` 的 `scrim`），点击关闭写在遮罩上。

### 8.5 5 主题切换

- 内存模型 `AppSettings { palette_id: PaletteId, custom_accent: Option<Hsla>, mode: ThemeMode }`，与 React 三键一一对应（`color-palette` / `custom_palette_accent` / `theme_mode`）。
- 切换流程：改设置 → `theme::apply(palette, Some(window), cx)` → `Theme::sync_base` → 全窗口刷新（逐 handle `update` + `refresh`；`cx.refresh_windows()` 是否存在未核实，见 §9）→ 写盘。
- 预设切换不重建窗口；`Theme::change` 内部换 `light_theme/dark_theme` 并通知（`theme/mod.rs:408`）。 custom 照搬 `deriveCustomPalette` 规则（`design-tokens.ts:171-236`），不要只换 primary；**扩展字段（sidebar/chart/title_bar）每次都要重写**（token 不含它们）。

### 8.6 双强调色

- `TODO_ACCENT = 0x3B82F6`（`constants.ts:17`）只给待办语义：checkbox 选中、行选中、图表、完成态。
- `theme.primary = 色板 accent` 给全局：Spinner、FAB、focus ring、链接。
- 各出一个函数（`todo_accent()` / `cx.theme().primary`），业务代码不许出现裸 `#3B82F6`。
- 优先级六色/状态色照 `PRIORITY_COLOR`/`STATUS_COLOR`（`constants.ts:20/33`）平移成常量表，不用主题色替代（语义色深浅主题都不变）。

### 8.7 图标映射脚本思路

React 用 `lucide-react` 的 PascalCase 组件名，GPUI 用 `gpui-kit-assets` 的 kebab-case SVG 文件名（1830 个）。

1. 扫 `apps/desktop-tauri/src/**/*.tsx` 的 lucide import 与 JSX 标签收集图标名，转 kebab（`ChevronRight → chevron-right`，注意数字边界 `Trash2 → trash-2`）。
2. 与 `assets/icons` 做集合差，缺失列表输出 `docs/18b-icon-missing.txt`，CI 里 `! -f` 即失败（对应「图标空白不报错」坑）。
3. 可选生成 `src/ui/icons.rs` 常量（`pub const CHEVRON_RIGHT: &str = "icons/chevron-right.svg";`）；别名表放脚本里（`trash-2`/`history` 在 0.11 资源里已改名，Argus `AGENTS.md:30`），不要散落业务代码。

### 8.8 字体与中文

- `Font { family: "Segoe UI Variable Text", fallbacks: FontFallbacks::from_fonts(vec!["Microsoft YaHei UI", "Yu Gothic UI", ...]), features: tnum, .. }`（`$OMNI/src/theme.rs:148-234`）。
- **中文族排日文族之前**，否则汉字用日文字形；等宽数字开 `tnum`（任务计数/倒计时/统计轴）。
- 13px 正文 + 20px 行高（§3.5）；行高不够 CJK 会挤，`line_height` 用 `px(20.)`。
- 字体只设在根节点（`.font(...)`），不要每行设（性能 + 继承一致性）。

### 8.9 窗口状态持久化

- 关窗前存 `window.bounds()` + `is_maximized()`，启动时恢复（`WindowOptions.window_bounds`）。
- `WindowKind::PopUp` 一律按客户区算尺寸（§7.1 #3）。
- 多显示器：恢复前校验 bounds 在可见显示器内（`window.display(cx)`），否则回退居中；最小尺寸 900×600（`tauri.conf.json` 同值）。

### 8.10 验收口径

1. `cargo fmt --check` + `cargo clippy -D warnings` + `cargo test` 全绿（18 计划 §0.5）。
2. 标题栏/侧栏/列表三处几何有**无头断言**（§6.3），不只靠截图。
3. 5 套主题 × 亮暗各截一张，与 React 并排比对（1280×832 口径）。 破坏性操作（删除任务/清空回收站）二次确认；Esc/遮罩关闭行为有测试。
4. 10k 任务滚动 30 秒后 RSS 与帧率记入 `docs/09` 同口径表。

## 9. 未确认点（≤5）

1. **任务书引用的 `omnipass/docs/38b-gpui-kit-api-map.md` 不存在**：omnipass `docs/` 只有 `38-gpui-full-plan.md`（350 行）、`38a-ui-parity-inventory.md`（780 行）、`38b-core-api-map.md`（629 行，是 **omni-core 业务 API** 地图）；`38-gpui-full-plan.md` 对本文件的引用是死链。本手册因此以源码 + omnipass 真实代码为准。
2. **`themeAccent = #4E8CFF` 在桌面 React 源码中无独立常量**：全仓只出现在测试夹具 `apps/desktop-tauri/src/features/todo/shared/kanban-group.test.ts:57`；AGENTS.md 的「双强调色」在桌面端实际是 `--primary` 色板 + `TODO_ACCENT`。GPUI 若要 `themeAccent` 常量，需先在 React 侧确认真值来源。
3. **`Theme::update` 的窗口广播范围 / `cx.refresh_windows()` 是否存在**：`Theme::global_mut` doc 推荐 `Theme::update`（`theme/mod.rs:308`），实现体未逐行读；主题切换后的「全窗口重绘」写法需 `cargo check` 实测。
4. **`CalendarState` / `DatePickerState` 的交互字段与自定义日格能力**：只核对了构造与公开 builder 签名；`Calendar` 是否有自定义日格 hook 未确认（`grep render_day` 无命中，倾向无）。
5. **orbit 桌面现有日历/日期选择是否自绘**（`apps/desktop-tauri/src` 未逐文件核对）——决定日历页「直接用 `Calendar`」还是「自绘月网格」，需在 18a-2 台账补一行证据。

## 10. 自检

- 文件：`docs/18b-gpui-kit-api-map.md`
- 行数：`wc -l` = **899 行**（目标 500–900）
- 已验证 API：**23 组符号 / 158 行含 `路径:行号` 的代码证据**（`grep -c -E ":[0-9]+"` 实测；附录 A 按符号索引；含逐行核对的 `DialogButtonProps`/`Tab::new`/`PopupMenu::item`/`Entity::update_in`/`From<IconName>` 等）
- 未确认点：5 条（§9）

### 附录 A：证据索引（按符号）

| 符号 | 证据（`$REG` 下对应 crate 的 `src/`） |
| --- | --- |
| `application` / `init` / `open_window` / `actions!` | `gpui-kit/src/lib.rs:196/:207/:181/:52` |
| `Root::new` / `open_dialog` / `open_sheet_at` / `push_notification` / `notification` 字段 | `gpui-base/src/root.rs:180`；`gpui-component/src/root.rs:392/:531/:577/:30` |
| `WindowControlArea` / `Div::window_control_area` / `WindowOptions` / `is_maximized` / `viewport_size` | `gpui-pre/src/window.rs:764/:2839/:3320`；`elements/div.rs:581`；`platform.rs:2691` |
| `TitleBar::window_options` / `window_corner_radii` / `GlobalState::suppress_text_selection` | `gpui-component/src/title_bar.rs:86`；`window_border.rs:28`；`gpui-base/src/global_state.rs:79` |
| `Icon` / `From<IconName>` / `IconName::Window*` / `Icon::path` / `empty` | `gpui-component/src/icon.rs:163/:59/:175/:221`；`title_bar.rs:186-190` |
| `Theme` / `ActiveTheme` / `ThemeMode` / `Theme::change` / `sync_base` / `semantic_tokens` / `apply_semantic_tokens` | `theme/mod.rs:162/:44/:835/:408/:491/:523/:630` |
| `SemanticThemeTokens` / `ColorTokens` / `RadiusTokens` / `SpacingTokens` / `TypographyTokens` / `ShadowTokens` | `gpui-base/src/theme_tokens.rs:12/:22/:112/:136/:177/:205` |
| `Button` / `ButtonVariants` / `ButtonVariant` / `ButtonRounded` / `ButtonIcon` / `DropdownButton` / `Toggle` | `button.rs:251/:50/:153/:26`；`button_icon.rs:25`；`dropdown_button.rs:46`；`toggle.rs:51` |
| `Input` / `InputState` / `Textarea` / `TextareaState` / `set_value` / `value` / `text` | `input/input.rs:241`；`gpui-base/src/input/input/mod.rs:10`；`textarea.rs:14`；`input/base/state.rs:1312/:1683/:1713` |
| `Checkbox` / `Switch` / `Select` / `SelectState` / `DropdownMenu` | `checkbox.rs:40`；`switch.rs:37`；`select.rs:697/:127`；`menu/dropdown_menu.rs:14` |
| `ContextMenu` / `ContextMenuExt` / `PopupMenu` / `PopupMenuItem` | `menu/context_menu.rs:57/:17`；`menu/popup_menu.rs:748/:700/:77` |
| `Popover` / `Tooltip` / `ManagedTooltipExt` / `Dialog` / `AlertDialog` / `DialogButtonProps` | `popover.rs:136`；`tooltip.rs:49/:286`；`dialog/dialog.rs:375/:46`；`alert_dialog.rs:81` |
| `Sheet` / `WindowExt`（open_dialog / open_sheet / push_notification） | `sheet.rs:58`；`window_ext.rs:12/:52/:20/:118` |
| `Notification` / `NotificationList` | `notification.rs:174/:709` |
| `Table` / `TableDelegate` / `DataTable` / `TableState` | `table/table.rs:42`；`table/delegate.rs:16`；`table/data_table.rs:101` |
| `v_virtual_list` / `h_virtual_list` / `VirtualListScrollHandle` / `scroll_to_item` | `gpui-base/src/virtual_list.rs:139/:160/:42/:107` |
| `List` / `ListState` / `Tab` / `TabBar` / `TabVariant` | `list/list.rs:838/:84`；`tab/tab.rs:535/:50/:623`；`tab_bar.rs:68/:187` |
| `Progress` / `ProgressCircle` / `Spinner` / `Skeleton` / `Calendar` / `DatePicker` / `TimeField` | `progress.rs:15`；`progress_circle.rs:17`；`spinner.rs:20`；`skeleton.rs:17`；`calendar.rs:38`；`date_picker.rs:542`；`time_field.rs:43` |
| `Form` / `Field` / `Scrollable` | `form/form.rs:30`；`form/field.rs:101`；`scroll/scrollable.rs:67` |
| `Context::subscribe` / `emit` / `spawn` / `listener`；`WeakEntity::update` / `Entity::update` / `update_in` | `gpui-pre/src/app/context.rs:93/:739/:225/:241`；`app/entity_map.rs:883/:577/:603` |
| `BackgroundExecutor::timer` / `with_animation` / 剪贴板 | `executor.rs:200`；`elements/animation.rs:84`；`app.rs:1938/:1972` |
| `TestWindowExt` / `wait_for` / `TestQueryExt` / `ElementSnapshot` / `test_support` / `TestAppContext` | `gpui-kit/src/test.rs:33/:572`；`test/query.rs:7`；`gpui-base/src/test_support.rs:25`；`observe.rs:20`；`gpui-pre/src/app/test_context.rs:220/:94/:882` |
| 图标资源 1830 个 | `ls $REG/gpui-kit-assets-0.11.0/assets/icons \| wc -l` |

### 附录 B：推荐模块树

```text
apps/desktop-gpui/            # 独立 workspace；gpui-kit = "=0.11.0"
├── Cargo.toml                # 平台 target 接 gpui-pre（windows-manifest / font-kit / wayland+x11）
└── src/
    ├── main.rs               # application().run → init → theme::apply → open_window（§1）
    ├── app.rs                # OrbitApp（根 Entity，持 Root/设置/服务层句柄）
    ├── theme/{mod.rs,palette.rs}  # apply(palette,window,cx) + 5 套色板常量（由 index.css 生成，§3）
    ├── ui/{tokens,widgets,title_bar,sidebar,toast,icons}.rs  # 原语层 + 36px 标题栏/侧栏/toast/图标常量
    ├── views/                # 今天/清单/日历/统计/设置/关于…
    ├── service/              # orbit-core 适配（18c）
    └── ui_shell_tests.rs     # #[gpui_kit::test] 无头回归（§6.3）
```
