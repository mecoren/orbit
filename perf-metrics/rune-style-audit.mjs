#!/usr/bin/env node
/**
 * Rune 桌面壳 Arke / GPUI 对齐设计审计（零依赖，CI 可跑）。
 *
 * 口径（docs/72）：GPUI 为唯一视觉真值——Rune 的色板/形状/字阶/壳层几何/原语样式
 * 必须与 `apps/desktop-gpui` 逐项一致；旧的 Apple-inspired 色板/同心圆角/胶囊按钮/
 * 主题预设/自定义强调色 UI 一律退场（遗留数据保留但不生效）。
 *
 * 用法：node perf-metrics/rune-style-audit.mjs
 * 退出码：0 = 全部通过；1 = 有违规。
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";

const ROOT = path.resolve(import.meta.dirname, "..");
const SRC = path.join(ROOT, "apps", "desktop-rune", "src");
const read = (rel) => fs.readFileSync(path.join(SRC, rel), "utf8");
const readGpui = (rel) => fs.readFileSync(path.join(ROOT, "apps", "desktop-gpui", "src", rel), "utf8");
const stripTests = (text) => text.split("#[cfg(test)]")[0];

const checks = [];
const ok = (name, cond, detail = "") => {
  checks.push({ name, ok: cond, detail });
  console.log(`${cond ? "PASS" : "FAIL"}  ${name}${cond ? "" : ` — ${detail}`}`);
};

const theme = stripTests(read("theme.rs"));
const tokens = read("ui/tokens.rs");
const widgets = stripTests(read("ui/widgets.rs"));
const app = read("app.rs");
const settingsView = stripTests(read("views/settings.rs"));

// ── 1. GPUI 真值色板（Feishu 浅色 / Linear 深色）逐项存在 ───────────────────
const palette = [
  ["飞书浅色 bg #f5f6f7", "0xf5f6f7"],
  ["飞书浅色 ink #1f2329", "0x1f2329"],
  ["飞书浅色 muted #646a73", "0x646a73"],
  ["飞书浅色 faint #8f959e", "0x8f959e"],
  ["飞书浅色 stroke #dee0e3", "0xdee0e3"],
  ["飞书浅色 accent #3482ff", "0x3482ff"],
  ["飞书浅色 danger #d93025", "0xd93025"],
  ["飞书浅色 warn #de7802", "0xde7802"],
  ["Linear 深色 bg #0e0e10", "0x0e0e10"],
  ["Linear 深色 layer #161618", "0x161618"],
  ["Linear 深色 layer_strong #1d1d20", "0x1d1d20"],
  ["Linear 深色 ink #ededef", "0xededef"],
  ["Linear 深色 muted #a0a0a8", "0xa0a0a8"],
  ["Linear 深色 faint #75757d", "0x75757d"],
  ["Linear 深色 accent #277af7", "0x277af7"],
  ["Linear 深色 accent_ink #5daaff", "0x5daaff"],
  ["Linear 深色 danger #f2784b", "0xf2784b"],
  ["Linear 深色 ok #4cb782", "0x4cb782"],
  ["Linear 深色 warn #f0bf4c", "0xf0bf4c"],
];
for (const [name, hex] of palette) {
  ok(`色板 ${name}`, theme.toLowerCase().includes(hex), `theme.rs 缺 ${hex}`);
}

// 旧 Apple 令牌禁用（核心主题/令牌/原语/壳层/设置页）。
const forbidden = /(0xf3f4f6|0xf5f5f7|#f3f4f6|#f5f5f7|0x1a9e6f|0xf5d90a|0xd9480f|0x9c9ca3)/gi;
const violations = [];
for (const [file, text] of [
  ["theme.rs", theme],
  ["ui/tokens.rs", tokens],
  ["ui/widgets.rs", widgets],
  ["app.rs", app],
]) {
  for (const line of text.split(/\r?\n/)) {
    if (/parse_hex_u32|with_accent|with_preset/.test(line)) continue;
    const stripped = line.replace(/\/\/.*$/, "").replace(/\/\*.*?\*\//g, "");
    forbidden.lastIndex = 0;
    if (forbidden.test(stripped)) violations.push(`${file}: ${line.trim().slice(0, 110)}`);
  }
}
ok("旧 Apple 色板已退场（核心主题/令牌/原语/壳层）", violations.length === 0, violations.slice(0, 5).join(" | "));

// ── 2. Arke 形状/字阶/控件几何（与 GPUI 同值） ──────────────────────────────
const geometry = [
  ["控件 32", /pub const CONTROL_HEIGHT: f32 = 32\.;/],
  ["小控件 26", /pub const CONTROL_SMALL: f32 = 26\.;/],
  ["中控件 30", /pub const CONTROL_MEDIUM: f32 = 30\.;/],
  ["细控件 24", /pub const CONTROL_XS: f32 = 24\.;/],
  ["行高 32", /pub const ROW_HEIGHT: f32 = 32\.;/],
  ["紧凑行 24", /pub const ROW_COMPACT: f32 = 24\.;/],
  ["表头 30", /pub const TABLE_HEADER_HEIGHT: f32 = 30\.;/],
  ["分组头 30", /pub const GROUP_HEADER_HEIGHT: f32 = 30\.;/],
  ["Logbook 日头 34", /pub const LOGBOOK_DAY_HEIGHT: f32 = 34\.;/],
  ["设置行 68", /pub const SETTINGS_ROW_HEIGHT: f32 = 68\.;/],
  ["标题栏 48", /pub const TITLE_BAR_HEIGHT: f32 = 48\.;/],
  ["页面工具行 44", /pub const PAGE_ACTION_HEIGHT: f32 = 44\.;/],
  ["侧栏 248", /pub const NAV_WIDTH: f32 = 248\.;/],
  ["折叠轨 52", /pub const NAV_RAIL_WIDTH: f32 = 52\.;/],
  ["侧栏内缩 8", /pub const NAV_INSET: f32 = 8\.;/],
  ["侧栏行 32", /pub const NAV_ROW_HEIGHT: f32 = 32\.;/],
  ["侧栏分组头 32", /pub const NAV_SECTION_HEIGHT: f32 = 32\.;/],
  ["侧栏范围 180", /pub const NAV_MIN_WIDTH: f32 = 180\.;/],
  ["侧栏范围 420", /pub const NAV_MAX_WIDTH: f32 = 420\.;/],
  ["详情 348", /pub const DETAILS_WIDTH: f32 = 348\.;/],
  ["详情下限 280", /pub const DETAILS_MIN_WIDTH: f32 = 280\.;/],
  ["详情上限 640", /pub const DETAILS_MAX_WIDTH: f32 = 640\.;/],
  ["详情占比 45%", /pub const DETAILS_WINDOW_SHARE: f32 = 0\.45;/],
  ["详情覆盖阈值 620", /pub const CONTENT_MIN_WIDTH_WITH_DETAILS: f32 = 620\.;/],
  ["窗控 32×32", /pub const CAPTION_BUTTON_WIDTH: f32 = 32\.;[\s\S]*?pub const CAPTION_BUTTON_HEIGHT: f32 = 32\.;/],
  ["窗控间距 2", /pub const CAPTION_BUTTON_GAP: f32 = 2\.;/],
  ["窗控贴右 8", /pub const CAPTION_EDGE_PADDING: f32 = 8\.;/],
];
for (const [name, re] of geometry) ok(`几何 ${name}`, re.test(tokens), "tokens.rs 缺对应常量");

const typeScale = [
  ["caption 12", /pub const FONT_CAPTION: f32 = 12\.;/],
  ["tiny 11", /pub const FONT_TINY: f32 = 11\.;/],
  ["xs 12", /pub const FONT_XS: f32 = 12\.;/],
  ["sm 14", /pub const FONT_SM: f32 = 14\.;/],
  ["md 15", /pub const FONT_MD: f32 = 15\.;/],
  ["lg 15", /pub const FONT_LG: f32 = 15\.;/],
  ["xl 20", /pub const FONT_XL: f32 = 20\.;/],
  ["xxl 20", /pub const FONT_XXL: f32 = 20\.;/],
  ["title 24", /pub const FONT_TITLE: f32 = 24\.;/],
  ["metric 24", /pub const FONT_METRIC: f32 = 24\.;/],
];
for (const [name, re] of typeScale) {
  const loose = new RegExp(re.source.replace(/\\.;/g, '\\.0?;'));
  ok(`字阶 ${name}`, loose.test(tokens) && loose.test(theme), "tokens.rs/theme.rs 缺对应常量");
}

const radii = [
  ["小标签 4", /pub const RADIUS_TAG: f32 = 4\.;/],
  ["控件 8", /pub const RADIUS: f32 = 8\.;/],
  ["浮层 12", /pub const RADIUS_MENU: f32 = 12\.;/],
  ["卡片 8", /pub const RADIUS_CARD: f32 = 8\.;/],
  ["tile 8", /pub const RADIUS_TILE: f32 = 8\.;/],
  ["胶囊 999", /pub const RADIUS_PILL: f32 = 999\.;/],
  ["内嵌 4", /pub const RADIUS_INNER: f32 = 4\.;/],
  ["面板 8", /pub const RADIUS_PANEL: f32 = 8\.;/],
];
for (const [name, re] of radii) ok(`圆角 ${name}`, re.test(tokens), "tokens.rs 缺对应常量");

ok("字号档五档与 GPUI 同倍率（12/13, 1, 14/13, 15/13, 16/13）", /12\.0 \/ 13\.0, 1\.0, 14\.0 \/ 13\.0, 15\.0 \/ 13\.0, 16\.0 \/ 13\.0/.test(theme));
ok("字号档文案对齐 GPUI（很小/小/标准/大/很大）", /\[\"很小\", \"小\", \"标准\", \"大\", \"很大\"\]/.test(theme));
ok("正文行高 1.6", /pub const LINE_HEIGHT: f32 = 1\.6;/.test(theme));
ok("TEXT_UI 14px / 行高 22.4", /TEXT_UI: TextStyle = TextStyle::new\(FONT_SM, WEIGHT_NORMAL\)\.lh\(22\.4\)/.test(theme));
ok("TEXT_DETAIL_TITLE 15/600", /TEXT_DETAIL_TITLE: TextStyle = TextStyle::new\(FONT_LG, WEIGHT_SEMIBOLD\)\.lh\(24\.0\)/.test(theme));

// ── 3. 密度/纸面/详情解析（GPUI 同口径） ────────────────────────────────────
ok(
  "密度表格行高 24/32/40 + 双行列表行高 44/56/64（GPUI 同口径）",
  /fn row_height[\s\S]*?Density::Compact => 24\.0[\s\S]*?ROW_HEIGHT[\s\S]*?Density::Spacious => 40\.0/.test(theme) &&
    /fn list_row_height[\s\S]*?Density::Compact => 44\.0[\s\S]*?LIST_ROW_HEIGHT[\s\S]*?Density::Spacious => 64\.0/.test(theme),
);
ok("密度分组头 24/30/38", /fn group_header_height[\s\S]*?Density::Compact => 24\.0[\s\S]*?GROUP_HEADER_HEIGHT[\s\S]*?Density::Spacious => 38\.0/.test(theme));
ok("密度 Logbook 日头 28/34/40", /fn logbook_day_height[\s\S]*?28\.0[\s\S]*?LOGBOOK_DAY_HEIGHT[\s\S]*?40\.0/.test(theme));
ok("纸面间距 2/4/8", /fn paper_gap[\s\S]*?2\.0[\s\S]*?4\.0[\s\S]*?8\.0/.test(theme));
ok("纸面圆角 6/8/12", /fn paper_radius[\s\S]*?6\.0[\s\S]*?8\.0[\s\S]*?12\.0/.test(theme));
ok("列表内缩 12/16/20", /fn list_inset[\s\S]*?12\.0[\s\S]*?16\.0[\s\S]*?20\.0/.test(theme));
ok("详情默认宽 22% clamp 280–380", /fn default_details_width[\s\S]*?0\.22[\s\S]*?DETAILS_MIN_WIDTH, 380\.0/.test(theme));
ok("详情 45% 上限 + 640 上限", /fn clamp_details_width[\s\S]*?DETAILS_WINDOW_SHARE[\s\S]*?DETAILS_MAX_WIDTH/.test(theme));
ok("详情覆盖判定 <620", /fn details_overlay_mode[\s\S]*?paper_gap\(\) - 10\.0 - details_width[\s\S]*?CONTENT_MIN_WIDTH_WITH_DETAILS/.test(theme));
ok("高对比调色板对齐 GPUI", /fn with_increased_contrast[\s\S]*?rgb\(0x000000\)[\s\S]*?rgba\(0xffffff, 0\.55\)/.test(theme));

// ── 4. 主题预设/自定义强调色退场（GPUI legacy 忽略） ────────────────────────
ok("with_accent 不再覆盖色板（旧数据忽略）", /pub fn with_accent\(self, _accent: Option<u32>\) -> Self \{\s*self\s*\}/.test(theme));
ok("with_preset 不再覆盖色板（旧数据忽略）", /pub fn with_preset\(self, _id: &str\) -> Self \{\s*self\s*\}/.test(theme));
ok("preset_preview 恒返回默认基线", /pub fn preset_preview\(_id: &str, fallback_dark: bool\) -> \[Color; 2\] \{\s*let p = Palette::of\(fallback_dark\);/.test(theme));
ok("设置页移除主题预设/自定义主题入口", !/theme_preset_rows\(|custom_theme_rows\(|text\("主题预设"\)|text\("自定义主题"\)/.test(settingsView));
ok("状态栏已撤（无 STATUS_BAR_HEIGHT / status_bar）", !/STATUS_BAR_HEIGHT/.test(tokens) && !/fn status_bar/.test(app));

// ── 5. 壳层/原语结构（GPUI 对齐） ───────────────────────────────────────────
ok("标题栏搜索 30% 视口 clamp 280–480（app view）", /\(viewport_w \* 0\.30\)\.clamp\(280\.0, 480\.0\)/.test(app));
ok("标题栏搜索 8 圆角 + 强调描边 + accent_soft 填充", /\.radius\(RADIUS\)[\s\S]{0,600}?if focused \|\| filled[\s\S]{0,120}?p\.accent[\s\S]{0,200}?if filled \{ p\.accent_soft\(\) \} else \{ p\.control \}/.test(app));
ok("标题栏搜索提示 Ctrl+F", /kbd_hint\(p, "Ctrl\+F"\)/.test(app));
ok("品牌块 248/文本 14 常规", /fn brand[\s\S]*?sidebar_width[\s\S]*?TEXT_UI/.test(app));
ok("窗控组 4×32+3×2+贴右 8", /let group_w = 4\.0 \* CAPTION_BUTTON_WIDTH \+ 3\.0 \* CAPTION_BUTTON_GAP;/.test(app));
ok("窗控关闭钮走主题 danger", /hover_fill\(p\.danger\)[\s\S]{0,240}?p\.on_danger/.test(app));
ok("无固定红色关闭钮", !/caption_close_red|0xd9480f/.test(app));
ok("页面纸面：mr/mb paper_gap + radius paper_radius + stroke + layer", /fn page_area[\s\S]*?\.mr\(theme::paper_gap\(\)\)[\s\S]*?\.mb\(theme::paper_gap\(\)\)[\s\S]*?\.radius\(theme::paper_radius\(\)\)[\s\S]*?\.border\(1\.0, p\.stroke\)[\s\S]*?\.fill\(p\.layer\)/.test(app));
ok("页面入场位移 12px / 180ms", /Transition::offset\(0\.0, 12\.0\)[\s\S]*?tween\(0\.18, rune::Easing::cubic\(0\.33, 1\.0, 0\.68, 1\.0\)\)/.test(app));
ok("页面工具行 44 高 + list_inset/12 内边距", /\.h\(PAGE_ACTION_HEIGHT\)[\s\S]*?\.pl\(theme::list_inset\(\)\)[\s\S]*?\.pr\(SPACE_LG\)/.test(app));
ok("侧栏无外层卡片（直接铺窗口底）", !/fn sidebar\([\s\S]*?widgets::card\(p\)[\s\S]*?sidebar-scroll/.test(app) && /fn sidebar\([\s\S]*?col\(\)\s*\.key\("sidebar"\)\s*\.w\(s\.sidebar_width\)\s*\.h_full\(\)/.test(app));
ok("侧栏页脚 32×32 图标钮（设置/关于/统计/回收站）", /widgets::foot_icon_button\([\s\S]*?"footer-settings"[\s\S]*?"footer-about"[\s\S]*?"footer-stats"[\s\S]*?"footer-trash"/.test(app));
ok("折叠轨 52 + 4 内边距，项目 36×36 accent_soft", /\.key\("sidebar-rail"\)[\s\S]*?\.w\(NAV_RAIL_WIDTH\)[\s\S]*?\.padding\(SPACE_XS\)/.test(app) && /size\(36\.0, 36\.0\)[\s\S]{0,300}?p\.accent_soft\(\)/.test(app));
const navStart = widgets.indexOf("fn nav_row_shell");
const navShell = navStart < 0 ? "" : widgets.slice(navStart, widgets.indexOf("\n}", navStart) + 2);
ok(
  "nav_row 32 高 neutral 纸面 + hairline（无 accent 胶囊）",
  navShell.includes("mix(p.layer, p.ink, 0.07)") &&
    navShell.includes("p.card()") &&
    /border\(\s*1\.0,\s*if active \{\s*p\.stroke/.test(navShell) &&
    navShell.includes(".h(NAV_ROW_HEIGHT)") &&
    navShell.includes(".mx(NAV_INSET)") &&
    navShell.includes(".radius(RADIUS)") &&
    !navShell.includes("if active { p.accent }"),
);
ok("nav_row 图标 16 + 标签 14 + 计数 11", /fn nav_row_shell[\s\S]*?TEXT_UI_MEDIUM[\s\S]*?TEXT_UI[\s\S]*?TEXT_TINY/.test(widgets) && !/el\(\)\.size\(26\.0, 26\.0\)/.test(widgets));
ok("nav_section 32 高 14 SEMIBOLD muted", /fn nav_section[\s\S]*?h\(NAV_SECTION_HEIGHT\)[\s\S]*?TEXT_UI_SEMIBOLD[\s\S]*?p\.muted/.test(widgets));
ok("rail_item 36×36 accent_soft + accent 图标", /fn icon_button[\s\S]*?size\(36\.0, 36\.0\)[\s\S]*?p\.accent_soft\(\)[\s\S]*?if active \{ p\.accent \} else \{ p\.muted \}/.test(widgets));
ok("toolbar_icon_button 32×32 透明底 hover 灰面", /fn toolbar_icon_button[\s\S]*?size\(CONTROL_HEIGHT, CONTROL_HEIGHT\)[\s\S]*?\.radius\(RADIUS\)[\s\S]*?\.fill\(NONE\)[\s\S]*?\.hover_fill\(p\.hover\)/.test(widgets));
const cardStart = widgets.indexOf("pub fn card(p: &Palette) -> El {");
const cardFn =
  cardStart < 0 ? "" : widgets.slice(cardStart, widgets.indexOf("\n}", cardStart) + 2);
ok(
  "card 8 圆角无投影 + hairline",
  cardFn.includes("RADIUS_CARD") && cardFn.includes("p.stroke") && cardFn.includes("p.card()") && !cardFn.includes(".shadow("),
);
ok(
  "action_button 32 高/px16/8 圆角/14 MEDIUM",
  /fn action_button_sized[\s\S]*?\.h\(height\)[\s\S]*?\.px\(SPACE_XL\)[\s\S]*?\.radius\(RADIUS\)[\s\S]*?TEXT_UI_MEDIUM/.test(widgets) &&
    /fn action_button[\s\S]*?action_button_kind/.test(widgets),
);
ok(
  "checkbox 18×18 / 4 圆角 / 2px 描边（20px 列表档走 checkbox_sized）",
  /fn checkbox_sized[\s\S]*?\.size\(size, size\)[\s\S]*?\.radius\(RADIUS_TAG\)[\s\S]*?\.border\(2\.0/.test(widgets) &&
    /fn checkbox[\s\S]*?checkbox_sized[\s\S]*?18\.0/.test(widgets),
);
ok("segmented 凹槽轨（8 圆角无边框）+ 28 选项/6 圆角/ink 字", /fn segmented[\s\S]*?let track_bg = if p\.dark \{\s*p\.background\s*\} else \{[\s\S]*?\.radius\(RADIUS\)\s*\.fill\(track_bg\)/.test(widgets) && /pub const SEGMENT_OPTION_HEIGHT: f32 = 28\.0;/.test(widgets) && /if active \{ p\.ink \} else \{ p\.muted \}/.test(widgets));
ok("计数胶囊 20 高/4 圆角/accent_soft+accent", /fn count_pill[\s\S]*?\.h\(CHIP_HEIGHT\)[\s\S]*?\.radius\(RADIUS_TAG\)[\s\S]*?\.fill\(p\.accent_soft\(\)\)[\s\S]*?p\.accent/.test(widgets));

// ── 6. 原语与 GPUI 视觉真值一致（关键色/透明度） ────────────────────────────
ok("accent_soft 14%/8%", /pub fn accent_soft\(&self\) -> Color \{\s*Color \{\s*a: if self\.dark \{ 0\.14 \} else \{ 0\.08 \}/.test(theme));
ok("sidebar_active 与 accent_soft 同值", /pub fn sidebar_active\(&self\) -> Color \{\s*self\.accent_soft\(\)/.test(theme));
ok("accent_on_control 深 18% / 浅 8%", /pub fn accent_on_control[\s\S]*?mix\(self\.control, self\.accent, 0\.18\)[\s\S]*?mix\(self\.card\(\), self\.accent, 0\.08\)/.test(theme));
ok("highlight 深 35% / 浅 77/255", /pub fn highlight[\s\S]*?0\.35[\s\S]*?77\.0 \/ 255\.0/.test(theme));
ok("四象限色 ①danger ②warn ③accent ④ok", /pub fn quadrant[\s\S]*?0 => self\.danger,[\s\S]*?1 => self\.warn,[\s\S]*?2 => self\.accent,[\s\S]*?_ => self\.ok/.test(theme));
ok("优先级六档取 GPUI 数组", /pub fn priority\(&self, level: i32\)[\s\S]*?self\.priority_colors\[index\]/.test(theme));

// ── 7. 与 GPUI 源码真值做数值对照（防双源漂移） ────────────────────────────
const gpuiTokens = readGpui("ui/tokens.rs");
const gpuiConst = (src, name) => {
  const m = src.match(new RegExp(`pub const ${name}: f32 = ([\\d.]+);`));
  return m ? Number(m[1]) : undefined;
};
const pairs = [
  ["ROW_HEIGHT", "ROW_HEIGHT"],
  ["TABLE_HEADER_HEIGHT", "TABLE_HEADER_HEIGHT"],
  ["GROUP_HEADER_HEIGHT", "GROUP_HEADER_HEIGHT"],
  ["LOGBOOK_DAY_HEIGHT", "LOGBOOK_DAY_HEIGHT"],
  ["SETTINGS_ROW_HEIGHT", "SETTINGS_ROW_HEIGHT"],
  ["CONTROL_HEIGHT", "CONTROL_HEIGHT"],
  ["CONTROL_SMALL", "CONTROL_SMALL"],
  ["CONTROL_MEDIUM", "CONTROL_MEDIUM"],
  ["FONT_SM", "FONT_SM"],
  ["FONT_MD", "FONT_MD"],
  ["FONT_XL", "FONT_XL"],
  ["FONT_TITLE", "FONT_TITLE"],
  ["RADIUS", "RADIUS"],
  ["RADIUS_MENU", "RADIUS_MENU"],
  ["RADIUS_CARD", "RADIUS_CARD"],
];
for (const [runeName, gpuiName] of pairs) {
  const want = gpuiConst(gpuiTokens, gpuiName);
  const got = gpuiConst(tokens, runeName);
  ok(`对照 GPUI ${gpuiName}=${want}`, got === want, `Rune ${runeName}=${got}`);
}

// ── 8. 动效原语与接线（GPUI R67/R68 对齐） ──────────────────────────────────
const stateSrc = stripTests(read("state.rs"));
const listView = stripTests(read("views/list.rs"));
const calendarView = stripTests(read("views/calendar.rs"));
ok(
  "弹簧原语：spring_progress ζ=0.72 ω=8 + 端点钳制",
  /pub fn spring_progress[\s\S]*?const ZETA: f32 = 0\.72;[\s\S]*?const OMEGA: f32 = 8\.0;/.test(theme),
);
ok(
  "方向原语 MotionDirection Forward/Backward + from_ranks",
  /pub enum MotionDirection[\s\S]*?Forward[\s\S]*?Backward[\s\S]*?pub fn from_ranks[\s\S]*?to >= from/.test(theme),
);
ok(
  "揭示/完成反馈纯函数：spring_slide_offset/pop_scale/flash_opacity/reveal_running",
  /pub fn spring_slide_offset/.test(theme) &&
    /pub fn pop_scale[\s\S]*?0\.16/.test(theme) &&
    /pub fn flash_opacity[\s\S]*?powi\(2\)/.test(theme) &&
    /pub fn reveal_running/.test(theme),
);
ok(
  "视图切换走 set_view_mode 方向感知入口（分段按钮 + 命令 + Ctrl+Tab）",
  /on_press\(move \|s: &mut State\| s\.set_view_mode\(mode\)\)/.test(app) &&
    /"view_cycle"[\s\S]*?set_view_mode\(ViewMode::ALL/.test(stateSrc) &&
    /Key::Tab && ev\.mods\.ctrl[\s\S]*?set_view_mode/.test(stateSrc),
);
ok(
  "视图揭示 280ms 弹簧横移接线（todo_page transform）",
  /pub const REVEAL_SECS: f32 = 0\.28;/.test(theme) &&
    /fn todo_page[\s\S]*?view_reveal_offset\(\)[\s\S]*?transform_matrix/.test(app),
);
ok(
  "日历翻页 180ms 方向揭示（calendar_nav + calendar-card transform）",
  /pub const CALENDAR_REVEAL_SECS: f32 = 0\.18;/.test(theme) &&
    /pub fn calendar_nav[\s\S]*?calendar_reveal_dir/.test(stateSrc) &&
    /fn render[\s\S]*?calendar_reveal_offset\(\)[\s\S]*?transform_matrix/.test(calendarView),
);
ok(
  "完成反馈 220ms 浅底淡出 + 勾选弹跳（减弱动效门控）",
  /pub const COMPLETION_FLASH_SECS: f32 = 0\.22;/.test(theme) &&
    /completion_flash\(id\)/.test(listView) &&
    /completion_pop_scale\(id\)/.test(listView) &&
    /fn completion_flash[\s\S]*?reduced_motion\.get\(\)/.test(stateSrc),
);
ok("poll 续帧覆盖揭示/完成动效", /if s\.reveal_animating\(\)/.test(stateSrc));

// ── 9. 功能覆盖：视图选项浮层键盘闭环（GPUI R69/R71 对齐） ─────────────────
ok(
  "视图选项浮层状态原语（打开/移动循环/激活 + 布局密度显示直通）",
  /pub const VIEW_OPTIONS_FOCUS_COUNT: usize = 10;/.test(stateSrc) &&
    /pub fn open_view_options[\s\S]*?view_options_open = true/.test(stateSrc) &&
    /pub fn move_view_options[\s\S]*?rem_euclid/.test(stateSrc) &&
    /pub fn activate_view_option[\s\S]*?5\.\.=7 => self\.set_density/.test(stateSrc),
);
ok(
  "视图选项键盘闭环（Esc/Enter/Up/Down/Home/End）",
  /if s\.view_options_open \{[\s\S]*?Key::Escape[\s\S]*?Key::Enter[\s\S]*?Key::Up[\s\S]*?Key::Down[\s\S]*?Key::Home[\s\S]*?Key::End/.test(
    stateSrc,
  ),
);
ok(
  "视图选项浮层渲染与入口（modal_root + page-more + Ctrl+Shift+V）",
  /if s\.view_options_open \{[\s\S]*?view_options_modal\(s, &p\)/.test(app) &&
    /fn view_options_modal[\s\S]*?modal_root\([\s\S]*?"view-options"/.test(app) &&
    /"view-options", "视图选项…"/.test(stateSrc) &&
    /Key::Command\('v'\) if ev\.mods\.shift[\s\S]*?open_view_options/.test(stateSrc),
);
ok(
  "视图选项浮层行样式（当前档 accent + 选中行 accent_soft 描边）",
  /fn view_option_row[\s\S]*?if active \{[\s\S]*?CHECK[\s\S]*?if focused \{[\s\S]*?fill\(p\.accent_soft\(\)\)[\s\S]*?border\(1\.0, p\.accent\)/.test(
    app,
  ),
);

ok(
  "W2 片二 今日条/Logbook 对齐 GPUI（Card Callout / 固定列 / 吸顶日头口径）",
  /pub\(crate\) fn today_strip[\s\S]*?\.mx\(SPACE_MD\)[\s\S]*?\.my\(6\.0\)[\s\S]*?\.fill\(p\.accent_soft\(\)\)/.test(app) &&
    /card = card\.child\(strip\)/.test(listView) &&
    /\.h\(40\.0\)[\s\S]*?\.px\(theme::list_inset\(\)\)[\s\S]*?\.gap\(6\.0\)/.test(listView) &&
    /fn column_header[\s\S]*?\.pl\(34\.0\)[\s\S]*?cell\("标签", 164\.0\)[\s\S]*?cell\("完成", 64\.0\)/.test(listView) &&
    /fn done_day_header[\s\S]*?p\.accent_soft\(\)[\s\S]*?theme::logbook_day_height\(\)/.test(listView) &&
    /fn logbook_task_row[\s\S]*?w\(34\.0\)[\s\S]*?ARCHIVE_RESTORE[\s\S]*?open_task_menu_keyed/.test(listView) &&
    /pub fn tag_bg[\s\S]*?self\.dark \{ 0\.10 \} else \{ 0\.12 \}/.test(theme),
);

ok(
  "W2 片四 外观字体族下拉（GPUI settings-font-family-select 口径）",
  /fn open_font_family_menu[\s\S]*?tx\.popup_menu\(\s*menu,\s*"font-family-select"/.test(stateSrc) &&
    /font-family-select/.test(read("views/settings.rs")) &&
    !read("views/settings.rs").includes("font-family-input"),
);

ok(
  "W5 片一 Rune 关于页 208 左导航 + max1000 内容列（GPUI about_view 口径）",
  /const TABS: \[&str; 4\] = \["应用信息", "更新日志", "开源许可", "开源组件"\];/.test(read("views/settings.rs")) &&
    /const TAB_ICONS: \[&rune::Icon; 4\]/.test(read("views/settings.rs")) &&
    /about-nav/.test(read("views/settings.rs")) &&
    read("views/settings.rs").includes("about-tab-{index}") &&
    /\.max_w\(1000\.0\)/.test(read("views/settings.rs")) &&
    !read("views/settings.rs").includes('"about-tabs"'),
);

ok(
  "W4 片一 Rune 搜索/命令面板入场动效（scrim 淡入 + 卡片透明度/8px 上移）",
  /"search-scrim"[\s\S]*?Transition::opacity\(\)[\s\S]*?transition_motion/.test(app) &&
    /"search-card"[\s\S]*?Transition::offset\(0\.0, 8\.0\)/.test(app) &&
    /"palette-scrim"[\s\S]*?Transition::opacity\(\)[\s\S]*?transition_motion/.test(app) &&
    /"palette-card"[\s\S]*?Transition::offset\(0\.0, 8\.0\)/.test(app),
);

ok(
  "W3 片一 Rune 看板/四象限对齐（列宽 248/透明列/卡片 8 圆角/象限格头）",
  /const COLUMN_WIDTH: f32 = 248\.0;/.test(read("views/board.rs")) &&
    /board-col-head-/.test(read("views/board.rs")) &&
    !read("views/board.rs").includes("widgets::count_pill(p, group.items.len())") &&
    /COLUMN_WIDTH/.test(read("views/board.rs")) &&
    /matrix-badge-/.test(read("views/matrix.rs")) &&
    read("views/matrix.rs").includes("RADIUS_CARD_INNER") &&
    !read("views/matrix.rs").includes("matrix-header"),
);

ok(
  "W5 片三 Rune 关于应用信息品牌头与信息行",
  read("views/settings.rs").includes("about-brand") &&
    read("views/settings.rs").includes("桌面优先 · 本地优先 · 端到端加密") &&
    read("views/settings.rs").includes("about-source-link") &&
    read("views/settings.rs").includes("about-licenses-link") &&
    read("views/settings.rs").includes('"界面框架"') &&
    read("views/settings.rs").includes('"数据策略"'),
);

ok(
  "W2 片五 Rune 详情头部与分区顺序对齐 GPUI",
  /detail-header[\s\S]*?\.pb\(SPACE_LG\)[\s\S]*?\.gap\(SPACE_LG\)/.test(read("views/detail.rs")) &&
    /detail-myday[\s\S]*?SUNRISE/.test(read("views/detail.rs")) &&
    /detail-close/.test(read("views/detail.rs")) &&
    /subtasks_section\(s, p, detail, kit, data\)\)[\s\S]*?labels_section[\s\S]*?attachments_section[\s\S]*?reminders_section[\s\S]*?relations_section/.test(read("views/detail.rs")),
);


ok(
  "W3 片二 Rune 统计页 vitals 卡/热力格/星期竖柱对齐 GPUI",
  read("views/stats.rs").includes("fn vital_card(") &&
    read("views/stats.rs").includes("128.0 * theme::font_scale()") &&
    read("views/stats.rs").includes("已完成 {} · 逾期 {}") &&
    read("views/stats.rs").includes('"stats-weekday-bar-') &&
    read("views/stats.rs").includes(".size(11.0, 11.0)") &&
    read("views/stats.rs").includes("完成趋势与分布"),
);

ok(
  "W5 片四 Rune 快捷键卡键帽左列 128 + 动作右列对齐 GPUI",
  read("views/settings.rs").includes(".w(128.0)") &&
    read("views/settings.rs").includes(".clip_x()") &&
    read("views/settings.rs").includes("row_frame(p, true)") &&
    read("views/settings.rs").includes('format!("setting-{label}")') &&
    read("views/settings.rs").includes("widgets::kbd(p, keys)") &&
    read("views/settings.rs").includes("settings_compact_rows()"),
);

const failed = checks.filter((c) => !c.ok);
console.log(
  `\n${failed.length === 0 ? "RUNE_STYLE_AUDIT_OK" : "RUNE_STYLE_AUDIT_FAIL"}（${checks.length - failed.length}/${checks.length}）`,
);
process.exit(failed.length === 0 ? 0 : 1);
