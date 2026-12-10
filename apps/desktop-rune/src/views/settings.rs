//! 设置页（核心分区）：外观（主题三档）/ 待办（隐藏已完成）/ 关于。
//!
//! 外壳几何照 GPUI `views/settings.rs`：左导航 184、内容最大宽 720、行 44、
//! 卡头 20/14、卡脚 11。主题切换即时落 `rune_settings.json`。

use rune::{El, col, el, icon, row, text};

use crate::state::{self, State, ThemeMode};
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets;
use crate::ui::widgets::NONE;

pub fn render(s: &State, p: &Palette) -> El {
    let section = s.settings_section.min(3);
    row()
        .key("settings-page")
        .w_full()
        .h_full()
        .child(nav(s, p, section))
        .child(
            col()
                .key("settings-scroll")
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .scroll(rune::ScrollSpec::default())
                .px(40.0)
                .py(SPACE_XXL)
                .items_center()
                .child(
                    col()
                        .key("settings-column")
                        .w_full()
                        .max_w(720.0)
                        .gap(SPACE_XL)
                        .child(match section {
                            1 => todo_card(s, p),
                            2 => sync_card(p),
                            3 => about_card(p),
                            _ => appearance_card(s, p),
                        }),
                ),
        )
}

fn nav(s: &State, p: &Palette, active: u8) -> El {
    let item = |key: &'static str, name: &'static str, ic: &'static rune::Icon, on: bool| {
        row()
            .key(key)
            .role("button")
            .label(name)
            .focusable(true)
            .w_full()
            .h(44.0)
            .px(SPACE_LG)
            .gap(SPACE_LG)
            .center_y()
            .radius(RADIUS_MENU)
            .fill(if on { p.accent_soft() } else { NONE })
            .hover(if on { p.accent_on_control() } else { p.hover })
            .on_press(move |s: &mut State| {
                s.settings_section = match key {
                    "set-appearance" => 0,
                    "set-todo" => 1,
                    "set-sync" => 2,
                    _ => 3,
                };
            })
            .child(icon(ic, ICON_MD).color(if on { p.accent } else { p.muted }))
            .child(
                text(name)
                    .font(theme::TEXT_SMALL)
                    .color(if on { p.accent } else { p.ink }),
            )
    };
    let _ = s;
    col()
        .key("settings-nav")
        .w(NAV_WIDTH)
        .h_full()
        .padding(SPACE_MD)
        .gap(2.0)
        .fill(p.layer)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.stroke)
        .child(
            text("设置")
                .font(theme::TEXT_14_SEMIBOLD)
                .color(p.ink)
                .px(SPACE_LG)
                .pt(SPACE_MD)
                .pb(SPACE_LG),
        )
        .child(item("set-appearance", "外观", &icons::SUN, active == 0))
        .child(item("set-todo", "待办", &icons::LIST_TODO, active == 1))
        .child(item("set-sync", "同步", &icons::CLOUD, active == 2))
        .child(item("set-about", "关于", &icons::INFO, active == 3))
        .child(el().grow(1.0))
        .child(
            text("改动自动保存 · 本地优先")
                .font(theme::TEXT_CAPTION)
                .color(p.faint)
                .px(SPACE_LG)
                .py(SPACE_MD),
        )
}

fn appearance_card(s: &State, p: &Palette) -> El {
    let mut segment = row()
        .key("theme-segment")
        .h(CONTROL_MEDIUM + 4.0)
        .padding(2.0)
        .gap(2.0)
        .radius(RADIUS_MENU)
        .border(1.0, p.stroke)
        .fill(p.layer);
    for mode in [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark] {
        let active = s.theme_mode == mode;
        segment = segment.child(
            el().key(format!("theme-{}", mode.pref()))
                .role("button")
                .label(mode.label())
                .focusable(true)
                .h(CONTROL_MEDIUM)
                .px(SPACE_LG)
                .center()
                .radius(RADIUS)
                .fill(if active { p.control_checked } else { NONE })
                .border(
                    if active { 1.0 } else { 0.0 },
                    if active { p.stroke } else { NONE },
                )
                .hover(p.hover)
                .press(p.press)
                .on_press(move |s: &mut State| {
                    s.theme_mode = mode;
                    state::save_prefs(s);
                })
                .child(text(mode.label()).font(theme::TEXT_SMALL).color(if active {
                    p.ink
                } else {
                    p.muted
                })),
        );
    }
    settings_card(
        p,
        "外观",
        "主题、强调色与字号",
        vec![setting_row(p, "主题", Some(segment))],
    )
}

fn todo_card(s: &State, p: &Palette) -> El {
    let on = s.hide_completed;
    let toggle = el()
        .key("hide-completed")
        .role("switch")
        .label("隐藏已完成")
        .checked(on)
        .focusable(true)
        .w(38.0)
        .h(22.0)
        .radius(11.0)
        .fill(if on { p.accent } else { p.control })
        .motion(rune::Spring::new(0.2, 0.0))
        .on_press(|s: &mut State| {
            s.hide_completed = !s.hide_completed;
            s.rebuild_rows();
            state::save_prefs(s);
        })
        .child(
            el().absolute(if on { 18.0 } else { 2.0 }, 2.0)
                .size(18.0, 18.0)
                .radius(9.0)
                .fill(p.control_checked)
                .shadow(1.0, 3.0, p.stroke),
        );
    settings_card(
        p,
        "待办",
        "列表与完成行为",
        vec![setting_row(p, "隐藏已完成", Some(toggle))],
    )
}

fn sync_card(p: &Palette) -> El {
    settings_card(
        p,
        "同步",
        "云同步与端到端加密",
        vec![
            setting_row(p, "同步状态", None),
            setting_row(p, "WebDAV / S3 / OSS 连接", None),
            setting_row(p, "同步密码与账本", None),
        ],
    )
    .child(
        col()
            .key("sync-hint")
            .w_full()
            .padding(SPACE_XL)
            .gap(SPACE_SM)
            .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
            .child(
                text("尚未配置云同步")
                    .font(theme::TEXT_SMALL_MEDIUM)
                    .color(p.ink),
            )
            .child(
                text("同步引擎、增量协议与冲突记录由 orbit-core 提供；本壳的同步设置表单在后续批次接入，当前任务数据完整保存在本地。")
                    .font(theme::TEXT_SMALL)
                    .color(p.muted)
                    .wrap(),
            ),
    )
}

fn about_card(p: &Palette) -> El {
    settings_card(
        p,
        "关于",
        "版本与本地优先说明",
        vec![
            setting_row(p, &format!("版本 {}", env!("CARGO_PKG_VERSION")), None),
            setting_row(p, "本地优先 · 无账号 · 无遥测", None),
            setting_row(p, "数据目录与 Tauri/GPUI 壳共用", None),
        ],
    )
}

fn settings_card(p: &Palette, title: &'static str, desc: &'static str, rows: Vec<El>) -> El {
    let count = rows.len();
    let mut body = col().key("settings-card-body").w_full();
    for (i, row) in rows.into_iter().enumerate() {
        body = body.child(if i + 1 == count {
            row.border_sides([0.0; 4], p.stroke)
        } else {
            row.border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
        });
    }
    widgets::card(p).w_full().child(
        col()
            .key("settings-card")
            .w_full()
            .child(
                col()
                    .key("settings-card-head")
                    .w_full()
                    .px(SPACE_XL)
                    .pt(SPACE_XL)
                    .pb(SPACE_LG)
                    .gap(SPACE_XS)
                    .child(text(title).font(theme::TEXT_20_SEMIBOLD).color(p.ink))
                    .child(text(desc).font(theme::TEXT_SMALL).color(p.muted)),
            )
            .child(body),
    )
}

fn setting_row(p: &Palette, label: &str, control: Option<El>) -> El {
    let mut r = row()
        .key(format!("setting-{label}"))
        .w_full()
        .h(44.0)
        .px(SPACE_XL)
        .gap(SPACE_XL)
        .center_y()
        .child(
            text(label.to_string())
                .font(theme::TEXT_SMALL)
                .color(p.ink)
                .w(200.0),
        )
        .child(el().grow(1.0));
    if let Some(control) = control {
        r = r.child(control);
    }
    r
}
