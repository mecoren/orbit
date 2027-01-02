#!/usr/bin/env node
/**
 * GPUI 桌面壳设计系统与交互原语审计（零依赖，CI 可跑）。
 *
 * 为什么需要它：GPUI 的视觉令牌、原语层、弹层/动效/焦点语义、无障碍锚点与
 * 高 DPI 验收入口分散在 theme / ui / views / tests 多处；没有像素基线时一次
 * 「顺手改色/改圆角/删掉 aria」不会让任何测试变红。本脚本把 docs/69 的
 * Arke 令牌（浅色飞书 / 深色 Linear 双色板 + 固定几何/字阶/动效）与
 * docs/04/05 的交互原语锚点固化为守卫（数值出处：skin.rs / theme.rs）。
 *
 * 用法：node perf-metrics/gpui-style-audit.mjs
 * 退出码：0 = 全部通过；1 = 有违规。
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";

const ROOT = path.resolve(import.meta.dirname, "..");
const SHELL = path.join(ROOT, "apps", "desktop-gpui");
const SRC = path.join(SHELL, "src");
const read = (rel) => fs.readFileSync(path.join(SRC, rel), "utf8");
const readShell = (rel) => fs.readFileSync(path.join(SHELL, rel), "utf8");
const exists = (rel) => fs.existsSync(path.join(SHELL, rel));
const existsSrc = (rel) => fs.existsSync(path.join(SRC, rel));
const stripTests = (text) => text.split("#[cfg(test)]")[0];

const checks = [];
const ok = (name, cond, detail = "") => {
  checks.push({ name, ok: cond, detail });
  console.log(`${cond ? "PASS" : "FAIL"}  ${name}${cond ? "" : ` — ${detail}`}`);
};

const theme = stripTests(read("theme.rs"));
const skin = stripTests(read("skin.rs"));
const tokens = read("ui/tokens.rs");
const widgets = stripTests(read("ui/widgets.rs"));
const settings = stripTests(read("settings.rs"));
const app = read("app.rs");
const main = read("main.rs");
const settingsView = read("views/settings.rs");
const pureLogic = readShell("tests/pure_logic.rs");
const uiBehavior = readShell("tests/ui_behavior.rs");
const workflow = readShell("tests/workflow.rs");

// ── 1. 双色板：浅色 = 飞书，深色 = Linear（内部色板，不暴露皮肤 UI） ───────
const skinTokens = [
  // 飞书浅色
  ["飞书浅色 bg #F5F6F7", "0xf5f6f7"],
  ["飞书浅色 ink #1F2329", "0x1f2329"],
  ["飞书浅色 muted #646A73", "0x646a73"],
  ["飞书浅色 faint #8F959E", "0x8f959e"],
  ["飞书浅色 stroke #DEE0E3", "0xdee0e3"],
  ["飞书浅色 accent #3370FF", "0x3370ff"],
  ["飞书浅色 danger #D93025", "0xd93025"],
  // Linear 深色
  ["Linear 深色 bg #0E0E10", "0x0e0e10"],
  ["Linear 深色 layer #161618", "0x161618"],
  ["Linear 深色 ink #EDEDEF", "0xededef"],
  ["Linear 深色 muted #A0A0A8", "0xa0a0a8"],
  ["Linear 深色 accent #5E6AD2", "0x5e6ad2"],
  ["Linear 深色 accent ink #8F98F5", "0x8f98f5"],
];
for (const [name, hex] of skinTokens) {
  ok(`色板 ${name}`, skin.toLowerCase().includes(hex), `skin.rs 缺 ${hex}`);
}
ok(
  "色板按明暗切换（浅色飞书 / 深色 Linear）",
  /pub fn palette\(dark: bool\) -> &'static SkinPalette[\s\S]{0,120}LINEAR_DARK[\s\S]{0,80}FEISHU_LIGHT/.test(skin),
);
ok(
  "皮肤不再暴露为可选项（无 Framework / 设置页无皮肤/预设/强调色入口）",
  !skin.includes("Framework") &&
    !settingsView.includes("皮肤") &&
    !settingsView.includes("主题预设") &&
    !settingsView.includes("自定义主题") &&
    /legacy_appearance_overrides_are_ignored_by_palette/.test(pureLogic) &&
    /theme_presets_are_kept_for_legacy_data_but_do_not_override_palette/.test(pureLogic),
);
ok(
  "旧主题预设仅留作遗留数据（不参与调色板覆盖）",
  /fn palette_light_is_feishu_dark_is_linear_with_fixed_arke_geometry/.test(pureLogic) &&
    /fn legacy_appearance_overrides_are_ignored_by_palette/.test(pureLogic),
);
ok(
  "强调色前景按 WCAG 对比度择优",
  /fn on_accent_for\(hex: u32\) -> Hsla/.test(theme) &&
    /contrast_ratio\(ink, bg\) >= contrast_ratio\(white, bg\)/.test(theme),
);

// ── 2. Arke 固定几何 / 圆角 / 字阶（切换明暗不改变几何） ───────────────────
const skinShape = [
  ["control 8", /control: 8\.,/],
  ["card 8", /card: 8\.,/],
  ["menu 12", /menu: 12\.,/],
  ["menu_item 8", /menu_item: 8\.,/],
  ["chip 4", /chip: 4\.,/],
  ["pill 999", /pill: 999\.,/],
];
for (const [name, re] of skinShape) {
  ok(`Arke 形状 ${name}`, re.test(skin), `skin.rs 缺 ${name}`);
}
ok(
  "Arke 字阶角色（页标题 24 / 详情 15 / 对话框 15 / 等宽 12 / 行高）",
  /page_title: 24\./.test(skin) &&
    /detail_title: 15\./.test(skin) &&
    /dialog_title: 15\./.test(skin) &&
    /mono: 12\./.test(skin) &&
    /pub fn line_height\(\) -> f32/.test(theme),
);
const radii = [
  ["RADIUS 8", /pub const RADIUS: f32 = 8\.;/],
  ["RADIUS_MENU 12", /pub const RADIUS_MENU: f32 = 12\.;/],
  ["RADIUS_CARD 8", /pub const RADIUS_CARD: f32 = 8\.;/],
  ["RADIUS_TAG 4", /pub const RADIUS_TAG: f32 = 4\.;/],
  ["RADIUS_PILL 999", /pub const RADIUS_PILL: f32 = 999\.;/],
];
for (const [name, re] of radii) ok(`圆角 ${name}`, re.test(tokens), `tokens.rs 缺 ${name}`);

const typeScale = [
  ["FONT_CAPTION 12", /pub const FONT_CAPTION: f32 = 12\.;/],
  ["FONT_SM 14", /pub const FONT_SM: f32 = 14\.;/],
  ["FONT_TITLE 24", /pub const FONT_TITLE: f32 = 24\.;/],
  ["FONT_METRIC 24", /pub const FONT_METRIC: f32 = 24\.;/],
];
for (const [name, re] of typeScale) ok(`字阶 ${name}`, re.test(tokens), `tokens.rs 缺 ${name}`);

const geometry = [
  ["窗口 1280×832", /pub const WINDOW_WIDTH: f32 = 1280\.;[\s\S]*?pub const WINDOW_HEIGHT: f32 = 832\.;/],
  ["最小窗 900×600", /pub const WINDOW_MIN_WIDTH: f32 = 900\.;[\s\S]*?pub const WINDOW_MIN_HEIGHT: f32 = 600\.;/],
  ["标题栏 48", /pub const TOOLBAR_HEIGHT: f32 = 48\.;/],
  ["工具行 44", /pub const TAB_BAR_HEIGHT: f32 = 44\.;/],
  ["侧栏 248 / rail 52", /pub const NAV_WIDTH: f32 = 248\.;[\s\S]*?pub const NAV_RAIL: f32 = 52\.;/],
  ["侧栏范围 180–420", /pub const NAV_MIN_WIDTH: f32 = 180\.;[\s\S]*?pub const NAV_MAX_WIDTH: f32 = 420\.;/],
  ["详情 348", /pub const DETAILS_WIDTH: f32 = 348\.;/],
  ["详情 45% 上限", /pub const DETAILS_WINDOW_SHARE: f32 = 0\.45;/],
  ["行高 32", /pub const ROW_HEIGHT: f32 = 32\.;/],
  ["分组头 30", /pub const GROUP_HEADER_HEIGHT: f32 = 30\.;/],
  ["表头 30", /pub const TABLE_HEADER_HEIGHT: f32 = 30\.;/],
  ["设置行 68", /pub const SETTINGS_ROW_HEIGHT: f32 = 68\.;/],
  ["纸面间距", /pub fn paper_gap\(\) -> Pixels/],
  ["纸面圆角", /pub fn paper_radius\(\) -> f32/],
  ["列表内缩", /pub fn list_inset\(\) -> f32/],
];
for (const [name, re] of geometry) {
  ok(`几何 ${name}`, re.test(theme) || re.test(tokens), `theme/tokens 缺 ${name}`);
}

// ── 4. 共享偏好（20 键）/ 字体三轴 / 原子写与损坏隔离 ─────────────────────
const sharedBlock = settings.match(/pub const SHARED_KEYS: \[&str; (\d+)\] = \[([\s\S]*?)\];/);
ok("共享偏好键 20 项", sharedBlock && Number(sharedBlock[1]) === 20, "SHARED_KEYS 数量漂移");
for (const key of ["theme_mode", "color_palette", "font_family", "font_size_level", "font_weight_level"]) {
  ok(`共享键 ${key}`, settings.includes(`"${key}"`), `settings.rs 缺 ${key}`);
}
ok(
  "字体三轴：家族/字号/字重",
  /pub fn font_scale_for_level\(level: u32\)/.test(settings) &&
    /pub fn set_font_family\(family: Option<&str>\)/.test(theme) &&
    /pub fn set_font_weight_level\(level: u32\)/.test(theme) &&
    /theme\.font_family = fonts::active_sans\(\)/.test(theme),
);
ok(
  "字体家族外观页下拉选择",
  /fn font_family_row\(/.test(settingsView) &&
    settingsView.includes("settings-font-family-select") &&
    /ui::select::select_button/.test(settingsView) &&
    /FontFamilyChanged/.test(settingsView),
);
ok(
  "设置损坏隔离 .corrupt 与原子写 .tmp+rename",
  /with_extension\("json\.corrupt"\)/.test(settings) &&
    /with_extension\("json\.tmp"\)/.test(settings) &&
    /fs::rename\(&tmp, &path\)/.test(settings),
);
ok("共享偏好走 core ui_preferences_api", /ui_preferences_api::merge/.test(settings));

// ── 5. 原语层文件齐全（缺件沉淀进 ui/，页面不手搓） ───────────────────────
const primitives = [
  "ui/tokens.rs",
  "ui/widgets.rs",
  "ui/field.rs",
  "ui/menu.rs",
  "ui/select.rs",
  "ui/tooltip.rs",
  "ui/presence.rs",
  "ui/scrim.rs",
  "ui/motion.rs",
  "ui/flip.rs",
  "ui/scrollbar.rs",
  "ui/smooth_scroll.rs",
  "ui/segmented.rs",
  "ui/toggle.rs",
  "ui/toast.rs",
  "ui/spinner.rs",
  "ui/wheel.rs",
  "ui/skeleton.rs",
];
const missingPrimitives = primitives.filter((rel) => !existsSrc(rel));
ok("共享原语层 18 文件齐全", missingPrimitives.length === 0, missingPrimitives.join(", "));
ok(
  "按钮/图标钮带 Button 角色与无障碍名",
  (widgets.match(/\.role\(Role::Button\)/g) ?? []).length >= 4 &&
    widgets.includes(".aria_label(accessible_label)") &&
    widgets.includes(".aria_label(accessible)"),
);

// 页面只经共用原语：18 个视图文件全部吃 Palette 且引用 ui/widgets 或 ui/field。
const viewDir = path.join(SRC, "views");
const viewFiles = fs
  .readdirSync(viewDir)
  .filter((name) => name.endsWith(".rs") && name !== "mod.rs");
const badViews = viewFiles.filter((name) => {
  const text = fs.readFileSync(path.join(viewDir, name), "utf8");
  return !text.includes("Palette") || !/widgets::|crate::ui::field|crate::ui::/.test(text);
});
ok(
  `页面统一走共享原语（${viewFiles.length} 视图）`,
  viewFiles.length >= 18 && badViews.length === 0,
  badViews.join(", "),
);
ok("视图清单 19 个 .rs（含 mod）", fs.readdirSync(viewDir).filter((n) => n.endsWith(".rs")).length >= 19);
{
  const literalPx = viewFiles.reduce(
    (total, name) => total + (read(`views/${name}`).match(/px\([0-9]+\.[0-9]+\)/g) ?? []).length,
    0,
  );
  const rawRgb = viewFiles.reduce(
    (total, name) => total + (read(`views/${name}`).match(/\brgb\(0x[0-9a-fA-F]+\)/g) ?? []).length,
    0,
  );
  ok(`视图层无裸 px 魔法数（≤2 处，现 ${literalPx}）`, literalPx <= 2);
  ok(`视图层语义色常量集中（raw rgb ≤25 处，现 ${rawRgb}）`, rawRgb <= 25);
}

// ── 6. 动效 / 遮罩 / 焦点安全 / 减少动效 ─────────────────────────────────
ok(
  "动效档 Arke 120/180ms + 页面 12px 入移 + 菜单 80ms / 退出 120ms",
  /pub const MOTION_FAST: u64 = 120;/.test(theme) &&
    /pub const MOTION_SLOW: u64 = 180;/.test(theme) &&
    /PAGE_ENTER_SHIFT: f32 = 12\./.test(theme) &&
    /pub const EXIT: Duration = Duration::from_millis\(120\)/.test(read("ui/motion.rs")) &&
    /pub const MENU: Duration = Duration::from_millis\(80\)/.test(read("ui/motion.rs")) &&
    /pub const NUDGE: f32 = 4\./.test(read("ui/motion.rs")),
);
ok(
  "Arke 阴影层级（paper / menu / thumb / 浮层 / tooltip）",
  /pub fn paper_shadow/.test(read("ui/motion.rs")) &&
    /pub fn menu_shadow_for/.test(read("ui/motion.rs")) &&
    /pub fn thumb_shadow/.test(read("ui/motion.rs")) &&
    /pub fn popover_shadow/.test(read("ui/motion.rs")) &&
    /pub fn tooltip_shadow/.test(read("ui/motion.rs")) &&
    /paper_shadow\(p\.dark\)/.test(app) &&
    /menu_shadow_for\(palette\.dark\)/.test(read("ui/menu.rs")) &&
    /tooltip_shadow\(p\.dark\)/.test(read("ui/tooltip.rs")),
);
ok(
  "Arke 壳层：纸面容器 / 视图选项浮层 / 详情栏内嵌列",
  /paper_shadow\(p\.dark\)/.test(app) &&
    /view_options_overlay/.test(read("app/chrome.rs")) &&
    /view-options-toggle/.test(read("app/chrome.rs")) &&
    /view_options_focus_step/.test(pureLogic) &&
    /view_options_leaving/.test(app) &&
    /details-splitter/.test(read("app/detail_pane.rs")) &&
    /details_overlay_mode/.test(theme) &&
    /ORBIT_START_VIEW_OPTIONS/.test(app),
);
ok(
  "Arke 交互细节：2px 内描边焦点环 / 窄窗视图切换收起 / 轻提示浮起阴影 / 空态 32·15·12",
  /pub fn focus_ring\(color: Hsla\) -> Vec<BoxShadow>/.test(read("ui/motion.rs")) &&
    /motion::focus_ring\(accent\)/.test(read("ui/widgets.rs")) &&
    /pub fn view_switcher_compact/.test(theme) &&
    /view_switcher_compact/.test(read("app/chrome.rs")) &&
    /float_shadow_for\(p\.dark\)/.test(read("ui/toast.rs")) &&
    /icon\(icon_path, 32\., palette\.faint\)/.test(read("ui/widgets.rs")) &&
    /view_switcher_collapses_to_compact_below_1000px/.test(pureLogic),
);
ok("减少动效闸门（系统开关 + reduce 归零）", /pub fn reduced_motion\(\) -> bool/.test(theme) && /if reduced_motion\(\) \{[\s\S]{0,80}0/.test(theme) && /cx\.set_reduce_motion\(theme::reduced_motion\(\)\)/.test(app));
ok("对话框存在态退出 167ms", /EXIT_SCALE_MS: u64 = 167/.test(read("ui/presence.rs")));
ok("共享遮罩 167ms 双向淡变", /SCRIM_FADE: Duration = Duration::from_millis\(167\)/.test(read("ui/scrim.rs")));
ok("确认弹层焦点归还", /confirm_return_focus/.test(app) && /confirm_return_focus\.take\(\)/.test(app) && /window\.focus\(&handle, cx\)/.test(app));
ok("Esc 页面级拦截器（弹层不泄漏到页面）", /intercept_keystrokes|on_key_down/.test(app) && app.includes("\"escape\""));
ok(
  "创建抽屉 App 级 Esc 拦截器（输入框焦点时仍可关闭）",
  /escape_interceptor/.test(read("views/create.rs")) &&
    /install_escape_interceptor/.test(read("views/create.rs")),
);
ok(
  "弹层关闭归还根焦点（命令面板/全局搜索）",
  /CommandEvent::Closed => \{[\s\S]{0,600}window\.focus\(&this\.focus, cx\)/.test(app) &&
    /SearchEvent::Closed => \{[\s\S]{0,600}window\.focus\(&this\.focus, cx\)/.test(app),
);
ok(
  "事件泵用 GPUI 定时器（不在 GPUI 执行器上碰 Tokio reactor）",
  /cx\.background_executor\(\)[\s\S]{0,200}\.timer\(std::time::Duration::from_millis\(250\)\)/.test(app) &&
    !/fn start_event_pump[\s\S]{0,900}tokio::time::sleep\(std::time::Duration::from_millis\(250\)\)/.test(app),
);
ok(
  "到屏 e2e / 视觉基线脚本在位",
  exists("scripts/e2e-smoke.ps1") && exists("scripts/visual-baseline.ps1"),
);
ok("菜单键盘导航（Down/Right/Enter/Esc 用例）", /menu_keyboard_navigation_activates_enabled_item/.test(uiBehavior) && /menu_keyboard_opens_submenu_and_activates_child/.test(uiBehavior) && /menu_escape_closes_without_action/.test(uiBehavior));
ok("对话框入场/退场续播用例", /dialog_presence_closing_during_entrance_continues_from_current_pose/.test(pureLogic) && /dialog_presence_exit_recedes_and_fades_out/.test(pureLogic));
ok("遮罩反向续播用例", /scrim_reversal_resumes_from_the_visible_level/.test(pureLogic) && /scrim_fade_finishes_after_the_panel_is_gone/.test(pureLogic));
ok(
  "弹簧动效原语（阻尼弹簧/方向语言/弹跳缩放，减弱动效归零）",
  /pub fn spring_progress\(progress: f32\) -> f32/.test(read("ui/motion.rs")) &&
    /pub enum MotionDirection/.test(read("ui/motion.rs")) &&
    /pub fn spring_slide_offset/.test(read("ui/motion.rs")) &&
    /pub fn pop_scale/.test(read("ui/motion.rs")) &&
    /pub fn spring_transition_ms\(ms: u64\) -> Transition \{[\s\S]{0,160}motion::duration|pub fn spring_transition_ms\(ms: u64\) -> Transition \{[\s\S]{0,160}duration\(Duration::from_millis\(ms\)\)/.test(read("ui/motion.rs")) &&
    /spring_direction_and_pop_motion_primitives/.test(pureLogic),
);
ok(
  "视图切换方向感知（目标视图序号决定 Forward/Backward）",
  /view_switch_dir/.test(app) &&
    /MotionDirection::from_ranks/.test(read("app/navigation.rs")) &&
    /view_switch_dir/.test(read("app/todo_page.rs")) &&
    /motion::spring_animation\(motion::SPRING_MS\)/.test(read("app/todo_page.rs")),
);
ok(
  "日历期间方向转场（仅前后期间方向轻横移；滚轮/切档/今天即时落位）",
  /calendar_reveal_dir/.test(app) &&
    /calendar_reveal_dir = -1\./.test(read("app/calendar_view.rs")) &&
    /calendar_reveal_dir = 1\./.test(read("app/calendar_view.rs")) &&
    /CALENDAR_PERIOD_MS/.test(read("app/calendar_view.rs")) &&
    /spring_animation\(motion::CALENDAR_PERIOD_MS\)/.test(read("app/calendar_view.rs")),
);
{
  const calendarView = read("app/calendar_view.rs");
  const todoPage = read("app/todo_page.rs");
  ok(
    "日历/视图切换无整页淡入闪动（仅无淡入轻横移或即时落位）",
    !/0\.25 \+ 0\.75/.test(calendarView) &&
      !/0\.25 \+ 0\.75/.test(todoPage) &&
      /slide_only_offset/.test(calendarView) &&
      /slide_only_offset/.test(todoPage),
  );
  ok(
    "日历右栏/议程虚拟行与日头铺满面板宽度（w_full）",
    /\.id\(\(id_prefix, id as usize\)\)[\s\S]{0,260}\.w_full\(\)/.test(calendarView) &&
      /\.id\(\("cal-panel-day", day as usize\)\)[\s\S]{0,260}\.w_full\(\)/.test(calendarView) &&
      /w_full\(\)[\s\S]{0,160}h\(px\(CALENDAR_DAY_HEADER_HEIGHT\)\)/.test(calendarView) &&
      /CalendarPanelRow::Month[\s\S]{0,650}\.w_full\(\)/.test(calendarView),
  );
  ok(
    "日历工具栏分段控件为内嵌胶囊轨道（无圆角裁剪犄角）",
    /fn calendar_mode_bar[\s\S]{0,3600}radius_segment_track\(\)/.test(calendarView) &&
      /fn calendar_mode_bar[\s\S]{0,3600}radius_segment_pill\(\)/.test(calendarView) &&
      !/fn calendar_mode_bar[\s\S]{0,3600}overflow_hidden\(\)/.test(calendarView) &&
      !/fn calendar_date_field_toggle/.test(calendarView),
  );
}
ok(
  "弹层/搜索/批量条弹簧入场",
  /motion::SPRING_MS/.test(read("views/command_palette.rs")) &&
    /motion::spring_animation\(motion::SPRING_MS\)/.test(read("views/command_palette.rs")) &&
    /motion::SPRING_MS/.test(read("views/search.rs")) &&
    /motion::spring_animation\(motion::SPRING_MS\)/.test(read("views/search.rs")) &&
    /batch-bar-enter/.test(read("app/cards.rs")) &&
    /motion::spring_animation\(motion::SPRING_MS\)/.test(read("app/cards.rs")),
);
ok(
  "完成反馈（勾选弹跳 + 行闪底，仅单条完成且受减弱动效闸门约束）",
  /recent_completion/.test(read("app/writes.rs")) &&
    /pop_scale/.test(read("app/task_row.rs")) &&
    /flash_opacity/.test(read("app/task_row.rs")) &&
    /completion-flash/.test(read("app/task_row.rs")) &&
    /reduced_motion\(\)/.test(read("app/task_row.rs")),
);
{
  // R74 动效审计：弹簧只取一次 + 浮层入场姿态（菜单/提示/对话框/Toast）+ 错峰线性时钟。
  const srcDir = path.join(SRC);
  const rsFiles = [];
  const walk = (dir) => {
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) walk(full);
      else if (entry.name.endsWith(".rs")) rsFiles.push(full);
    }
  };
  walk(srcDir);
  const doubleSpring = rsFiles.filter((file) => {
    if (file.endsWith(path.join("ui", "motion.rs"))) return false;
    return fs.readFileSync(file, "utf8").includes("with_easing(motion::spring_ease())");
  });
  ok(
    "R74 弹簧单次取用（无 with_easing(spring_ease) 二次套用，统一走 spring_animation）",
    doubleSpring.length === 0,
    doubleSpring.map((file) => path.relative(SRC, file)).join(","),
  );
  const menuSrc = read("ui/menu.rs");
  const tooltipSrc = read("ui/tooltip.rs");
  const overlaysSrc = read("app/overlays.rs");
  const toastSrc = read("ui/toast.rs");
  ok(
    "R74 浮层入场姿态（菜单上浮 / 提示淡入 / 对话框落位 / Toast 弹簧）",
    /orbit-menu-enter/.test(menuSrc) &&
      /menu_enter_offset\(delta\)/.test(menuSrc) &&
      /motion::MENU_ENTER_MS/.test(menuSrc) &&
      /tooltip-enter/.test(tooltipSrc) &&
      /motion::tooltip_enter\(delta\)/.test(tooltipSrc) &&
      /TOOLTIP_ENTER_MS/.test(tooltipSrc) &&
      /motion::dialog_rise\(pose\.scale\)/.test(overlaysSrc) &&
      /ENTER_SCALE_MS/.test(overlaysSrc) &&
      /spring_animation\(motion::TOAST_ENTER_MS\)/.test(toastSrc) &&
      /motion::toast_enter\(delta\)/.test(toastSrc) &&
      /r74_overlay_enter_poses_and_single_spring_clock/.test(pureLogic),
  );
  ok(
    "R74 错峰揭示线性时钟（缓动只加在单项局部进度上）",
    !/REVEAL_TOTAL_MS\)\)\s*\.with_easing/.test(read("views/stats.rs")) &&
      !/REVEAL_TOTAL_MS,?\s*\)?\)?\s*\.with_easing/.test(read("views/detail.rs")) &&
      /reveal_ease\(local\)/.test(read("views/stats.rs")) &&
      /pub fn reveal_ease/.test(read("ui/motion.rs")),
  );
  ok(
    "R74 日历密度档切换轻落位（cal-mode-switch + switch_reveal）",
    /calendar_mode_seq/.test(app) &&
      /cal-mode-switch/.test(read("app/calendar_view.rs")) &&
      /switch_reveal\(progress\)/.test(read("app/calendar_view.rs")),
  );
}
ok(
  "命令面板 2.0（模糊匹配/跨会话记忆/49 命令/设置分区直达）",
  /pub const ALL: \[Command; 49\]/.test(read("views/command_palette.rs")) &&
    /pub fn fuzzy_match/.test(read("views/command_palette.rs")) &&
    /sanitize_recent_commands/.test(read("views/command_palette.rs")) &&
    /set_recent_commands/.test(read("views/command_palette.rs")) &&
    /recent_commands/.test(read("settings.rs")) &&
    /pub fn highlighted_ranges/.test(read("ui/widgets.rs")) &&
    /open_settings_section/.test(app) &&
    /Command::SettingsSync/.test(app) &&
    /Command::NewProject/.test(app) &&
    /Command::ToggleOnTop/.test(app) &&
    /Command::SyncNow/.test(app) &&
    /command_palette_fuzzy_recents_and_persistence_roundtrip/.test(pureLogic),
);

// ── 7. 无障碍 / IME 锚点 ─────────────────────────────────────────────────
const dialogRoles = (read("app.rs").match(/Role::Dialog/g) ?? []).length +
  viewFiles.reduce((total, name) => {
    const text = fs.readFileSync(path.join(viewDir, name), "utf8");
    return total + (text.match(/Role::Dialog/g) ?? []).length;
  }, 0);
ok("Dialog 语义覆盖 ≥12 处", dialogRoles >= 12, `仅 ${dialogRoles} 处`);
ok("复选框/表格无障碍锚点", /Role::CheckBox/.test(read("views/table.rs")) && /aria_toggled/.test(read("views/table.rs")) && /accessibility_id/.test(read("views/table.rs")) && /Role::Table/.test(read("views/table.rs")));
for (const anchor of [
  "search-input",
  "quick-add-input",
  "new-project-input",
  "settings-font-family-select",
  "command-palette-input",
  "create-title-input",
  "detail-title-input",
]) {
  ok(`自动控件锚点 ${anchor}`, app.includes(anchor) || viewFiles.some((name) => fs.readFileSync(path.join(viewDir, name), "utf8").includes(anchor)) || read("app/chrome.rs").includes(anchor) || read("app/todo_page.rs").includes(anchor) || read("app/sidebar.rs").includes(anchor));
}
ok("UIA / IME 探针脚本在位", exists("scripts/uia-probe.ps1") && exists("scripts/ime-probe.ps1"));
ok("原生输入 IME 组合保护", /is_composing\(\)/.test(app));

// ── 8. 主题 / 高 DPI / 视觉验收入口 ───────────────────────────────────────
ok("Mica 窗口背景与高对比度回退", /WindowBackgroundAppearance::MicaBackdrop/.test(main) && /theme::set_backdrop/.test(main) && /system_high_contrast/.test(main));
ok("高 DPI 窗口尺寸钩子与宿主倍率探针", /ORBIT_START_WINDOW/.test(main) && /scale=\{\}/.test(app) && /hostScale=/.test(readShell("scripts/dpi-matrix-probe.mjs")));
ok("字号档/主题模式启动钩子", /ORBIT_START_FONT_SIZE/.test(app) && /let forced_theme = match std::env::var\("ORBIT_THEME"\)/.test(app) && /theme_mode: forced_theme/.test(app));
ok("高 DPI × 主题 × 字号几何矩阵用例", /dpi_theme_font_layout_matrix_has_no_escape/.test(pureLogic) && /font_family_setting_roundtrips_shared_and_drives_theme_font/.test(pureLogic));
ok("分数 DPI 原语绘制用例", /fractional_scale_factors_keep_primitives_drawable/.test(uiBehavior));
ok("DPI 矩阵真实进程探针脚本", exists("scripts/dpi-matrix-probe.mjs") && readShell("scripts/dpi-matrix-probe.mjs").includes("DPI_MATRIX_OK"));
ok("几何探针脚本与首帧探针", exists("scripts/check-geometry.mjs") && /ORBIT_GEOMETRY_PROBE/.test(app) && /first_frame_ms=/.test(app));
ok(
  "界面密度三档与集中度量",
  /pub enum Density[\s\S]*?Compact[\s\S]*?Standard[\s\S]*?Spacious/.test(theme) &&
    /pub fn row_height\(\)/.test(theme) &&
    /pub fn settings_row_height\(\)/.test(theme) &&
    /density_setting_roundtrips_and_scales_metrics/.test(pureLogic),
);
ok(
  "列表自动 FLIP 与视图切换揭示（减弱动效闸门）",
  /自动 FLIP/.test(read("app/queries.rs")) &&
    /self\.flip\.moved/.test(read("app/queries.rs")) &&
    /view-switch/.test(read("app/todo_page.rs")) &&
    /view_switch_seq/.test(read("app/navigation.rs")) &&
    /pub\(super\) fn cycle_density/.test(read("app/navigation.rs")),
);
ok(
  "标题栏/动作行不挂缓存（原生 WindowControlArea 命中不丢）+ 列表隐藏快捷钮跳过 Tab",
  /fn window_control_chrome_is_not_cached/.test(pureLogic) &&
    /let trailing_always = my_day_today \|\| favorite \|\| selected;[\s\S]{0,200}task_quick_actions\([^)]*trailing_always, cx\)/.test(
      read("app/task_row.rs"),
    ) &&
    /fn task_quick_actions[\s\S]{0,1600}when\(!tabbable, \|button\| button\.tab_stop\(false\)\)/.test(
      read("app/task_row.rs"),
    ),
);
ok(
  "渲染热路径共享项目/标签文本（SharedString 映射 + 每行只取前 2 标签）",
  /task_labels_shared/.test(read("app/queries.rs")) &&
    /HashMap<i64, \(SharedString, Hsla\)>/.test(read("app/queries.rs")) &&
    !/Vec<\(String, Hsla\)>/.test(read("app/task_row.rs")) &&
    !/Vec<\(String, Hsla\)>/.test(read("app/matrix_view.rs")) &&
    !/Vec<\(String, Hsla\)>/.test(read("app/calendar_view.rs")),
);
ok(
  "搜索/命令浮层表现力 2.0（浮起投影 / 搜索骨架 / 规范空态 / 分类滑块）",
  /popover_shadow\(p\.dark\)/.test(read("views/search.rs")) &&
    /popover_shadow\(p\.dark\)/.test(read("views/command_palette.rs")) &&
    /skeleton::pulse\("search-loading"/.test(read("views/search.rs")) &&
    /widgets::empty_state/.test(read("views/search.rs")) &&
    /widgets::empty_state/.test(read("views/command_palette.rs")) &&
    /pub fn filter_pill_rect/.test(read("views/search.rs")) &&
    /transition_slow\(\)/.test(read("views/search.rs")) &&
    /search_filter_pill_rect_tracks_selection_and_widths/.test(pureLogic),
);
ok(
  "功能覆盖 2.0（列表关键词拼音全拼/首字母 + 勾选框 Shift 区间多选）",
  /pinyin_grams_into/.test(read("search_index.rs")) &&
    /keyword_matches\(/.test(read("search_index.rs")) &&
    /pub fn title_pinyin_matches/.test(read("logic.rs")) &&
    /pub fn keyword_matches/.test(read("logic.rs")) &&
    /select_range_public/.test(read("app/writes.rs")) &&
    /Shift\+点击勾选框 = 以最近一次勾选为锚做区间多选/.test(read("app/task_row.rs")) &&
    /select_range_public/.test(read("views/table.rs")) &&
    /this\.select_range\(id, cx\)/.test(read("app/kanban_view.rs")) &&
    /this\.select_range\(id, cx\)/.test(read("app/matrix_view.rs")) &&
    /search_index_pinyin_full_and_initials_match_list_scan/.test(pureLogic),
);
ok(
  "UI 表现力 3.0（跨视图完成反馈 + 详情/设置切换轻过渡）",
  /completion_flash_seq/.test(read("app/task_row.rs")) &&
    /completion_flash_seq/.test(read("app/kanban_view.rs")) &&
    /completion_flash_seq/.test(read("app/matrix_view.rs")) &&
    /kanban-completion-flash/.test(read("app/kanban_view.rs")) &&
    /matrix-completion-flash/.test(read("app/matrix_view.rs")) &&
    /detail-switch/.test(read("app/detail_pane.rs")) &&
    /settings-section-switch/.test(read("views/settings.rs")) &&
    /pub const SWITCH_MS/.test(read("ui/motion.rs")) &&
    /pub fn switch_reveal/.test(read("ui/motion.rs")) &&
    /switch_reveal_light_transition_primitive/.test(pureLogic),
);
ok(
  "UI 收口 R73（表格横向滚动/页头截断/键盘可达/动效契约）",
  /pub const TABLE_MIN_WIDTH: f32 = 860\./.test(read("views/table.rs")) &&
    /overflow_x_scroll\(\)/.test(read("views/table.rs")) &&
    /scrolled_horizontal\(/.test(read("views/table.rs")) &&
    /flex_shrink_1\(\)[\s\S]{0,200}min_w_0\(\)/.test(read("app/todo_page.rs")) &&
    /aria_label\("清除筛选"\)/.test(read("app/todo_page.rs")) &&
    /aria_label\("详情栏宽度"\)/.test(read("app/detail_pane.rs")) &&
    /details_resize_focus[\s\S]{0,200}tab_index\(0\)[\s\S]{0,300}focus_ring/.test(read("app/detail_pane.rs")) &&
    /sidebar_resize_focus[\s\S]{0,200}tab_index\(0\)[\s\S]{0,300}focus_ring/.test(app) &&
    /activate_project\(id, cx\)/.test(read("app/sidebar.rs")) &&
    /pub const BASE: Duration = Duration::from_millis\(MOTION_SLOW\)/.test(read("ui/motion.rs")) &&
    /LEAVE_DURATION_MS: u64 = motion::EXIT\.as_millis\(\) as u64/.test(read("ui/toast.rs")) &&
    /keyboard_focus\([\s\S]{0,600}role\(Role::Button\)/.test(read("ui/widgets.rs")) &&
    /motion_arke_scale_constants_match_design/.test(pureLogic),
);

// ── R75：非阻塞浮层退场 / Toast 精确退场与连续槽位收起 ─────────────────────
const motionSrc = read("ui/motion.rs");
const toastSrc = stripTests(read("ui/toast.rs"));
const paletteSrc = stripTests(read("views/command_palette.rs"));
const searchSrc = stripTests(read("views/search.rs"));
const createSrc = read("views/create.rs"); // create.rs 76 行有 #[cfg(test)] 辅助函数，不能按首个 cfg(test) 截断
const exitGhostBody = (src) => {
  const start = src.indexOf("fn render_exit_ghost(");
  if (start < 0) return null;
  const next = src.indexOf("\n    fn ", start + 20);
  const endImpl = src.indexOf("\nimpl ", start + 20);
  const candidates = [next, endImpl].filter((v) => v > start);
  const end = candidates.length ? Math.min(...candidates) : src.length;
  return src.slice(start, end);
};
ok(
  "R75 浮层/Toast 退场曲线统一 120ms motion::EXIT 且减少动效归零",
  /OVERLAY_EXIT_MS: u64 = 120/.test(motionSrc) &&
    /pub fn overlay_exit_pose\([\s\S]*?if reduced \{[\s\S]*?done: true/.test(motionSrc) &&
    /pub fn leave_ms\(reduced: bool\) -> u32 \{[\s\S]*?if reduced \{ 0 \}/.test(toastSrc) &&
    /pub fn toast_exit_pose\([\s\S]*?LEAVE_DURATION_MS as f32/.test(toastSrc) &&
    !/leave_ms = 167|167ms 退场/.test(toastSrc),
);
ok(
  "R75 命令面板/搜索/抽屉均为非阻塞残影（leave_seq 防旧定时器误拆 + 立即发关闭事件）",
  [paletteSrc, searchSrc, createSrc].every(
    (src) =>
      /leaving_at: Option<std::time::Instant>/.test(src) &&
      /leave_seq: u64/.test(src) &&
      /pub fn is_leaving\(&self\) -> bool/.test(src) &&
      /this\.leave_seq == seq/.test(src) &&
      src.includes("fn render_exit_ghost("),
  ) &&
    /self\.leaving_at = Some\(std::time::Instant::now\(\)\);[\s\S]*?self\.open = false;[\s\S]*?cx\.emit\(CommandEvent::Closed\);/.test(paletteSrc) &&
    /self\.leaving_at = Some\(std::time::Instant::now\(\)\);[\s\S]*?self\.open = false;[\s\S]*?cx\.emit\(SearchEvent::Closed\);/.test(searchSrc),
);
ok(
  "R75 残影层零命中盒/零焦点陷阱/零交互监听（滚轮与点击穿透底层）",
  [paletteSrc, searchSrc, createSrc].every((src) => {
    const body = exitGhostBody(src) ?? "";
    return (
      body.length > 200 &&
      !/\.occlude\(|focus_trap\(|\.on_click\(|\.on_mouse_down\(|\.track_focus\(|track_scroll\(/.test(body)
    );
  }),
);
ok(
  "R75 Toast 精确移除定时器 + 槽位高度同步收起 + 残影零交互实体",
  /pub fn advance_dwell_reporting\(/.test(toastSrc) &&
    /fn schedule_leave_removal\(&self, id: u64/.test(toastSrc) &&
    /self\.begin_leave_by_id\(id, cx\)/.test(toastSrc) &&
    /\.mb\(px\(-8\./.test(toastSrc) &&
    !/"toast-out"/.test(toastSrc) &&
    /command_palette_exit_window_nonblocking_and_reentrant/.test(uiBehavior) &&
    /toast_host_removes_on_exact_exit_not_ticker_boundary/.test(uiBehavior) &&
    /overlay_exit_pose_curves_and_reduced_motion_contract/.test(pureLogic) &&
    /toast_exit_pose_and_leave_duration_alignment/.test(pureLogic),
);

// ── R76-A：二级模态弹层统一进出场原语（ui/modal.rs） ─────────────────────
const modalSrc = read("ui/modal.rs");
const presenceSrc = read("ui/presence.rs");
const scrimSrc = read("ui/scrim.rs");
ok(
  "R76 二级模态原语（ModalMotion/ModalClose/after_leave/animated_card/scrim_bg 与根级对话框同源）",
  /pub const LEAVE_MS: u64 = presence::EXIT_FADE_MS/.test(modalSrc) &&
    /pub fn leave_wait_ms\(reduced: bool\) -> u64 \{\s*if reduced \{ 0 \} else \{ LEAVE_MS \}/.test(modalSrc) &&
    /pub fn scrim_alpha\(entered_ms: f32, left_ms: Option<f32>, reduced: bool\) -> f32/.test(modalSrc) &&
    /if reduced \{\s*return 1\.;\s*\}/.test(modalSrc) &&
    /pub struct ModalMotion/.test(modalSrc) &&
    /pub trait ModalClose: Sized \+ 'static/.test(modalSrc) &&
    /fn begin_modal_close\(&mut self, cx: &mut Context<Self>\)/.test(modalSrc) &&
    /pub fn after_leave<T, G, F>/.test(modalSrc) &&
    /pub fn animated_card<T>\(motion: &ModalMotion, id: &str, card: T\) -> AnyElement/.test(modalSrc) &&
    /pub fn scrim_bg\(palette: &Palette, motion: &ModalMotion\) -> Hsla/.test(modalSrc) &&
    /if crate::theme::reduced_motion\(\) \{\s*return card\.into_any_element\(\);\s*\}/.test(modalSrc) &&
    /fn entered_ms\(&self\) -> f32/.test(presenceSrc) &&
    /fn left_ms\(&self\) -> Option<f32>/.test(presenceSrc) &&
    /pub const FADE_MS: u64 = 167/.test(scrimSrc) &&
    /r76_modal_motion_scrim_and_reentry_contract/.test(pureLogic),
);

// ── R76-B：日期选择器接入 + 关于标签/日期面板切换轻过渡 ────────────────
const datePickerSrc = read("views/date_picker.rs");
ok(
  "R76 日期选择器接入统一进出场（逻辑立即关、100ms 退场窗、减少动效即时收口）",
  /ModalMotion/.test(datePickerSrc) &&
    /modal::scrim_bg\(p, &self\.motion\)/.test(datePickerSrc) &&
    /modal::animated_card\(&self\.motion, "date-picker-card", card\)/.test(datePickerSrc) &&
    !/\.bg\(p\.scrim\)/.test(datePickerSrc) &&
    !/\.bg\(crate::theme::modal_scrim\(\)\)/.test(datePickerSrc) &&
    /self\.motion\.begin_leave\(\)/.test(datePickerSrc) &&
    /if !self\.open \{\s*return;\s*\}/.test(datePickerSrc) &&
    /self\.motion\.is_leaving\(\)/.test(datePickerSrc) &&
    /pub fn is_leaving_visual\(&self\) -> bool/.test(datePickerSrc) &&
    /secondary_modal_close_window_is_delayed_idempotent_and_reentrant/.test(uiBehavior) &&
    /date_picker_modal_leave_window_and_reentry/.test(uiBehavior),
);
ok(
  "R76 切换轻过渡补齐（关于标签 / 日期面板走 switch_reveal，滚轮扫月保持即时）",
  /about-tab-switch-/.test(read("app/about_view.rs")) &&
    /switch_reveal\(progress\)/.test(read("app/about_view.rs")) &&
    /date-picker-panel-/.test(datePickerSrc) &&
    /switch_reveal\(progress\)/.test(datePickerSrc) &&
    /date-picker-panel-\{panel_key\}/.test(datePickerSrc) &&
    !/date-picker-panel-\{.*month/.test(datePickerSrc),
);

// ── R76-C：六辅助模态与设置页两浮层接入统一进出场 ───────────────────────
const secondaryModals = [
  "views/label_manager.rs",
  "views/saved_filter.rs",
  "views/plan_day.rs",
  "views/triage.rs",
  "views/weekly_review.rs",
  "views/review.rs",
];
ok(
  "R76 六个辅助模态接入统一进出场（ModalClose + scrim_bg + animated_card，无硬切遮罩）",
  secondaryModals.every((rel) => {
    const src = stripTests(read(rel));
    return (
      /ModalMotion/.test(src) &&
      /impl ModalClose for /.test(src) &&
      /self\.begin_modal_close\(cx\)/.test(src) &&
      /modal::scrim_bg\(/.test(src) &&
      /modal::animated_card\(/.test(src) &&
      !/\.bg\(p\.scrim\)/.test(src) &&
      !/\.bg\(crate::theme::modal_scrim\(\)\)/.test(src)
    );
  }),
);
ok(
  "R76 设置页恢复/CSV 导入两浮层接入统一姿态（唯一收口点，无游离 open 赋值）",
  (() => {
    const src = stripTests(read("views/settings.rs"));
    const falseAssigns = (src.match(/recovery_open = false/g) || []).length;
    const csvNone = (src.match(/csv_import_file = None/g) || []).length;
    return (
      /recovery_motion: ModalMotion/.test(src) &&
      /csv_motion: ModalMotion/.test(src) &&
      /fn begin_close_recovery/.test(src) &&
      /fn finish_close_recovery/.test(src) &&
      /fn begin_close_csv/.test(src) &&
      /fn finish_close_csv/.test(src) &&
      /modal::scrim_bg\(p, &self\.recovery_motion\)/.test(src) &&
      /modal::scrim_bg\(p, &self\.csv_motion\)/.test(src) &&
      /modal::animated_card\(\s*&self\.recovery_motion/.test(src) &&
      /modal::animated_card\(\s*&self\.csv_motion/.test(src) &&
      falseAssigns === 1 &&
      csvNone === 1
    );
  })(),
);

// ── R77：交互与响应式收口（日历矮窗 / 在途态 / 悬停反馈 / 撤销条退场） ─────
const logicSrc = read("logic.rs");
const calendarSrc = read("app/calendar_view.rs");
const overlaysSrc = read("app/overlays.rs");
const writesSrc = read("app/writes.rs");
ok(
  "R77 日历月/年视图矮窗自适应（紧凑档 / 年视图滚动，常规窗不改）",
  /pub fn calendar_month_cell_density/.test(logicSrc) &&
    /pub fn calendar_year_scrollable/.test(logicSrc) &&
    /cell_density\.lunar/.test(calendarSrc) &&
    /cell_density\.dots/.test(calendarSrc) &&
    /calendar_year_scrollable\.set\(year_scrollable\)/.test(calendarSrc) &&
    /calendar_year_scroll/.test(calendarSrc) &&
    /calendar_month_and_year_view_adapt_to_short_viewport/.test(pureLogic),
);
ok(
  "R77 同步/备份异步操作在途态（button_busy + 忙标记读入渲染 + 重入守卫）",
  /pub fn button_busy\(/.test(widgets) &&
    /button_busy\([\s\S]{0,120}"sync-test"/.test(settingsView) &&
    /button_busy\([\s\S]{0,120}"sync-run"/.test(settingsView) &&
    /button_busy\([\s\S]{0,160}"backup-export"/.test(settingsView) &&
    /button_busy\([\s\S]{0,180}"backup-export-cloud"/.test(settingsView) &&
    /if self\.sync_testing \{\s*return;\s*\}/.test(settingsView) &&
    /if self\.sync_running \{\s*return;\s*\}/.test(settingsView) &&
    /if self\.backup_exporting\.is_some\(\) \{\s*return;\s*\}/.test(settingsView) &&
    /this\.backup_exporting = None;/.test(settingsView),
);
ok(
  "R77 悬停反馈补齐（筛选 chip / 折叠行 / 年份选择 / 时间轴块）",
  /\.hover\(move \|style\| style\.bg\(chip_hover\)\)/.test(app) &&
    /\.hover\(move \|style\| style\.bg\(collapse_row_hover\)\)/.test(settingsView) &&
    /\.hover\(move \|style\| style\.bg\(holiday_row_hover\)\)/.test(settingsView) &&
    /\.hover\(move \|style\| style\.bg\(hover_bg\)\)/.test(read("views/saved_filter.rs")) &&
    /\.hover\(move \|style\| style\.bg\(year_hover\)\)/.test(read("views/stats.rs")) &&
    /color\.opacity\(0\.26\)/.test(calendarSrc),
);
ok(
  "R77 撤销条退场窗与 Toast 栈连续让位",
  /fn retire_undo/.test(writesSrc) &&
    /fn show_undo/.test(writesSrc) &&
    /undo_exit: Option<UndoExit>/.test(app) &&
    /self\.retire_undo\(cx\)/.test(writesSrc) &&
    /toast_exit_pose\(elapsed_ms, theme::reduced_motion\(\)\)/.test(app) &&
    /fn undo_bar\(/.test(overlaysSrc) &&
    /"undo-toast-stack-bottom"/.test(overlaysSrc) &&
    /let undo_visible = self\.undo_delete\.is_some\(\) \|\| self\.undo_exit\.is_some\(\)/.test(overlaysSrc),
);

// ── R78：剩余可点控件悬停反馈与数据导出/附件清理在途态 ────────────────────
const detailSrc = read("views/detail.rs");
const tableSrc = read("views/table.rs");
const kanbanSrc = read("app/kanban_view.rs");
const matrixSrc = read("views/matrix.rs");
ok(
  "R78 设置数据导出/附件清理在途态（button_busy + 重入守卫 + 收口清标记）",
  /button_busy\([\s\S]{0,160}"export-plaintext-json"/.test(settingsView) &&
    /button_busy\([\s\S]{0,160}"export-plaintext-csv"/.test(settingsView) &&
    /button_busy\([\s\S]{0,160}"export-ics"/.test(settingsView) &&
    /button_busy\([\s\S]{0,180}"settings-unused-scan"/.test(settingsView) &&
    /button_busy\([\s\S]{0,220}"settings-unused-clean-selected"/.test(settingsView) &&
    /button_busy\([\s\S]{0,160}"settings-unused-clean"/.test(settingsView) &&
    /if self\.plaintext_exporting\.is_some\(\) \{\s*return;\s*\}/.test(settingsView) &&
    /if self\.ics_exporting \{\s*return;\s*\}/.test(settingsView) &&
    /if self\.unused_scanning \|\| self\.unused_cleaning \{\s*return;\s*\}/.test(settingsView) &&
    /this\.plaintext_exporting = None;/.test(settingsView) &&
    /this\.ics_exporting = false;/.test(settingsView) &&
    /this\.unused_scanning = false;/.test(settingsView) &&
    /this\.unused_cleaning = false;/.test(settingsView),
);
ok(
  "R78 剩余可点控件悬停反馈（详情标题/父任务清除/看板多选/表格/矩阵勾选）",
  /\.hover\(move \|style\| style\.bg\(p\.on_card\(p\.hover_strong\)\)\)/.test(detailSrc) &&
    /\.id\("subtask-parent-clear"\)[\s\S]{0,200}\.hover\(move \|style\| style\.bg\(p\.hover\)\)/.test(detailSrc) &&
    /\.hover\(move \|style\| \{[\s\S]{0,260}border_color\(p\.accent\)/.test(kanbanSrc) &&
    /\.hover\(move \|style\| style\.border_color\(p\.accent\)\)/.test(tableSrc) &&
    /\.hover\(move \|style\| style\.border_color\(p\.accent\)\)/.test(matrixSrc),
);

// ── R79：侧栏「我的一天 / 计划内」计数 O(1) 化 ─────────────────────────────
const serviceSrc = read("service.rs");
ok(
  "R79 侧栏快捷计数 O(1)（Snapshot my_day/planned + quick_view_special_counts）",
  /pub my_day: i64/.test(serviceSrc) &&
    /pub planned: i64/.test(serviceSrc) &&
    /pub fn quick_view_special_counts/.test(serviceSrc) &&
    /my_day_zero == today_zero/.test(serviceSrc) &&
    /snapshot\.quick_view_special_counts\(today_zero\)/.test(read("app/queries.rs")) &&
    /snapshot_quick_view_special_counts_match_full_scan_across_local_writes/.test(pureLogic),
);

ok(
  "R79 命令面板减弱动态效果命令 + 选中行淡入过渡",
  /ToggleReduceMotion/.test(read("views/command_palette.rs")) &&
    /Command::ToggleReduceMotion => self\.toggle_reduce_motion\(cx\)/.test(app) &&
    /fn toggle_reduce_motion\(/.test(read("app/navigation.rs")) &&
    /command-item-hl-/.test(read("views/command_palette.rs")) &&
    /Animation::new\(fade_ms\)/.test(read("views/command_palette.rs")),
);

// ── R80：任务按 id 查找走 Snapshot::task（O(1) 下标表） ───────────────────
ok(
  "R80 任务按 id 查找 O(1)（Snapshot::task 下标表 + 热路径零线性扫描）",
  /pub fn task\(&self, id: i64\)/.test(serviceSrc) &&
    /task_by_id\.get\(&id\)/.test(serviceSrc) &&
    /snapshot\.task\(/.test(read("app/writes.rs")) &&
    /snapshot\.task\(/.test(read("app/menus.rs")) &&
    /snapshot\.task\(/.test(read("app/calendar_view.rs")) &&
    /snapshot_task_lookup_matches_linear_scan_across_local_writes/.test(pureLogic),
);

ok(
  "R80 清除列表筛选命令 + 搜索选中行淡入过渡",
  /ClearFilters/.test(read("views/command_palette.rs")) &&
    /Command::ClearFilters => self\.clear_list_filters\(cx\)/.test(app) &&
    /fn clear_list_filters\(/.test(read("app/navigation.rs")) &&
    /search-hit-hl-/.test(read("views/search.rs")) &&
    /Animation::new\(fade_ms\)/.test(read("views/search.rs")),
);

// ── R81：逾期边界推进走 Snapshot due_counts 有序索引 O(log N) ──────────────
ok(
  "R81 逾期边界推进 O(log N)（Snapshot::next_overdue_boundary_after due_counts range）",
  /pub fn next_overdue_boundary_after\(&self, now_ms: i64\)/.test(serviceSrc) &&
    /due_counts[\s\S]{0,160}\.range\(\(Bound::Excluded\(now_ms\), Bound::Unbounded\)\)/.test(serviceSrc) &&
    /snapshot\.next_overdue_boundary_after\(now_ms\)/.test(read("app/queries.rs")) &&
    !/logic::next_overdue_boundary/.test(read("app/queries.rs")) &&
    /snapshot_overdue_boundary_matches_linear_scan_across_local_writes/.test(pureLogic),
);

// ── R81：完成历史命令 + 侧栏选中行底色淡入 ───────────────────────────────
ok(
  "R81 完成历史命令 + 侧栏选中行底色淡入过渡",
  /Self::ViewLogbook => "view_logbook"/.test(read("views/command_palette.rs")) &&
    /Command::ViewLogbook => self\.open_logbook\(cx\)/.test(app) &&
    /fn open_logbook\(/.test(read("app/navigation.rs")) &&
    /nav-row-hl-/.test(read("ui/shell.rs")) &&
    /Animation::new\(fade_ms\)/.test(read("ui/shell.rs")) &&
    /filter_commands\("logbook"/.test(pureLogic),
);

// ── R82：项目按 id 查找 O(1) + 回顾中心命令 + 日历选中日淡入 ──────────────
ok(
  "R82 项目按 id 查找 O(1)（Snapshot::project + project_by_id 下标表）",
  /pub fn project\(&self, id: i64\)/.test(serviceSrc) &&
    /project_by_id: ProjectIdMap/.test(serviceSrc) &&
    /snapshot\.project\(id\)/.test(read("app/queries.rs")) &&
    /snapshot\.project\(project_id\)/.test(app) &&
    !/projects\s*\.iter\(\)\s*\.find\(/.test(app) &&
    !/projects\s*\.iter\(\)\s*\.find\(/.test(read("app/queries.rs")) &&
    /snapshot_project_lookup_matches_linear_scan_across_local_writes/.test(pureLogic),
);
ok(
  "R82 打开回顾中心命令 + 日历选中日柔光淡入过渡",
  /Self::ReviewCenter => "review_center"/.test(read("views/command_palette.rs")) &&
    /Command::ReviewCenter => self\.open_review\(window, cx\)/.test(app) &&
    /cal-day-sel-/.test(read("app/calendar_view.rs")) &&
    /fn calendar_selected_tint\(/.test(read("app/calendar_view.rs")) &&
    /Animation::new\(fade_ms\)/.test(read("app/calendar_view.rs")) &&
    /filter_commands\("review center"/.test(pureLogic),
);

// ── R83：命令面板/全局搜索 IME 组合态 Enter 不执行选中项 + 键盘主路径用例 ──────────
ok(
  "R83 命令面板/全局搜索 IME 组合态回车不触发执行",
  /self\.input\.read\(cx\)\.is_composing\(\)/.test(read("views/command_palette.rs")) &&
    /self\.input\.read\(cx\)\.is_composing\(\)/.test(read("views/search.rs")) &&
    /command_palette_keyboard_filters_navigates_executes_and_escape_closes/.test(uiBehavior),
);

// ── R84：IME 组合态 Esc / 方向键守卫（全输入面）+ 真实 marked text 组合回归 ──────────
ok(
  "R84 IME 组合态 Esc/方向键守卫与真实 marked text 组合用例",
  /cancel_input_composition\(&self\.input, window, cx\)/.test(read("views/command_palette.rs")) &&
    /cancel_input_composition\(&self\.input, window, cx\)/.test(read("views/search.rs")) &&
    /cancel_input_composition\(\s*&this\.title/.test(read("views/create.rs")) &&
    /cancel_textarea_composition\(\s*&this\.description/.test(read("views/create.rs")) &&
    /cancel_input_composition\(\s*&this\.section_search/.test(read("views/settings.rs")) &&
    /cancel_input_composition\(\s*&this\.recovery_password/.test(read("views/settings.rs")) &&
    /let ime_escape = cx\.intercept_keystrokes/.test(read("views/detail.rs")) &&
    /let ime_escape = cx\.intercept_keystrokes/.test(app) &&
    /cancel_input_composition/.test(read("views/label_manager.rs")) &&
    /cancel_input_composition/.test(read("views/saved_filter.rs")) &&
    /cancel_input_composition/.test(read("views/plan_day.rs")) &&
    /command_palette_ime_composition_guards_enter_arrows_and_escape/.test(uiBehavior) &&
    /search_overlay_ime_composition_escape_cancels_without_closing/.test(uiBehavior),
);
ok(
  "R84 新建抽屉校验错误输入即清除（过期红条不滞留）",
  /this\.error\.take\(\)\.is_some\(\)/.test(read("views/create.rs")),
);

// ── R85：项目创建/编辑/评论表单在途与校验闭环 ──────────────────────────────
ok(
  "R85 侧栏新建项目在途守卫（Enter+Blur 不重复建项）",
  /new_project_inflight: bool/.test(app) &&
    /if self\.new_project_inflight/.test(read("app/writes.rs")) &&
    /this\.new_project_inflight = false/.test(read("app/writes.rs")),
);
ok(
  "R85 项目编辑错误输入即清除 + 保存按钮在途态",
  /edit\.error\.take\(\)\.is_some\(\)/.test(app) &&
    /if state\.busy/.test(read("app/writes.rs")) &&
    /edit\.busy = true/.test(read("app/writes.rs")) &&
    /"edit-project-save"[\s\S]{0,120}state\.busy/.test(read("app/overlays.rs")),
);
ok(
  "R85 评论弹层空内容内联提示 + 保存在途守卫",
  /comment_saving: bool/.test(app) &&
    /if self\.comment_saving/.test(read("app/writes.rs")) &&
    /请输入评论内容/.test(read("app/writes.rs")) &&
    /comment_error\.take\(\)\.is_some\(\)/.test(app) &&
    /"comment-save"[\s\S]{0,140}self\.comment_saving/.test(read("app/overlays.rs")),
);
ok(
  "R85 设置/关于页文本焦点让位 Ctrl+Z 与 ?",
  /pub fn has_text_focus\(&self, window: &Window, cx: &App\)/.test(read("views/settings.rs")) &&
    /settings_view\.read\(cx\)\.has_text_focus\(window, cx\)/.test(read("app/navigation.rs")) &&
    /&self\.components_filter,/.test(read("app/navigation.rs")) &&
    /settings_search_text_focus_is_detected_and_released/.test(uiBehavior),
);

// ── R86：标签管理弹层表单 / 键盘 / 可访问性闭环 ─────────────────────────────
const labelManager = read("views/label_manager.rs");
ok(
  "R86 标签管理回车提交 + 在途守卫 + 草稿保留",
  /_input_sub: Option<Subscription>/.test(labelManager) &&
    /InputEvent::PressEnter \{ \.\. \} if !input\.read\(cx\)\.is_composing\(\)/.test(labelManager) &&
    /if self\.busy \{\s*return;/.test(labelManager) &&
    /this\.busy = false;/.test(labelManager) &&
    /button_busy\(/.test(labelManager) &&
    /label_manager_enter_submits_once_without_duplicates/.test(uiBehavior),
);
ok(
  "R86 标签色板键盘可达（Tab 焦点链 + Enter/Space 激活）",
  /widgets::keyboard_focus\(swatch, p\.accent\)/.test(labelManager) &&
    (labelManager.match(/widgets::keyboard_focus\(swatch, p\.accent\)/g) || []).length === 2 &&
    /\.debug_selector\(\|\| "label-title-input"/.test(labelManager),
);
const datePicker = read("views/date_picker.rs");
ok(
  "R86 日期选择器切月/切年后重锚选中日（确认不回写旧日期）",
  /fn reanchor_day_in_month\(day_ms: i64, year: i32, month: u32\) -> i64/.test(datePicker) &&
    (datePicker.match(/this\.reanchor_day_to_view\(\)/g) || []).length === 2 &&
    (datePicker.match(/self\.reanchor_day_to_view\(\)/g) || []).length === 2 &&
    /date_picker_year_panel_confirm_reanchors_selected_day/.test(uiBehavior) &&
    /date_picker_month_scroll_clamps_selected_day_to_month_end/.test(uiBehavior),
);
ok(
  "R86 模态退场窗不再接受业务动作（确认/评论/项目/规划今天/回顾）",
  /pub\(super\) fn run_confirm[\s\S]{0,180}if self\.confirm_leaving/.test(read("app/overlays.rs")) &&
    /self\.comment_saving \|\| self\.comment_leaving/.test(read("app/overlays.rs")) &&
    /self\.comment_saving \|\| self\.comment_leaving/.test(read("app/writes.rs")) &&
    /state\.busy \|\| self\.edit_project_leaving/.test(read("app/writes.rs")) &&
    /fn apply\(&mut self, cx: &mut Context<Self>\) \{\s*if self\.applying \|\| self\.motion\.is_leaving\(\)/.test(read("views/plan_day.rs")) &&
    /this\.motion\.settle\(\);\s*this\.open = false;/.test(read("views/plan_day.rs")) &&
    (read("views/weekly_review.rs").match(/self\.motion\.is_leaving\(\)/g) || []).length >= 4 &&
    /busy: bool,/.test(read("views/review.rs")) &&
    (read("views/review.rs").match(/self\.motion\.is_leaving\(\) \|\| self\.busy/g) || []).length === 3,
);
ok(
  "R86 全局搜索改词/点历史复位结果滚动",
  (read("views/search.rs").match(/self\.scroll\.scroll_to_item\(0\);/g) || []).length >= 3,
);
ok(
  "R86 保存筛选器弹层回车提交 + 保存在途 + 失败保留草稿",
  /_name_sub: Option<Subscription>/.test(read("views/saved_filter.rs")) &&
    /InputEvent::PressEnter \{ \.\. \} if !input\.read\(cx\)\.is_composing\(\)/.test(read("views/saved_filter.rs")) &&
    /if self\.busy \{\s*return;/.test(read("views/saved_filter.rs")) &&
    /this\.renaming = None;/.test(read("views/saved_filter.rs")) &&
    /button_busy\(/.test(read("views/saved_filter.rs")),
);

// ── R87：单字符关键词走倒排索引一元组通道（不再全表 + 逐任务拼音转换） ──────────
ok(
  "R87 单字符关键词一元组倒排（TaskSearchIndex unigrams + queries 非空即走索引）",
  /const UNIGRAM_TAG: u64 = 1 << 63;/.test(read("search_index.rs")) &&
    /unigrams: GramMap<Vec<u32>>/.test(read("search_index.rs")) &&
    /UNIGRAM_TAG \| u64::from\(chars\[0\]\)/.test(read("search_index.rs")) &&
    /fn lower_grams_into\(/.test(read("search_index.rs")) &&
    /fn unigram_count\(&self\)/.test(read("search_index.rs")) &&
    /\(!self\.keyword\.trim\(\)\.is_empty\(\)\)\.then\(\|\| snapshot\.search_index\(\)\)/.test(
      read("app/queries.rs"),
    ) &&
    !/chars\(\)\.count\(\) >= 2/.test(read("app/queries.rs")) &&
    /search_unigram_matches_full_scan|unigram_count\(\) > 0/.test(pureLogic),
);

// ── R87：快捷键面板/任务模板/同步冲突命令 + 侧栏项目行选中底色淡入 ──────────────
ok(
  "R87 快捷键面板/任务模板/同步冲突命令 + 侧栏项目行选中淡入",
  /Self::ToggleHelp => "toggle_help"/.test(read("views/command_palette.rs")) &&
    /Command::ToggleHelp => self\.toggle_help\(window, cx\)/.test(app) &&
    /pub\(super\) fn toggle_help\(/.test(read("app/navigation.rs")) &&
    /pub\(super\) fn open_help\(/.test(app) &&
    /Self::SettingsTemplates => "settings_templates"/.test(read("views/command_palette.rs")) &&
    /Self::SettingsSyncConflicts => "settings_sync_conflicts"/.test(read("views/command_palette.rs")) &&
    /SettingsSection::Templates/.test(app) &&
    /SettingsSection::SyncConflicts/.test(app) &&
    /project-row-hl-/.test(read("app/sidebar.rs")) &&
    /Animation::new\(fade_ms\)/.test(read("app/sidebar.rs")) &&
    /filter_commands\("help panel"/.test(pureLogic),
);

// ── R88：详情/重复规则表单闭环（标签去重与在途、提醒编辑过期提示、数字框回车应用） ──
const detail88 = read("views/detail.rs");
const repeat88 = read("views/repeat_editor.rs");
ok(
  "R88 详情新建标签同名复用 + 在途守卫 + 失败保留草稿",
  /if self\.new_label_busy \|\| self\.loading/.test(detail88) &&
    /self\.new_label_busy = true;/.test(detail88) &&
    /this\.new_label_busy = false;/.test(detail88) &&
    /eq_ignore_ascii_case\(&title\)/.test(detail88) &&
    /create_title/.test(detail88) &&
    /if this\.new_label\.read\(cx\)\.value\(\)\.trim\(\) == title/.test(detail88),
);
ok(
  "R88 提醒编辑改选时刻清除过期校验提示",
  /fn set_reminder_edit_time[\s\S]{0,160}self\.error = None;/.test(detail88) &&
    (detail88.match(/this\.set_reminder_edit_time\(/g) || []).length >= 3,
);
ok(
  "R88 重复规则数字框回车应用 + 输入清错误",
  /InputEvent::PressEnter \{ \.\. \} if !input\.read\(cx\)\.is_composing\(\) => \{\s*this\.apply\(cx\);/.test(repeat88) &&
    /debug_selector\(\|\| "repeat-end-count-field"/.test(repeat88) &&
    /repeat_editor_enter_applies_latest_interval_value/.test(uiBehavior),
);

// ── R89：Logbook 过滤单槽缓存 + 快捷视图命令直达 + 侧栏计数徽标淡入 ─────────────
ok(
  "R89 Logbook 过滤单槽缓存 + 到期回顾缓存键前置",
  /pub struct LogbookFilterCache/.test(read("logic.rs")) &&
    /self\.key == Some\(key\)/.test(read("logic.rs")) &&
    /logbook_filter_cache\.borrow_mut\(\)\.get\(/.test(read("app/queries.rs")) &&
    /review_due_cache\.borrow\(\)/.test(read("app/queries.rs")) &&
    /logbook_filter_cache_matches_scan_and_reuses_hit/.test(pureLogic) &&
    /logbookFilterSpeedup/.test(readShell("../../perf-metrics/gpui-scorecard-baselines.json")),
);
ok(
  "R89 命令面板快捷视图 8 档直达 + 侧栏计数徽标淡入",
  /Self::QuickViewMyDay => "quick_view_my_day"/.test(read("views/command_palette.rs")) &&
    /Self::QuickViewFavorite => "quick_view_favorite"/.test(read("views/command_palette.rs")) &&
    /Command::QuickViewToday => self\.select_quick_view\(QuickView::Today, cx\)/.test(app) &&
    /pub\(super\) fn select_quick_view\(/.test(read("app/navigation.rs")) &&
    /this\.select_quick_view\(\*view, cx\)/.test(read("app/sidebar.rs")) &&
    /nav-count-/.test(read("ui/shell.rs")) &&
    /project-count-/.test(read("app/sidebar.rs")) &&
    /filter_commands\("my day"/.test(pureLogic),
);

// ── R90：交互复测修复（错误保留 / 关联键盘 / 评论子任务守卫 / 列表滚动复位） ──
const detail90 = read("views/detail.rs");
const reloadBody90 = detail90.slice(
  detail90.indexOf("fn reload_detail"),
  detail90.indexOf("fn reload_app"),
);
ok(
  "R90 详情写失败错误提示不被自动重载清空",
  reloadBody90.length > 0 &&
    !/this\.error = None/.test(reloadBody90) &&
    (detail90.match(/this\.error = Some\(format!\("(?:附件上传|粘贴图片|拖入附件)失败：\{error\}"\)\);\s*\} else \{\s*this\.error = None;\s*\}/g) || []).length === 3,
);
ok(
  "R90 详情关联选择器键盘导航 + Esc 先收浮层 + 滚动跟随",
  /relation_highlight: usize/.test(detail90) &&
    /fn relation_candidates\(&self\)/.test(detail90) &&
    /fn handle_relation_key\(/.test(detail90) &&
    /logic::next_cursor_index\(Some\(self\.relation_highlight\), rows\.len\(\), delta\)/.test(detail90) &&
    /logic::keep_index_visible\(/.test(detail90) &&
    /relation_weak[\s\S]{0,400}handle_relation_key\(key, window, cx\)/.test(detail90) &&
    /if self\.relation_input\.read\(cx\)\.is_composing\(\)/.test(detail90) &&
    /if !self[\s\S]{0,80}\.relation_input[\s\S]{0,80}\.focus_handle\(cx\)[\s\S]{0,60}\.is_focused\(window\)/.test(detail90) &&
    /else if self\.relation_open \{[\s\S]{0,120}set_relation_open\(false, window, cx\)/.test(detail90) &&
    /relation_error: Option<SharedString>/.test(detail90) &&
    /keep_index_visible_scrolls_minimally_and_clamps/.test(pureLogic),
);
ok(
  "R90 详情内联评论/子任务提交在途守卫与失败保留草稿",
  /subtask_busy: bool/.test(detail90) &&
    /comment_sending: bool/.test(detail90) &&
    /fn submit_subtask[\s\S]{0,220}if self\.subtask_busy \|\| self\.loading/.test(detail90) &&
    /fn submit_comment[\s\S]{0,220}if self\.comment_sending \|\| self\.loading/.test(detail90) &&
    /添加子任务失败：\{error\}/.test(detail90) &&
    /提交评论失败：\{error\}/.test(detail90) &&
    /请输入评论内容/.test(detail90) &&
    /fn collapse_comment[\s\S]{0,220}if self\.comment_sending/.test(detail90) &&
    /button_busy\([\s\S]{0,160}"comment-submit"/.test(detail90) &&
    (detail90.match(/InputEvent::Change => \{\s*if this\.error\.take\(\)\.is_some\(\)/g) || [])
      .length >= 2,
);
ok(
  "R90 切换视图/筛选/排序重置列表滚动到顶部",
  /struct ListQuerySig/.test(app) &&
    /fn reset_list_scroll_on_query_change\(&mut self, cx: &mut Context<Self>\)/.test(app) &&
    /fn sync_views\(&mut self, cx: &mut Context<Self>\) \{\s*self\.reset_list_scroll_on_query_change\(cx\);/.test(app) &&
    /self\.list_scroll\.set_offset\(point\(px\(0\.\), px\(0\.\)\)\)/.test(app) &&
    !/this\.keyword = value;[\s\S]{0,160}if this\.prefs\.view_mode == ViewMode::Table/.test(app) &&
    /this\.keyword\.clear\(\);\s*this\s*\.search\s*\.update\(cx, \|state, cx\| state\.set_value\("", window, cx\)\);\s*this\.sync_views\(cx\);/.test(app),
);
const calendar90 = read("app/calendar_view.rs");
ok(
  "R90 日历工具栏/统计年份/表格列头补齐键盘焦点与语义",
  (calendar90.match(/widgets::keyboard_focus\(pill, p\.accent\)/g) || []).length === 3 &&
    /aria_label\(format!\("按\{\}日期显示"/.test(calendar90) &&
    /aria_label\(format!\("时间轴跨度：\{label\}"\)\)/.test(calendar90) &&
    /aria_label\(format!\("日历视图：\{\}", mode\.label\(\)\)\)/.test(calendar90) &&
    /widgets::keyboard_focus\(\s*year_pick/.test(read("views/stats.rs")) &&
    /widgets::keyboard_focus\(element, p\.accent\)/.test(read("views/stats.rs")) &&
    /aria_label\(format!\("切换年份，当前 \{\} 年", year\)\)/.test(read("views/stats.rs")) &&
    (read("views/table.rs").match(/widgets::keyboard_focus\(cell, palette\.accent\)/g) || []).length === 2 &&
    /aria_label\(format!\("按\{\}排序", column\.label\(\)\)\)/.test(read("views/table.rs")),
);

// ── R91：设置/关于可点行键盘焦点与读屏语义补齐 ─────────────────────────────
const settings91 = read("views/settings.rs");
const about91 = read("app/about_view.rs");
ok(
  "R91 设置页分区导航/搜索命中/节假日与同步折叠行补齐键盘焦点和语义",
  (settings91.match(/widgets::keyboard_focus\(/g) || []).length >= 5 &&
    /aria_label\("同步账本，点击展开或收起"\)/.test(settings91) &&
    /aria_label\("同步历史，点击展开或收起"\)/.test(settings91) &&
    /aria_label\(format!\("\{year\} 年节假日（\{count\} 条），点击展开或收起"\)\)/.test(settings91) &&
    /let hit = widgets::keyboard_focus\(\s*row_frame\(p, last\)/.test(settings91) &&
    /let year_row = widgets::keyboard_focus\(\s*row_frame\(p, false\)/.test(settings91) &&
    /widgets::keyboard_focus\(\s*item\.child\(widgets::icon\(section\.icon\(\)/.test(settings91),
);
ok(
  "R91 关于页标签/顶部链接/更新日志/许可与组件行补齐键盘焦点和语义",
  /nav_items\.push\(widgets::keyboard_focus\(row, p\.accent\)\.into_any_element\(\)\)/.test(about91) &&
    /aria_label\("源码仓库"\)/.test(about91) &&
    /aria_label\("开源许可"\)/.test(about91) &&
    /aria_label\(format!\(\s*"v\{\} 更新日志（\{\}），点击\{\}"/.test(about91) &&
    /aria_label\(format!\("\{\} 开源许可，打开项目主页", row\.name\)\)/.test(about91) &&
    /aria_label\(format!\(\s*"\{\} \{\}，许可 \{\}，点击\{\}"/.test(about91) &&
    /card\.child\(widgets::keyboard_focus\(item, p\.accent\)\)/.test(about91) &&
    /block = block\.child\(widgets::keyboard_focus\(item, p\.accent\)\)/.test(about91),
);
const savedFilter91 = read("views/saved_filter.rs");
ok(
  "R91 保存筛选器改名/编辑统一回填目标条件，避免旧表单覆盖原筛选器",
  /fn load_filter_into_form\(/.test(savedFilter91) &&
    (savedFilter91.match(/this\.load_filter_into_form\(/g) || []).length === 2 &&
    /let rename_conditions = filter\.conditions\.clone\(\);/.test(savedFilter91) &&
    !/this\.renaming = Some\(id\);/.test(savedFilter91) &&
    /self\.conditions_broken = true;/.test(savedFilter91),
);
const review91 = read("views/review.rs");
ok(
  "R91 项目回顾周期档位独立成行并允许换行，避免溢出卡片",
  /let mut row = div\(\)\.flex\(\)\.flex_col\(\)\.gap\(px\(SPACE_XS\)\)\.child\(line\);/.test(review91) &&
    /flex_wrap\(\)/.test(review91) &&
    /row = row\.child\(choices\);/.test(review91) &&
    !/line = line\.child\(choices\);/.test(review91),
);
ok(
  "R91 同步配置保存/密码解锁/改密在途守卫与按钮忙态",
  /sync_saving: bool/.test(settings91) &&
    /sync_unlocking: bool/.test(settings91) &&
    /sync_changing: bool/.test(settings91) &&
    /fn save_sync[\s\S]{0,220}if self\.sync_saving \{\s*return;\s*\}/.test(settings91) &&
    /fn unlock_sync[\s\S]{0,220}if self\.sync_unlocking \{\s*return;\s*\}/.test(settings91) &&
    /fn change_sync_password[\s\S]{0,220}if self\.sync_changing \{\s*return;\s*\}/.test(settings91) &&
    /this\.sync_saving = false;/.test(settings91) &&
    /this\.sync_unlocking = false;/.test(settings91) &&
    /this\.sync_changing = false;/.test(settings91) &&
    /"sync-unlock",[\s\S]{0,700}self\.sync_unlocking,/.test(settings91) &&
    /"sync-save",[\s\S]{0,400}self\.sync_saving,/.test(settings91) &&
    /"sync-change-confirm",[\s\S]{0,700}self\.sync_changing,/.test(settings91),
);
const planDay91 = read("views/plan_day.rs");
const triage91 = read("views/triage.rs");
ok(
  "R91 规划今天/分诊提示区分成功与错误色，成功提示不再被刷新清空",
  /message_error: bool/.test(planDay91) &&
    /message_error: bool/.test(triage91) &&
    !/fn refresh[\s\S]{0,500}self\.message = None;/.test(planDay91) &&
    /this\.message_error = false;\s*this\.prefs_loaded = true;\s*this\.refresh\(cx\);/.test(planDay91) &&
    /text_color\(if self\.message_error \{ p\.danger \} else \{ p\.ok \}\)/.test(planDay91) &&
    /text_color\(if self\.message_error \{ p\.danger \} else \{ p\.ok \}\)/.test(triage91) &&
    /this\.message = Some\("已撤销上一步"\.into\(\)\);\s*this\.message_error = false;/.test(triage91) &&
    /this\.message = None;\s*this\.message_error = false;/.test(triage91),
);
ok(
  "R91 查询变化同步复位表格/看板/四象限滚动",
  /self\.kanban_scroll\.set_offset\(point\(px\(0\.\), px\(0\.\)\)\);/.test(app) &&
    /for handle in self\.kanban_column_scrolls\.borrow\(\)\.values\(\)/.test(app) &&
    /for handle in &self\.matrix_scrolls/.test(app) &&
    /if let Some\(view\) = self\.table_view\.clone\(\) \{\s*view\.update\(cx, \|view, cx\| view\.reset_scroll\(cx\)\);/.test(app) &&
    /pub fn reset_scroll\(&mut self, cx: &mut Context<Self>\)/.test(read("views/table.rs")) &&
    /self\.h_scroll\.set_offset\(point\(px\(0\.\), px\(0\.\)\)\);/.test(read("views/table.rs")),
);
const chrome91 = read("app/chrome.rs");
ok(
  "R91 布局选项与窄窗视图切换补齐键盘焦点/读屏语义",
  /widgets::keyboard_focus\(\s*div\(\)\s*\.id\("view-options-toggle"\)[\s\S]{0,450}\.role\(Role::Button\)[\s\S]{0,120}\.aria_label\("布局选项"\)/.test(chrome91) &&
    /widgets::keyboard_focus\(\s*div\(\)\s*\.id\("view-mode-compact"\)[\s\S]{0,450}\.role\(Role::Button\)[\s\S]{0,180}\.aria_label\(format!\("当前视图：/ .test(chrome91),
);
const savedFilter92 = read("views/saved_filter.rs");
ok(
  "R92 保存筛选器条件表单档位行/项目与标签 chips 补齐键盘焦点和语义",
  /fn cycle_row[\s\S]{0,1200}widgets::keyboard_focus\(/.test(savedFilter92) &&
    /let aria = SharedString::from\(format!\("\{label\}：\{value\}，点击切换"\)\);\s*widgets::keyboard_focus\(/.test(savedFilter92) &&
    /let aria = SharedString::from\(format!\("\{label\}：\{value\}，点击选择"\)\);\s*widgets::keyboard_focus\(/.test(savedFilter92) &&
    /\.aria_label\(SharedString::from\(format!\("按项目筛选：\{title\}"\)\)\)/.test(savedFilter92) &&
    /\.aria_label\(SharedString::from\(format!\("按标签筛选：\{title\}"\)\)\)/.test(savedFilter92) &&
    (savedFilter92.match(/\.aria_toggled\(selected\.into\(\)\)/g) || []).length >= 2 &&
    (savedFilter92.match(/\.focus_visible\(move \|style\| style\.border_color\(p\.ink\)\)/g) || []).length >= 2,
);
const search92 = read("views/search.rs");
ok(
  "R92 搜索浮层清空历史/查看全部/分类标签接入键盘焦点",
  /let clear = widgets::keyboard_focus\(\s*div\(\)\s*\.id\("search-history-clear"\)[\s\S]{0,500}\.role\(Role::Button\)/.test(search92) &&
    /let chip = widgets::keyboard_focus\(\s*div\(\)\s*\.id\(\("search-filter", index\)\)\s*\.role\(Role::Tab\)/.test(search92) &&
    /widgets::keyboard_focus\(\s*div\(\)\s*\.id\("search-show-all"\)[\s\S]{0,250}\.role\(Role::Button\)/.test(search92),
);

// ── 9. 视图 / 入口 / 虚拟化 / 性能门禁 ────────────────────────────────────
const pageEnum = app.match(/enum Page \{([\s\S]*?)\}/);
const pageVariants = pageEnum ? [...pageEnum[1].matchAll(/^\s*(\w+),/gm)].map((m) => m[1]) : [];
ok("顶层路由 5 个（Page 枚举）", pageVariants.length === 5, pageVariants.join(","));
const settingsEnum = settingsView.match(/pub enum SettingsSection \{([\s\S]*?)\}/);
const sectionVariants = settingsEnum ? [...settingsEnum[1].matchAll(/^\s*(\w+),/gm)].map((m) => m[1]) : [];
ok("设置 13 分区（含独立测试数据分区；关于已迁到独立关于页）", sectionVariants.length === 13, `仅 ${sectionVariants.length}`);
ok("视图五档（列表/看板/日历/表格/矩阵）", /enum ViewMode \{[\s\S]*?List[\s\S]*?Kanban[\s\S]*?Calendar[\s\S]*?Table[\s\S]*?Matrix/.test(read("state.rs")));
ok("日历五档（月/周/时间轴/年/议程）", /enum CalendarSubMode \{[\s\S]*?Month[\s\S]*?Week[\s\S]*?Timeline[\s\S]*?Year[\s\S]*?Agenda/.test(app));
ok("快捷视图 8 档（含 Logbook=Done 分组）", /pub const ALL: \[QuickView; 8\]/.test(read("state.rs")) && /logbook_groups_done_by_day_desc/.test(pureLogic));
ok("主列表/表格/回顾虚拟化", /v_virtual_list/.test(app) && /v_virtual_list/.test(read("views/table.rs")) && /v_virtual_list/.test(read("views/weekly_review.rs")));
ok("渲染帧探针 render_us", /ORBIT_FRAME_TRACE/.test(app) && /render_us=/.test(app));
ok(
  "平台 present 探针（present-probe 特性 + foreground journal）",
  /present-probe = \["gpui-kit\/profiler"\]/.test(readShell("Cargo.toml")) &&
    /present_us=/.test(app) &&
    /frame_us=/.test(app) &&
    /present_p95_ms/.test(readShell("scripts/perf-probe.ps1")),
);
ok("启动阶段探针 startup_trace", /startup_trace/.test(read("lib.rs")) && /startup_trace/.test(main) && /startup_trace_once\("first_render"\)/.test(app));

// ── 10. 测试与门禁资产 ────────────────────────────────────────────────────
const pureCount = (pureLogic.match(/#\[test\]/g) ?? []).length;
const uiCount = (uiBehavior.match(/#\[gpui::test\]/g) ?? []).length;
const workflowCount = (workflow.match(/#\[test\]/g) ?? []).length;
ok(`pure_logic ≥152 用例（现 ${pureCount}）`, pureCount >= 152);
ok(`ui_behavior ≥6 用例（现 ${uiCount}）`, uiCount >= 6);
ok(`workflow ≥3 用例（现 ${workflowCount}）`, workflowCount >= 3);
ok("JS 侧门禁脚本在位", exists("scripts/parity-report.mjs") && exists("scripts/perf-probe.ps1") && exists("scripts/capture-screens.ps1"));

// ── 11. 旧蓝/饱和强调色不得回流核心主题 ───────────────────────────────────
const legacyBlue = /#?(0067c0|4cc2ff|0071e3|007aff|4e8cff)/i;
const legacyLines = theme
  .split(/\r?\n/)
  .filter((line) => legacyBlue.test(line.replace(/\/\/.*$/, "")));
ok("核心主题无旧蓝/饱和强调色回流", legacyLines.length === 0, legacyLines.slice(0, 3).join(" | "));

const failed = checks.filter((check) => !check.ok);
if (failed.length > 0) {
  console.error(`\nGPUI_STYLE_AUDIT_FAILED（${checks.length - failed.length}/${checks.length}）`);
  process.exit(1);
}
console.log(`\nGPUI_STYLE_AUDIT_OK（${checks.length}/${checks.length}）`);
