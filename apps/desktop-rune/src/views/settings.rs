//! 设置页（14 分区，GPUI `SettingsSection::ALL` 同序）：外观 / 数据 / 待办 / 日历 /
//! 安全 / 同步 / 备份 / 快捷键 / 模板 / 冲突记录 / 通知 / 诊断 / 测试数据。
//! 「关于」已迁到独立关于页（`about_page`），设置页不再包含关于分区。
//!
//! 外壳几何照 GPUI `views/settings.rs`：左导航 208、内容最大宽 1000、px 24、
//! 搜索框在内容区顶部与内容列同宽、分区名作 H1 24/600 页标题。所有开关/表单都落真实数据源（`orbit-core` 或
//! `rune_settings.json`），不摆空壳。

use rune::{Color, El, col, el, icon, row, text};
use rune_kit::TextInput;

use crate::logic;
use crate::state::{self, State, ThemeMode};
use crate::theme::{self, Palette};
use crate::ui::fold::{fold_block, stagger_s};
use crate::ui::icons;
use crate::ui::settings::{card_footer, group_box, label_cell_ex, row_frame, section_card};
use crate::ui::tokens::*;
use crate::ui::widgets::{self, NONE, ScrollWithBar};

/// 设置页左导航宽（GPUI `views/settings.rs::NAV_WIDTH`：Arke 208）。
const SETTINGS_NAV_WIDTH: f32 = 208.0;
/// 设置页内容列最大宽（GPUI `CONTENT_MAX_WIDTH`：Arke page_max_w 1000）。
const SETTINGS_CONTENT_MAX_WIDTH: f32 = 1000.0;

pub fn render(s: &State, p: &Palette, dark: bool) -> El {
    let section = s.settings_section.min(13);
    let searching = !s.settings_query.text.trim().is_empty();
    let label = crate::ui::settings::SETTINGS_SECTIONS[section as usize];
    // 搜索框（GPUI 口径）：移到内容区顶部、与内容列同宽；输入即跨分区过滤。
    let mut search_input = TextInput::new(&s.settings_query)
        .placeholder("搜索设置")
        .leading_icon(&icons::SEARCH)
        .width(None)
        .height(32.0);
    if searching {
        search_input = search_input.clear_button();
    }
    let search_input = search_input
        .on_edit(|s: &mut State| &mut s.settings_query)
        .build(s.kit(dark))
        .key("settings-search-input");
    let search_row = row()
        .key("settings-search-row")
        .w_full()
        .px(SPACE_XXXL)
        .pt(SPACE_XL)
        .justify_center()
        .child(
            el().w_full()
                .max_w(SETTINGS_CONTENT_MAX_WIDTH)
                .child(search_input),
        );
    row()
        .key("settings-page")
        .w_full()
        .h_full()
        .child(nav(s, p, section, dark))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .min_h(0.0)
                .h_full()
                .child(search_row)
                .child(
                    col()
                        .key("settings-scroll")
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .items_center()
                        .scroll(rune::ScrollSpec::default())
                        .child(
                            col()
                                .key("settings-column")
                                .w_full()
                                .max_w(SETTINGS_CONTENT_MAX_WIDTH)
                                .px(SPACE_XXXL)
                                .pt(SPACE_XXXL)
                                .pb(SPACE_XXXL)
                                .gap(SPACE_MD)
                                .child(if let Some((ok, message)) = &s.settings_message {
                                    message_banner(p, *ok, message)
                                } else {
                                    el()
                                })
                                .child(if searching {
                                    el()
                                } else {
                                    text(label)
                                        .font(theme::style(theme::TEXT_PAGE_TITLE))
                                        .color(p.ink)
                                        .pb(SPACE_MD)
                                })
                                .child(if searching {
                                    search_results(s, p)
                                } else {
                                    match section {
                                        1 => data_card(s, p, dark),
                                        2 => todo_card(s, p),
                                        3 => calendar_card(s, p),
                                        4 => security_card(s, p, dark),
                                        5 => sync_card(s, p, dark),
                                        6 => backup_card(s, p, dark),
                                        7 => shortcut_card(s, p),
                                        8 => template_card(s, p, dark),
                                        9 => conflicts_card(s, p),
                                        10 => notification_card(s, p, dark),
                                        11 => diagnostics_card(s, p),
                                        12 => test_data_card(s, p),
                                        _ => appearance_card(s, p),
                                    }
                                }),
                        )
                        .scroll_with_bar(p),
                ),
        )
}

/// 设置页左侧导航（GPUI `views/settings.rs` 同口径）：宽 208、行 32 高 px12 圆角 8、
/// 14 号字；选中为墨色 10% 叠纸面底 + ink 文字（无强调色侧条/描边）。
fn nav(s: &State, p: &Palette, active: u8, _dark: bool) -> El {
    let item = |key: &'static str, name: &'static str, ic: &'static rune::Icon, idx: u8| {
        let on = active == idx;
        let active_bg = p.nav_selection();
        let glyph = icon(ic, ICON_MD).color(if on { p.ink } else { p.faint });
        let glyph = match s.icon_pose(key) {
            Some(pose) => glyph.transform_matrix(pose.matrix()),
            None => glyph,
        };
        row()
            .key(key)
            .role("button")
            .label(name)
            .help(name)
            .focusable(true)
            .w_full()
            .h(NAV_ROW_HEIGHT)
            .px(SPACE_LG)
            .gap(SPACE_MD)
            .center_y()
            .radius(RADIUS)
            .fill(if on { active_bg } else { NONE })
            .border(1.0, NONE)
            .hover_fill(if on { active_bg } else { p.hover })
            .press_fill(p.press)
            .hover_group()
            .on_hover_change(move |s: &mut State, hovered: bool, tx: &mut rune::Tx| {
                if hovered && !on && !s.reduced_motion.get() {
                    s.start_icon_play(key, crate::icon_motion::Motion::of(key));
                    tx.request_poll();
                }
            })
            .on_press(move |s: &mut State| s.open_settings(idx))
            .child(glyph)
            .child(
                text(name)
                    .font(if on {
                        theme::style(theme::TEXT_UI_MEDIUM)
                    } else {
                        theme::style(theme::TEXT_UI)
                    })
                    .color(if on { p.ink } else { p.muted })
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
            )
    };
    let pending = s
        .settings_data
        .as_ref()
        .map(|data| {
            let listed = data
                .conflicts
                .iter()
                .filter(|conflict| conflict.resolution == "unresolved")
                .count();
            // core count_conflicts 为权威总数（列表可能分页截断），
            // 与本地列表计数取大，兼容未走 load_settings 的单测夹具。
            listed.max(data.conflict_unresolved_count.max(0) as usize)
        })
        .unwrap_or(0);
    let conflicts = item("set-conflicts", "冲突记录", &icons::TRIANGLE_ALERT, 9);
    let conflicts = if pending > 0 {
        conflicts.child(widgets::count_pill(p, pending))
    } else {
        conflicts
    };
    col()
        .key("settings-nav")
        .w(SETTINGS_NAV_WIDTH)
        .h_full()
        .padding(SPACE_MD)
        .gap(SPACE_XXS)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.stroke)
        .child(
            col()
                .key("settings-nav-list")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(SPACE_XXS)
                .scroll(rune::ScrollSpec::default())
                .child(item("set-appearance", "外观", &icons::SUN, 0))
                .child(item("set-data", "数据", &icons::DATABASE, 1))
                .child(item("set-todo", "待办", &icons::LIST_TODO, 2))
                .child(item("set-calendar", "日历", &icons::CALENDAR, 3))
                .child(item("set-security", "安全", &icons::SHIELD, 4))
                .child(item("set-sync", "同步", &icons::CLOUD, 5))
                .child(item("set-backup", "备份", &icons::HARD_DRIVE, 6))
                .child(item("set-keys", "快捷键", &icons::KEYBOARD, 7))
                .child(item("set-template", "模板", &icons::COPY, 8))
                .child(conflicts)
                .child(item("set-notify", "通知", &icons::BELL, 10))
                .child(item("set-diagnostics", "诊断", &icons::BAR_CHART_3, 11))
                .child(item("set-test-data", "测试数据", &icons::FLASK, 12))
                .scroll_with_bar(p),
        )
}

/// 设置搜索动态目录：运行时数据里的行（数据表 / 日志文件 / 备份 / 模板 / OSS 组件 /
/// 更新日志版本）逐条加入索引；条目标题与界面行标签一致，结果页点击即可定位高亮。
fn dynamic_settings(s: &State) -> Vec<crate::ui::settings::DynamicSetting> {
    use crate::ui::settings::DynamicSetting;
    let mut out = Vec::new();
    let data = s.settings_data.as_ref();
    if let Some(diagnostics) = data.and_then(|d| d.diagnostics.as_ref()) {
        let mut tables = diagnostics.table_rows.clone();
        tables.sort_by_key(|row| std::cmp::Reverse(row.rows));
        for table in tables.iter().take(8) {
            out.push(DynamicSetting {
                section: 11,
                title: table.table.clone(),
                description: format!("数据表 · {} 行", table.rows),
                icon: &icons::DATABASE,
            });
        }
    }
    if let Some(logs) = &s.log_overview {
        for file in logs.files.iter().take(20) {
            out.push(DynamicSetting {
                section: 11,
                title: file.name.clone(),
                description: format!("日志文件 · {}", format_size(file.size_bytes)),
                icon: &icons::FILE_TEXT,
            });
        }
    }
    if let Some(data) = data {
        for backup in data.backups.iter().take(20) {
            out.push(DynamicSetting {
                section: 6,
                title: backup.filename.clone(),
                description: format!("本地备份 · {}", format_size(backup.file_size as i64)),
                icon: &icons::ARCHIVE,
            });
        }
        for backup in data.cloud_backups.iter() {
            out.push(DynamicSetting {
                section: 6,
                title: backup.name.clone(),
                description: format!("云端备份 · {}", format_size(backup.size_bytes as i64)),
                icon: &icons::CLOUD,
            });
        }
    }
    if let Some(snapshot) = &s.snapshot {
        for template in &snapshot.templates {
            out.push(DynamicSetting {
                section: 8,
                title: template.name.clone(),
                description: format!("任务模板 · {}", template_summary(&template.payload)),
                icon: &icons::COPY,
            });
        }
    }
    if cfg!(debug_assertions) {
        out.push(DynamicSetting {
            section: 12,
            title: "测试数据（仅开发构建）".to_string(),
            description: "开发辅助 · 一键生成/清除示例任务库（两步确认，不碰手工数据）".to_string(),
            icon: &icons::DATABASE,
        });
    }
    out
}

/// 设置搜索命中（带查询+动态目录代次缓存）：结果页每帧复用同一 `Rc` 命中，
/// 只有查询串或动态目录来源变化时才重建/排序动态目录，不再逐帧克隆/哈希。
pub(crate) fn cached_settings_hits(s: &State) -> std::rc::Rc<Vec<crate::ui::settings::SettingHit>> {
    let query = s.settings_query.text.trim().to_string();
    if query.is_empty() {
        return std::rc::Rc::new(Vec::new());
    }
    let source_gen = s.settings_dynamic_gen.wrapping_add(s.snapshot_gen);
    if let Some((cached_query, cached_gen, hits)) = s.settings_search_cache.borrow().as_ref()
        && *cached_query == query
        && *cached_gen == source_gen
    {
        return hits.clone();
    }
    let dynamic = dynamic_settings(s);
    let hits = std::rc::Rc::new(crate::ui::settings::search_settings_with_dynamic(
        &query, &dynamic,
    ));
    *s.settings_search_cache.borrow_mut() = Some((query, source_gen, hits.clone()));
    hits
}

/// 搜索设置结果页（Argus `section_search` 同口径）：按分区分组列出命中项，
/// 点一行切到该分区并定位高亮目标行；空结果给清空入口。
fn search_results(s: &State, p: &Palette) -> El {
    use crate::ui::settings::SETTINGS_SECTIONS;
    let query = s.settings_query.text.trim().to_string();
    let hits = cached_settings_hits(s);
    let mut out = col().key("settings-search").w_full().gap(SPACE_XL).child(
        row()
            .key("settings-search-head")
            .w_full()
            .gap(SPACE_MD)
            .center_y()
            .child(icon(&icons::SEARCH, ICON_LG).color(p.accent))
            .child(
                text(format!("搜索设置「{query}」"))
                    .font(theme::style(theme::TEXT_18_SEMIBOLD))
                    .color(p.ink)
                    .grow(1.0),
            )
            .child(
                text(format!("{} 项匹配", hits.len()))
                    .font(theme::style(theme::TEXT_SMALL))
                    .color(p.muted),
            )
            .child(action_button(
                p,
                "settings-search-clear",
                "清空",
                false,
                |s: &mut State| s.clear_settings_search(),
            )),
    );
    if hits.is_empty() {
        return out.child(
            widgets::card(p).w_full().child(
                col()
                    .key("settings-search-empty")
                    .w_full()
                    .items_center()
                    .py(SPACE_XXXL)
                    .gap(SPACE_MD)
                    .child(icon(&icons::SEARCH, 24.0).color(p.faint))
                    .child(
                        text(format!("没有找到与「{query}」匹配的设置"))
                            .font(theme::style(theme::TEXT_UI))
                            .color(p.ink),
                    )
                    .child(
                        text("换个关键词，或清空搜索回到当前分区")
                            .font(theme::style(theme::TEXT_SMALL))
                            .color(p.muted),
                    )
                    .child(action_button(
                        p,
                        "settings-search-empty-clear",
                        "清空搜索",
                        false,
                        |s: &mut State| s.clear_settings_search(),
                    )),
            ),
        );
    }
    for section_index in 0..SETTINGS_SECTIONS.len() as u8 {
        let section_hits: Vec<&crate::ui::settings::SettingHit> = hits
            .iter()
            .filter(|hit| hit.section == section_index)
            .collect();
        if section_hits.is_empty() {
            continue;
        }
        let count = section_hits.len();
        let mut body = col().w_full();
        for (index, hit) in section_hits.into_iter().enumerate() {
            let title = hit.title.clone();
            let title_for_locate = title.clone();
            let description = hit.description.clone().unwrap_or_default();
            let icon_ = hit.icon;
            let mut hit_row = row()
                .key(format!("settings-hit-{section_index}-{title}"))
                .role("button")
                .label(title.clone())
                .focusable(true)
                .w_full()
                .min_h(theme::settings_row_height())
                .px(SPACE_XL)
                .gap(SPACE_XL)
                .center_y()
                .hover(p.hover)
                .on_press(move |s: &mut State| {
                    s.locate_setting(section_index, &title_for_locate);
                })
                .child(
                    el().w(ICON_XL)
                        .center()
                        .child(icon(icon_, ICON_XL).color(p.ink)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text(title)
                                .font(theme::style(theme::TEXT_UI))
                                .color(p.ink)
                                .truncate(),
                        )
                        .child(
                            text(description)
                                .font(theme::style(theme::TEXT_SMALL))
                                .color(p.muted)
                                .truncate(),
                        ),
                )
                .child(
                    text(SETTINGS_SECTIONS[section_index as usize].to_string())
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                );
            if index + 1 < count {
                hit_row = hit_row.border_sides([0.0, 0.0, 1.0, 0.0], p.stroke);
            }
            body = body.child(hit_row);
        }
        out = out.child(
            col()
                .key(format!("settings-search-section-{section_index}"))
                .w_full()
                .gap(SPACE_XS)
                .child(
                    text(SETTINGS_SECTIONS[section_index as usize].to_string())
                        .font(theme::style(theme::TEXT_UI_MEDIUM))
                        .color(p.muted)
                        .px(SPACE_XS),
                )
                .child(widgets::card(p).w_full().child(body)),
        );
    }
    out
}

fn message_banner(p: &Palette, ok: bool, message: &str) -> El {
    let color = if ok { p.ok } else { p.danger };
    row()
        .key("settings-message")
        .w_full()
        .px(SPACE_XL)
        .py(SPACE_MD)
        .gap(SPACE_SM)
        .center_y()
        .radius(RADIUS_CARD)
        .fill(Color { a: 0.10, ..color })
        .child(
            icon(
                if ok {
                    &icons::CHECK
                } else {
                    &icons::TRIANGLE_ALERT
                },
                ICON_SM,
            )
            .color(color),
        )
        .child(
            text(message.to_string())
                .font(theme::style(theme::TEXT_SMALL))
                .color(color)
                .grow(1.0)
                .wrap(),
        )
}

// ── 外观 ────────────────────────────────────────────────────────────────────

fn appearance_card(s: &State, p: &Palette) -> El {
    const THEME_LABELS: [&str; 3] = ["跟随系统", "浅色", "深色"];
    let theme_index = match s.theme_mode {
        ThemeMode::System => 0,
        ThemeMode::Light => 1,
        ThemeMode::Dark => 2,
    };
    let segment = widgets::segmented(
        p,
        "theme-segment",
        &THEME_LABELS,
        theme_index,
        |s: &mut State, index| {
            let mode = match index {
                1 => ThemeMode::Light,
                2 => ThemeMode::Dark,
                _ => ThemeMode::System,
            };
            s.set_theme_mode(mode);
        },
    );
    let current_family = if s.font_family.is_empty() {
        "系统默认".to_string()
    } else {
        s.font_family.clone()
    };
    let font_family_control = row().min_w(0.0).shrink().child(
        row()
            .key("font-family-select")
            .role("button")
            .focusable(true)
            .label(format!("字体族：{current_family}"))
            .help("选择系统字体族")
            .h(CONTROL_HEIGHT)
            .min_w(180.0)
            .max_w(280.0)
            .px(10.0)
            .gap(SPACE_SM)
            .center_y()
            .radius(RADIUS)
            .border(1.0, p.stroke)
            .fill(p.control)
            .hover(p.control_hover)
            .press(p.press)
            .on_press(|s: &mut State, tx: &mut rune::Tx| s.open_font_family_menu(tx))
            .child(
                text(current_family)
                    .font(theme::style(theme::TEXT_UI))
                    .color(p.ink)
                    .min_w(0.0)
                    .shrink()
                    .truncate(),
            )
            .child(icon(&icons::CHEVRON_DOWN, 12.0).color(p.muted)),
    );
    let settings_path = crate::settings::path(&s.data_dir).display().to_string();
    // GPUI `appearance_card` 同序同文案：主题模式 → 字体族 → 字号 → 字重 → 界面密度
    // → 减弱动态效果 → 卡脚注设置文件路径；数据目录 / 开机自启移入「数据」分区。
    let card = settings_card(
        p,
        "浅色使用飞书配色，深色使用 Linear 配色；字号与字重会立即写入本机设置。",
        vec![
            setting_row(s, p, "主题模式", Some(segment)),
            setting_row(s, p, "字体族", Some(font_family_control)),
            setting_row(
                s,
                p,
                "字号",
                Some(widgets::segmented(
                    p,
                    "font-size-segment",
                    &theme::FONT_SIZE_LABELS,
                    s.font_scale_level as usize,
                    |s: &mut State, index| s.set_font_scale_level(index),
                )),
            ),
            setting_row(
                s,
                p,
                "字重",
                Some(widgets::segmented(
                    p,
                    "font-weight-segment",
                    &theme::FONT_WEIGHT_LABELS,
                    s.font_weight_level as usize,
                    |s: &mut State, index| s.set_font_weight_level(index),
                )),
            ),
            setting_row(
                s,
                p,
                "界面密度",
                Some(widgets::segmented(
                    p,
                    "density-segment",
                    &theme::DENSITY_LABELS,
                    s.density.index(),
                    |s: &mut State, index| s.set_density(theme::Density::ALL[index]),
                )),
            ),
            setting_row(
                s,
                p,
                "减弱动态效果",
                Some(widgets::segmented(
                    p,
                    "motion-segment",
                    &state::REDUCE_MOTION_LABELS,
                    s.reduce_motion_pref.index(),
                    |s: &mut State, index| {
                        s.set_reduce_motion_pref(state::ReduceMotionPref::ALL[index]);
                    },
                )),
            ),
        ],
    );
    card.child(card_footer(p, format!("设置文件：{settings_path}")))
}

fn todo_card(s: &State, p: &Palette) -> El {
    let retention = s
        .settings_data
        .as_ref()
        .map(|d| d.trash_retention_days)
        .unwrap_or(30);
    const RETENTION_DAYS: [i64; 4] = [0, 7, 30, 90];
    const RETENTION_LABELS: [&str; 4] = ["永久", "7 天", "30 天", "90 天"];
    let retention_index = RETENTION_DAYS
        .iter()
        .position(|days| *days == retention)
        .unwrap_or(2);
    let segment = widgets::segmented(
        p,
        "retention-segment",
        &RETENTION_LABELS,
        retention_index,
        |s: &mut State, index| s.set_trash_retention(RETENTION_DAYS[index]),
    );
    // 描述悬浮预览延迟档（Tauri DESC_PREVIEW_DELAY_CHOICES 同值）。
    const PREVIEW_DELAYS: [i64; 5] = [300, 500, 800, 1500, 3000];
    const PREVIEW_LABELS: [&str; 5] = ["0.3 秒", "0.5 秒", "0.8 秒", "1.5 秒", "3 秒"];
    let preview_index = PREVIEW_DELAYS
        .iter()
        .position(|ms| *ms == s.desc_preview_delay_ms)
        .unwrap_or(2);
    // 持续提醒默认间隔档（Tauri CONSTANT_INTERVAL_PRESETS_MIN 同值；只作新建初值）。
    const CONSTANT_PRESETS: [i64; 6] = [1, 5, 10, 15, 30, 60];
    const CONSTANT_LABELS: [&str; 6] = ["1 分", "5 分", "10 分", "15 分", "30 分", "60 分"];
    let constant_index = CONSTANT_PRESETS
        .iter()
        .position(|minutes| *minutes == s.constant_interval_default_min)
        .unwrap_or(1);
    settings_card(
        p,
        "列表与删除行为",
        vec![
            setting_row(
                s,
                p,
                "隐藏已完成",
                Some(toggle(
                    p,
                    "hide-completed",
                    s.hide_completed,
                    "隐藏已完成",
                    |s| {
                        s.hide_completed = !s.hide_completed;
                        s.rebuild_rows();
                        state::save_prefs(s);
                    },
                )),
            ),
            setting_row(s, p, "回收站保留", Some(segment)),
            setting_row(
                s,
                p,
                "持续提醒间隔",
                Some(widgets::segmented(
                    p,
                    "constant-interval-default",
                    &CONSTANT_LABELS,
                    constant_index,
                    |s: &mut State, index| {
                        s.set_constant_interval_default(CONSTANT_PRESETS[index]);
                    },
                )),
            ),
            setting_row(
                s,
                p,
                "描述预览",
                Some(toggle(
                    p,
                    "desc-preview",
                    s.desc_preview_enabled,
                    "描述悬浮预览",
                    |s| {
                        s.desc_preview_enabled = !s.desc_preview_enabled;
                        s.desc_preview_open = false;
                        state::save_prefs(s);
                    },
                )),
            ),
            setting_row(
                s,
                p,
                "预览延迟",
                Some(widgets::segmented(
                    p,
                    "desc-preview-delay",
                    &PREVIEW_LABELS,
                    preview_index,
                    |s: &mut State, index| {
                        s.desc_preview_delay_ms = PREVIEW_DELAYS[index];
                        s.desc_preview_open = false;
                        state::save_prefs(s);
                    },
                )),
            ),
            setting_row(
                s,
                p,
                "完成规则",
                Some(
                    text("重复任务完成后的下一次实例由 Rust 核心生成")
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(p.faint),
                ),
            ),
        ],
    )
}

// ── 日历 ────────────────────────────────────────────────────────────────────

/// 节假日缓存汇总（Tauri `summarizeHolidayCache` 同口径）：总数/放假/补班/年数。
fn holiday_cache_summary(
    cache: &[orbit_core::api::holiday_api::HolidayInfo],
) -> (usize, usize, usize, usize) {
    let off = cache.iter().filter(|item| item.is_holiday).count();
    let work = cache.len().saturating_sub(off);
    let mut years: Vec<i32> = cache.iter().map(|item| item.year).collect();
    years.sort_unstable();
    years.dedup();
    (cache.len(), off, work, years.len())
}

/// 节假日缓存按年份倒序分组计数（组内保持 date 升序）。
fn holiday_year_groups(cache: &[orbit_core::api::holiday_api::HolidayInfo]) -> Vec<(i32, usize)> {
    let mut groups: std::collections::BTreeMap<i32, usize> = std::collections::BTreeMap::new();
    for item in cache {
        *groups.entry(item.year).or_insert(0) += 1;
    }
    groups.into_iter().rev().collect()
}

fn calendar_card(s: &State, p: &Palette) -> El {
    let week = widgets::segmented(
        p,
        "week-start-segment",
        &["周一", "周日"],
        usize::from(s.calendar_week_start.min(1)),
        |s: &mut State, index| {
            s.calendar_week_start = index as u8;
            s.set_calendar_prefs();
        },
    );
    let holiday_auto = s
        .settings_data
        .as_ref()
        .map(|d| d.holiday_auto)
        .unwrap_or(true);
    let last_update = s
        .settings_data
        .as_ref()
        .map(|d| logic::holiday_status_text(d.holiday_last_update_ms, d.holiday_failure_count))
        .unwrap_or_else(|| "尚未成功更新过".to_string());
    let holiday_cache = s
        .settings_data
        .as_ref()
        .map(|d| d.holiday_cache.as_slice())
        .unwrap_or(&[]);
    let (cache_total, cache_off, cache_work, cache_years) = holiday_cache_summary(holiday_cache);
    let cache_summary = if cache_total == 0 {
        "暂无缓存（点「按范围更新」拉取）".to_string()
    } else {
        format!(
            "{cache_total} 条 · 放假 {cache_off} · 补班 {cache_work} · 覆盖 {cache_years} 个年份"
        )
    };
    let mut rows = vec![
        setting_row(s, p, "每周起始", Some(week)),
        setting_row(
            s,
            p,
            "显示周数",
            Some(toggle(
                p,
                "show-weeks",
                s.calendar_show_weeks,
                "显示周数",
                |s| {
                    s.calendar_show_weeks = !s.calendar_show_weeks;
                    s.set_calendar_prefs();
                },
            )),
        ),
        setting_row(
            s,
            p,
            "农历与节假日",
            Some(toggle(
                p,
                "show-lunar",
                s.calendar_lunar,
                "显示农历",
                |s| {
                    s.calendar_lunar = !s.calendar_lunar;
                    s.set_calendar_prefs();
                },
            )),
        ),
        setting_row(
            s,
            p,
            "节假日自动更新",
            Some(toggle(
                p,
                "holiday-auto",
                holiday_auto,
                "自动更新",
                move |s| {
                    s.set_holiday_auto(!holiday_auto);
                },
            )),
        ),
        action_row(
            s,
            p,
            "上次更新",
            last_update,
            "立即刷新",
            |s: &mut State| s.refresh_holidays(),
        ),
        action_row(
            s,
            p,
            "预取节假日",
            "按范围补写（支持进度与取消；2013 至今年+1）",
            "按范围更新",
            |s: &mut State| s.open_holiday_range(),
        ),
        setting_row(s, p, "缓存概览", Some(info_text(p, cache_summary))),
    ];
    // 节假日缓存按年分组：每组一行可单独更新该年（Tauri 日历分区缓存卡同口径）。
    for (year, count) in holiday_year_groups(holiday_cache) {
        let label = format!("{year} 年");
        rows.push(action_row(
            s,
            p,
            &label,
            format!("{count} 条缓存"),
            "更新",
            move |s: &mut State| s.refresh_holiday_year(year),
        ));
    }
    settings_card(p, "周起始、周数与节假日", rows)
}

// ── 通知 ────────────────────────────────────────────────────────────────────

/// 通知类型 → 中文标签（core `kind` 取值见 notification_log_api 行注释）。
fn notification_kind_label(kind: &str) -> &'static str {
    match kind {
        "reminder_due" => "提醒到期",
        "snooze" => "推迟",
        "complete" => "完成",
        "boot_skip" => "跳过",
        "digest" => "每日摘要",
        _ => "其他",
    }
}

fn notification_card(s: &State, p: &Palette, dark: bool) -> El {
    let data = s.settings_data.as_ref();
    let enabled = data.map(|d| d.digest_enabled).unwrap_or(false);
    // 摘要时刻任意 HH:mm（Tauri/GPUI 同口径），回车或「应用」提交。
    let digest_time = row()
        .gap(SPACE_MD)
        .center_y()
        .child(
            TextInput::new(&s.digest_time_input)
                .placeholder("HH:mm")
                .plain()
                .width(Some(72.0))
                .height(26.0)
                .on_edit(|s: &mut State| &mut s.digest_time_input)
                .on_submit(|s: &mut State, _| s.apply_digest_time_input())
                .build(s.kit(dark))
                .key("digest-time-input"),
        )
        .child(
            el().key("digest-time-apply")
                .role("button")
                .focusable(true)
                .label("应用摘要时间")
                .h(24.0)
                .px(SPACE_MD)
                .center()
                .radius(RADIUS)
                .hover(p.hover)
                .on_press(|s: &mut State| s.apply_digest_time_input())
                .child(
                    text("应用")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.accent),
                ),
        );
    let mut history = col().key("notification-history").w_full();
    if s.notifications.is_empty() {
        history = history.child(
            text("还没有通知记录。提醒到期后会在此留下一条。")
                .font(theme::style(theme::TEXT_XS))
                .color(p.faint)
                .px(SPACE_XL)
                .py(SPACE_MD),
        );
    } else {
        history = history.child(
            row()
                .key("notification-count")
                .w_full()
                .h(36.0)
                .px(SPACE_XL)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
                .child(
                    text(format!("最近 {} 条", s.notifications.len()))
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                ),
        );
        for row_data in s.notifications.iter().take(100) {
            history = history.child(
                row()
                    .key(format!("notification-{}", row_data.id))
                    .w_full()
                    .min_h(32.0)
                    .px(SPACE_XL)
                    .gap(SPACE_MD)
                    .center_y()
                    .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
                    .child(
                        text(notification_kind_label(&row_data.kind))
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.faint)
                            .w(76.0),
                    )
                    .child(
                        text(row_data.task_title.clone())
                            .font(theme::style(theme::TEXT_SMALL))
                            .color(p.ink)
                            .grow(1.0)
                            .truncate(),
                    )
                    .child(
                        text(logic::format_local_datetime(row_data.created_at))
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.faint),
                    ),
            );
        }
    }
    history = history.child(
        row()
            .key("notification-clear")
            .w_full()
            .min_h(44.0)
            .px(SPACE_XL)
            .gap(SPACE_MD)
            .center_y()
            .child(
                text(if s.notification_clear_confirm {
                    "将删除全部本地通知记录，此操作不可撤销（不影响任务数据与云同步）。"
                } else {
                    "通知轨迹只留在本机，不上报。"
                })
                .font(theme::style(theme::TEXT_CAPTION))
                .color(if s.notification_clear_confirm {
                    p.danger
                } else {
                    p.faint
                })
                .grow(1.0)
                .truncate(),
            )
            .child(if s.notification_clear_confirm {
                action_button(p, "notif-clear-cancel", "取消", false, |s| {
                    s.notification_clear_confirm = false
                })
            } else {
                el()
            })
            .child(action_button(
                p,
                "notif-clear",
                if s.notification_clear_confirm {
                    "确认清空"
                } else {
                    "清空历史"
                },
                false,
                |s| {
                    if s.notification_clear_confirm {
                        s.clear_notifications();
                    } else {
                        s.notification_clear_confirm = true;
                    }
                },
            )),
    );

    col()
        .key("notification-section")
        .w_full()
        .gap(SPACE_XL)
        .child(settings_card(
            p,
            "每日摘要与提醒",
            vec![
                setting_row(
                    s,
                    p,
                    "每日摘要",
                    Some(toggle(
                        p,
                        "digest-enabled",
                        enabled,
                        "每日摘要",
                        move |s| {
                            let current_hour =
                                s.settings_data.as_ref().map(|d| d.digest_hour).unwrap_or(9);
                            s.set_digest_prefs(!enabled, current_hour);
                        },
                    )),
                ),
                setting_row(s, p, "摘要时间", Some(digest_time)),
                setting_row(
                    s,
                    p,
                    "今日摘要预览",
                    Some(
                        text(
                            s.settings_data
                                .as_ref()
                                .and_then(|data| data.digest_preview.clone())
                                .unwrap_or_else(|| "暂无（启用每日摘要后生成）".to_string()),
                        )
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint)
                        .max_w(440.0)
                        .truncate(),
                    ),
                ),
                setting_row(
                    s,
                    p,
                    "提醒",
                    Some(
                        text("提醒时间由任务详情维护；到期项在应用内提示")
                            .font(theme::style(theme::TEXT_SMALL))
                            .color(p.faint)
                            .max_w(420.0)
                            .truncate(),
                    ),
                ),
            ],
        ))
        .child(
            settings_group(
                p,
                "通知历史",
                "提醒到期 / 贪睡 / 完成与启动跳过的轨迹",
                vec![],
            )
            .child(history),
        )
}

// ── 同步 ────────────────────────────────────────────────────────────────────

fn sync_card(s: &State, p: &Palette, dark: bool) -> El {
    let kit = s.kit(dark);
    let data = s.settings_data.as_ref();
    let config = data.and_then(|d| d.sync_config.as_ref());
    let proto = widgets::segmented(
        p,
        "sync-proto-segment",
        &["WebDAV", "S3 / OSS"],
        usize::from(s.sync_protocol.min(1)),
        |s: &mut State, index| s.sync_protocol = index as u8,
    );
    let status = config
        .map(|c| {
            format!(
                "{} · {} · 上次同步 {}",
                c.protocol,
                c.endpoint,
                c.last_synced_at
                    .map(logic::format_local_datetime)
                    .unwrap_or_else(|| "从未".to_string())
            )
        })
        .unwrap_or_else(|| "尚未配置云同步".to_string());
    let history = data.map(|d| d.sync_history.as_slice()).unwrap_or(&[]);
    // 四档筛选（Tauri/GPUI 同口径：全部 / 增量 / 仅推 / 仅拉），换档即重拉。
    let history_scope = widgets::segmented(
        p,
        "sync-history-scope",
        &["全部", "增量", "仅推", "仅拉"],
        usize::from(s.sync_history_scope.min(3)),
        |s: &mut State, index| s.set_sync_history_scope(index),
    );
    let mut history_rows = col().key("sync-history").w_full();
    // 同步类型按行为命名（Tauri SYNC_TYPE_LABELS 同口径；未知值原样显示）。
    let type_label = |sync_type: &str| match sync_type {
        "incremental" => "完整同步".to_string(),
        "push_only" => "仅推送".to_string(),
        "pull_only" => "先拉后推".to_string(),
        other => other.to_string(),
    };
    for row_ in history.iter().take(50) {
        let duration = row_
            .finished_at
            .filter(|finished| *finished > row_.started_at)
            .map(|finished| format!(" · {:.1}s", (finished - row_.started_at) as f64 / 1000.0))
            .unwrap_or_default();
        history_rows = history_rows.child(
            row()
                .key(format!("sync-history-{}", row_.id))
                .w_full()
                .h(30.0)
                .px(SPACE_XL)
                .gap(SPACE_MD)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
                // N33：成功绿点、主动取消中灰点、失败红点。
                .child(
                    el().size(6.0, 6.0)
                        .radius(3.0)
                        .fill(if row_.status == "success" {
                            p.ok
                        } else if row_.status == "cancelled" {
                            p.muted
                        } else {
                            p.danger
                        })
                        .help(match row_.status.as_str() {
                            "success" => "成功",
                            "cancelled" => "已取消",
                            _ => "失败",
                        }),
                )
                .child(
                    text(type_label(&row_.sync_type))
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.muted)
                        .w(64.0),
                )
                .child(
                    text(format!(
                        "{}{duration}",
                        logic::format_local_datetime(row_.started_at)
                    ))
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.faint)
                    .w(178.0)
                    .truncate(),
                )
                .child(
                    text(format!(
                        "拉取 {} 项 / 推送 {} 项{}{}",
                        row_.pulled_count,
                        row_.pushed_count,
                        if row_.conflict_count > 0 {
                            format!(" / 冲突 {}", row_.conflict_count)
                        } else {
                            String::new()
                        },
                        row_.error_message
                            .as_deref()
                            .filter(|_| row_.status != "cancelled")
                            .map(|error| format!(" · {error}"))
                            .unwrap_or_default(),
                    ))
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(if row_.status == "success" {
                        p.faint
                    } else if row_.status == "cancelled" {
                        p.muted
                    } else {
                        p.danger
                    })
                    .grow(1.0)
                    .truncate(),
                ),
        );
    }
    if history.is_empty() {
        history_rows = history_rows.child(
            text("暂无同步历史")
                .font(theme::style(theme::TEXT_XS))
                .color(p.faint)
                .px(SPACE_XL)
                .py(SPACE_MD),
        );
    }

    let (has_sync, unlocked, version_code, version_text) = match s.sync_crypto_cached.get() {
        Some((has, unlocked, version)) => {
            let (code, text) = match version {
                2 => (2u8, "v2 · 密码确定性派生"),
                1 => (1u8, "v1 · 随机 Data Key"),
                _ => (0u8, "未设置同步密钥"),
            };
            (has, unlocked, code, text)
        }
        None => {
            let (has, unlocked) = crate::service::sync_crypto_status(&s.data_dir);
            let version = crate::service::sync_crypto_meta_version(&s.data_dir);
            let (code, text) = match version.as_deref() {
                Some("v2") => (2u8, "v2 · 密码确定性派生"),
                Some("v1") => (1u8, "v1 · 随机 Data Key"),
                _ => (0u8, "未设置同步密钥"),
            };
            (has, unlocked, code, text)
        }
    };
    let mut fields = vec![
        setting_row(s, p, "同步方式", Some(proto)),
        setting_row(
            s,
            p,
            "同步密钥",
            Some(info_text(
                p,
                if unlocked {
                    "已解锁".to_string()
                } else if has_sync {
                    "已设置，未解锁".to_string()
                } else {
                    "未设置".to_string()
                },
            )),
        ),
        setting_row(
            s,
            p,
            "密钥方案",
            Some(info_text(p, version_text.to_string())),
        ),
        text_field_row(
            s,
            p,
            "同步密码",
            TextInput::new(&s.sync_crypto_password)
                .placeholder(if has_sync {
                    "输入同步密码解锁"
                } else {
                    "首次设置同步密码"
                })
                .secure()
                .width(None)
                .on_edit(|s: &mut State| &mut s.sync_crypto_password)
                .on_submit(|s: &mut State, _| s.submit_sync_crypto_password())
                .build(kit),
        ),
        action_row(
            s,
            p,
            "同步密钥操作",
            if has_sync {
                "解锁本机 Data Key"
            } else {
                "生成并保存 Data Key"
            },
            if has_sync { "解锁" } else { "设置" },
            |s: &mut State| s.submit_sync_crypto_password(),
        ),
        text_field_row(
            s,
            p,
            "服务器地址",
            TextInput::new(&s.sync_endpoint)
                .placeholder("https://dav.example.com/dav")
                .width(None)
                .on_edit(|s: &mut State| &mut s.sync_endpoint)
                .build(kit),
        ),
        text_field_row(
            s,
            p,
            "用户名 / Access Key",
            TextInput::new(&s.sync_user)
                .placeholder("用户名或 Access Key")
                .width(None)
                .on_edit(|s: &mut State| &mut s.sync_user)
                .build(kit),
        ),
        text_field_row(
            s,
            p,
            "密码 / Secret",
            TextInput::new(&s.sync_password)
                .placeholder("留空沿用已保存凭据")
                .secure()
                .width(None)
                .on_edit(|s: &mut State| &mut s.sync_password)
                .build(kit),
        ),
        text_field_row(
            s,
            p,
            "会话令牌 / Session Token",
            TextInput::new(&s.sync_session_token)
                .placeholder("S3 STS 临时凭据（可选，留空沿用）")
                .width(None)
                .on_edit(|s: &mut State| &mut s.sync_session_token)
                .build(kit),
        ),
        text_field_row(
            s,
            p,
            "Bucket",
            TextInput::new(&s.sync_bucket)
                .placeholder("S3 桶名（WebDAV 可留空）")
                .width(None)
                .on_edit(|s: &mut State| &mut s.sync_bucket)
                .build(kit),
        ),
        text_field_row(
            s,
            p,
            "Region / 路径",
            TextInput::new(&s.sync_region)
                .placeholder("区域（如 auto / us-east-1）")
                .width(None)
                .on_edit(|s: &mut State| &mut s.sync_region)
                .build(kit),
        ),
        text_field_row(
            s,
            p,
            "远端目录",
            TextInput::new(&s.sync_path)
                .placeholder("base_path，可留空")
                .width(None)
                .on_edit(|s: &mut State| &mut s.sync_path)
                .build(kit),
        ),
        setting_row(
            s,
            p,
            "跳过 TLS 校验",
            Some(toggle(
                p,
                "sync-skip-tls",
                s.sync_skip_tls,
                "跳过 TLS 校验",
                |s| {
                    s.sync_skip_tls = !s.sync_skip_tls;
                },
            )),
        ),
        setting_row(
            s,
            p,
            "定时同步",
            Some(toggle(
                p,
                "sync-auto",
                s.sync_auto_sync,
                "定时同步",
                |s| {
                    s.sync_auto_sync = !s.sync_auto_sync;
                },
            )),
        ),
        setting_row(
            s,
            p,
            "同步间隔",
            Some(widgets::segmented(
                p,
                "sync-interval",
                &["10 分", "30 分", "60 分", "2 小时", "6 小时"],
                logic::sync_interval_index(s.sync_interval),
                |s: &mut State, index| {
                    s.sync_interval = [10i64, 30, 60, 120, 360][index.min(4)];
                },
            )),
        ),
        setting_row(
            s,
            p,
            "修改后立即同步",
            Some(
                row()
                    .gap(SPACE_SM)
                    .center_y()
                    .child(toggle(
                        p,
                        "sync-on-change",
                        s.sync_on_change,
                        "修改后立即同步",
                        |s| {
                            s.sync_on_change = !s.sync_on_change;
                        },
                    ))
                    .child(
                        text(if s.sync_on_change {
                            "编辑/删除任务后约 5 秒自动推送"
                        } else {
                            "仅按定时或手动同步"
                        })
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                    ),
            ),
        ),
        text_field_row(
            s,
            p,
            "请求超时（秒）",
            TextInput::new(&s.sync_timeout_input)
                .placeholder("5–300")
                .width(None)
                .height(32.0)
                .on_edit(|s: &mut State| &mut s.sync_timeout_input)
                .build(kit)
                .key("sync-timeout"),
        ),
        text_field_row(
            s,
            p,
            "当前同步密码",
            TextInput::new(&s.sync_old_password)
                .placeholder("修改同步密码时填写")
                .secure()
                .width(None)
                .on_edit(|s: &mut State| &mut s.sync_old_password)
                .build(kit),
        ),
        text_field_row(
            s,
            p,
            "新同步密码",
            TextInput::new(&s.sync_new_password)
                .placeholder("至少 6 位")
                .secure()
                .width(None)
                .on_edit(|s: &mut State| &mut s.sync_new_password)
                .on_submit(|s: &mut State, _| s.change_sync_password())
                .build(kit),
        ),
        action_row(
            s,
            p,
            "修改同步密码",
            if version_code == 2 {
                "v2 改密会全量重传云端，失败自动回滚"
            } else {
                "v1 改密只重新包装 Data Key，无需重传"
            },
            "修改",
            |s: &mut State| s.change_sync_password(),
        ),
        action_row_tx(
            s,
            p,
            "导出同步密钥包",
            "换机 / 忘记云端密码时导出（不含明文密码）",
            "导出",
            |s: &mut State, tx| s.export_sync_bundle(tx),
        ),
        action_row_tx(
            s,
            p,
            "导入同步密钥包",
            "从 JSON 密钥包恢复 Data Key",
            "选择文件",
            |s: &mut State, tx| s.pick_sync_bundle(tx),
        ),
    ];
    if version_code == 1 {
        fields.push(action_row(
            s,
            p,
            "升级到 v2",
            "改用密码确定性派生并全量重加密云端",
            "升级",
            |s: &mut State| s.sync_upgrade_confirm = true,
        ));
    }
    if has_sync {
        fields.push(action_row(
            s,
            p,
            "以本机为准重加密",
            "丢弃云端独有数据，用本机密钥全量覆盖",
            "重置云端",
            |s: &mut State| s.sync_rekey_confirm = true,
        ));
        // 锁定/忘记缓存：Tauri 同步分区同款两动作（锁定保留钥匙串，忘记需重输）。
        fields.push(action_row(
            s,
            p,
            "锁定同步加密",
            "清除内存 Data Key，保留本机钥匙串缓存",
            "锁定",
            |s: &mut State| s.lock_sync_crypto(),
        ));
        fields.push(action_row(
            s,
            p,
            "忘记本机同步密码",
            "删除钥匙串缓存，下次同步需重新输入",
            "忘记",
            |s: &mut State| s.forget_sync_password(),
        ));
    }
    let mut card = settings_card(p, "WebDAV / S3 / OSS", fields);
    let mut status_col = col()
        .key("sync-status")
        .w_full()
        .px(SPACE_XL)
        .py(SPACE_LG)
        .gap(SPACE_SM)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
        .child(
            text(status)
                .font(theme::style(theme::TEXT_SMALL))
                .color(if config.is_some() { p.ink } else { p.faint })
                .wrap(),
        );
    if s.sync_running {
        status_col = status_col
            .child(
                row()
                    .key("sync-progress")
                    .w_full()
                    .gap(SPACE_SM)
                    .center_y()
                    .child(
                        text(format!("{} · {}%", s.sync_stage, s.sync_percent))
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.accent)
                            .grow(1.0)
                            .truncate(),
                    ),
            )
            .child(
                el().w_full().h(4.0).radius(2.0).fill(p.control).child(
                    el().w_frac((s.sync_percent as f32 / 100.0).clamp(0.0, 1.0))
                        .h_full()
                        .radius(2.0)
                        .fill(p.accent),
                ),
            );
    }
    let compact = settings_compact_rows();
    let mut status_buttons = if compact {
        col().w_full().gap(SPACE_SM)
    } else {
        row().w_full().gap(SPACE_MD).flex_wrap()
    }
    .child(action_button(
        p,
        "sync-save",
        "保存配置",
        true,
        |s: &mut State| s.save_sync_form(),
    ))
    .child(action_button(
        p,
        "sync-test",
        "测试连接",
        false,
        |s: &mut State| s.test_sync_connection(),
    ));
    status_buttons = if s.sync_running {
        status_buttons.child(action_button(
            p,
            "sync-cancel",
            "取消同步",
            false,
            |s| s.cancel_sync(),
        ))
    } else {
        status_buttons.child(action_button(p, "sync-run", "立即同步", false, |s| {
            s.run_sync_now()
        }))
    };
    status_buttons = status_buttons.child(action_button(
        p,
        "sync-disconnect",
        "断开同步",
        false,
        |s: &mut State| s.ask_disconnect_sync(),
    ));
    card = card.child(status_col.child(status_buttons));
    // KeyMismatch 恢复：重输密码无效（密码本身正确，是本机与云端 Data Key 不同），
    // 唯一出口是导入正确密钥包或以本机为准重加密云端。
    let recovery_block = {
        let mut recovery = col()
            .key("sync-recovery")
            .w_full()
            .px(SPACE_XL)
            .py(SPACE_LG)
            .gap(SPACE_SM)
            .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
            .child(
                text("云端密钥与本机不一致（KeyMismatch）")
                    .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                    .color(p.danger),
            )
            .child(
                text(
                    "重输密码不会解决：本机 Data Key 与云端密文不匹配。请导入原设备的密钥包，或以本机为准全量重加密云端（云端独有数据会被丢弃）。",
                )
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.muted)
                .wrap(),
            );
        if let Some(message) = &s.sync_recovery_message {
            recovery = recovery.child(
                text(message.clone())
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(if message.contains("[local_meta_exists]") {
                        p.warn
                    } else {
                        p.danger
                    })
                    .wrap(),
            );
        }
        if let Some((name, _)) = &s.sync_bundle_pending {
            recovery = recovery.child(
                text(format!("已选择：{name}"))
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.muted),
            );
        }
        recovery = recovery.child(
            row()
                .gap(SPACE_MD)
                .center_y()
                .child(action_button_tx(
                    p,
                    "sync-bundle-pick",
                    "选择密钥包…",
                    false,
                    |s: &mut State, tx| s.pick_sync_bundle(tx),
                ))
                .child(action_button(
                    p,
                    "sync-bundle-import",
                    if s.sync_bundle_force {
                        "强制导入"
                    } else {
                        "导入密钥包"
                    },
                    true,
                    |s: &mut State| s.import_sync_bundle(),
                ))
                .child(action_button(
                    p,
                    "sync-recovery-close",
                    "关闭",
                    false,
                    |s| s.close_sync_recovery(),
                )),
        );
        if s.sync_bundle_pending.is_some() {
            recovery = recovery.child(
                row()
                    .gap(SPACE_MD)
                    .center_y()
                    .child(
                        TextInput::new(&s.sync_bundle_password)
                            .placeholder("密钥包密码")
                            .secure()
                            .width(Some(220.0))
                            .on_edit(|s: &mut State| &mut s.sync_bundle_password)
                            .build(s.kit(dark))
                            .key("sync-bundle-password"),
                    )
                    .child(
                        text("导入后本机 Data Key 切换为密钥包中的密钥")
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.faint),
                    ),
            );
        }
        recovery = recovery
            .child(
                text(if s.sync_rekey_confirm {
                    "确认丢弃云端独有数据？此操作不可撤销。"
                } else {
                    "或者：以本机为准，全量重加密云端"
                })
                .font(theme::style(theme::TEXT_CAPTION))
                .color(if s.sync_rekey_confirm {
                    p.danger
                } else {
                    p.faint
                }),
            )
            .child(if s.sync_rekey_confirm {
                row()
                    .gap(SPACE_MD)
                    .child(action_button(
                        p,
                        "sync-rekey-cancel",
                        "取消",
                        false,
                        |s| s.sync_rekey_confirm = false,
                    ))
                    .child(action_button(
                        p,
                        "sync-rekey-confirm",
                        "确认重置云端",
                        false,
                        |s: &mut State| s.rekey_cloud(),
                    ))
            } else {
                row().gap(SPACE_MD).child(action_button(
                    p,
                    "sync-rekey",
                    "以本机为准重置云端",
                    false,
                    |s: &mut State| s.sync_rekey_confirm = true,
                ))
            });
        recovery
    };
    card = card.child(fold_block(
        s,
        "sync-recovery",
        s.sync_key_mismatch,
        stagger_s(0),
        recovery_block,
    ));
    let upgrade_block = col()
        .key("sync-upgrade-confirm")
        .w_full()
        .gap(SPACE_SM)
        .px(SPACE_XL)
        .py(SPACE_LG)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
        .child(
            text("升级会改用密码确定性派生并全量重加密云端；请先在「同步密码」填写当前密码。")
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.danger),
        )
        .child(
            row()
                .gap(SPACE_MD)
                .justify_end()
                .child(action_button(p, "sync-upgrade-cancel", "取消", false, |s| {
                    s.sync_upgrade_confirm = false
                }))
                .child(action_button(
                    p,
                    "sync-upgrade-confirm",
                    "确认升级",
                    true,
                    |s: &mut State| {
                        s.ask_danger(
                            "upgrade",
                            "升级同步密钥 v2",
                            "升级会改用密码确定性派生并全量重加密云端；请先在「同步密码」填写当前密码。",
                            "确认升级",
                        )
                    },
                )),
        );
    card = card.child(fold_block(
        s,
        "sync-upgrade-confirm",
        s.sync_upgrade_confirm,
        stagger_s(1),
        upgrade_block,
    ));
    let rekey_block = col()
        .key("sync-rekey-confirm-card")
        .w_full()
        .gap(SPACE_SM)
        .px(SPACE_XL)
        .py(SPACE_LG)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
        .child(
            text("将以本机密钥全量重加密云端；云端独有数据会被覆盖丢弃。")
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.danger),
        )
        .child(
            row()
                .gap(SPACE_MD)
                .justify_end()
                .child(action_button(
                    p,
                    "sync-rekey-cancel",
                    "取消",
                    false,
                    |s| s.sync_rekey_confirm = false,
                ))
                .child(action_button(
                    p,
                    "sync-rekey-confirm",
                    "确认重置云端",
                    false,
                    |s: &mut State| {
                        s.ask_danger(
                            "rekey",
                            "以本机为准重置云端",
                            "将以本机密钥全量重加密云端；云端独有数据会被覆盖丢弃。",
                            "确认重置云端",
                        )
                    },
                )),
        );
    card = card.child(fold_block(
        s,
        "sync-rekey-confirm",
        s.sync_rekey_confirm && !s.sync_key_mismatch,
        stagger_s(2),
        rekey_block,
    ));
    card.child(
        col()
            .key("sync-history-card")
            .w_full()
            .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
            .child(
                row()
                    .w_full()
                    .px(SPACE_XL)
                    .py(SPACE_MD)
                    .gap(SPACE_MD)
                    .center_y()
                    .child(
                        text("同步历史")
                            .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                            .color(p.muted),
                    )
                    .child(el().grow(1.0))
                    .child(history_scope),
            )
            .child(history_rows),
    )
    .child(
        // 同步账本（Tauri `SyncLedgerCard` 同口径）：水位线 / epoch / 设备 / 桶指纹。
        settings_group(p, "同步账本", "桶指纹与水位线（排障用）", {
            let mut rows = Vec::new();
            match (&s.sync_ledger, &s.sync_ledger_error) {
                (Some(state), _) => {
                    rows.push(setting_row(
                        s,
                        p,
                        "上次同步",
                        Some(info_text(
                            p,
                            logic::format_local_datetime(state.last_synced_at),
                        )),
                    ));
                    rows.push(setting_row(
                        s,
                        p,
                        "推送水位线",
                        Some(info_text(
                            p,
                            logic::format_local_datetime(state.last_pushed_clock_ms),
                        )),
                    ));
                    rows.push(setting_row(
                        s,
                        p,
                        "拉取水位线",
                        Some(info_text(
                            p,
                            logic::format_local_datetime(state.last_synced_clock_ms),
                        )),
                    ));
                    rows.push(setting_row(
                        s,
                        p,
                        "远端清单",
                        Some(info_text(
                            p,
                            if state.manifest_epoch > 0 {
                                format!("epoch {}", state.manifest_epoch)
                            } else {
                                "未建立".to_string()
                            },
                        )),
                    ));
                    rows.push(setting_row(
                        s,
                        p,
                        "本机设备",
                        Some(info_text(
                            p,
                            if state.device_id.is_empty() {
                                "—".to_string()
                            } else {
                                state.device_id.clone()
                            },
                        )),
                    ));
                    for (table, buckets) in state.remote_tables.iter().take(8) {
                        let first = buckets
                            .iter()
                            .next()
                            .map(|(_, fingerprint)| fingerprint.chars().take(8).collect::<String>())
                            .unwrap_or_default();
                        rows.push(setting_row(
                            s,
                            p,
                            &format!("桶·{table}"),
                            Some(
                                text(format!("{} 桶 · 首个 {first}", buckets.len()))
                                    .font(theme::style(theme::TEXT_CAPTION))
                                    .color(p.faint)
                                    .max_w(420.0)
                                    .truncate(),
                            ),
                        ));
                    }
                    for (table, buckets) in state.remote_tombstones.iter().take(4) {
                        rows.push(setting_row(
                            s,
                            p,
                            &format!("墓碑·{table}"),
                            Some(
                                text(format!("{} 个桶键", buckets.len()))
                                    .font(theme::style(theme::TEXT_CAPTION))
                                    .color(p.faint),
                            ),
                        ));
                    }
                }
                (None, Some(error)) => rows.push(setting_row(
                    s,
                    p,
                    "读取失败",
                    Some(info_text(p, error.clone())),
                )),
                _ => rows.push(setting_row(
                    s,
                    p,
                    "读取中",
                    Some(info_text(p, "…".to_string())),
                )),
            }
            rows.push(action_row(
                s,
                p,
                "刷新账本",
                "读取 sync_state.json（同步完成后自动刷新）",
                "刷新",
                |s: &mut State| s.load_sync_ledger(),
            ));
            rows
        }),
    )
}

// ── 备份 ────────────────────────────────────────────────────────────────────

fn backup_card(s: &State, p: &Palette, dark: bool) -> El {
    let kit = s.kit(dark);
    let data = s.settings_data.as_ref();
    let prefs = data.map(|d| d.backup_prefs.clone()).unwrap_or_default();
    let backups = data.map(|d| d.backups.as_slice()).unwrap_or(&[]);
    let mut list = col().key("backup-list").w_full();
    for item in backups.iter().take(20) {
        let path = item.file_path.display().to_string();
        let backup_row = row()
            .key(format!("backup-{}", item.filename))
            .w_full()
            .h(34.0)
            .px(SPACE_XL)
            .gap(SPACE_MD)
            .center_y()
            .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
            .child(icon(&icons::HARD_DRIVE, ICON_XS).color(p.muted))
            .child(
                text(item.filename.clone())
                    .font(theme::style(theme::TEXT_SMALL))
                    .color(p.ink)
                    .grow(1.0)
                    .truncate(),
            )
            .child(
                text(format_size(item.file_size as i64))
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.faint),
            )
            .child(
                text(logic::format_local_datetime(item.modified_at * 1000))
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.faint),
            )
            .child(widgets::icon_button_small(
                s,
                p,
                format!("backup-del-{}", item.filename),
                &icons::X,
                "删除备份",
                false,
                move |s: &mut State| s.delete_backup(path.clone()),
            ));
        list = list.child(located_row(s, p, &item.filename, backup_row));
    }
    if backups.is_empty() {
        list = list.child(
            text("暂无本地备份")
                .font(theme::style(theme::TEXT_XS))
                .color(p.faint)
                .px(SPACE_XL)
                .py(SPACE_MD),
        );
    }
    let mut card = settings_card(
        p,
        "全量备份、明文导出与恢复",
        vec![
            setting_row(
                s,
                p,
                "同步前自动备份",
                Some(toggle(
                    p,
                    "backup-auto",
                    prefs.local_backup_enabled,
                    "自动备份",
                    move |s| s.set_backup_auto(!prefs.local_backup_enabled),
                )),
            ),
            setting_row(
                s,
                p,
                "仅保留最新",
                Some(toggle(
                    p,
                    "backup-keep",
                    prefs.keep_latest,
                    "仅保留最新",
                    move |s| s.set_backup_keep_latest(!prefs.keep_latest),
                )),
            ),
            setting_row(
                s,
                p,
                "导出不含已删除行",
                Some(toggle(
                    p,
                    "export-exclude-deleted",
                    s.export_exclude_deleted,
                    "导出不含已删除行",
                    |s: &mut State| s.export_exclude_deleted = !s.export_exclude_deleted,
                )),
            ),
            action_row(
                s,
                p,
                "导出本地备份",
                "生成 .orfullsync 到数据目录 backups/",
                "立即导出",
                |s: &mut State| s.export_backup(false),
            ),
            action_row(
                s,
                p,
                "明文导出 JSON",
                "原生保存对话框；全部可同步表（墓碑按上方开关）",
                "导出",
                |s: &mut State| s.ask_plaintext_export(false),
            ),
            action_row(
                s,
                p,
                "明文导出 CSV",
                "原生保存对话框；导出任务表 CSV",
                "导出",
                |s: &mut State| s.ask_plaintext_export(true),
            ),
            action_row_tx(
                s,
                p,
                "导出 ICS",
                "RFC 5545 VTODO，可导入系统日历",
                "导出",
                |s: &mut State, tx| s.export_ics(tx),
            ),
            action_row_tx(
                s,
                p,
                "导入 CSV / ICS",
                "预览前 50 行，确认后写入本机库",
                "选择文件",
                |s: &mut State, tx| s.pick_csv_file(tx),
            ),
            text_field_row(
                s,
                p,
                "恢复备份",
                TextInput::new(&s.backup_path)
                    .placeholder("备份文件绝对路径 .orfullsync")
                    .width(None)
                    .on_edit(|s: &mut State| &mut s.backup_path)
                    .on_submit(|s: &mut State, _| s.import_backup())
                    .build(kit),
            ),
        ],
    );
    card = card.child(
        col()
            .key("backup-actions")
            .w_full()
            .px(SPACE_XL)
            .py(SPACE_LG)
            .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
            .child(
                row()
                    .gap(SPACE_MD)
                    .child(action_button_tx(
                        p,
                        "backup-pick",
                        "选择备份文件…",
                        false,
                        |s: &mut State, tx: &mut rune::Tx| s.pick_backup_file(tx),
                    ))
                    .child(action_button(
                        p,
                        "backup-import",
                        "从路径恢复",
                        false,
                        |s: &mut State| s.import_backup(),
                    )),
            ),
    );
    card.child(
        col()
            .key("backup-list-card")
            .w_full()
            .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
            .child(
                text("本地备份")
                    .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                    .color(p.muted)
                    .px(SPACE_XL)
                    .py(SPACE_MD),
            )
            .child(list),
    )
}

// ── 数据（云备份 / 自动备份 / 恢复预览） ───────────────────────────────────

/// 恢复预览表计数（Tauri `backup-preview-body` 同口径）：按固定业务表顺序、
/// 仅收录 >0 的表，未知表尾随，输出「中文名 N」。
fn restore_table_counts(counts: &std::collections::BTreeMap<String, usize>) -> Vec<String> {
    const ORDER: [(&str, &str); 11] = [
        ("todo_tasks", "任务"),
        ("todo_projects", "项目"),
        ("todo_subtasks", "子任务"),
        ("todo_labels", "标签"),
        ("todo_task_labels", "标签关联"),
        ("todo_comments", "评论"),
        ("todo_task_relations", "关联"),
        ("todo_reminders", "提醒"),
        ("todo_task_attachments", "附件"),
        ("todo_saved_filters", "筛选器"),
        ("todo_templates", "模板"),
    ];
    let mut out: Vec<String> = ORDER
        .iter()
        .filter_map(|(table, label)| {
            counts
                .get(*table)
                .filter(|count| **count > 0)
                .map(|count| format!("{label} {count}"))
        })
        .collect();
    for (table, count) in counts {
        if *count > 0 && !ORDER.iter().any(|(known, _)| known == table) {
            out.push(format!("{table} {count}"));
        }
    }
    out
}

fn backup_step_button(
    p: &Palette,
    key: impl Into<String>,
    label: &'static str,
    symbol: &'static str,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    el().key(key.into())
        .role("button")
        .label(label)
        .help(label)
        .focusable(true)
        .size(28.0, 28.0)
        .center()
        .radius(RADIUS)
        .border(1.0, p.stroke)
        .fill(p.control)
        .hover(p.control_hover)
        .press(p.press)
        .on_press(on_press)
        .child(
            text(symbol)
                .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                .color(p.muted),
        )
}

#[allow(clippy::too_many_arguments)]
fn backup_stepper(
    p: &Palette,
    key: &'static str,
    field: u8,
    value: i64,
    min: i64,
    max: i64,
    unit: &'static str,
) -> El {
    row()
        .key(format!("backup-{key}"))
        .gap(SPACE_SM)
        .center_y()
        .child(backup_step_button(
            p,
            format!("backup-{key}-dec"),
            "减少",
            "−",
            move |s: &mut State| s.set_backup_schedule_field(field, (value - 1).max(min)),
        ))
        .child(
            text(format!("{value} {unit}"))
                .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                .color(p.ink)
                .w(64.0)
                .center(),
        )
        .child(backup_step_button(
            p,
            format!("backup-{key}-inc"),
            "增加",
            "+",
            move |s: &mut State| s.set_backup_schedule_field(field, (value + 1).min(max)),
        ))
}

fn data_card(s: &State, p: &Palette, dark: bool) -> El {
    let kit = s.kit(dark);
    let data = s.settings_data.as_ref();
    let prefs = data.map(|d| d.backup_prefs.clone()).unwrap_or_default();
    use orbit_core::full_sync_backup::backup_prefs::ScheduleType;
    let schedule_kind = match prefs.schedule_type {
        ScheduleType::Off => 0u8,
        ScheduleType::Hourly => 1,
        ScheduleType::Daily => 2,
        ScheduleType::Weekly => 3,
        ScheduleType::Monthly => 4,
        ScheduleType::Yearly => 5,
    };
    let mut schedule = row().key("backup-schedule").gap(SPACE_XS);
    for (label, kind) in [
        ("关闭", 0u8),
        ("每小时", 1),
        ("每天", 2),
        ("每周", 3),
        ("每月", 4),
        ("每年", 5),
    ] {
        let on = schedule_kind == kind;
        schedule = schedule.child(
            el().key(format!("backup-schedule-{kind}"))
                .role("button")
                .label(label)
                .checked(on)
                .focusable(true)
                .h(28.0)
                .px(SPACE_LG)
                .center()
                .radius(RADIUS)
                .fill(if on { p.accent_soft() } else { p.control })
                .hover(p.hover)
                .press(p.press)
                .on_press(move |s: &mut State| s.set_backup_schedule(kind))
                .child(
                    text(label)
                        .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                        .color(if on { p.accent } else { p.muted }),
                ),
        );
    }
    let mut schedule_rows: Vec<El> = Vec::new();
    schedule_rows.push(setting_row(
        s,
        p,
        "自动备份",
        Some(row().gap(SPACE_XS).child(schedule)),
    ));
    match schedule_kind {
        1 => schedule_rows.push(setting_row(
            s,
            p,
            "调度分钟",
            Some(backup_stepper(
                p,
                "minute",
                0,
                prefs.schedule_minute as i64,
                0,
                59,
                "分",
            )),
        )),
        3 => schedule_rows.push(setting_row(
            s,
            p,
            "星期",
            Some(widgets::segmented::<State>(
                p,
                "backup-weekday",
                &["日", "一", "二", "三", "四", "五", "六"],
                (prefs.schedule_weekday as usize).min(6),
                |s: &mut State, index| s.set_backup_schedule_field(1, index as i64),
            )),
        )),
        4 => schedule_rows.push(setting_row(
            s,
            p,
            "每月日期",
            Some(backup_stepper(
                p,
                "day",
                2,
                prefs.schedule_day_of_month as i64,
                1,
                28,
                "日",
            )),
        )),
        5 => {
            schedule_rows.push(setting_row(
                s,
                p,
                "月份",
                Some(backup_stepper(
                    p,
                    "month",
                    3,
                    prefs.schedule_month as i64,
                    1,
                    12,
                    "月",
                )),
            ));
            schedule_rows.push(setting_row(
                s,
                p,
                "每月日期",
                Some(backup_stepper(
                    p,
                    "day",
                    2,
                    prefs.schedule_day_of_month as i64,
                    1,
                    28,
                    "日",
                )),
            ));
        }
        _ => {}
    }
    if schedule_kind != 0 && schedule_kind != 1 {
        schedule_rows.push(text_field_row(
            s,
            p,
            "备份时刻",
            TextInput::new(&s.backup_time_input)
                .placeholder("HH:mm")
                .width(None)
                .on_edit(|s: &mut State| &mut s.backup_time_input)
                .on_submit(|s: &mut State, _| s.save_backup_time())
                .build(kit),
        ));
        schedule_rows.push(action_row(
            s,
            p,
            "保存时刻",
            "仅每天/每周/每月/每年档位生效",
            "保存",
            |s: &mut State| s.save_backup_time(),
        ));
    }

    let next_text = if prefs.next_backup_at > 0 {
        logic::format_local_datetime(prefs.next_backup_at * 1000)
    } else {
        "未排期".to_string()
    };
    let last_text = if prefs.last_backup_at > 0 {
        logic::format_local_datetime(prefs.last_backup_at * 1000)
    } else {
        "尚无".to_string()
    };

    let mut local_list = col().key("backup-list").w_full();
    for item in data
        .map(|d| d.backups.as_slice())
        .unwrap_or(&[])
        .iter()
        .take(20)
    {
        let path = item.file_path.display().to_string();
        let path_for_delete = path.clone();
        let label = item.filename.clone();
        local_list = local_list.child(
            row()
                .key(format!("backup-{}", item.filename))
                .w_full()
                .min_h(38.0)
                .px(SPACE_XL)
                .gap(SPACE_MD)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
                .child(icon(&icons::HARD_DRIVE, ICON_XS).color(p.muted))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text(item.filename.clone())
                                .font(theme::style(theme::TEXT_SMALL))
                                .color(p.ink)
                                .truncate(),
                        )
                        .child(
                            text(format!(
                                "{} · {}",
                                format_size(item.file_size as i64),
                                logic::format_local_datetime(item.modified_at * 1000)
                            ))
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.faint),
                        ),
                )
                .child(action_button(
                    p,
                    "backup-restore",
                    "恢复",
                    false,
                    move |s| {
                        s.preview_local_backup(
                            std::path::PathBuf::from(path.clone()),
                            label.clone(),
                        )
                    },
                ))
                .child(widgets::icon_button_small(
                    s,
                    p,
                    format!("backup-del-{}", item.filename),
                    &icons::X,
                    "删除备份",
                    false,
                    move |s: &mut State| s.delete_backup(path_for_delete.clone()),
                )),
        );
    }
    if local_list_placeholder(data) {
        local_list = local_list.child(
            text("还没有本地备份")
                .font(theme::style(theme::TEXT_XS))
                .color(p.faint)
                .px(SPACE_XL)
                .py(SPACE_MD),
        );
    }

    let mut card = settings_card(
        p,
        "全量备份包含业务数据与附件清单；自动备份由宿主 60s 调度器执行，恢复会覆盖当前数据。",
        {
            // 数据目录 / 开机自启（原外观页，GPUI 归「数据」分区）。
            let mut rows = vec![
                action_row(
                    s,
                    p,
                    "数据目录",
                    s.data_dir.display().to_string(),
                    "打开目录",
                    |s: &mut State| s.open_data_dir(),
                ),
                setting_row(
                    s,
                    p,
                    "开机自启",
                    Some(toggle(
                        p,
                        "pref-autostart",
                        s.autostart,
                        "开机自启",
                        |s| s.set_autostart(!s.autostart),
                    )),
                ),
            ];
            rows.extend(schedule_rows);
            rows.extend(vec![
                setting_row(
                    s,
                    p,
                    "仅保留最新一份",
                    Some(toggle(
                        p,
                        "backup-keep",
                        prefs.keep_latest,
                        "仅保留最新",
                        move |s| s.set_backup_pref(0, !prefs.keep_latest),
                    )),
                ),
                setting_row(
                    s,
                    p,
                    "本地副本",
                    Some(toggle(
                        p,
                        "backup-local",
                        prefs.local_backup_enabled,
                        "本地副本",
                        move |s| s.set_backup_pref(1, !prefs.local_backup_enabled),
                    )),
                ),
                setting_row(
                    s,
                    p,
                    "云端副本",
                    Some(toggle(
                        p,
                        "backup-cloud",
                        prefs.cloud_backup_enabled,
                        "云端副本",
                        move |s| s.set_backup_pref(2, !prefs.cloud_backup_enabled),
                    )),
                ),
                setting_row(s, p, "下次备份", Some(info_text(p, next_text))),
                setting_row(s, p, "上次备份", Some(info_text(p, last_text))),
                action_row(
                    s,
                    p,
                    "立即导出本地备份",
                    "生成 .orfullsync 到数据目录 backups/",
                    "导出",
                    |s: &mut State| s.export_backup(false),
                ),
                action_row(
                    s,
                    p,
                    "导出并上传云端",
                    "需要先在同步分区解锁同步密码",
                    "导出",
                    |s: &mut State| s.export_backup(true),
                ),
                text_field_row(
                    s,
                    p,
                    "从路径恢复",
                    TextInput::new(&s.backup_path)
                        .placeholder("备份文件绝对路径 .orfullsync")
                        .width(None)
                        .on_edit(|s: &mut State| &mut s.backup_path)
                        .on_submit(|s: &mut State, _| s.import_backup())
                        .build(kit),
                ),
            ]);
            rows
        },
    );
    card = card.child(
        col()
            .key("backup-list-card")
            .w_full()
            .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
            .child(
                text("本地备份")
                    .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                    .color(p.muted)
                    .px(SPACE_XL)
                    .py(SPACE_MD),
            )
            .child(local_list),
    );

    // 云端备份（仅配置了云同步时显示；展开/收起走折叠原语，避免瞬时出现/消失）
    let has_sync = data.and_then(|d| d.sync_config.as_ref()).is_some();
    let cloud_block = {
        let mut cloud_list = col().key("cloud-backup-list").w_full();
        if s.cloud_backups_loading {
            cloud_list = cloud_list.child(
                row()
                    .key("cloud-backups-loading")
                    .px(SPACE_XL)
                    .py(SPACE_MD)
                    .gap(SPACE_SM)
                    .center_y()
                    .child(widgets::ring_spinner(p, s.spinner_phase(), 14.0))
                    .child(
                        text("加载中…")
                            .font(theme::style(theme::TEXT_XS))
                            .color(p.faint),
                    ),
            );
        } else if let Some(error) = &s.cloud_backups_error {
            cloud_list = cloud_list.child(
                text(format!("读取云端备份列表失败：{error}"))
                    .font(theme::style(theme::TEXT_XS))
                    .color(p.danger)
                    .px(SPACE_XL)
                    .py(SPACE_MD)
                    .wrap(),
            );
        } else {
            for entry in data.map(|d| d.cloud_backups.as_slice()).unwrap_or(&[]) {
                let path = entry.cloud_path.clone();
                let label = entry.name.clone();
                let cloud_row = row()
                    .key(format!("cloud-backup-{}", entry.name))
                    .w_full()
                    .min_h(38.0)
                    .px(SPACE_XL)
                    .gap(SPACE_MD)
                    .center_y()
                    .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
                    .child(icon(&icons::CLOUD, ICON_XS).color(p.muted))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(1.0)
                            .child(
                                text(entry.name.clone())
                                    .font(theme::style(theme::TEXT_SMALL))
                                    .color(p.ink)
                                    .truncate(),
                            )
                            .child(
                                text(format!(
                                    "{} · {}",
                                    format_size(entry.size_bytes as i64),
                                    logic::format_local_datetime(entry.modified_at)
                                ))
                                .font(theme::style(theme::TEXT_CAPTION))
                                .color(p.faint),
                            ),
                    )
                    .child(action_button(
                        p,
                        "cloud-restore",
                        "恢复",
                        false,
                        move |s| s.preview_cloud_backup(path.clone(), label.clone()),
                    ));
                cloud_list = cloud_list.child(located_row(s, p, &entry.name, cloud_row));
            }
            if data.map(|d| d.cloud_backups.is_empty()).unwrap_or(true) {
                cloud_list = cloud_list.child(
                    text("云端暂无备份")
                        .font(theme::style(theme::TEXT_XS))
                        .color(p.faint)
                        .px(SPACE_XL)
                        .py(SPACE_MD),
                );
            }
        }
        col()
            .key("cloud-backup-card")
            .w_full()
            .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
            .child(
                row()
                    .w_full()
                    .px(SPACE_XL)
                    .py(SPACE_MD)
                    .center_y()
                    .child(
                        text("云端备份")
                            .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                            .color(p.muted)
                            .grow(1.0),
                    )
                    .child(action_button(p, "cloud-refresh", "刷新", false, |s| {
                        s.refresh_cloud_backups()
                    })),
            )
            .child(cloud_list)
    };
    card = card.child(fold_block(
        s,
        "cloud-backup-card",
        has_sync,
        stagger_s(0),
        cloud_block,
    ));

    // 恢复确认：pending_restore 清除后仍用上一份预览播折叠收场（不然内容瞬灭只剩空白收缩）。
    let restore_pending = s
        .pending_restore
        .as_ref()
        .or(s.pending_restore_last.as_ref());
    let restore_block = if let Some(pending) = restore_pending {
        let mismatch = if pending.preview.schema_mismatch {
            format!(
                " · schema 不一致（备份 {} / 当前 {}），确认后强制导入",
                pending.preview.manifest.schema_version, pending.preview.current_schema_version
            )
        } else {
            String::new()
        };
        col()
            .key("restore-confirm-body")
            .w_full()
            .gap(SPACE_SM)
            .px(SPACE_XL)
            .py(SPACE_LG)
            .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
            .child(
                text(format!(
                    "确认用「{}」覆盖当前数据？此操作不可撤销。",
                    pending.label
                ))
                .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                .color(p.danger),
            )
            .child(
                text(format!(
                    "备份 v{} · {} · 任务 {}（存活 {} / 完成 {} / 墓碑 {}）{}",
                    pending.preview.manifest.app_version,
                    logic::format_local_datetime(pending.preview.manifest.created_at_ts * 1000),
                    pending.preview.task_stats.total,
                    pending.preview.task_stats.alive,
                    pending.preview.task_stats.done,
                    pending.preview.task_stats.deleted,
                    mismatch
                ))
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.faint),
            )
            .child({
                let chips = restore_table_counts(&pending.preview.manifest.table_counts);
                if chips.is_empty() {
                    el().key("restore-table-counts-empty")
                } else {
                    let mut grid = col().key("restore-table-counts").w_full().gap(SPACE_XS);
                    for chunk in chips.chunks(5) {
                        let mut row_chips = row().gap(SPACE_XS);
                        for chip in chunk {
                            row_chips = row_chips.child(widgets::neutral_chip(p, chip.clone()));
                        }
                        grid = grid.child(row_chips);
                    }
                    grid
                }
            })
            .child({
                let samples = &pending.preview.sample_tasks;
                if samples.is_empty() {
                    el().key("restore-sample-empty").child(
                        text("备份内没有可预览的任务样例")
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.faint),
                    )
                } else {
                    let mut list = col().key("restore-sample-tasks").w_full().gap(2.0);
                    for (index, task) in samples.iter().take(10).enumerate() {
                        let status = if task.done || task.status == "done" {
                            "已完成"
                        } else if task.status == "doing" {
                            "进行中"
                        } else {
                            "待办"
                        };
                        let priority = match task.priority {
                            1 => "低",
                            2 => "中",
                            3 => "高",
                            4 => "紧急",
                            5 => "立即处理",
                            _ => "",
                        };
                        let mut meta: Vec<String> = vec![
                            status.to_string(),
                            task.due_date
                                .map(logic::format_local_date)
                                .unwrap_or_else(|| "无截止".to_string()),
                        ];
                        if !priority.is_empty() {
                            meta.push(format!("优先级 {priority}"));
                        }
                        if let Some(project) = &task.project {
                            meta.push(project.clone());
                        }
                        if task.is_deleted {
                            meta.push("墓碑".to_string());
                        }
                        list = list.child(
                            row()
                                .key(format!("restore-sample-{index}"))
                                .w_full()
                                .min_h(22.0)
                                .gap(SPACE_SM)
                                .center_y()
                                .child(
                                    text(task.title.clone())
                                        .font(theme::style(theme::TEXT_CAPTION))
                                        .color(p.ink)
                                        .grow(1.0)
                                        .truncate(),
                                )
                                .child(
                                    text(meta.join(" · "))
                                        .font(theme::style(theme::TEXT_CAPTION))
                                        .color(p.faint)
                                        .truncate(),
                                ),
                        );
                    }
                    col()
                        .key("restore-sample")
                        .w_full()
                        .gap(SPACE_XS)
                        .child(
                            text(format!("任务样例（前 {} 条）", samples.len().min(10)))
                                .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                                .color(p.muted),
                        )
                        .child(list)
                }
            })
            .child(
                row()
                    .gap(SPACE_MD)
                    .justify_end()
                    .child(action_button(p, "restore-cancel", "取消", false, |s| {
                        s.pending_restore = None
                    }))
                    .child(action_button(
                        p,
                        "restore-confirm",
                        if s.restore_confirming {
                            "恢复中…"
                        } else if pending.preview.schema_mismatch {
                            "强制恢复…"
                        } else {
                            "确认恢复"
                        },
                        true,
                        |s| {
                            if s.restore_confirming {
                                return;
                            }
                            let mismatch = s
                                .pending_restore
                                .as_ref()
                                .is_some_and(|pending| pending.preview.schema_mismatch);
                            if mismatch {
                                s.ask_danger(
                                    "restore",
                                    "版本不一致仍要恢复",
                                    "备份 schema 版本与当前应用不同，忽略差异强制恢复可能导致部分字段丢失或展示异常；此操作不可撤销。",
                                    "仍要恢复",
                                )
                            } else {
                                s.ask_danger(
                                    "restore",
                                    "恢复备份",
                                    "将用备份内容覆盖本机现有数据；恢复前建议先导出当前数据。",
                                    "确认恢复",
                                )
                            }
                        },
                    )),
            )
    } else {
        col().key("restore-confirm-body").w_full()
    };
    card = card.child(fold_block(
        s,
        "restore-confirm",
        s.pending_restore.is_some(),
        stagger_s(1),
        restore_block,
    ));
    card
}

fn local_list_placeholder(data: Option<&crate::service::SettingsData>) -> bool {
    data.map(|d| d.backups.is_empty()).unwrap_or(true)
}

// ── 冲突记录 ────────────────────────────────────────────────────────────────

fn conflicts_card(s: &State, p: &Palette) -> El {
    let all = s
        .settings_data
        .as_ref()
        .map(|d| d.conflicts.as_slice())
        .unwrap_or(&[]);
    let pending = all
        .iter()
        .filter(|conflict| conflict.resolution == "unresolved")
        .count()
        .max(
            s.settings_data
                .as_ref()
                .map(|d| d.conflict_unresolved_count.max(0) as usize)
                .unwrap_or(0),
        );
    let rows: Vec<_> = all
        .iter()
        .filter(|conflict| !s.conflict_pending_only || conflict.resolution == "unresolved")
        .collect();

    let mut list = col().key("conflict-list").w_full();
    if rows.is_empty() {
        list = list.child(
            text("没有冲突记录")
                .font(theme::style(theme::TEXT_XS))
                .color(p.faint)
                .px(SPACE_XL)
                .py(SPACE_MD),
        );
    }
    for conflict in rows {
        let id = conflict.id;
        let expanded = s.conflict_expanded == Some(id);
        let unresolved = conflict.resolution == "unresolved";
        let status = match conflict.resolution.as_str() {
            "restored" => "已恢复",
            "dismissed" => "已忽略",
            _ => "待处理",
        };
        let mut line = row()
            .key(format!("conflict-{id}"))
            .w_full()
            .min_h(44.0)
            .px(SPACE_XL)
            .gap(SPACE_MD)
            .center_y()
            .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
            .child(icon(&icons::TRIANGLE_ALERT, ICON_SM).color(if unresolved {
                p.warn
            } else {
                p.faint
            }))
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .child(
                        text(format!(
                            "{} · {}",
                            conflict_table_label(&conflict.table_name),
                            conflict.record_title
                        ))
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(p.ink)
                        .truncate(),
                    )
                    .child(
                        text(format!(
                            "{} · {}",
                            status,
                            logic::format_local_datetime(conflict.created_at)
                        ))
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                    ),
            );
        if let Some((confirm_id, restore)) = s.conflict_confirm
            && confirm_id == id
        {
            line = line
                .child(action_button(p, "conflict-cancel", "取消", false, |s| {
                    s.conflict_confirm = None
                }))
                .child(action_button(
                    p,
                    "conflict-confirm",
                    if restore {
                        "确认恢复"
                    } else {
                        "确认忽略"
                    },
                    true,
                    move |s| {
                        if restore {
                            s.restore_conflict(id)
                        } else {
                            s.dismiss_conflict(id)
                        }
                    },
                ));
        } else {
            if unresolved {
                line = line
                    .child(action_button(
                        p,
                        "conflict-restore",
                        "恢复",
                        false,
                        move |s| s.conflict_confirm = Some((id, true)),
                    ))
                    .child(action_button(
                        p,
                        "conflict-dismiss",
                        "忽略",
                        false,
                        move |s| s.conflict_confirm = Some((id, false)),
                    ));
            }
            line = line.child(action_button(
                p,
                "conflict-expand",
                if expanded { "收起" } else { "详情" },
                false,
                move |s| s.conflict_expanded = if expanded { None } else { Some(id) },
            ));
        }
        list = list.child(line);
        if expanded {
            // 逐字段差异表（Tauri `diffFields` 三列：字段 / 当前胜方 / 被覆盖败方）；
            // 载荷损坏时明确提示，不把空差异当成「无改动」。
            let winner_side = if conflict.winner_side == "local" {
                "本端"
            } else {
                "他端"
            };
            let loser_side = if conflict.loser_side == "local" {
                "本端"
            } else {
                "他端"
            };
            let mut detail = col()
                .key(format!("conflict-detail-{id}"))
                .w_full()
                .gap(SPACE_XS)
                .px(SPACE_XL)
                .py(SPACE_MD)
                .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
                .fill(p.hover)
                .child(
                    row()
                        .w_full()
                        .gap(SPACE_MD)
                        .child(
                            text("字段")
                                .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                                .color(p.muted)
                                .w(112.0),
                        )
                        .child(
                            text(format!("当前（胜方 · {winner_side}）"))
                                .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                                .color(p.muted)
                                .grow(1.0),
                        )
                        .child(
                            text(format!("被覆盖（败方 · {loser_side}）"))
                                .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                                .color(p.muted)
                                .grow(1.0),
                        ),
                );
            match logic::conflict_diff(&conflict.loser_payload, &conflict.winner_payload) {
                None => {
                    detail = detail.child(
                        text("载荷损坏，无法比较字段。")
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.danger),
                    );
                }
                Some(diffs) if diffs.is_empty() => {
                    detail = detail.child(
                        text("两侧业务字段无可见差异（差异可能只存在于记录元数据）。")
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.faint),
                    );
                }
                Some(diffs) => {
                    for diff in diffs {
                        detail = detail.child(
                            row()
                                .w_full()
                                .gap(SPACE_MD)
                                .items_start()
                                .child(
                                    text(diff.label)
                                        .font(theme::style(theme::TEXT_CAPTION))
                                        .color(p.muted)
                                        .w(112.0)
                                        .truncate(),
                                )
                                .child(
                                    text(diff.winner)
                                        .font(theme::style(theme::TEXT_CAPTION))
                                        .color(p.ink)
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .wrap(),
                                )
                                .child(
                                    text(diff.loser)
                                        .font(theme::style(theme::TEXT_CAPTION))
                                        .color(p.warn)
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .wrap(),
                                ),
                        );
                    }
                }
            }
            list = list.child(detail);
        }
    }

    let mut card = settings_card(
        p,
        "多端同时修改同一条数据时，本机保留被覆盖的那一版；可恢复为败方版本。仅存本机，不随云同步。",
        vec![
            setting_row(
                s,
                p,
                "筛选",
                Some(
                    row()
                        .gap(SPACE_XS)
                        .child(action_button(
                            p,
                            "conflict-filter-pending",
                            "待处理",
                            s.conflict_pending_only,
                            |s| s.conflict_pending_only = true,
                        ))
                        .child(action_button(
                            p,
                            "conflict-filter-all",
                            "全部",
                            !s.conflict_pending_only,
                            |s| s.conflict_pending_only = false,
                        ))
                        .child(
                            text(format!("待处理 {pending} / 全部 {}", all.len()))
                                .font(theme::style(theme::TEXT_CAPTION))
                                .color(p.faint),
                        ),
                ),
            ),
            list,
        ],
    );
    if !s.conflict_clear_confirm {
        card = card.child(
            row()
                .w_full()
                .justify_end()
                .px(SPACE_XL)
                .py(SPACE_LG)
                .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
                .child(action_button(
                    p,
                    "conflict-clear",
                    "清空记录",
                    false,
                    |s| s.conflict_clear_confirm = true,
                )),
        );
    }
    let clear_confirm_block = row()
        .w_full()
        .gap(SPACE_MD)
        .justify_end()
        .px(SPACE_XL)
        .py(SPACE_LG)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
        .child(
            text("只删除本地留档，不影响业务数据")
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.faint)
                .grow(1.0),
        )
        .child(action_button(
            p,
            "conflict-clear-cancel",
            "取消",
            false,
            |s| s.conflict_clear_confirm = false,
        ))
        .child(action_button(
            p,
            "conflict-clear-confirm",
            "确认清空",
            true,
            |s| s.clear_conflicts(),
        ));
    card = card.child(fold_block(
        s,
        "conflict-clear-confirm",
        s.conflict_clear_confirm,
        stagger_s(0),
        clear_confirm_block,
    ));
    card
}

fn conflict_table_label(table: &str) -> &str {
    match table {
        "todo_projects" => "项目",
        "todo_tasks" => "任务",
        "todo_subtasks" => "子任务",
        "todo_labels" => "标签",
        "todo_task_labels" => "任务标签",
        "todo_comments" => "评论",
        "todo_task_relations" => "任务关系",
        "todo_reminders" => "提醒",
        "todo_task_attachments" => "附件关联",
        "todo_saved_filters" => "筛选器",
        "todo_templates" => "任务模板",
        other => other,
    }
}

// ── 模板 ────────────────────────────────────────────────────────────────────

fn template_card(s: &State, p: &Palette, dark: bool) -> El {
    let kit = s.kit(dark);
    let templates = s
        .snapshot
        .as_ref()
        .map(|snap| snap.templates.as_slice())
        .unwrap_or(&[]);
    let mut list = col().key("template-list").w_full();
    for template in templates {
        let id = template.id;
        let name = template.name.clone();
        let summary = template_summary(&template.payload);
        let confirming = s.template_editor.confirm_delete == Some(id);
        let locate_label = template.name.clone();
        let mut row_ = row()
            .key(format!("template-{id}"))
            .w_full()
            .min_h(44.0)
            .px(SPACE_XL)
            .gap(SPACE_MD)
            .center_y()
            .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
            .child(icon(&icons::COPY, ICON_SM).color(p.muted))
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .child(
                        text(name)
                            .font(theme::style(theme::TEXT_SMALL))
                            .color(p.ink)
                            .truncate(),
                    )
                    .child(
                        text(summary)
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.faint)
                            .truncate(),
                    ),
            );
        if confirming {
            row_ = row_
                .child(
                    text("删除后不可恢复")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.danger),
                )
                .child(action_button(
                    p,
                    "template-cancel-delete",
                    "取消",
                    false,
                    |s| {
                        s.template_editor.confirm_delete = None;
                    },
                ))
                .child(action_button(
                    p,
                    "template-confirm-delete",
                    "确认删除",
                    true,
                    move |s| s.delete_template(id),
                ));
        } else {
            row_ = row_
                .child(action_button_tx(
                    p,
                    "template-apply",
                    "新建任务",
                    false,
                    move |s, tx| s.apply_template(id, tx),
                ))
                .child(action_button(
                    p,
                    "template-edit",
                    "编辑",
                    false,
                    move |s| s.open_template_editor(Some(id)),
                ))
                .child(widgets::icon_button_small(
                    s,
                    p,
                    format!("template-del-{id}"),
                    &icons::X,
                    "删除模板",
                    false,
                    move |s: &mut State| s.template_editor.confirm_delete = Some(id),
                ));
        }
        list = list.child(located_row(s, p, &locate_label, row_));
    }
    if templates.is_empty() {
        list = list.child(
            text("还没有任务模板。新建一个，把常用任务骨架存下来。")
                .font(theme::style(theme::TEXT_XS))
                .color(p.faint)
                .px(SPACE_XL)
                .py(SPACE_MD),
        );
    }
    let mut card = settings_card(
        p,
        "模板是自包含 JSON（标题 / 备注 / 优先级 / 截止偏移 / 子任务），不引用项目与标签 id。",
        vec![list],
    );
    card = card.child(
        row()
            .key("template-actions")
            .w_full()
            .px(SPACE_XL)
            .py(SPACE_LG)
            .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
            .child(action_button(
                p,
                "template-new",
                "新建模板",
                false,
                |s: &mut State| s.open_template_editor(None),
            )),
    );
    card = card.child(fold_block(
        s,
        "template-editor",
        s.template_editor.open,
        stagger_s(0),
        template_editor(p, s, kit),
    ));
    card
}

/// 模板 payload 摘要（与 GPUI `template_summary` 同文案）。
fn template_summary(payload: &str) -> String {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(payload) else {
        return "（模板内容无法解析）".to_string();
    };
    let Some(object) = value.as_object() else {
        return "（模板内容无法解析）".to_string();
    };
    let mut parts = Vec::new();
    if let Some(title) = object.get("title").and_then(|value| value.as_str())
        && !title.trim().is_empty()
    {
        parts.push(format!("标题：{title}"));
    }
    if let Some(priority) = object.get("priority").and_then(|value| value.as_i64()) {
        parts.push(format!("优先级 {priority}"));
    }
    if let Some(offset) = object
        .get("due_offset_days")
        .and_then(|value| value.as_i64())
    {
        parts.push(format!("截止偏移 {offset} 天"));
    }
    if let Some(subtasks) = object.get("subtasks").and_then(|value| value.as_array())
        && !subtasks.is_empty()
    {
        parts.push(format!("{} 条子任务", subtasks.len()));
    }
    if parts.is_empty() {
        "（空模板）".to_string()
    } else {
        parts.join(" · ")
    }
}

/// 模板结构化编辑器（设置「模板」分区内联展开）。
fn template_editor(p: &Palette, s: &State, kit: &rune_kit::Kit) -> El {
    use rune_kit::TextArea;

    let editor = &s.template_editor;
    let mut priorities = row().key("template-priority").gap(SPACE_XS);
    for priority in 0..=5 {
        let on = editor.priority == priority;
        priorities = priorities.child(
            el().key(format!("template-priority-{priority}"))
                .role("button")
                .label(crate::logic::PRIORITY_LABELS[priority as usize])
                .checked(on)
                .focusable(true)
                .h(24.0)
                .px(SPACE_MD)
                .center()
                .radius(RADIUS)
                .fill(if on { p.accent_soft() } else { p.control })
                .hover(p.hover)
                .press(p.press)
                .on_press(move |s: &mut State| s.template_editor.priority = priority)
                .child(
                    text(crate::logic::PRIORITY_LABELS[priority as usize])
                        .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                        .color(if on { p.accent } else { p.muted }),
                ),
        );
    }
    let mut column = col()
        .key("template-editor")
        .w_full()
        .px(SPACE_XL)
        .py(SPACE_LG)
        .gap(SPACE_MD)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
        .child(
            row()
                .gap(SPACE_MD)
                .center_y()
                .child(
                    text(if editor.edit_id.is_some() {
                        "编辑模板"
                    } else {
                        "新建模板"
                    })
                    .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                    .color(p.ink),
                )
                .child(
                    text("只保存有值字段；空字符串不会写进 payload。")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                ),
        );
    if let Some(message) = &editor.message {
        column = column.child(
            text(message.clone())
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.danger),
        );
    }
    column = column
        .child(text_field_row(
            s,
            p,
            "名称",
            TextInput::new(&editor.name)
                .placeholder("如：周报")
                .width(None)
                .on_edit(|s: &mut State| &mut s.template_editor.name)
                .build(kit),
        ))
        .child(text_field_row(
            s,
            p,
            "标题",
            TextInput::new(&editor.title)
                .placeholder("任务标题")
                .width(None)
                .on_edit(|s: &mut State| &mut s.template_editor.title)
                .build(kit),
        ))
        .child(text_field_row(
            s,
            p,
            "备注",
            TextArea::new(&editor.notes)
                .placeholder("任务备注（可选）")
                .width(None)
                .auto_grow(2, 4)
                .on_edit(|s: &mut State| &mut s.template_editor.notes)
                .build(kit),
        ))
        .child(
            row()
                .gap(SPACE_LG)
                .center_y()
                .child(
                    text("优先级")
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(p.muted)
                        .w(132.0),
                )
                .child(priorities),
        )
        .child(text_field_row(
            s,
            p,
            "截止偏移",
            TextInput::new(&editor.due_offset)
                .placeholder("天（可正可负，套用时按今天加减）")
                .width(None)
                .on_edit(|s: &mut State| &mut s.template_editor.due_offset)
                .build(kit),
        ))
        .child(text_field_row(
            s,
            p,
            "子任务",
            TextArea::new(&editor.subtasks)
                .placeholder("每行一个子任务")
                .width(None)
                .auto_grow(2, 5)
                .on_edit(|s: &mut State| &mut s.template_editor.subtasks)
                .build(kit),
        ))
        .child(
            row()
                .gap(SPACE_MD)
                .justify_end()
                .child(action_button(p, "template-cancel", "取消", false, |s| {
                    s.close_template_editor()
                }))
                .child(action_button(p, "template-save", "保存", true, |s| {
                    s.save_template_editor()
                })),
        );
    column
}

// ── 快捷键 ──────────────────────────────────────────────────────────────────

fn shortcut_card(s: &State, p: &Palette) -> El {
    let mut children: Vec<El> = Vec::new();
    for (group_index, (title, rows)) in crate::state::SHORTCUT_GROUPS.iter().enumerate() {
        children.push(
            el().key(format!("shortcut-group-{group_index}"))
                .w_full()
                .px(SPACE_XL)
                .pt(SPACE_MD)
                .pb(SPACE_XS)
                .child(
                    text(*title)
                        .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                        .color(p.muted),
                ),
        );
        for (keys, label) in *rows {
            let action = text(*label)
                .font(theme::style(theme::TEXT_UI))
                .color(p.ink)
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .truncate();
            let body = if settings_compact_rows() {
                col()
                    .key(format!("setting-{label}"))
                    .w_full()
                    .px(SPACE_XL)
                    .py(SPACE_MD)
                    .gap(SPACE_SM)
                    .child(
                        row().w_full().child(
                            row()
                                .w(128.0)
                                .shrink()
                                .clip_x()
                                .child(widgets::kbd(p, keys)),
                        ),
                    )
                    .child(action.w_full())
            } else {
                row_frame(p, true)
                    .key(format!("setting-{label}"))
                    .child(
                        row()
                            .w(128.0)
                            .shrink()
                            .clip_x()
                            .child(widgets::kbd(p, keys)),
                    )
                    .child(action)
            };
            children.push(located_row(s, p, label, body));
        }
    }
    settings_card(p, "键盘操作一览", children)
}

// ── 诊断 ────────────────────────────────────────────────────────────────────

fn diagnostics_card(s: &State, p: &Palette) -> El {
    let diagnostics = s
        .settings_data
        .as_ref()
        .and_then(|d| d.diagnostics.as_ref());
    let mut rows = vec![setting_row(
        s,
        p,
        "运行环境",
        Some(info_text(
            p,
            format!(
                "{} {} · 循迹 v{} · Rune dev 6346b81f",
                std::env::consts::OS,
                std::env::consts::ARCH,
                env!("CARGO_PKG_VERSION")
            ),
        )),
    )];
    let device_id = orbit_core::context::get_device_id()
        .map(str::to_string)
        .unwrap_or_else(|_| "—".to_string());
    let device_copy = device_id.clone();
    rows.push(action_row_tx(
        s,
        p,
        "设备标识",
        device_id,
        "复制",
        move |s: &mut State, tx: &mut rune::Tx| {
            if device_copy != "—" {
                tx.copy(device_copy.clone());
                s.push_toast("设备标识已复制", None, crate::state::ToastKind::Success);
            }
        },
    ));
    rows.push(setting_row(
        s,
        p,
        "数据库体积",
        Some(info_text(
            p,
            diagnostics
                .map(|d| format_size(d.db_size_bytes))
                .unwrap_or_else(|| "—".to_string()),
        )),
    ));
    rows.push(setting_row(
        s,
        p,
        "附件缓存",
        Some(info_text(
            p,
            diagnostics
                .map(|d| {
                    format!(
                        "{}（{} 个文件）",
                        format_size(d.attachment_cache_bytes),
                        d.attachment_cache_files
                    )
                })
                .unwrap_or_else(|| "—".to_string()),
        )),
    ));
    rows.push(setting_row(
        s,
        p,
        "墓碑行",
        Some(info_text(
            p,
            diagnostics
                .map(|d| d.tombstone_rows.to_string())
                .unwrap_or_else(|| "—".to_string()),
        )),
    ));
    if let Some(diagnostics) = diagnostics {
        let mut tables = diagnostics.table_rows.clone();
        tables.sort_by_key(|row| std::cmp::Reverse(row.rows));
        for table in tables.into_iter().take(8) {
            rows.push(setting_row(
                s,
                p,
                &table.table,
                Some(info_text(p, table.rows.to_string())),
            ));
        }
    }
    // 日志清单（Tauri 诊断同口径）：目录可打开，文件按修改时间倒序、截断 20。
    rows.push(action_row(
        s,
        p,
        "日志清单",
        if s.log_overview.is_some() {
            "进入分区时已重采；点此再次刷新".to_string()
        } else {
            "读取目录中…".to_string()
        },
        "刷新",
        |s: &mut State| s.load_log_overview(),
    ));
    if let Some(logs) = &s.log_overview {
        if !logs.readable {
            rows.push(setting_row(
                s,
                p,
                "日志可读性",
                Some(info_text(
                    p,
                    logs.reason.clone().unwrap_or_else(|| "不可读".to_string()),
                )),
            ));
        }
        let dir_path = std::path::PathBuf::from(&logs.dir);
        rows.push(action_row(
            s,
            p,
            "日志目录",
            if logs.dir.is_empty() {
                "—".to_string()
            } else {
                logs.dir.clone()
            },
            "打开",
            move |_s: &mut State| {
                let _ = rune::open_path(&dir_path);
            },
        ));
        // 打开最新日志（files 已按修改时间倒序；与 Tauri「最新日志」同口径）。
        if let Some(latest) = logs.files.first() {
            let path = std::path::Path::new(&logs.dir).join(&latest.name);
            rows.push(action_row(
                s,
                p,
                "最新日志",
                latest.name.clone(),
                "打开",
                move |_s: &mut State| {
                    let _ = rune::open_path(&path);
                },
            ));
        }
        for file in logs.files.iter().take(20) {
            let path = std::path::Path::new(&logs.dir).join(&file.name);
            let desc = format!(
                "{} · {}",
                format_size(file.size_bytes),
                logic::format_local_datetime(file.modified_ms)
            );
            rows.push(action_row(
                s,
                p,
                &file.name,
                desc,
                "打开",
                move |_s: &mut State| {
                    let _ = rune::open_path(&path);
                },
            ));
        }
    }
    rows.push(action_row(
        s,
        p,
        "数据库维护",
        "附件 GC / 日志 TTL / ANALYZE / VACUUM",
        "立即维护",
        |s: &mut State| s.run_maintenance(),
    ));
    // 本地未使用附件（Tauri `attachments_unused_list/delete` 同口径）：扫描 → 二次确认删除。
    let (unused_count, unused_bytes) = s
        .unused_attachments
        .as_ref()
        .map(|items| {
            (
                items.len(),
                items.iter().map(|item| item.size_bytes).sum::<i64>(),
            )
        })
        .unwrap_or((0, 0));
    let checked_unused = s.unused_attachments_checked.len();
    let unused_hint = if s.unused_attachments_busy {
        "处理中…".to_string()
    } else if s.unused_attachments.is_some() {
        if unused_count == 0 {
            "没有未使用的本地附件".to_string()
        } else {
            format!(
                "{} 个，共 {} · 已选 {}（再次点击删除）",
                unused_count,
                format_size(unused_bytes),
                checked_unused
            )
        }
    } else {
        "扫描附件账本中无任务引用的本地文件（回收站未彻底删除的仍算使用中）".to_string()
    };
    rows.push(action_row(
        s,
        p,
        "本地未使用附件",
        unused_hint,
        if unused_count > 0 && checked_unused > 0 {
            "确认删除"
        } else if unused_count > 0 {
            "全选"
        } else {
            "扫描"
        },
        if unused_count > 0 && checked_unused > 0 {
            |s: &mut State| {
                s.ask_danger(
                    "unused-attachments",
                    "删除本地未使用附件",
                    "将删除已勾选、附件账本中无任务引用且已无云端副本的本地文件；不可恢复。",
                    "删除附件",
                )
            }
        } else if unused_count > 0 {
            |s: &mut State| s.select_all_unused_attachments()
        } else {
            |s: &mut State| s.scan_unused_attachments()
        },
    ));
    // 逐项勾选清单（Tauri unused-attachments-dialog 同口径；截前 20 项，全选仍覆盖全部）。
    if let Some(items) = &s.unused_attachments {
        for item in items.iter().take(20) {
            let hash = item.hash.clone();
            let name = if item.original_name.trim().is_empty() {
                item.hash.clone()
            } else {
                item.original_name.clone()
            };
            let checked = s.unused_attachments_checked.contains(&item.hash);
            let mut flags = Vec::new();
            if item.is_uploaded != 0 {
                flags.push("已上传");
            }
            if item.is_local_cached != 0 {
                flags.push("本地");
            }
            rows.push(
                row_frame(p, false)
                    .key(format!("unused-att-{}", item.hash))
                    .child(widgets::checkbox(
                        p,
                        format!("unused-att-check-{}", item.hash),
                        checked,
                        format!("选择 {name}"),
                        None,
                        move |s: &mut State| s.toggle_unused_attachment(&hash),
                    ))
                    .child(
                        el().grow(1.0).min_w(0.0).center_y().child(
                            text(name)
                                .font(theme::style(theme::TEXT_SMALL))
                                .color(p.ink)
                                .truncate(),
                        ),
                    )
                    .child(
                        text(format!(
                            "{} · {}",
                            format_size(item.size_bytes),
                            flags.join(" / ")
                        ))
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                    ),
            );
        }
        if items.len() > 20 {
            rows.push(setting_row(
                s,
                p,
                "更多未使用附件",
                Some(info_text(
                    p,
                    format!(
                        "仅显示前 20 项（共 {} 个）；全选/删除仍覆盖全部",
                        items.len()
                    ),
                )),
            ));
        }
    }
    // 云端诊断卡（Tauri diagnostics-section「云端存储」同口径）：仅排障用的单向同步。
    let sync_configured = s
        .settings_data
        .as_ref()
        .and_then(|d| d.sync_config.as_ref())
        .is_some_and(|config| config.is_active != 0);
    if sync_configured {
        rows.push(setting_row(
            s,
            p,
            "云端存储",
            Some(info_text(
                p,
                "单向同步只用于判断卡在拉取还是推送；它会跳过另一侧，不要当作常规同步使用。"
                    .to_string(),
            )),
        ));
        rows.push(action_row(
            s,
            p,
            "云端仅推送",
            "跳过拉取，只上传本机变更（排障用）",
            "开始",
            |s| s.run_diag_sync(false),
        ));
        rows.push(action_row(
            s,
            p,
            "云端先拉后推",
            "先合并云端变更再上传本机（排障用）",
            "开始",
            |s| s.run_diag_sync(true),
        ));
    }
    // 云端孤儿清理（docs/15）：扫描 → 逐项勾选（Tauri cloud-unused-attachments-dialog 同口径）
    // → 5s 冷静期确认 → epoch CAS 删除 → 自动重扫；分桶回收只动 tables/。
    let orphan_count = s
        .cloud_orphans
        .as_ref()
        .map(|scan| scan.items.len())
        .unwrap_or(0);
    let (orphan_selected, orphan_selected_bytes, orphan_all_selected) = s.cloud_orphans_selection();
    let orphan_hint = if s.cloud_orphans_busy {
        "处理中…".to_string()
    } else if let Some(scan) = &s.cloud_orphans {
        if scan.items.is_empty() {
            "没有可清理的孤儿附件".to_string()
        } else {
            format!(
                "已扫描到 {} 个（仅 {} 天前）；逐项勾选或全选后删除",
                scan.items.len(),
                scan.min_age_secs / 86_400
            )
        }
    } else {
        "扫描云端清单未引用的附件对象（只读扫描，不自动删除）".to_string()
    };
    rows.push(action_row(
        s,
        p,
        "云端孤儿附件",
        orphan_hint,
        if s.cloud_orphans.is_some() {
            "重新扫描"
        } else {
            "扫描"
        },
        |s: &mut State| s.scan_cloud_orphans(),
    ));
    if let Some(scan) = &s.cloud_orphans
        && !scan.items.is_empty()
    {
        let summary = format!(
            "已选 {} / 共 {} 项 · 合计 {}",
            orphan_selected,
            orphan_count,
            format_size(orphan_selected_bytes as i64)
        );
        rows.push(action_row(
            s,
            p,
            "已选云端孤儿",
            summary,
            if orphan_all_selected {
                "取消全选"
            } else {
                "全选"
            },
            |s: &mut State| s.toggle_all_cloud_orphans(),
        ));
        for item in &scan.items {
            let hash = item.hash.clone();
            let label = logic::cloud_attachment_label(&item.hash, &item.original_name);
            let checked = s.cloud_orphans_checked.contains(&item.hash);
            let bytes = logic::cloud_item_bytes(item.cipher_bytes, item.size_bytes);
            let size_text = if bytes > 0 {
                format_size(bytes as i64)
            } else {
                "体积未知".to_string()
            };
            let mut meta = format!(
                "{} · {} · {}",
                logic::cloud_kind_label(&item.kind),
                size_text,
                logic::format_cloud_last_modified(item.last_modified)
            );
            if item.is_local_cached != 0 {
                meta.push_str(" · 本地有副本");
            }
            rows.push(
                row_frame(p, false)
                    .key(format!("cloud-orphan-{}", item.hash))
                    .hover(p.hover)
                    .child(
                        widgets::checkbox(
                            p,
                            format!("cloud-orphan-check-{}", item.hash),
                            checked,
                            format!("选择 {label}"),
                            None,
                            move |s: &mut State| s.toggle_cloud_orphan(&hash),
                        )
                        .help(format!("选择 {label}")),
                    )
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text(label)
                                    .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                                    .color(p.ink)
                                    .truncate(),
                            )
                            .child(
                                text(meta)
                                    .font(theme::style(theme::TEXT_CAPTION))
                                    .color(p.faint)
                                    .truncate(),
                            ),
                    ),
            );
        }
        if orphan_selected > 0 {
            rows.push(action_row(
                s,
                p,
                "删除已选云端孤儿",
                format!(
                    "永久删除云端已选 {} 个对象（{}），先经 5 秒冷静期确认",
                    orphan_selected,
                    format_size(orphan_selected_bytes as i64)
                ),
                "确认删除",
                |s: &mut State| s.ask_delete_selected_cloud_orphans(),
            ));
        }
        rows.push(action_row(
            s,
            p,
            "删除全部云端孤儿",
            "删除本次扫描出的全部附件对象（同样先经 5 秒冷静期确认）",
            "全部删除",
            |s: &mut State| s.ask_delete_all_cloud_orphans(),
        ));
    }
    rows.push(action_row(
        s,
        p,
        "云端孤儿分桶",
        "回收 tables/ 下清单未引用且早于 24h 的数据桶",
        "清理",
        |s: &mut State| s.gc_cloud_orphan_chunks(),
    ));
    rows.push(action_row(
        s,
        p,
        "数据目录",
        s.data_dir.display().to_string(),
        "打开",
        |s: &mut State| s.open_data_dir(),
    ));
    rows.push(action_row(
        s,
        p,
        "诊断日志",
        "logs/orbit.log（env_logger 文件目标）",
        "打开日志目录",
        |s: &mut State| s.open_log_dir(),
    ));
    settings_card(p, "本地库读数与维护（只读聚合）", rows)
}

// ── 测试数据 ────────────────────────────────────────────────────────────────

/// 测试数据分区（GPUI `SettingsSection::TestData` 同口径）：DEV-only 示例数据播种与清除；
/// 生产构建不编译该能力，只提示不可用。
fn test_data_card(s: &State, p: &Palette) -> El {
    let mut rows: Vec<El> = Vec::new();
    // DEV-only 测试数据（Tauri test-data-section / GPUI dev_seed_section 同口径）：
    // 仅开发构建展示；release 常量折叠不出现入口，service 侧也返回不可用。
    if cfg!(debug_assertions) {
        const SCALES: [i64; 3] = [300, 1_200, 5_000];
        const SCALE_LABELS: [&str; 3] = ["300", "1,200", "5,000"];
        rows.push(setting_row(
            s,
            p,
            "测试数据（仅开发构建）",
            Some(info_text(
                p,
                "一键写入覆盖列表/看板/日历/统计/回收站的示例项目、标签、任务、子任务、提醒、评论与关联；生成前先清上一批，不碰手工数据。".to_string(),
            )),
        ));
        let scale_index = SCALES
            .iter()
            .position(|tasks| *tasks == s.dev_seed_tasks)
            .unwrap_or(1);
        rows.push(setting_row(
            s,
            p,
            "生成规模",
            Some(widgets::segmented(
                p,
                "dev-seed-scale",
                &SCALE_LABELS,
                scale_index,
                |s: &mut State, index| s.set_dev_seed_tasks(SCALES[index]),
            )),
        ));
        rows.push(action_row(
            s,
            p,
            "生成示例数据",
            format!(
                "将写入约 {} 条示例任务及按固定比例派生的子任务/提醒/评论/关联；需两步确认",
                s.dev_seed_tasks
            ),
            if s.dev_seed_busy {
                "处理中…"
            } else {
                "生成"
            },
            |s: &mut State| s.ask_dev_seed(false),
        ));
        rows.push(action_row(
            s,
            p,
            "清除示例数据",
            "删除库中 uuid 以 dev-seed- 开头的全部示例行；需两步确认",
            "清除",
            |s: &mut State| s.ask_dev_seed(true),
        ));
        if let Some((clear, step)) = s.dev_seed_confirm {
            let title = if clear {
                if step == 1 {
                    "清除示例数据（第 1 步 / 共 2 步）"
                } else {
                    "再次确认清除（第 2 步 / 共 2 步）"
                }
            } else if step == 1 {
                "生成示例数据（第 1 步 / 共 2 步）"
            } else {
                "再次确认生成（第 2 步 / 共 2 步）"
            };
            let description = if clear {
                if step == 1 {
                    "将删除库中 uuid 以 dev-seed- 开头的全部示例行（项目、标签、任务、子任务、提醒、评论、关联），手工数据不受影响。"
                } else {
                    "再确认一次：删除是物理删除、不可撤销，确认后需重新生成才能恢复示例数据。"
                }
            } else if step == 1 {
                "将写入示例任务，以及按固定比例派生的子任务、提醒、评论、标签关联与任务关联；生成前会先清掉上一批示例数据，手工数据不受影响。"
            } else {
                "再确认一次：本次会先删掉上一批示例数据，再写入示例任务；写入后可在本页用「清除示例数据」撤销。"
            };
            let confirm_label = if step == 1 {
                "继续"
            } else if clear {
                "确认清除"
            } else {
                "确认生成"
            };
            rows.push(
                col()
                    .key("dev-seed-confirm-row")
                    .w_full()
                    .px(SPACE_XL)
                    .py(SPACE_MD)
                    .gap(SPACE_MD)
                    .child(
                        text(title)
                            .font(theme::style(theme::TEXT_UI_SEMIBOLD))
                            .color(p.ink),
                    )
                    .child(
                        text(description.to_string())
                            .font(theme::style(theme::TEXT_SMALL))
                            .color(p.muted)
                            .wrap(),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(SPACE_MD)
                            .justify_end()
                            .child(widgets::action_button(
                                p,
                                "dev-seed-cancel",
                                "取消",
                                false,
                                |s: &mut State| s.cancel_dev_seed_confirm(),
                            ))
                            .child(widgets::action_button(
                                p,
                                "dev-seed-confirm",
                                confirm_label,
                                false,
                                |s: &mut State| s.confirm_dev_seed_step(),
                            )),
                    ),
            );
        }
    }
    if !cfg!(debug_assertions) {
        rows.push(setting_row(
            s,
            p,
            "测试数据",
            Some(info_text(p, "生产构建不提供测试数据播种入口".to_string())),
        ));
    }
    settings_card(
        p,
        "开发构建专用的示例数据播种与清除入口；生产构建不编译该能力。",
        rows,
    )
}

// ── 安全 ────────────────────────────────────────────────────────────────────

fn security_card(s: &State, p: &Palette, dark: bool) -> El {
    let kit = s.kit(dark);
    let encrypted = s.encrypted;
    let base_row = setting_row(
        s,
        p,
        "数据库加密",
        Some(info_text(
            p,
            if encrypted {
                "已启用 SQLCipher（主密码）".to_string()
            } else {
                "未加密（明文库）".to_string()
            },
        )),
    );
    let encrypted_rows = vec![
        text_field_row(
            s,
            p,
            "当前密码",
            TextInput::new(&s.master_old)
                .placeholder("主密码")
                .secure()
                .width(None)
                .on_edit(|s: &mut State| &mut s.master_old)
                .build(kit),
        ),
        text_field_row(
            s,
            p,
            "新密码",
            TextInput::new(&s.master_new)
                .placeholder("至少 8 位")
                .secure()
                .width(None)
                .on_edit(|s: &mut State| &mut s.master_new)
                .build(kit),
        ),
        text_field_row(
            s,
            p,
            "确认新密码",
            TextInput::new(&s.master_confirm)
                .placeholder("再输入一次")
                .secure()
                .width(None)
                .on_edit(|s: &mut State| &mut s.master_confirm)
                .build(kit),
        ),
        action_row(
            s,
            p,
            "修改主密码",
            "数据库密钥不变，仅重新包装",
            "修改",
            |s: &mut State| s.change_master_password(),
        ),
        action_row(
            s,
            p,
            "清除主密码",
            "数据库迁移为明文，需重启应用",
            "清除",
            |s: &mut State| s.clear_master_password(),
        ),
    ];
    let plain_rows = vec![
        text_field_row(
            s,
            p,
            "主密码",
            TextInput::new(&s.master_new)
                .placeholder("至少 8 位")
                .secure()
                .width(None)
                .on_edit(|s: &mut State| &mut s.master_new)
                .build(kit),
        ),
        text_field_row(
            s,
            p,
            "确认主密码",
            TextInput::new(&s.master_confirm)
                .placeholder("再输入一次")
                .secure()
                .width(None)
                .on_edit(|s: &mut State| &mut s.master_confirm)
                .build(kit),
        ),
        action_row(
            s,
            p,
            "启用加密",
            "迁移为 SQLCipher 加密库，完成后需重启",
            "设置主密码",
            |s: &mut State| s.set_master_password(),
        ),
    ];
    let body = col()
        .key("settings-card-body")
        .w_full()
        .child(base_row.border_sides([0.0, 0.0, 1.0, 0.0], p.stroke))
        .child(fold_block(
            s,
            "security-encrypted",
            encrypted,
            stagger_s(0),
            settings_row_group(p, encrypted_rows),
        ))
        .child(fold_block(
            s,
            "security-plain",
            !encrypted,
            stagger_s(0),
            settings_row_group(p, plain_rows),
        ));
    section_card(
        p,
        "主密码与数据库加密",
        widgets::card(p)
            .w_full()
            .child(col().key("settings-card").w_full().child(body)),
    )
}

// ── 关于 ────────────────────────────────────────────────────────────────────

/// 直接依赖清单（「开源许可 / 开源组件」两页数据源；与 Cargo.toml 同口径）。
/// 只登记本壳真实直接依赖，移动端专属库不在此列（Tauri 关于页同判据）。
const OSS_COMPONENTS: &[(&str, &str, &str, &str)] = &[
    (
        "rune",
        "dev 6346b81f",
        "Apache-2.0",
        "github.com/anomalyco/rune",
    ),
    (
        "rune-kit",
        "dev 6346b81f",
        "Apache-2.0",
        "github.com/anomalyco/rune",
    ),
    ("tokio", "1.x", "MIT", "github.com/tokio-rs/tokio"),
    (
        "reqwest",
        "0.12",
        "MIT / Apache-2.0",
        "github.com/seanmonstar/reqwest",
    ),
    (
        "minisign-verify",
        "0.2",
        "MIT",
        "github.com/jedisct1/rust-minisign-verify",
    ),
    (
        "regex",
        "1",
        "MIT / Apache-2.0",
        "github.com/rust-lang/regex",
    ),
    (
        "semver",
        "1",
        "MIT / Apache-2.0",
        "github.com/dtolnay/semver",
    ),
    (
        "base64",
        "0.22",
        "MIT / Apache-2.0",
        "github.com/marshallpierce/rust-base64",
    ),
    (
        "sqlx",
        "0.8",
        "MIT / Apache-2.0",
        "github.com/launchbadge/sqlx",
    ),
    (
        "chrono",
        "0.4",
        "MIT / Apache-2.0",
        "github.com/chronotope/chrono",
    ),
    (
        "serde",
        "1.x",
        "MIT / Apache-2.0",
        "github.com/serde-rs/serde",
    ),
    (
        "serde_json",
        "1.x",
        "MIT / Apache-2.0",
        "github.com/serde-rs/json",
    ),
    (
        "notify-rust",
        "4.18",
        "MIT / Apache-2.0",
        "github.com/hoodie/notify-rust",
    ),
    (
        "keyring",
        "3.x",
        "MIT / Apache-2.0",
        "github.com/open-source-cooperative/keyring-rs",
    ),
    (
        "windows",
        "0.61",
        "MIT / Apache-2.0",
        "github.com/microsoft/windows-rs",
    ),
    (
        "windows-sys",
        "0.61",
        "MIT / Apache-2.0",
        "github.com/microsoft/windows-rs",
    ),
    ("log", "0.4", "MIT / Apache-2.0", "github.com/rust-lang/log"),
    (
        "env_logger",
        "0.11",
        "MIT / Apache-2.0",
        "github.com/rust-cli/env_logger",
    ),
    (
        "dirs",
        "6.x",
        "MIT / Apache-2.0",
        "github.com/dirs-dev/dirs-rs",
    ),
    (
        "orbit-core",
        env!("CARGO_PKG_VERSION"),
        "MIT",
        "github.com/mecoren/orbit",
    ),
];

/// 开源组件来源归类：Rune / Orbit / 第三方（与 `homepage` 对应）。
fn oss_source(homepage: &str) -> &'static str {
    if homepage.contains("anomalyco/rune") {
        "Rune"
    } else if homepage.contains("mecoren/orbit") {
        "Orbit"
    } else {
        "第三方"
    }
}

/// 开源组件列表按查询词、来源档、排序档与方向过滤排序（纯函数，可无头测试）。
fn oss_rows(
    query: &str,
    filter: u8,
    sort: u8,
    desc: bool,
) -> Vec<(&'static str, &'static str, &'static str, &'static str)> {
    let needle = query.trim().to_lowercase();
    let mut rows: Vec<_> = OSS_COMPONENTS
        .iter()
        .copied()
        .filter(|(name, version, license, homepage)| {
            let source_ok = match filter {
                1 => oss_source(homepage) == "Rune",
                2 => oss_source(homepage) == "第三方",
                3 => oss_source(homepage) == "Orbit",
                _ => true,
            };
            let query_ok = needle.is_empty()
                || name.to_lowercase().contains(&needle)
                || version.to_lowercase().contains(&needle)
                || license.to_lowercase().contains(&needle)
                || homepage.to_lowercase().contains(&needle);
            source_ok && query_ok
        })
        .collect();
    rows.sort_by(|a, b| {
        let by_name =
            |x: &(&'static str, &'static str, &'static str, &'static str),
             y: &(&'static str, &'static str, &'static str, &'static str)| {
                x.0.to_lowercase().cmp(&y.0.to_lowercase())
            };
        let order = match sort {
            1 => a.2.cmp(b.2).then_with(|| by_name(a, b)),
            2 => oss_source(a.3)
                .cmp(oss_source(b.3))
                .then_with(|| by_name(a, b)),
            _ => by_name(a, b),
        };
        if desc { order.reverse() } else { order }
    });
    rows
}

/// 更新日志分类计数（Arke 版本行口径）：「新增 N · 修复 N · 优化 N · 其他 N」。
fn changelog_counts_text(changes: &[orbit_core::models::changelog::ChangelogEntry]) -> String {
    use orbit_core::models::changelog::ChangelogCategory as C;
    let mut counts = [0usize; 4];
    for change in changes {
        let slot = match change.category {
            C::Feature => 0,
            C::Fix => 1,
            C::Refactor => 2,
            C::Chore => 3,
        };
        counts[slot] += 1;
    }
    const LABELS: [&str; 4] = ["新增", "修复", "优化", "其他"];
    counts
        .iter()
        .zip(LABELS)
        .filter(|(n, _)| **n > 0)
        .map(|(n, label)| format!("{label} {n}"))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// 独立「关于」页（GPUI `app/about_view.rs`）：208 左导航 + 内容列 max 1000 / px24 /
/// pt24 pb24 / H1 24 置顶；四页签 32 高行、选中中性导航底。
pub fn about_page(s: &State, p: &Palette) -> El {
    const TABS: [&str; 4] = ["应用信息", "更新日志", "开源许可", "开源组件"];
    const TAB_ICONS: [&rune::Icon; 4] = [
        &icons::INFO,
        &icons::SCROLL_TEXT,
        &icons::BOOK_OPEN,
        &icons::CODE,
    ];
    let tab = s.about_tab.min(3) as usize;
    let mut nav = col()
        .key("about-nav")
        .w(208.0)
        .h_full()
        .shrink_by(0.0)
        .padding(SPACE_MD)
        .gap(2.0)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.stroke);
    for (index, label) in TABS.iter().enumerate() {
        let ic = TAB_ICONS[index];
        let selected = index == tab;
        nav = nav.child(
            row()
                .key(format!("about-tab-{index}"))
                .role("button")
                .focusable(true)
                .label(*label)
                .help(*label)
                .h(32.0)
                .px(SPACE_LG)
                .gap(SPACE_MD)
                .center_y()
                .radius(RADIUS)
                .fill(if selected { p.nav_selection() } else { NONE })
                .hover(if selected { p.nav_selection() } else { p.hover })
                .press(p.press)
                .on_press(move |s: &mut State| s.about_tab = index as u8)
                .child(icon(ic, ICON_MD).color(if selected { p.ink } else { p.faint }))
                .child(
                    text(*label)
                        .font(if selected {
                            theme::style(theme::TEXT_UI_MEDIUM)
                        } else {
                            theme::style(theme::TEXT_UI)
                        })
                        .color(if selected { p.ink } else { p.muted }),
                ),
        );
    }
    row().key("about-page").w_full().h_full().child(nav).child(
        col()
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .items_center()
            .scroll(rune::ScrollSpec::default())
            .child({
                let mut column = col()
                    .key("about-column")
                    .w_full()
                    .max_w(1000.0)
                    .px(SPACE_XXXL)
                    .pt(SPACE_XXXL)
                    .pb(SPACE_XXXL)
                    .gap(SPACE_MD)
                    .child(
                        text(TABS[tab])
                            .font(theme::style(theme::TEXT_PAGE_TITLE))
                            .color(p.ink),
                    );
                if tab == 0 {
                    column = column.child(
                        row()
                            .key("about-brand")
                            .w_full()
                            .gap(SPACE_XL)
                            .pt(SPACE_XS)
                            .pb(SPACE_MD)
                            .px(SPACE_XS)
                            .center_y()
                            .child(
                                el().size(64.0, 64.0)
                                    .radius(RADIUS_CARD)
                                    .fill(p.accent)
                                    .center()
                                    .child(
                                        text("O")
                                            .font(theme::style(theme::TEXT_20_SEMIBOLD))
                                            .color(p.on_accent),
                                    ),
                            )
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .gap(2.0)
                                    .child(
                                        text("循迹")
                                            .font(theme::style(theme::TEXT_20_SEMIBOLD))
                                            .color(p.ink),
                                    )
                                    .child(
                                        text("桌面优先 · 本地优先 · 端到端加密")
                                            .font(theme::style(theme::TEXT_UI))
                                            .color(p.muted),
                                    )
                                    .child(
                                        text(format!(
                                            "版本 v{} · Rune + Rune Kit（原生 Rust UI）",
                                            env!("CARGO_PKG_VERSION")
                                        ))
                                        .font(theme::style(theme::TEXT_UI))
                                        .color(p.muted),
                                    )
                                    .child(
                                        text("MIT License · © 2026 Orbit Authors")
                                            .font(theme::style(theme::TEXT_XS))
                                            .color(p.muted)
                                            .min_w(0.0)
                                            .wrap(),
                                    )
                                    .child(
                                        row()
                                            .gap(SPACE_LG)
                                            .pt(SPACE_XS)
                                            .flex_wrap()
                                            .child(
                                                el().key("about-source-link")
                                                    .role("button")
                                                    .focusable(true)
                                                    .label("源码仓库")
                                                    .on_press(
                                                        |_s: &mut State, tx: &mut rune::Tx| {
                                                            let _ = tx.open_url(
                                                                "https://github.com/mecoren/orbit",
                                                            );
                                                        },
                                                    )
                                                    .child(
                                                        text("源码仓库")
                                                            .font(theme::style(theme::TEXT_XS))
                                                            .color(p.accent),
                                                    ),
                                            )
                                            .child(
                                                el().key("about-licenses-link")
                                                    .role("button")
                                                    .focusable(true)
                                                    .label("开源许可")
                                                    .on_press(|s: &mut State| s.about_tab = 2)
                                                    .child(
                                                        text("开源许可")
                                                            .font(theme::style(theme::TEXT_XS))
                                                            .color(p.accent),
                                                    ),
                                            ),
                                    ),
                            ),
                    );
                }
                column.child(about_card(s, p))
            })
            .scroll_with_bar(p),
    )
}

fn about_card(s: &State, p: &Palette) -> El {
    let tab = s.about_tab.min(3);
    let mut rows: Vec<El> = Vec::new();
    let versions = orbit_core::api::changelog_api::changelog_versions();
    match tab {
        0 => {
            rows.push(setting_row(
                s,
                p,
                "应用名称",
                Some(info_text(p, "循迹（Orbit）".to_string())),
            ));
            rows.push(setting_row(
                s,
                p,
                "版本",
                Some(info_text(p, format!("v{}", env!("CARGO_PKG_VERSION")))),
            ));
            rows.push(setting_row(
                s,
                p,
                "界面框架",
                Some(info_text(p, "Rune + Rune Kit（原生 Rust UI）".to_string())),
            ));
            rows.push(setting_row(
                s,
                p,
                "数据策略",
                Some(info_text(p, "全部本地存储 · 无账号 · 无遥测".to_string())),
            ));
            rows.push(setting_row(
                s,
                p,
                "本地优先",
                Some(info_text(p, "无账号 · 无遥测 · 端到端加密".to_string())),
            ));
            rows.push(setting_row(
                s,
                p,
                "技术栈",
                Some(info_text(
                    p,
                    "Rune + Rune Kit（原生 Rust UI）· orbit-core 业务核心".to_string(),
                )),
            ));
            rows.push(setting_row(
                s,
                p,
                "数据库模式",
                Some(info_text(
                    p,
                    if s.encrypted {
                        "SQLCipher 加密".to_string()
                    } else {
                        "SQLite 明文".to_string()
                    },
                )),
            ));
            rows.push(setting_row(
                s,
                p,
                "数据目录",
                Some(info_text(p, "与 Tauri / GPUI 壳共用".to_string())),
            ));
            // 应用内更新：清单 latest-rune.json → 下载 → minisign 验签 → `/UPDATE` → 退出。
            if let Some(update) = &s.update_available {
                let desc = match &update.notes {
                    Some(notes) if !notes.trim().is_empty() => {
                        format!("v{} · {}", update.version, notes.trim())
                    }
                    _ => format!("v{} · 下载后自动校验签名并安装", update.version),
                };
                rows.push(action_row(
                    s,
                    p,
                    "发现新版本",
                    desc,
                    if s.update_downloading {
                        "下载中…"
                    } else {
                        "下载并安装"
                    },
                    |s: &mut State| s.install_update(),
                ));
                // 对齐 Tauri 更新失败回退：复制当前平台安装包直链，便于手动下载/转存。
                let url = update.url.clone();
                rows.push(action_row_tx(
                    s,
                    p,
                    "复制下载链接",
                    "复制当前平台更新包地址（手动下载 / 转存）",
                    "复制",
                    move |s: &mut State, tx: &mut rune::Tx| {
                        tx.copy(url.clone());
                        s.push_toast("下载链接已复制", None, crate::state::ToastKind::Success);
                    },
                ));
            } else {
                rows.push(action_row(
                    s,
                    p,
                    "检查更新",
                    if s.update_checking {
                        "正在检查…".to_string()
                    } else {
                        format!("应用内检查最新版本（当前 v{}）", env!("CARGO_PKG_VERSION"))
                    },
                    "检查",
                    |s: &mut State| s.check_update(),
                ));
            }
            rows.push(action_row_tx(
                s,
                p,
                "发布页",
                "GitHub Releases（手动下载 / 查看全部版本）",
                "打开",
                |_s: &mut State, tx: &mut rune::Tx| {
                    let _ = tx.open_url("https://github.com/mecoren/orbit/releases");
                },
            ));
        }
        1 => {
            // Arke「新功能」口径：当前版本头 + 版本折叠行，默认只展开最新版本，
            // 点击版本行展开/收起（可多开）。
            rows.push(setting_row(
                s,
                p,
                "当前版本",
                Some(info_text(
                    p,
                    format!(
                        "v{} · 共 {} 个版本",
                        env!("CARGO_PKG_VERSION"),
                        versions.len()
                    ),
                )),
            ));
            for (index, version) in versions.iter().enumerate() {
                let open = s.about_changelog_open.contains(&index);
                let counts = if index == 0 {
                    changelog_counts_text(&version.changes)
                } else {
                    String::new()
                };
                let mut header = row()
                    .key(format!("about-changelog-{}", version.version))
                    .role("button")
                    .label(format!(
                        "{} v{} 更新日志",
                        if open { "收起" } else { "展开" },
                        version.version
                    ))
                    .focusable(true)
                    .w_full()
                    .min_h(44.0)
                    .px(SPACE_XL)
                    .py(SPACE_MD)
                    .gap(SPACE_MD)
                    .center_y()
                    .hover(p.hover)
                    .press(p.press)
                    .on_press(move |s: &mut State| {
                        if let Some(pos) = s.about_changelog_open.iter().position(|i| *i == index) {
                            s.about_changelog_open.remove(pos);
                        } else {
                            s.about_changelog_open.push(index);
                        }
                    })
                    .child(
                        icon(
                            if open {
                                &icons::CHEVRON_DOWN
                            } else {
                                &icons::CHEVRON_RIGHT
                            },
                            ICON_SM,
                        )
                        .color(p.muted),
                    )
                    .child(
                        text(format!("v{}", version.version))
                            .font(theme::style(theme::TEXT_14_SEMIBOLD))
                            .color(p.ink),
                    )
                    .child(
                        text(version.date.clone())
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.muted),
                    );
                if !counts.is_empty() {
                    header = header.child(
                        text(counts)
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.muted),
                    );
                }
                let mut block = col().w_full().child(header);
                if open {
                    let mut body = col()
                        .key(format!("about-changelog-body-{}", version.version))
                        .w_full()
                        .px(SPACE_XL)
                        .pb(SPACE_LG)
                        .gap(SPACE_SM);
                    if !version.summary.trim().is_empty() {
                        body = body.child(
                            text(version.summary.clone())
                                .font(theme::style(theme::TEXT_BODY_13))
                                .color(p.muted)
                                .wrap(),
                        );
                    }
                    for (change_index, change) in version.changes.iter().enumerate() {
                        let (label, color) = match change.category {
                            orbit_core::models::changelog::ChangelogCategory::Feature => {
                                ("新增", p.accent)
                            }
                            orbit_core::models::changelog::ChangelogCategory::Fix => {
                                ("修复", p.danger)
                            }
                            orbit_core::models::changelog::ChangelogCategory::Refactor => {
                                ("优化", p.ok)
                            }
                            orbit_core::models::changelog::ChangelogCategory::Chore => {
                                ("其他", p.muted)
                            }
                        };
                        body = body.child(
                            row()
                                .key(format!(
                                    "about-changelog-{}-change-{change_index}",
                                    version.version
                                ))
                                .w_full()
                                .min_w(0.0)
                                .gap(SPACE_MD)
                                .center_y()
                                .child(
                                    el().w(40.0)
                                        .py(2.0)
                                        .radius(3.0)
                                        .center()
                                        .fill(Color { a: 0.14, ..color })
                                        .child(
                                            text(label)
                                                .font(theme::style(theme::TEXT_MICRO))
                                                .color(color),
                                        ),
                                )
                                .child(
                                    text(change.description.clone())
                                        .font(theme::style(theme::TEXT_CAPTION))
                                        .color(p.ink)
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .shrink()
                                        .wrap(),
                                ),
                        );
                    }
                    block = block.child(body);
                }
                rows.push(block);
            }
        }
        2 => {
            for (name, _, license, homepage) in OSS_COMPONENTS {
                rows.push(setting_row(
                    s,
                    p,
                    name,
                    Some(
                        text(format!("{license} · {homepage}"))
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.faint)
                            .max_w(440.0)
                            .truncate(),
                    ),
                ));
            }
        }
        _ => {
            const FILTERS: [&str; 4] = ["全部", "Rune", "第三方", "Orbit"];
            const SORTS: [&str; 3] = ["名称", "许可证", "来源"];
            let filter = s.about_oss_filter.min(3) as usize;
            let sort = s.about_oss_sort.min(2) as usize;
            let kit = s.kit(p.dark);
            rows.push(setting_row(
                s,
                p,
                "筛选组件",
                Some(
                    TextInput::new(&s.about_oss_query)
                        .placeholder("组件名 / 许可证 / 来源")
                        .plain()
                        .width(Some(220.0))
                        .height(28.0)
                        .on_edit(|s: &mut State| &mut s.about_oss_query)
                        .on_change(|s: &mut State, _| s.about_oss_detail = None)
                        .build(kit)
                        .key("about-oss-query"),
                ),
            ));
            rows.push(setting_row(
                s,
                p,
                "来源筛选",
                Some(widgets::segmented(
                    p,
                    "about-oss-filter",
                    &FILTERS,
                    filter,
                    |s: &mut State, index| {
                        s.about_oss_filter = index as u8;
                        s.about_oss_detail = None;
                    },
                )),
            ));
            rows.push(setting_row(
                s,
                p,
                "排序",
                Some(
                    row()
                        .gap(SPACE_SM)
                        .center_y()
                        .child(widgets::segmented(
                            p,
                            "about-oss-sort",
                            &SORTS,
                            sort,
                            |s: &mut State, index| s.about_oss_sort = index as u8,
                        ))
                        .child(widgets::action_button(
                            p,
                            "about-oss-dir",
                            if s.about_oss_desc { "降序" } else { "升序" },
                            false,
                            |s: &mut State| s.about_oss_desc = !s.about_oss_desc,
                        )),
                ),
            ));
            let filtered = oss_rows(
                &s.about_oss_query.text,
                s.about_oss_filter,
                s.about_oss_sort,
                s.about_oss_desc,
            );
            rows.push(setting_row(
                s,
                p,
                "匹配组件",
                Some(info_text(p, format!("{} 项", filtered.len()))),
            ));
            if filtered.is_empty() {
                rows.push(setting_row(
                    s,
                    p,
                    "开源组件",
                    Some(info_text(p, "没有匹配的组件".to_string())),
                ));
            }
            for (name, version, license, homepage) in filtered {
                let source = oss_source(homepage);
                let open = s.about_oss_detail.as_deref() == Some(name);
                let name_owned = name.to_string();
                let toggle_key = format!("about-oss-toggle-{name}");
                let body = row_frame(p, true)
                    .key(format!("setting-{name}"))
                    .child(label_cell_ex(p, name, None))
                    .child(
                        el().grow(1.0).min_w(0.0).child(
                            text(format!("{version} · {license} · {source} · {homepage}"))
                                .font(theme::style(theme::TEXT_CAPTION))
                                .color(p.faint)
                                .truncate(),
                        ),
                    )
                    .child(widgets::action_button(
                        p,
                        toggle_key,
                        if open { "收起" } else { "详情" },
                        false,
                        move |s: &mut State| {
                            if s.about_oss_detail.as_deref() == Some(name_owned.as_str()) {
                                s.about_oss_detail = None;
                            } else {
                                s.about_oss_detail = Some(name_owned.clone());
                            }
                        },
                    ));
                rows.push(located_row(s, p, name, body));
                if open {
                    rows.push(
                        col()
                            .key(format!("about-oss-detail-{name}"))
                            .w_full()
                            .px(SPACE_XL)
                            .pb(SPACE_LG)
                            .gap(2.0)
                            .child(
                                text(format!("{name} {version}"))
                                    .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                                    .color(p.ink),
                            )
                            .child(
                                text(format!("许可证：{license}"))
                                    .font(theme::style(theme::TEXT_CAPTION))
                                    .color(p.muted),
                            )
                            .child(
                                text(format!("来源：{source}"))
                                    .font(theme::style(theme::TEXT_CAPTION))
                                    .color(p.muted),
                            )
                            .child(
                                text(format!("主页：{homepage}"))
                                    .font(theme::style(theme::TEXT_CAPTION))
                                    .color(p.muted),
                            ),
                    );
                }
            }
        }
    }
    settings_card(p, "循迹 Orbit", rows)
}

// ── 原语 ────────────────────────────────────────────────────────────────────

/// 主分区卡：GPUI `section_card`（说明行在卡外 13px muted，卡内不再重复标题）。
fn settings_card(p: &Palette, desc: &'static str, rows: Vec<El>) -> El {
    let body = settings_row_group(p, rows);
    section_card(
        p,
        desc,
        widgets::card(p)
            .w_full()
            .child(col().key("settings-card").w_full().child(body)),
    )
}

/// 二级分组卡：GPUI `group_box`（卡外 13px 半粗分组头 + 可选 12px faint 说明 + 卡片）。
fn settings_group(p: &Palette, title: &'static str, desc: &'static str, rows: Vec<El>) -> El {
    let body = settings_row_group(p, rows);
    group_box(
        p,
        title,
        desc,
        widgets::card(p)
            .w_full()
            .child(col().key("settings-card").w_full().child(body)),
    )
}

/// 把设置行竖排成一组（非末行补 1px 底部分隔线），供条件折叠块复用。
fn settings_row_group(p: &Palette, rows: Vec<El>) -> El {
    let count = rows.len();
    let mut body = col().key(format!("settings-card-body-{count}")).w_full();
    for (i, row) in rows.into_iter().enumerate() {
        body = body.child(if i + 1 == count {
            row.border_sides([0.0; 4], p.stroke)
        } else {
            row.border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
        });
    }
    body
}

/// 深链定位高亮（Argus `located_colors` 同口径）：1.8 秒内从 12% 强调色
/// 缓出回卡片色，并给左缘一条 3px 强调色条（行内不叠加描边，避免覆盖分隔线）。
fn located_row(s: &State, p: &Palette, label: &str, body: El) -> El {
    let tint = s.settings_located_tint(label);
    if tint <= 0.0 {
        return body;
    }
    let base = p.card();
    let fill = theme::mix(base, theme::mix(base, p.accent, 0.12), tint);
    body.fill(fill)
        .child(el().absolute(0.0, 0.0).w(3.0).h_full().fill(Color {
            a: tint,
            ..p.accent
        }))
}

/// 大字号档（≥1.15×）设置行改上下两段：标题占满整行、控件区独立横向滚动，
/// 避免 900×600 最小窗里「标题被压缩 + 分段/按钮行横向逃逸」。
fn settings_compact_rows() -> bool {
    // Arke 字号档：0.923 / 1.0 / 1.077 / 1.154 / 1.231；≥ 第 2 档转纵向紧凑行
    // （对应旧 15px 档位下 1.125/1.25/1.375 的紧凑阈值）。
    theme::font_scale() > 1.05
}

fn setting_row(s: &State, p: &Palette, label: &str, control: Option<El>) -> El {
    let compact = settings_compact_rows();
    let label_cell = label_cell_ex(p, label, s.settings_error_for(label));
    let mut r = if compact {
        col()
            .w_full()
            .key(format!("setting-{label}"))
            .px(SPACE_XL)
            .py(SPACE_MD)
            .gap(SPACE_SM)
            .child(label_cell.w_full())
    } else {
        row_frame(p, true)
            .key(format!("setting-{label}"))
            .child(label_cell)
    };
    if let Some(control) = control {
        r = if compact {
            r.child(row().w_full().min_w(0.0).scroll_x().child(control))
        } else {
            r.child(control)
        };
    }
    located_row(s, p, label, r)
}

fn text_field_row(s: &State, p: &Palette, label: &str, input: El) -> El {
    let label_cell = label_cell_ex(p, label, s.settings_error_for(label));
    let body = if settings_compact_rows() {
        col()
            .w_full()
            .key(format!("field-{label}"))
            .px(SPACE_XL)
            .py(SPACE_MD)
            .gap(SPACE_SM)
            .child(label_cell.w_full())
            .child(row().w_full().min_w(0.0).scroll_x().child(input))
    } else {
        row_frame(p, true)
            .key(format!("field-{label}"))
            .child(label_cell)
            .child(el().grow(1.0).min_w(0.0).center_y().child(input))
    };
    located_row(s, p, label, body)
}

fn action_row(
    s: &State,
    p: &Palette,
    label: &str,
    desc: impl Into<String>,
    action: &'static str,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let desc = desc.into();
    let body = if settings_compact_rows() {
        col()
            .w_full()
            .key(format!("action-{label}"))
            .px(SPACE_XL)
            .py(SPACE_MD)
            .gap(SPACE_SM)
            .child(label_cell_ex(p, label, s.settings_error_for(label)).w_full())
            .child(
                text(desc)
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.faint)
                    .w_full()
                    .wrap(),
            )
            .child(row().w_full().justify_end().child(action_button(
                p,
                "row-action",
                action,
                false,
                on_press,
            )))
    } else {
        row_frame(p, true)
            .key(format!("action-{label}"))
            .child(label_cell_ex(p, label, s.settings_error_for(label)))
            .child(
                el().grow(1.0).max_w(360.0).min_w(0.0).child(
                    text(desc)
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint)
                        .truncate(),
                ),
            )
            .child(action_button(p, "row-action", action, false, on_press))
    };
    located_row(s, p, label, body)
}

fn action_button(
    p: &Palette,
    key: &'static str,
    label: &'static str,
    primary: bool,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    widgets::action_button(p, key, label, primary, on_press)
}

fn action_row_tx(
    s: &State,
    p: &Palette,
    label: &str,
    desc: impl Into<String>,
    action: &'static str,
    on_press: impl Fn(&mut State, &mut rune::Tx) + 'static,
) -> El {
    let desc = desc.into();
    let body = if settings_compact_rows() {
        col()
            .w_full()
            .key(format!("action-{label}"))
            .px(SPACE_XL)
            .py(SPACE_MD)
            .gap(SPACE_SM)
            .child(label_cell_ex(p, label, s.settings_error_for(label)).w_full())
            .child(
                text(desc)
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.faint)
                    .w_full()
                    .wrap(),
            )
            .child(row().w_full().justify_end().child(action_button_tx(
                p,
                "row-action",
                action,
                false,
                on_press,
            )))
    } else {
        row_frame(p, true)
            .key(format!("action-{label}"))
            .child(label_cell_ex(p, label, s.settings_error_for(label)))
            .child(
                el().grow(1.0).max_w(360.0).min_w(0.0).child(
                    text(desc)
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint)
                        .truncate(),
                ),
            )
            .child(action_button_tx(p, "row-action", action, false, on_press))
    };
    located_row(s, p, label, body)
}

fn action_button_tx(
    p: &Palette,
    key: &'static str,
    label: &'static str,
    primary: bool,
    on_press: impl Fn(&mut State, &mut rune::Tx) + 'static,
) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .help(label)
        .focusable(true)
        .h(28.0)
        .px(SPACE_LG)
        .center()
        .radius(RADIUS)
        .fill(if primary { p.accent } else { p.control })
        .border(if primary { 0.0 } else { 1.0 }, p.stroke)
        .hover(if primary {
            Color {
                a: 0.88,
                ..p.accent
            }
        } else {
            p.control_hover
        })
        .press(p.press)
        .on_press(on_press)
        .child(
            text(label)
                .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                .color(if primary { p.on_accent } else { p.muted }),
        )
}

fn info_text(p: &Palette, value: String) -> El {
    text(value)
        .font(theme::style(theme::TEXT_SMALL))
        .color(p.muted)
        .max_w(420.0)
        .truncate()
}

fn toggle(
    p: &Palette,
    key: &'static str,
    on: bool,
    label: &'static str,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    widgets::toggle(p, key, on, label, on_press)
}

pub(crate) fn format_size(bytes: i64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::{
        OSS_COMPONENTS, holiday_cache_summary, holiday_year_groups, oss_rows, oss_source,
        restore_table_counts,
    };

    /// 开源组件筛选/排序纯函数：来源归类、查询串、排序档与方向。
    #[test]
    fn oss_rows_filters_and_sorts_components() {
        assert_eq!(oss_source("github.com/anomalyco/rune"), "Rune");
        assert_eq!(oss_source("github.com/mecoren/orbit"), "Orbit");
        assert_eq!(oss_source("github.com/serde-rs/serde"), "第三方");

        let all = oss_rows("", 0, 0, false);
        assert_eq!(all.len(), OSS_COMPONENTS.len());
        assert!(all.windows(2).all(|pair| pair[0].0 <= pair[1].0));

        let rune = oss_rows("", 1, 0, false);
        assert_eq!(rune.len(), 2, "Rune 来源应为 rune + rune-kit");
        assert!(rune.iter().all(|row| oss_source(row.3) == "Rune"));

        let orbit = oss_rows("", 3, 0, false);
        assert_eq!(orbit.len(), 1);
        assert_eq!(orbit[0].0, "orbit-core");

        let by_query = oss_rows("serde", 0, 0, false);
        assert!(by_query.iter().any(|row| row.0 == "serde_json"));
        assert!(!by_query.iter().any(|row| row.0 == "tokio"));

        let by_license = oss_rows("", 0, 1, true);
        assert!(by_license.windows(2).all(|pair| pair[0].2 >= pair[1].2));
        let desc_names = oss_rows("", 0, 0, true);
        assert_eq!(desc_names[0].0, all.last().unwrap().0);
    }

    /// 节假日缓存汇总与按年倒序分组。
    #[test]
    fn holiday_cache_summary_and_groups() {
        use orbit_core::api::holiday_api::HolidayInfo;
        let cache = vec![
            HolidayInfo {
                date: "2026-01-01".to_string(),
                year: 2026,
                is_holiday: true,
                name: "元旦".to_string(),
            },
            HolidayInfo {
                date: "2026-02-14".to_string(),
                year: 2026,
                is_holiday: false,
                name: "补班".to_string(),
            },
            HolidayInfo {
                date: "2025-10-01".to_string(),
                year: 2025,
                is_holiday: true,
                name: "国庆".to_string(),
            },
        ];
        assert_eq!(holiday_cache_summary(&cache), (3, 2, 1, 2));
        assert_eq!(holiday_year_groups(&cache), vec![(2026, 2), (2025, 1)]);
    }

    /// 恢复预览表计数：按业务表顺序、过滤 0 值、未知表尾随。
    #[test]
    fn restore_table_counts_orders_and_filters_zero() {
        let mut counts = std::collections::BTreeMap::new();
        counts.insert("todo_templates".to_string(), 3usize);
        counts.insert("todo_tasks".to_string(), 12);
        counts.insert("todo_projects".to_string(), 0);
        counts.insert("todo_reminders".to_string(), 2);
        counts.insert("custom_table".to_string(), 4);
        assert_eq!(
            restore_table_counts(&counts),
            vec![
                "任务 12".to_string(),
                "提醒 2".to_string(),
                "模板 3".to_string(),
                "custom_table 4".to_string(),
            ]
        );
    }

    /// 关于页「开源许可/开源组件」的 Rune 版本必须随 Cargo.toml pin 的 rev 同步，
    /// 防止上游追新时只改清单不改界面（R44 曾停留在 2f4529ff）。
    #[test]
    fn oss_rune_version_tracks_cargo_manifest_rev() {
        let manifest = include_str!("../../Cargo.toml");
        let rev = manifest
            .lines()
            .find_map(|line| line.split("rev = \"").nth(1))
            .and_then(|rest| rest.split('"').next())
            .expect("Cargo.toml 缺少 rune rev");
        assert!(rev.len() >= 8, "rev 过短：{rev}");
        let expected = format!("dev {}", &rev[..8]);
        for name in ["rune", "rune-kit"] {
            let (_, version, _, _) = OSS_COMPONENTS
                .iter()
                .find(|component| component.0 == name)
                .unwrap_or_else(|| panic!("OSS_COMPONENTS 缺少 {name}"));
            assert_eq!(
                *version, expected,
                "{name} 关于页版本未随 Cargo.toml rev 更新"
            );
        }
    }
}
