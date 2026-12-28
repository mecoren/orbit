#!/usr/bin/env node
/**
 * Rune 桌面壳 Apple-inspired 设计令牌审计（零依赖，CI 可跑）。
 *
 * 为什么需要它：主题色板/同心圆角/字阶/原语几何落在多个 Rust 文件里，视觉回归
 * 没有像素基线时，一次「顺手改色/改圆角」不会让任何测试变红。本脚本静态核对
 * `theme.rs` / `ui/tokens.rs` / `ui/widgets.rs` 的核心令牌与共享原语约束。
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
const stripTests = (text) => text.split("#[cfg(test)]")[0];

const checks = [];
const ok = (name, cond, detail = "") => {
  checks.push({ name, ok: cond, detail });
  console.log(`${cond ? "PASS" : "FAIL"}  ${name}${cond ? "" : ` — ${detail}`}`);
};

const theme = stripTests(read("theme.rs"));
const tokens = read("ui/tokens.rs");
const widgets = stripTests(read("ui/widgets.rs"));

// ── 1. Palette：Apple 色板 ────────────────────────────────────────────────
const palette = [
  ["air #F3F4F6", "0xf3f4f6"],
  ["ink #111114", "0x111114"],
  ["titanium #63636A", "0x63636a"],
  ["titanium2 #9C9CA3", "0x9c9ca3"],
  ["jade #1A9E6F", "0x1a9e6f"],
  ["ember #D9480F", "0xd9480f"],
];
for (const [name, hex] of palette) {
  ok(`Palette ${name}`, theme.toLowerCase().includes(hex), `theme.rs 缺 ${hex}`);
}

// ── 2. 同心圆角 / 字阶 / 控件几何 ─────────────────────────────────────────
const radii = [
  ["RADIUS_INNER 6", /pub const RADIUS_INNER: f32 = 6\.;/],
  ["RADIUS 12", /pub const RADIUS: f32 = 12\.;/],
  ["RADIUS_MENU 14", /pub const RADIUS_MENU: f32 = 14\.;/],
  ["RADIUS_CARD_INNER 18", /pub const RADIUS_CARD_INNER: f32 = 18\.;/],
  ["RADIUS_PANEL 20", /pub const RADIUS_PANEL: f32 = 20\.;/],
  ["RADIUS_CARD 26", /pub const RADIUS_CARD: f32 = 26\.;/],
  ["RADIUS_PILL 999", /pub const RADIUS_PILL: f32 = 999\.;/],
];
for (const [name, re] of radii) ok(`圆角 ${name}`, re.test(tokens));

ok("紧凑胶囊 CHIP_HEIGHT 20", /pub const CHIP_HEIGHT: f32 = 20\.;/.test(tokens));

const typeScale = [
  ["FONT_CAPTION 12", /pub const FONT_CAPTION: f32 = 12\.;/],
  ["FONT_SM 15", /pub const FONT_SM: f32 = 15\.;/],
  ["FONT_TITLE 32", /pub const FONT_TITLE: f32 = 32\.;/],
  ["FONT_METRIC 56", /pub const FONT_METRIC: f32 = 56\.;/],
];
for (const [name, re] of typeScale) ok(`字阶 ${name}`, re.test(tokens));

// 跨壳几何门禁同值的壳层常量（防止单壳改高）。
const geometry = [
  ["标题栏 48", /pub const TITLE_BAR_HEIGHT: f32 = 48\.;/],
  ["动作行 32", /pub const PAGE_ACTION_HEIGHT: f32 = 32\.;/],
  ["状态栏 31", /pub const STATUS_BAR_HEIGHT: f32 = 31\.;/],
  ["侧栏 184", /pub const NAV_WIDTH: f32 = 184\.;/],
  ["详情 348", /pub const DETAILS_WIDTH: f32 = 348\.;/],
  ["行高 30", /pub const ROW_HEIGHT: f32 = 30\.;/],
  ["表头 34", /pub const TABLE_HEADER_HEIGHT: f32 = 34\.;/],
  ["设置行 68", /pub const SETTINGS_ROW_HEIGHT: f32 = 68\.;/],
];
for (const [name, re] of geometry) ok(`几何 ${name}`, re.test(tokens));

// ── 3. 旧蓝/饱和强调色禁用（核心主题与共享原语；不含测试夹具） ────────────
const forbidden = /#?(0067c0|4cc2ff|0071e3|007aff|3b82f6|4e8cff)/gi;
const violations = [];
for (const [file, text] of [
  ["theme.rs", theme],
  ["ui/tokens.rs", tokens],
  ["ui/widgets.rs", widgets],
]) {
  for (const line of text.split(/\r?\n/)) {
    if (/parse_hex_u32|with_accent/.test(line)) continue;
    const stripped = line.replace(/\/\/.*$/, "").replace(/\/\*.*?\*\//g, "");
    if (forbidden.test(stripped)) violations.push(`${file}: ${line.trim().slice(0, 110)}`);
    forbidden.lastIndex = 0;
  }
}
ok("禁用旧蓝/饱和强调色（主题与共享原语）", violations.length === 0, violations.slice(0, 5).join(" | "));

// ── 4. 共享原语：卡片 26 + 轻阴影、分段对比色、开关非等比按压 ────────────
ok(
  "card() 26pt 圆角 + 纯黑轻阴影",
  /RADIUS_CARD/.test(widgets) && /\.shadow\(\s*0\.0,\s*8\.0,/.test(widgets),
);
ok(
  "分段选中文字用 on_accent",
  /fn segment_label_color\([^)]*\)[^{]*\{[^}]*p\.on_accent/s.test(widgets),
);
ok(
  "开关按压 17×14 非等比（press_group + group_press_scale_xy）",
  /\.press_group\(\)/.test(widgets) && /\.group_press_scale_xy\(17\.0 \/ 14\.0, 1\.0\)/.test(widgets),
);
ok(
  "开关 hover 14×14（group_scale 14/12）",
  /\.group_scale\(14\.0 \/ 12\.0\)/.test(widgets),
);
ok(
  "panel() 20pt 同心圆角 + card_soft + hairline",
  /pub fn panel\(p: &Palette\) -> El \{[\s\S]*?RADIUS_PANEL[\s\S]*?card_soft\(\)/.test(widgets) &&
    /pub fn panel\(p: &Palette\) -> El \{[\s\S]*?\.border\(1\.0, p\.stroke\)/.test(widgets),
);

// ── 5. R52 跨壳偏好镜像 / 布局状态持久化 / 交互细节回归守卫 ──────────────
const settings = stripTests(read("settings.rs"));
const state = read("state.rs");
const listView = read("views/list.rs");
const tableView = read("views/table.rs");
const requiredPrefKeys = [
  "theme_mode",
  "color_palette",
  "custom_palette_accent",
  "font_family",
  "font_size_level",
  "font_weight_level",
  "todo_view_mode",
  "todo_sort_key",
  "todo_sort_dir",
  "todo_hide_done",
  "todo_calendar_date_field",
  "todo_capacity_budget_minutes",
  "todo_constant_interval_default",
  "todo_sidebar_ungrouped_after",
  "todo_planned_collapsed",
  "todo_section_collapsed",
  "desc_preview_enabled",
  "desc_preview_delay",
  "color_theme_custom_themes",
  "color_theme_current_custom_id",
];
const sharedBlock =
  settings.match(/pub const SHARED_KEYS: \[&str; 20\] = \[([\s\S]*?)\];/)?.[1] ?? "";
const sharedKeys = [...sharedBlock.matchAll(/"([^"]+)"/g)].map((item) => item[1]);
ok(
  "共享偏好键 SHARED_KEYS 20 键与 Tauri/GPUI 同集",
  sharedKeys.length === 20 && requiredPrefKeys.every((key) => sharedKeys.includes(key)),
  `缺 ${requiredPrefKeys.filter((key) => !sharedKeys.includes(key)).join(", ")}`,
);
ok(
  "共享偏好镜像读写接入 core ui_preferences_api",
  /ui_preferences_api::read/.test(settings) && /ui_preferences_api::merge/.test(settings),
);
ok(
  "表格方向/分组折叠/项目折叠持久化字段齐全",
  /pub table_sort_desc: Option<bool>/.test(settings) &&
    /pub collapsed_groups: Option<Vec<String>>/.test(settings) &&
    /pub collapsed_projects: Option<Vec<i64>>/.test(settings),
);
ok(
  "偏好保存出口走 save_synced 镜像导出",
  /crate::settings::save_synced\(&s\.data_dir, &prefs\)/.test(state),
);
ok(
  "列表分组头支持折叠态双箭头",
  /if collapsed \{[\s\S]{0,80}&icons::CHEVRON_RIGHT[\s\S]{0,80}&icons::CHEVRON_DOWN/.test(
    listView,
  ),
);
ok(
  "表格空态走 EmptyState 原语",
  /key\("table-empty"\)/.test(tableView) && /empty_state\(/.test(tableView),
);

// ── 6. 无像素基线时的树/动效/无障碍静态回归守卫（R-P1-2） ──────────────────
const libSource = read("lib.rs");
const appView = read("app.rs");
const mainSource = read("main.rs");
const dialogs = read("views/dialogs.rs");
ok(
  "900×600 + 字号档 0/2/4 全表面零 Escape 用例在位",
  /max_font_scale_surfaces_have_no_escape/.test(libSource) &&
    /for scale in \[0u8, 2, 4\]/.test(libSource),
);
ok(
  "系统 reduced-motion / 高对比 / 文本缩放接入并有测试",
  /system_reduced_motion_and_contrast_are_honored/.test(libSource) &&
    /is_reduced_motion\(\)/.test(appView) &&
    /set_system_text_scale\(/.test(appView),
);
ok(
  "模态焦点陷阱 + 焦点环 + 减少动效落定守卫",
  /modal_trap\(\)/.test(appView) &&
    /modal_trap\(\)/.test(dialogs) &&
    /focus_ring\(/.test(appView) &&
    /reduced_motion/.test(read("ui/fold.rs")),
);
ok(
  "环境/失焦帧率上限 60/30 + 900 宽表格横向滚动守卫",
  /\.ambient_fps\(60\.0\)/.test(mainSource) &&
    /\.unfocused_fps\(30\.0\)/.test(mainSource) &&
    /table-x-scroll/.test(tableView),
);

// ── 7. R53 端到端交付守卫（云端孤儿逐项/字体族/DEV 测试数据/布局矩阵/搜索缓存） ──
const settingsView = stripTests(read("views/settings.rs"));
const uiSettings = read("ui/settings.rs");
const paritySource = fs.readFileSync(
  path.join(ROOT, "perf-metrics", "rune-parity.mjs"),
  "utf8",
);
ok(
  "云端孤儿附件逐项勾选：勾选态/全选/选中与全部删除/epoch CAS/重扫",
  /pub cloud_orphans_checked: HashSet<String>/.test(state) &&
    /pub fn toggle_all_cloud_orphans/.test(state) &&
    /pub fn ask_delete_selected_cloud_orphans/.test(state) &&
    /pub fn ask_delete_all_cloud_orphans/.test(state) &&
    /cloud_delete_hashes\(/.test(state) &&
    /cloud-orphan-check-/.test(settingsView) &&
    /cloud_orphans_checked\.clear\(\)/.test(state) &&
    /diagnostics_cloud_orphans_select_delete_and_rescan/.test(libSource),
);
ok(
  "字体族跨壳对齐：Prefs/共享镜像/外观行/有界 intern/往返用例",
  /pub font_family: Option<String>/.test(settings) &&
    /values\.insert\("font_family"/.test(settings) &&
    /prefs\.font_family = Some\(family\.trim\(\)\.to_string\(\)\)/.test(settings) &&
    /font-family-input/.test(settingsView) &&
    /text_field_row\(s, p, "字体族"/.test(settingsView) &&
    /\(0, "字体族"\)/.test(uiSettings) &&
    /Family::intern/.test(theme) &&
    /FONT_FAMILY_PTR/.test(theme) &&
    /appearance_font_family_applies_clears_and_mirrors_shared/.test(libSource),
);
ok(
  "字体族热路径无锁：style 原子读 Acquire/Release，sans 槽只接管默认字族",
  /FONT_FAMILY_PTR: std::sync::atomic::AtomicUsize/.test(theme) &&
    /Ordering::Acquire/.test(theme) &&
    /Ordering::Release/.test(theme) &&
    /styled\.family == rune::Family::Sans/.test(theme) &&
    /font_family_applies_to_sans_slot_and_clears/.test(read("theme.rs")),
);
ok(
  "DEV 测试数据区：仅 debug 入口/两步确认/释放可用性/收回白名单",
  /if cfg!\(debug_assertions\)/.test(settingsView) &&
    /dev-seed-confirm/.test(settingsView) &&
    /pub fn confirm_dev_seed_step/.test(state) &&
    /dev_seed_api::seed_demo_data/.test(read("service.rs")) &&
    !/dev_seed_api::seed_demo_data/.test(paritySource) &&
    !/dev_seed_api::clear_demo_data/.test(paritySource) &&
    /diagnostics_dev_seed_two_step_confirm_and_scale/.test(libSource),
);
ok(
  "900×600 × 字号档 0/2/4 布局矩阵覆盖新行（云端孤儿/字体族/测试数据）",
  /for scale in \[0u8, 2, 4\]/.test(libSource) &&
    /cloud-orphan/.test(libSource) &&
    /font_family_input = rune::TextEdit::new/.test(libSource) &&
    /dev_seed_confirm = Some\(\(false, 2\)\)/.test(libSource) &&
    /preferences_persist_table_sort_and_collapsed_state/.test(libSource),
);
ok(
  "设置搜索缓存：查询+动态目录代次复用 Rc，清空/切分区释放",
  /pub settings_search_cache/.test(state) &&
    /pub settings_dynamic_gen: u64/.test(state) &&
    /std::rc::Rc<Vec<crate::ui::settings::SettingHit>>/.test(state) &&
    /pub\(crate\) fn cached_settings_hits/.test(settingsView) &&
    /cached_settings_hits\(s\)/.test(settingsView) &&
    /settings_search_cache\.borrow_mut\(\)\.take\(\)/.test(state) &&
    /settings_search_cache_reuses_and_invalidates/.test(libSource),
);

// ── 8. R54 端到端交付守卫（项目候选/快捷键/正确性/功能长尾/UI/性能） ──────
ok(
  "项目候选全量：创建/右键/详情无截断，项目删除二次确认与子项目父级正确",
  !/snapshot\.projects\.iter\(\)\.take\(/.test(state) &&
    /for project in &snapshot\.projects/.test(state) &&
    /pub fn project_menu_pick/.test(state) &&
    /open_project_editor\(None, tx\);[\s\S]{0,120}project_parent_uuid = Some\(project\.uuid\)/.test(state) &&
    /open_project_editor\(Some\(id\), tx\);[\s\S]{0,80}delete_project_editor\(\)/.test(state) &&
    /project_candidates_are_not_truncated_in_create_and_task_menus/.test(libSource) &&
    /detail_project_picker_lists_all_projects/.test(libSource) &&
    /project_menu_delete_requires_confirm_and_child_uses_clicked_project/.test(libSource),
);
ok(
  "快捷键手册与设置分区共用 SHORTCUT_GROUPS 单一数据源",
  /pub const SHORTCUT_GROUPS/.test(state) &&
    /SHORTCUT_GROUPS\.iter\(\)/.test(appView) &&
    /SHORTCUT_GROUPS\.iter\(\)/.test(settingsView) &&
    /"Ctrl\+Enter"/.test(state) &&
    /"Shift\+点击勾选框"/.test(state) &&
    /shortcut_groups_drive_settings_card_and_help_modal/.test(libSource),
);
ok(
  "色值解析统一 sRGB + 乐观更新推进快照代际刷新派生缓存",
  /pub\(crate\) fn parse_hex\(hex: &str, fallback: Color\) -> Color \{\s*crate::theme::parse_hex_u32\(hex\)\s*\.map\(crate::theme::rgb\)/.test(dialogs) &&
    /self\.snapshot_gen = self\.snapshot_gen\.wrapping_add\(1\);/.test(state) &&
    /dialogs_parse_hex_uses_srgb_and_falls_back_safely/.test(libSource) &&
    /task_mut_bumps_generation_and_refreshes_today_load_cache/.test(state),
);
ok(
  "功能长尾对齐：提醒首轮跳过+历史/CSV 预览门控/统计优先级/搜索错误/日历口径/命令面板",
    /STALE_REMINDER_SKIP_MS/.test(read("service.rs")) &&
    /log_notification\([\s\S]{0,160}"reminder_due"/.test(read("service.rs")) &&
    /preview\.stats\.success > 0/.test(dialogs) &&
    /pub result: Option<orbit_core::api::csv_import_api::CsvImportStats>/.test(state) &&
    /data\.by_priority[\s\S]{0,200}done_count/.test(read("views/stats.rs")) &&
    /pub search_error: Option<String>/.test(state) &&
    /let date_field = \(s\.calendar_mode != CalendarMode::Timeline\)\.then/.test(read("views/calendar.rs")) &&
    /"切换到列表"/.test(state) &&
    /reminder_poll_skips_stale_first_round_and_logs_history/.test(read("service.rs")) &&
    /stats_priority_distribution_includes_zero_and_done_counts/.test(libSource),
);
ok(
  "大字号响应式 + 折叠/减少动效生命周期收口",
  /pub\(crate\) fn month_cell_height/.test(read("views/calendar.rs")) &&
    /CELL \* scale/.test(read("views/date_picker.rs")) &&
    /\.min_h\(28\.0\)/.test(appView) &&
    /settings_compact_rows\(\)/.test(settingsView) &&
    /if self\.page != Page::Settings/.test(state) &&
    /!s\.reduced_motion\.get\(\)/.test(widgets) &&
    /date_picker_large_font_keeps_controls_inside_card/.test(libSource) &&
    /leaving_settings_clears_fold_animation_and_reduced_motion_stops_highlights/.test(libSource),
);
ok(
  "性能收口：分组折叠快路径/时间轴按日桶/年视图总数/同步状态缓存/搜索 Rc",
  /pub flat_rows: Vec<ListRow>/.test(state) &&
    /pub fn apply_collapsed_ref/.test(read("logic.rs")) &&
    /fn sync_row_view/.test(state) &&
    /pub fn timeline_day_blocks/.test(state) &&
    /by_day\.values_mut\(\)/.test(state) &&
    /YearEntriesCache = \(u64, u8, i32, std::rc::Rc<Vec<YearEntry>>, usize\)/.test(read("views/calendar.rs")) &&
    /pub sync_crypto_cached: std::cell::Cell<Option<\(bool, bool, u8\)>>/.test(state) &&
    /pub fn refresh_sync_crypto_cache/.test(state) &&
    /sync_crypto_render_uses_cached_status_not_live_disk_reads/.test(libSource) &&
    /group_collapse_fast_path_keeps_keyboard_rows_in_sync/.test(libSource) &&
    /timeline_cache_buckets_blocks_by_local_day/.test(libSource),
);

// ── 9. R55 端到端守卫（高 DPI/主题矩阵、真实弹层零逃逸、跨壳能力接入） ────
const detailView = read("views/detail.rs");
const matrixView = read("views/matrix.rs");
const calendarView = read("views/calendar.rs");
ok(
  "高 DPI 150%/175% × 6 主题预设 × 字号档 × 20 弹层零 Escape 矩阵用例在位",
  /dpi_theme_overlay_matrix_have_no_escape/.test(libSource) &&
    /1\.75/.test(libSource) &&
    /"emerald-night"/.test(libSource) &&
    /Overlay\/BatchLabels/.test(libSource) &&
    /Detail\/RepeatEditor/.test(libSource) &&
    /Settings\/CloudOrphans/.test(libSource) &&
    /state\.apply_theme_preset\(preset\)/.test(libSource),
);
ok(
  "详情属性输入（截止/开始/时长/子任务编辑）走可收缩 flex 槽，关系/提醒行可截断",
  (detailView.match(/el\(\)\.grow\(1\.0\)\.min_w\(0\.0\)\.center_y\(\)\.child\(/g) ?? []).length >= 4 &&
    /relation-row-/.test(detailView) &&
    /\.min_w\(0\.0\)\s*\.shrink\(\)/.test(detailView) &&
    /detail-reminder-presets/.test(detailView) &&
    /preset_btn/.test(detailView),
);
ok(
  "四象限信息行按可用宽度预算（measure + take），窄格/大字只保关键元信息",
  /info_budget/.test(matrixView) &&
    /rune::text::measure\(value, &\[\], micro, None\)/.test(matrixView) &&
    /let mut take = \|want: f32\|/.test(matrixView) &&
    /matrix-reminder-/.test(matrixView),
);
ok(
  "日历窄格日期徽标让位任务计数 + 年视图迷你日号随大字号收缩",
  /let show_day_count = calendar_content_width\(s\) >= 480\.0;/.test(calendarView) &&
    /mini_day_style/.test(calendarView) &&
    /tasks\.is_empty\(\) \|\| !show_day_count/.test(calendarView),
);
ok(
  "批量条按钮可收缩截断（10 钮在 900 宽/特大字号下不横向溢出）",
  /\.h\(24\.0\)\s*\.px\(SPACE_MD\)\s*\.min_w\(0\.0\)\s*\.shrink\(\)/.test(listView) &&
    /fn batch_button\(/.test(listView),
);
ok(
  "跨壳能力接入：force_sync/trash_meta/save_backup_prefs/count_conflicts/import_limits/changelog_versions",
  /cloud_sync_api::force_sync/.test(read("service.rs")) &&
    /trash_api::trash_meta/.test(read("service.rs")) &&
    /full_sync_backup_api::save_backup_prefs/.test(read("service.rs")) &&
    /sync_conflict_api::count_conflicts/.test(read("service.rs")) &&
    /csv_import_api::import_limits/.test(dialogs) &&
    /changelog_api::changelog_versions/.test(settingsView) &&
    /Msg::BackupPrefsSaved/.test(read("state.rs")) &&
    !/cloud_sync_api::force_sync/.test(paritySource) &&
    !/trash_api::trash_meta/.test(paritySource) &&
    !/csv_import_api::import_limits/.test(paritySource),
);

ok(
  "Logbook 完成日头非交互版式（勾 + 今日胶囊 + N 条 + 分隔线）且 done-* 忽略折叠",
  /fn done_day_header\(/.test(listView) &&
    /HeaderKind::DoneDay/.test(listView) &&
    /title == "今天"/.test(listView) &&
    /format!\("\{count\} 条"\)/.test(listView) &&
    /key\.starts_with\("done-"\)/.test(stripTests(read("state.rs"))) &&
    /header\.kind != HeaderKind::DoneDay/.test(stripTests(read("logic.rs"))),
);

ok(
  "悬浮快速添加与标题并入页工具行（单一入口/四触发/剪裁/批量让位）",
  /pub fn quick_add_floating\(/.test(listView) &&
    /pub fn selection_heading\(/.test(listView) &&
    /pub fn quick_add_floating_expanded\(/.test(state) &&
    /pub fn quick_add_expanded\(/.test(state) &&
    /\.clip_x\(\)/.test(listView) &&
    /selection_heading/.test(appView) &&
    !/view-quick-add/.test(appView) &&
    /floating_quick_add_and_toolbar_heading_render_across_views/.test(libSource),
);
ok(
  "搜索 2.0：分类过滤/最近搜索/关键词高亮/列表查看全部/行内动作",
  /pub enum SearchFilter/.test(state) &&
    /pub fn remember_search\(/.test(state) &&
    /pub fn apply_search_history\(/.test(state) &&
    /pub fn show_all_search_in_list\(/.test(state) &&
    /search-filter-row/.test(appView) &&
    /search-history/.test(appView) &&
    /search-show-all/.test(appView) &&
    /search-done-/.test(appView) &&
    /pub fn highlight_ranges\(/.test(read("logic.rs")) &&
    /pub fn highlighted_text\(/.test(widgets) &&
    /search_2_0_render_filters_history_and_inline_actions/.test(libSource),
);
ok(
  "命令面板 2.0：模糊匹配/命中高亮/最近命令持久化/命令表与设置直达",
  /pub struct CommandSpec/.test(state) &&
    /pub const COMMANDS: \[CommandSpec;/.test(state) &&
    /pub fn fuzzy_match\(/.test(read("logic.rs")) &&
    /pub fn sanitize_recent_commands\(/.test(state) &&
    /pub fn record_command\(/.test(state) &&
    /recent_commands/.test(settings) &&
    /settings_appearance/.test(state) &&
    /palette-row-/.test(appView) &&
    /command_palette_2_recent_fuzzy_and_dispatch/.test(libSource),
);
ok(
  "复制任务闭环：详情动作 + 批量单次批处理",
  /detail-duplicate/.test(detailView) &&
    /pub fn batch_duplicate\(/.test(state) &&
    /fn spawn_tasks_duplicate\(/.test(state) &&
    /batch-duplicate/.test(listView) &&
    /detail-duplicate/.test(libSource),
);
ok(
  "界面密度三档/减少动效三态/Logbook 2.0/连续完成提示",
  /pub enum Density/.test(theme) &&
    /pub fn list_row_height\(/.test(theme) &&
    /pub fn set_density\(/.test(state) &&
    /pub reduce_motion_pref/.test(state) &&
    /density-segment/.test(settingsView) &&
    /motion-segment/.test(settingsView) &&
    /logbook-filter-bar/.test(listView) &&
    /restore-/.test(listView) &&
    /pub fn logbook_range_cutoff\(/.test(state) &&
    /pub fn streak_today_hint\(/.test(read("logic.rs")) &&
    /density_reduced_motion_and_streak_hint/.test(libSource) &&
    /logbook_2_filters_summary_and_done_row_actions/.test(libSource),
);
ok(
  "搜索加载骨架/列表关键词高亮/窄窗详情覆盖",
  /pub fn skeleton_bar\(/.test(widgets) &&
    /search_loading/.test(appView) &&
    /widgets::highlighted_text\(/.test(listView) &&
    /pub fn detail_overlay_active\(/.test(state) &&
    /detail-overlay-host/.test(appView) &&
    /search_loading_skeleton_and_narrow_detail_overlay_render/.test(libSource),
);

ok(
  "性能：标签反查索引候选裁剪 + 快加解析单条缓存",
  /pub fn build_label_task_index\(/.test(read("logic.rs")) &&
    /pub label_task_index_cache/.test(state) &&
    /fn label_task_index_map\(/.test(state) &&
    /qa_chips_cache/.test(state) &&
    /pub fn qa_chips\(&self\) -> std::rc::Rc/.test(state) &&
    /label_task_index_prunes_and_reuses_per_snapshot/.test(libSource) &&
    /qa_chips_cache_reuses_and_invalidates/.test(libSource),
);

const failed = checks.filter((c) => !c.ok);
console.log(
  `\n${failed.length === 0 ? "RUNE_STYLE_AUDIT_OK" : "RUNE_STYLE_AUDIT_FAIL"}（${checks.length - failed.length}/${checks.length}）`,
);
process.exit(failed.length === 0 ? 0 : 1);
