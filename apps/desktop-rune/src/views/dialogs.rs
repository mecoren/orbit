//! 全局弹层：标签管理 / 保存筛选器编辑。
//!
//! 几何照 GPUI（Argus 基线）：标签卡 480、筛选器卡 520，遮罩 0.28/0.45，
//! 卡面 `flyout` + 8 圆角；点遮罩关闭、卡内点击不透传。
//! 条件为 14 键白名单 JSON，本模块只负责表单编排，序列化在 `state`。

use rune::{Color, El, col, el, icon, row, text};
use rune_kit::{TextArea, TextInput};

use crate::logic;
use crate::state::State;
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets::{self, NONE, ScrollWithBar};

/// 与 `color_palette` 前 12 色同源（标签不提供自由取色）。
pub const SWATCHES: [(&str, &str); 12] = [
    ("蓝", "#3B82F6"),
    ("靛", "#6366F1"),
    ("紫", "#8B5CF6"),
    ("粉", "#EC4899"),
    ("红", "#EF4444"),
    ("橙", "#F97316"),
    ("琥珀", "#F59E0B"),
    ("黄", "#EAB308"),
    ("绿", "#22C55E"),
    ("青", "#14B8A6"),
    ("天蓝", "#0EA5E9"),
    ("灰", "#64748B"),
];

const LABEL_SHEET_WIDTH: f32 = 480.0;
const FILTER_SHEET_WIDTH: f32 = 520.0;

/// Argus 对话框卡面（`dialog_body` + `dialog_footer`，`dialogs/frame.rs`）：
/// 标题 20/500、正文 13 muted、正文区 pt22/px24/pb20 gap10；
/// 页脚 px24/py16 gap8 + 1px 顶边 stroke + layer 底；按钮最小宽 96。
/// 卡面描边/圆角由 `modal_root` 统一（stroke_strong + 8）。
fn dialog_frame(p: &Palette, title: &str, body: &str, buttons: Vec<El>) -> El {
    let mut footer = row()
        .w_full()
        .px(24.0)
        .py(16.0)
        .gap(8.0)
        .justify_end()
        .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
        .fill(p.layer);
    for button in buttons {
        footer = footer.child(button);
    }
    col()
        .key("dialog-frame")
        .gap(0.0)
        .child(
            col()
                .w_full()
                .pt(22.0)
                .px(24.0)
                .pb(20.0)
                .gap(10.0)
                .child(
                    text(title.to_string())
                        .font(theme::display_style(theme::TEXT_20_MEDIUM))
                        .color(p.ink),
                )
                .child(
                    text(body.to_string())
                        .font(theme::style(theme::TEXT_UI))
                        .color(p.muted)
                        .wrap(),
                ),
        )
        .child(footer)
}

/// 不可逆操作 5 秒冷静期确认（Tauri DangerousConfirmDialog 同口径）：
/// 确认钮在倒计时走完前禁用，文案随剩余秒数变化。
pub(crate) fn danger_modal(s: &State, p: &Palette) -> El {
    let Some(danger) = &s.danger else {
        return el().key("danger-empty");
    };
    let remaining = s.danger_remaining();
    let confirm_label = if remaining > 0 {
        format!("请阅读后果（{remaining}s）")
    } else {
        danger.confirm_label.to_string()
    };
    // Apple 危险操作：浅灰实心底 + ember 字（不铺红底，与取消同档面）。
    let (bg, fg, border) = if remaining > 0 {
        (p.control, p.faint, p.stroke)
    } else {
        (p.control, p.danger, p.stroke)
    };
    let confirm = el()
        .key("danger-confirm")
        .role("button")
        .label(confirm_label.clone())
        .help(confirm_label.clone())
        .focusable(remaining == 0)
        .disabled(remaining > 0)
        .h(CONTROL_HEIGHT)
        .min_w(96.0)
        .px(SPACE_XL)
        .center()
        .radius(RADIUS_PILL)
        .fill(bg)
        .border(1.0, border)
        .hover_fill(if remaining > 0 { bg } else { p.control_hover })
        .press_fill(if remaining > 0 { bg } else { p.press })
        .on_press(|s: &mut State| s.confirm_danger())
        .child(
            text(confirm_label)
                .font(theme::style(theme::TEXT_UI_SEMIBOLD))
                .color(fg),
        );
    // Argus 页脚顺序：确认在左、取消最右（右对齐）。
    let card = dialog_frame(
        p,
        &danger.title,
        &danger.message,
        vec![
            confirm,
            widgets::action_button(p, "danger-cancel", "取消", false, |s: &mut State| {
                s.cancel_danger()
            })
            .min_w(96.0),
        ],
    )
    .w(420.0);
    modal_root(p, "danger-modal", |s| s.cancel_danger(), card)
}

/// 普通二次确认弹层（断开同步 / 明文导出风险告知；无 5s 冷静期）。
pub(crate) fn simple_confirm_modal(s: &State, p: &Palette) -> El {
    let Some(confirm) = &s.simple_confirm else {
        return el().key("simple-confirm-empty");
    };
    let confirm_label = confirm.confirm_label;
    let ok = el()
        .key("simple-confirm-ok")
        .role("button")
        .label(confirm_label)
        .help(confirm_label)
        .focusable(true)
        .h(CONTROL_HEIGHT)
        .min_w(96.0)
        .px(SPACE_XL)
        .center()
        .radius(RADIUS_PILL)
        .fill(if p.dark {
            Color {
                a: 0.92,
                ..p.accent
            }
        } else {
            Color {
                a: 0.86,
                ..p.accent
            }
        })
        .hover(p.accent)
        .press(Color {
            a: 0.90,
            ..p.accent
        })
        .on_press(|s: &mut State, tx: &mut rune::Tx| s.confirm_simple(tx))
        .child(
            text(confirm_label)
                .font(theme::style(theme::TEXT_UI_SEMIBOLD))
                .color(p.on_accent),
        );
    let card = dialog_frame(
        p,
        confirm.title,
        &confirm.message,
        vec![
            ok,
            widgets::action_button(
                p,
                "simple-confirm-cancel",
                "取消",
                false,
                |s: &mut State| s.cancel_simple_confirm(),
            )
            .min_w(96.0),
        ],
    )
    .w(420.0);
    modal_root(
        p,
        "simple-confirm-modal",
        |s| s.cancel_simple_confirm(),
        card,
    )
}

/// 新建抽屉草稿保护：「放弃这份草稿？」（Tauri task-create-drawer 同口径）。
pub(crate) fn discard_create_modal(_s: &State, p: &Palette) -> El {
    let card = dialog_frame(
        p,
        "放弃这份草稿？",
        "已填写的标题、描述、日期、标签等不会保存。",
        vec![
            widgets::action_button(
                p,
                "create-discard",
                "放弃草稿",
                true,
                |s: &mut State| s.discard_create(),
            )
            .min_w(96.0),
            widgets::action_button(p, "create-keep", "继续编辑", false, |s: &mut State| {
                s.keep_create()
            })
            .min_w(96.0),
        ],
    )
    .w(420.0);
    modal_root(p, "create-discard", State::keep_create, card)
}

/// 自定义主题编辑器：名称 + 基底亮暗 + 强调色（12 色板，与标签同源）。
pub(crate) fn theme_editor_modal(s: &State, p: &Palette, dark: bool) -> El {
    let kit = s.kit(dark);
    let mut swatches = row().gap(SPACE_SM);
    for (name, hex) in SWATCHES {
        let on = s.theme_editor_accent.eq_ignore_ascii_case(hex);
        let hex_owned = hex.to_string();
        swatches = swatches.child(
            el().key(format!("theme-color-{name}"))
                .role("button")
                .focusable(true)
                .label(format!("主题颜色 {name}"))
                .help(format!("选择主题强调色：{name}"))
                .size(32.0, 32.0)
                .radius(16.0)
                .border(2.0, if on { p.ink } else { p.stroke })
                .fill(parse_hex(hex, p.accent))
                .hover_border(p.accent)
                .press(p.press)
                .on_press(move |s: &mut State| s.set_theme_editor_accent(&hex_owned)),
        );
    }
    let mut actions = row().w_full().gap(SPACE_MD).center_y();
    if s.theme_editor_id.is_some() {
        actions = actions.child(action_button(
            p,
            "theme-delete",
            if s.theme_editor_confirm_delete {
                "确认删除"
            } else {
                "删除主题"
            },
            false,
            |s: &mut State| s.delete_theme_editor(),
        ));
    }
    actions = actions
        .child(el().grow(1.0))
        .child(action_button(p, "theme-cancel", "取消", false, |s| {
            s.close_theme_editor()
        }))
        .child(action_button(p, "theme-save", "保存", true, |s| {
            s.save_theme_editor()
        }));
    let card = col()
        .key("theme-editor-card")
        .w(520.0)
        .gap(SPACE_LG)
        .padding(SPACE_XXL)
        .child(
            row()
                .w_full()
                .gap(SPACE_MD)
                .center_y()
                .child(
                    text(if s.theme_editor_id.is_some() {
                        "编辑自定义主题"
                    } else {
                        "新增自定义主题"
                    })
                    .font(theme::style(theme::TEXT_MD_SEMIBOLD))
                    .color(p.ink),
                )
                .child(el().grow(1.0))
                .child(widgets::kbd(p, "Esc")),
        )
        .child(
            TextInput::new(&s.theme_editor_name)
                .placeholder("主题名称")
                .width(None)
                .on_edit(|s: &mut State| &mut s.theme_editor_name)
                .on_submit(|s: &mut State, _| s.save_theme_editor())
                .build(kit)
                .key("theme-name"),
        )
        .child(widgets::segmented(
            p,
            "theme-base-segment",
            &["浅色基底", "深色基底"],
            usize::from(s.theme_editor_dark),
            |s: &mut State, index| s.theme_editor_dark = index == 1,
        ))
        .child(
            text("强调色")
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.faint),
        )
        .child(swatches)
        .child(
            row()
                .key("theme-accent-hex-row")
                .w_full()
                .gap(SPACE_MD)
                .center_y()
                .child(
                    text("自定义色值")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                )
                .child(
                    el().grow(1.0).min_w(0.0).child(
                        TextInput::new(&s.theme_editor_accent_input)
                            .placeholder("#RRGGBB")
                            .plain()
                            .width(None)
                            .height(28.0)
                            .on_edit(|s: &mut State| &mut s.theme_editor_accent_input)
                            .on_change(|s: &mut State, _| s.apply_theme_editor_accent_input())
                            .on_submit(|s: &mut State, _| s.apply_theme_editor_accent_input())
                            .build(kit)
                            .key("theme-accent-hex"),
                    ),
                ),
        )
        .child(
            row()
                .key("theme-preview")
                .w_full()
                .h(40.0)
                .px(SPACE_MD)
                .gap(SPACE_SM)
                .center_y()
                .radius(RADIUS)
                .fill(p.control)
                .border(1.0, p.stroke)
                .child(
                    el().size(10.0, 10.0)
                        .radius(5.0)
                        .fill(parse_hex(&s.theme_editor_accent, p.accent)),
                )
                .child(
                    text("强调色预览：勾选 / 选中态 / 按钮")
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(p.ink),
                )
                .child(el().grow(1.0))
                .child(widgets::checkbox(
                    p,
                    "theme-preview-check",
                    true,
                    "预览勾选",
                    None,
                    |_: &mut State| {},
                )),
        )
        .child(actions);
    modal_root(p, "theme-editor", State::close_theme_editor, card)
}

pub(crate) fn modal_root(p: &Palette, key: &'static str, close: fn(&mut State), card: El) -> El {
    el().key(key)
        .role("dialog")
        .modal_trap()
        .on_escape(move |s: &mut State, _| close(s))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(p.scrim)
        // Argus 弹层入场：遮罩 167ms 淡入、卡面 250ms scale .96 → 1（退出即时）。
        .transition(rune::Transition::opacity())
        .transition_motion(
            rune::Curve::tween(0.167, rune::Easing::EASE_OUT),
            rune::Anim::INSTANT,
        )
        .on_press(close)
        .child(
            col()
                .w_full()
                .h_full()
                .items_center()
                .justify_center()
                .child(
                    // Argus `presence`：卡面缩放 250ms `(0,0,0,1)`、淡入独立 83ms（线性）。
                    el().transition(rune::Transition::opacity())
                        .transition_motion(
                            rune::Curve::tween(0.083, rune::Easing::LINEAR),
                            rune::Anim::INSTANT,
                        )
                        .child(
                            card.radius(RADIUS_CARD)
                                .border(1.0, p.stroke_strong)
                                .fill(p.flyout)
                                .clip_rounded(RADIUS_CARD)
                                // Argus 对话框双层投影：亮 8/28 .14 + 2/6 .06，
                                // 暗 12/32 .42 + 2/8 .25（`shadow` 按调用累积）。
                                .shadow(
                                    if p.dark { 12.0 } else { 8.0 },
                                    if p.dark { 32.0 } else { 28.0 },
                                    crate::theme::rgba(0x000000, if p.dark { 0.32 } else { 0.10 }),
                                )
                                .shadow(
                                    2.0,
                                    if p.dark { 8.0 } else { 6.0 },
                                    crate::theme::rgba(0x000000, if p.dark { 0.18 } else { 0.05 }),
                                )
                                .transition(rune::Transition::scale(0.96))
                                .transition_motion(
                                    rune::Curve::tween(
                                        0.25,
                                        rune::Easing::cubic(0.0, 0.0, 0.0, 1.0),
                                    ),
                                    rune::Anim::INSTANT,
                                )
                                .on_press(|_: &mut State| {}),
                        ),
                ),
        )
}

/// 右侧全高抽屉根（GPUI `views/create.rs`：560 宽、无边距/无圆角/左侧 1px 描边）。
pub(crate) fn drawer_root(p: &Palette, key: &'static str, close: fn(&mut State), card: El) -> El {
    el().key(key)
        .role("dialog")
        .modal_trap()
        .on_escape(move |s: &mut State, _| close(s))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(p.scrim)
        .transition(rune::Transition::opacity())
        .transition_motion(
            rune::Curve::tween(0.167, rune::Easing::EASE_OUT),
            rune::Anim::INSTANT,
        )
        .on_press(close)
        // 抽屉从标题栏下沿开始：原生 caption 在标题带右侧，全高覆盖会把窗控
        // 压在抽屉头下面（点不到关闭/最大化）。
        .child(
            col().w_full().h_full().pt(TITLE_BAR_HEIGHT).child(
                row().w_full().grow(1.0).min_h(0.0).justify_end().child(
                    card.h_full()
                        .w(560.0)
                        .border_sides([0.0, 0.0, 0.0, 1.0], p.stroke)
                        .fill(p.flyout)
                        .on_press(|_: &mut State| {}),
                ),
            ),
        )
}

// ── 标签管理 ────────────────────────────────────────────────────────────────

pub fn label_manager(s: &State, p: &Palette, dark: bool) -> El {
    let kit = s.kit(dark);
    let editor = &s.label_editor;
    let labels = s
        .snapshot
        .as_ref()
        .map(|snap| snap.labels.as_slice())
        .unwrap_or(&[]);

    let mut list = col().key("label-list").w_full().gap(0.0);
    for label in labels {
        let id = label.id;
        let title = label.title.clone();
        let color = parse_hex(&label.hex_color, p.accent);
        let confirming = editor.confirm_delete == Some(id);
        let editing = editor.edit_id == Some(id);
        let mut line = row()
            .key(format!("label-row-{id}"))
            .w_full()
            .min_h(40.0)
            .px(SPACE_MD)
            .gap(SPACE_MD)
            .center_y()
            .radius(RADIUS)
            .hover(p.hover)
            .child(el().size(10.0, 10.0).radius(5.0).fill(color));
        if editing {
            // 行内编辑（Tauri label-manager 同口径）：行内输入 + 回车/保存，取消退出。
            line = line
                .child(
                    el().grow(1.0).min_w(0.0).child(
                        TextInput::new(&editor.name)
                            .placeholder("标签名称")
                            .width(None)
                            .height(28.0)
                            .on_edit(|s: &mut State| &mut s.label_editor.name)
                            .on_submit(|s: &mut State, _| s.save_label())
                            .build(kit),
                    ),
                )
                .child(action_button(p, "label-save", "保存", true, |s| {
                    s.save_label()
                }))
                .child(action_button(p, "label-cancel", "取消", false, |s| {
                    s.cancel_label_edit()
                }));
        } else if confirming {
            line = line
                .child(
                    text(title)
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(p.ink)
                        .grow(1.0)
                        .truncate(),
                )
                .child(
                    text("删除后任务上的该标签一并移除")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.danger),
                )
                .child(action_button(
                    p,
                    "label-cancel-delete",
                    "取消",
                    false,
                    |s| s.label_editor.confirm_delete = None,
                ))
                .child(action_button(
                    p,
                    "label-confirm-delete",
                    "确认删除",
                    true,
                    move |s| s.delete_label(id),
                ));
        } else {
            line = line
                .child(
                    text(title)
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(p.ink)
                        .grow(1.0)
                        .truncate(),
                )
                .child(action_button(p, "label-edit", "编辑", false, move |s| {
                    s.begin_label_edit(id)
                }))
                .child(action_button(
                    p,
                    "label-delete",
                    "删除",
                    false,
                    move |s| s.label_editor.confirm_delete = Some(id),
                ));
        }
        list = list.child(line);
    }
    if labels.is_empty() {
        list = list.child(
            text("还没有标签")
                .font(theme::style(theme::TEXT_XS))
                .color(p.faint)
                .px(SPACE_MD)
                .py(SPACE_MD),
        );
    }

    let mut swatches = row().key("label-swatches").gap(SPACE_SM);
    for (name, hex) in SWATCHES {
        let selected = editor.color.eq_ignore_ascii_case(hex);
        swatches = swatches.child(
            el().key(format!("label-swatch-{hex}"))
                .role("button")
                .label(format!("颜色 {name}"))
                .help(name)
                .focusable(true)
                .size(22.0, 22.0)
                .radius(11.0)
                .fill(parse_hex(hex, p.accent))
                .border(
                    if selected { 2.0 } else { 1.0 },
                    if selected { p.ink } else { p.stroke },
                )
                .hover_border(p.accent)
                .press(p.press)
                .on_press(move |s: &mut State| s.set_label_color(hex)),
        );
    }

    let mut card = col()
        .key("label-manager")
        .w(LABEL_SHEET_WIDTH)
        .max_h(560.0)
        .padding(SPACE_XXL)
        .gap(SPACE_LG);
    card = card
        .child(
            row()
                .w_full()
                .center_y()
                .gap(SPACE_MD)
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(
                            text("标签管理")
                                .font(theme::style(theme::TEXT_14_SEMIBOLD))
                                .color(p.ink),
                        )
                        .child(
                            text("标签用于跨项目的横向归类；删除后任务上的该标签一并移除。")
                                .font(theme::style(theme::TEXT_CAPTION))
                                .color(p.faint),
                        ),
                )
                .child(action_button(p, "label-close", "关闭", false, |s| {
                    s.close_label_manager()
                })),
        )
        .child(
            col()
                .key("label-list-scroll")
                .w_full()
                .max_h(240.0)
                .scroll(rune::ScrollSpec::default())
                .child(list)
                .scroll_with_bar(p),
        );
    if let Some(message) = &editor.message {
        card = card.child(
            text(message.clone())
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.danger),
        );
    }
    if editor.edit_id.is_none() {
        card = card.child(
            row()
                .w_full()
                .gap(SPACE_MD)
                .center_y()
                .child(
                    TextInput::new(&editor.name)
                        .placeholder("标签名称")
                        .width(None)
                        .height(32.0)
                        .on_edit(|s: &mut State| &mut s.label_editor.name)
                        .on_submit(|s: &mut State, _| s.save_label())
                        .build(kit),
                )
                .child(action_button(p, "label-add", "添加", true, |s| {
                    s.save_label()
                })),
        );
    }
    card = card.child(swatches).child(
        text(if editor.edit_id.is_some() {
            "正在行内编辑：回车或点「保存」写回，色板改色后一并保存。"
        } else {
            "选择颜色后输入名称，回车或点「添加」创建。"
        })
        .font(theme::style(theme::TEXT_CAPTION))
        .color(p.faint),
    );

    modal_root(p, "label-scrim", |s| s.close_label_manager(), card)
}

// ── 保存筛选器 ──────────────────────────────────────────────────────────────

pub fn filter_editor(s: &State, p: &Palette, dark: bool) -> El {
    let kit = s.kit(dark);
    let editor = &s.filter_editor;
    let filters = s
        .snapshot
        .as_ref()
        .map(|snap| snap.saved_filters.as_slice())
        .unwrap_or(&[]);

    let mut list = col().key("filter-list").w_full().gap(0.0);
    for filter in filters {
        let id = filter.id;
        let name = filter.name.clone();
        let summary = logic::parse_saved_filter_conditions(&filter.conditions)
            .map(|conditions| logic::saved_filter_summary(&conditions))
            .unwrap_or_else(|| "条件损坏".to_string());
        let editing = editor.edit_id == Some(id);
        let mut line = row()
            .key(format!("filter-row-{id}"))
            .w_full()
            .min_h(40.0)
            .px(SPACE_MD)
            .gap(SPACE_MD)
            .center_y()
            .radius(RADIUS)
            .fill(if editing { p.accent_soft() } else { NONE })
            .hover(p.hover)
            .child(icon(&icons::FILTER, ICON_SM).color(if editing { p.accent } else { p.muted }))
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .child(
                        text(name)
                            .font(theme::style(theme::TEXT_SMALL))
                            .color(if editing { p.accent } else { p.ink })
                            .truncate(),
                    )
                    .child(
                        text(summary)
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.faint)
                            .truncate(),
                    ),
            )
            .child(action_button(p, "filter-edit", "编辑", false, move |s| {
                s.begin_filter_edit(id)
            }));
        if editor.confirm_delete == Some(id) {
            line = line
                .child(action_button(
                    p,
                    "filter-delete-cancel",
                    "取消",
                    false,
                    |s| s.filter_editor.confirm_delete = None,
                ))
                .child(action_button(
                    p,
                    "filter-delete-confirm",
                    "确认删除",
                    true,
                    move |s| s.delete_filter(id),
                ));
        } else {
            line = line.child(action_button(
                p,
                "filter-delete",
                "删除",
                false,
                move |s| s.filter_editor.confirm_delete = Some(id),
            ));
        }
        if editing {
            line = line.child(
                text("正在编辑")
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.accent),
            );
        }
        list = list.child(line);
    }
    if filters.is_empty() {
        list = list.child(
            text("还没有保存的筛选器")
                .font(theme::style(theme::TEXT_XS))
                .color(p.faint)
                .px(SPACE_MD)
                .py(SPACE_MD),
        );
    }

    let chip_row = |key: &'static str, items: Vec<(&'static str, bool, u8)>| -> El {
        let mut row_ = row().key(key).gap(SPACE_XS);
        for (label, selected, value) in items {
            row_ = row_.child(
                el().key(format!("{key}-{value}"))
                    .role("button")
                    .label(label)
                    .checked(selected)
                    .focusable(true)
                    .h(24.0)
                    .px(SPACE_MD)
                    .center()
                    .radius(RADIUS)
                    .fill(if selected { p.accent_soft() } else { p.control })
                    .hover(p.hover)
                    .press(p.press)
                    .on_press(move |s: &mut State| match key {
                        "filter-status" => s.filter_editor.status = value,
                        "filter-priority" => s.filter_editor.priority = value as i32 - 1,
                        "filter-due" => s.set_filter_due_range(value),
                        _ => {}
                    })
                    .child(
                        text(label)
                            .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                            .color(if selected { p.accent } else { p.muted }),
                    ),
            );
        }
        row_
    };

    let status = chip_row(
        "filter-status",
        vec![
            ("不限", editor.status == 0, 0),
            ("待处理", editor.status == 1, 1),
            ("进行中", editor.status == 2, 2),
            ("已完成", editor.status == 3, 3),
        ],
    );
    let priority = chip_row(
        "filter-priority",
        std::iter::once(("不限", editor.priority < 0, 0))
            .chain(
                logic::PRIORITY_LABELS
                    .iter()
                    .enumerate()
                    .map(|(i, label)| (*label, editor.priority == i as i32, i as u8 + 1)),
            )
            .collect(),
    );
    let due = chip_row(
        "filter-due",
        vec![
            ("不限", editor.due_range == 0, 0),
            ("1天", editor.due_range == 1, 1),
            ("3天", editor.due_range == 2, 2),
            ("7天", editor.due_range == 3, 3),
            ("14天", editor.due_range == 4, 4),
            ("30天", editor.due_range == 5, 5),
            ("90天", editor.due_range == 6, 6),
            ("仅逾期", editor.due_range == 7, 7),
        ],
    );

    let mut projects = row()
        .key("filter-projects")
        .w_full()
        .flex_wrap()
        .gap(SPACE_XS);
    let any_project = editor.projects.is_empty();
    projects = projects.child(
        el().key("filter-project-any")
            .role("button")
            .label("任意项目")
            .checked(any_project)
            .focusable(true)
            .h(24.0)
            .px(SPACE_MD)
            .center()
            .radius(RADIUS)
            .fill(if any_project {
                p.accent_soft()
            } else {
                p.control
            })
            .hover(p.hover)
            .press(p.press)
            .on_press(|s: &mut State| s.filter_editor.projects.clear())
            .child(
                text("任意")
                    .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                    .color(if any_project { p.accent } else { p.muted }),
            ),
    );
    if let Some(snap) = &s.snapshot {
        for project in snap.projects.iter() {
            let id = project.id;
            let on = editor.projects.contains(&id);
            projects = projects.child(
                el().key(format!("filter-project-{id}"))
                    .role("checkbox")
                    .label(project.title.clone())
                    .checked(on)
                    .focusable(true)
                    .h(24.0)
                    .px(SPACE_MD)
                    .center()
                    .radius(RADIUS)
                    .fill(if on { p.accent_soft() } else { p.control })
                    .hover(p.hover)
                    .on_press(move |s: &mut State| {
                        if !s.filter_editor.projects.remove(&id) {
                            s.filter_editor.projects.insert(id);
                        }
                    })
                    .child(
                        text(project.title.clone())
                            .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                            .color(if on { p.accent } else { p.muted }),
                    ),
            );
        }
    }
    let mut labels = row()
        .key("filter-labels")
        .w_full()
        .flex_wrap()
        .gap(SPACE_XS);
    let any_label = editor.labels.is_empty();
    labels = labels.child(
        el().key("filter-label-any")
            .role("button")
            .label("任意标签")
            .checked(any_label)
            .focusable(true)
            .h(24.0)
            .px(SPACE_MD)
            .center()
            .radius(RADIUS)
            .fill(if any_label {
                p.accent_soft()
            } else {
                p.control
            })
            .hover(p.hover)
            .press(p.press)
            .on_press(|s: &mut State| s.filter_editor.labels.clear())
            .child(
                text("任意")
                    .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                    .color(if any_label { p.accent } else { p.muted }),
            ),
    );
    if let Some(snap) = &s.snapshot {
        for label in snap.labels.iter() {
            let id = label.id;
            let on = editor.labels.contains(&id);
            labels = labels.child(
                el().key(format!("filter-label-{id}"))
                    .role("checkbox")
                    .label(label.title.clone())
                    .checked(on)
                    .focusable(true)
                    .h(24.0)
                    .px(SPACE_MD)
                    .center()
                    .radius(RADIUS)
                    .fill(if on { p.accent_soft() } else { p.control })
                    .hover(p.hover)
                    .on_press(move |s: &mut State| {
                        if !s.filter_editor.labels.remove(&id) {
                            s.filter_editor.labels.insert(id);
                        }
                    })
                    .child(
                        text(label.title.clone())
                            .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                            .color(if on { p.accent } else { p.muted }),
                    ),
            );
        }
    }

    let tri = |key: &'static str, value: u8, label: &'static str| -> El {
        let mut row_ = row().key(key).gap(SPACE_XS);
        for (text_label, option) in [("不限", 0u8), ("有", 1), ("无", 2)] {
            let on = value == option;
            row_ = row_.child(
                el().key(format!("{key}-{option}"))
                    .role("button")
                    .label(format!("{label}：{text_label}"))
                    .checked(on)
                    .focusable(true)
                    .h(24.0)
                    .px(SPACE_MD)
                    .center()
                    .radius(RADIUS)
                    .fill(if on { p.accent_soft() } else { p.control })
                    .hover(p.hover)
                    .on_press(move |s: &mut State| match key {
                        "filter-has-reminder" => s.filter_editor.has_reminder = option,
                        "filter-has-attachment" => s.filter_editor.has_attachment = option,
                        "filter-has-subtask" => s.filter_editor.has_open_subtask = option,
                        _ => {}
                    })
                    .child(
                        text(text_label)
                            .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                            .color(if on { p.accent } else { p.muted }),
                    ),
            );
        }
        row_
    };

    let date_row = |key: &'static str,
                    label: &'static str,
                    target: crate::state::DateTarget,
                    value: &str|
     -> El {
        let trimmed = value.trim();
        let has_value = !trimmed.is_empty();
        let display = if has_value {
            trimmed.to_string()
        } else {
            "不限".to_string()
        };
        let mut control = row().gap(SPACE_XS).center_y().child(
            el().key(key)
                .role("button")
                .label(format!("{label}：{display}"))
                .help("选择日期")
                .focusable(true)
                .h(28.0)
                .min_w(132.0)
                .px(SPACE_MD)
                .gap(SPACE_SM)
                .center_y()
                .radius(RADIUS)
                .border(1.0, p.stroke)
                .fill(p.control)
                .hover(p.hover)
                .press(p.press)
                .on_press(move |s: &mut State| {
                    let initial = s.filter_date_value(target);
                    s.open_date_picker(target, initial)
                })
                .child(icon(&icons::CALENDAR, ICON_XS).color(p.faint))
                .child(
                    text(display)
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(if has_value { p.ink } else { p.faint }),
                ),
        );
        if has_value {
            control = control.child(
                el().key(format!("{key}-clear"))
                    .role("button")
                    .label(format!("清除{label}"))
                    .help("清除日期")
                    .focusable(true)
                    .size(24.0, 24.0)
                    .center()
                    .radius(RADIUS)
                    .hover(p.hover)
                    .press(p.press)
                    .on_press(move |s: &mut State| s.set_filter_date(target, None))
                    .child(icon(&icons::X, ICON_SM).color(p.muted)),
            );
        }
        condition_row(p, label, control)
    };

    let form = col()
        .key("filter-form")
        .w_full()
        .max_h(360.0)
        .gap(SPACE_SM)
        .scroll(rune::ScrollSpec::default())
        .child(text_field(
            p,
            kit,
            "名称",
            TextInput::new(&editor.name)
                .placeholder("筛选器名称")
                .width(None)
                .height(28.0)
                .on_edit(|s: &mut State| &mut s.filter_editor.name)
                .build(kit),
        ))
        .child(condition_row(p, "状态", status))
        .child(condition_row(p, "优先级下限", priority))
        .child(condition_row(p, "截止范围", due))
        .child(condition_row(
            p,
            "仅收藏",
            action_button(
                p,
                "filter-favorite",
                if editor.favorite { "是" } else { "否" },
                editor.favorite,
                |s| s.filter_editor.favorite = !s.filter_editor.favorite,
            ),
        ))
        .child(condition_wrap_row(p, "项目", projects))
        .child(condition_wrap_row(p, "标签", labels))
        .child(date_row(
            "filter-due-from",
            "截止起",
            crate::state::DateTarget::FilterDueFrom,
            &editor.due_from.text,
        ))
        .child(date_row(
            "filter-due-until",
            "截止止",
            crate::state::DateTarget::FilterDueUntil,
            &editor.due_until.text,
        ))
        .child(date_row(
            "filter-created-from",
            "创建起",
            crate::state::DateTarget::FilterCreatedFrom,
            &editor.created_from.text,
        ))
        .child(date_row(
            "filter-done-from",
            "完成起",
            crate::state::DateTarget::FilterDoneFrom,
            &editor.done_from.text,
        ))
        .child(condition_row(
            p,
            "有提醒",
            tri("filter-has-reminder", editor.has_reminder, "有提醒"),
        ))
        .child(condition_row(
            p,
            "有附件",
            tri("filter-has-attachment", editor.has_attachment, "有附件"),
        ))
        .child(condition_row(
            p,
            "未完成子任务",
            tri(
                "filter-has-subtask",
                editor.has_open_subtask,
                "有未完成子任务",
            ),
        ))
        .scroll_with_bar(p);

    let summary = editor
        .summary()
        .unwrap_or_else(|| "条件：日期格式应为 YYYY-MM-DD".to_string());

    let mut card = col()
        .key("filter-editor")
        .w(FILTER_SHEET_WIDTH)
        .max_h(720.0)
        .padding(SPACE_XXL)
        .gap(SPACE_LG);
    card = card
        .child(
            row()
                .w_full()
                .center_y()
                .gap(SPACE_MD)
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(
                            text("保存筛选器")
                                .font(theme::style(theme::TEXT_14_SEMIBOLD))
                                .color(p.ink),
                        )
                        .child(
                            text("把常用条件存成侧栏可一键切回的筛选器。")
                                .font(theme::style(theme::TEXT_CAPTION))
                                .color(p.faint),
                        ),
                )
                .child(action_button(p, "filter-close", "关闭", false, |s| {
                    s.close_filter_editor()
                })),
        )
        .child(
            col()
                .key("filter-list-scroll")
                .w_full()
                .max_h(160.0)
                .scroll(rune::ScrollSpec::default())
                .child(list)
                .scroll_with_bar(p),
        )
        .child(form)
        .child(
            text(summary)
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.faint),
        );
    if let Some(message) = &editor.message {
        card = card.child(
            text(message.clone())
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.danger),
        );
    }
    card = card.child(
        row()
            .gap(SPACE_MD)
            .justify_end()
            .child(action_button(p, "filter-cancel", "取消", false, |s| {
                s.close_filter_editor()
            }))
            .child(
                action_button(p, "filter-save", "保存筛选器", true, |s| {
                    s.save_filter_editor()
                })
                // 条件损坏时禁止保存（state 侧同样早退，按钮态双保险）。
                .disabled(s.filter_editor.broken),
            ),
    );

    modal_root(p, "filter-scrim", |s| s.close_filter_editor(), card)
}

fn condition_row(p: &Palette, label: &'static str, control: El) -> El {
    row()
        .w_full()
        .min_h(30.0)
        .gap(SPACE_MD)
        .center_y()
        .child(
            text(label)
                .font(theme::style(theme::TEXT_SMALL))
                .color(p.muted)
                .w(88.0),
        )
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .gap(SPACE_XS)
                .scroll(rune::ScrollSpec::default())
                .child(control),
        )
}

/// 可换行条件行：项目/标签多选 chip 全量展示并自动折行（不截断、不横滚）。
fn condition_wrap_row(p: &Palette, label: &'static str, control: El) -> El {
    row()
        .w_full()
        .min_h(30.0)
        .gap(SPACE_MD)
        .items_start()
        .child(
            text(label)
                .font(theme::style(theme::TEXT_SMALL))
                .color(p.muted)
                .w(88.0)
                .pt(SPACE_XS),
        )
        .child(el().grow(1.0).min_w(0.0).child(control))
}

fn text_field(p: &Palette, _kit: &rune_kit::Kit, label: &'static str, input: El) -> El {
    row()
        .w_full()
        .min_h(30.0)
        .gap(SPACE_MD)
        .center_y()
        .child(
            text(label)
                .font(theme::style(theme::TEXT_SMALL))
                .color(p.muted)
                .w(88.0),
        )
        .child(input)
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

/// 节假日范围更新弹层（Tauri `calendar-section` 同口径：起止年份 + 进度 + 取消）。
pub fn holiday_range_modal(s: &State, p: &Palette) -> El {
    let year_row = |label: &'static str, key_prefix: &'static str, value: i64, start: bool| {
        row()
            .w_full()
            .gap(SPACE_MD)
            .center_y()
            .child(
                text(label)
                    .font(theme::style(theme::TEXT_SMALL))
                    .color(p.muted)
                    .w(72.0),
            )
            .child(widgets::icon_button_small(
                s,
                p,
                format!("{key_prefix}-minus"),
                &icons::MINUS,
                "上一年",
                false,
                move |s: &mut State| s.shift_holiday_range_year(start, -1),
            ))
            .child(
                text(value.to_string())
                    .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                    .color(p.ink),
            )
            .child(widgets::icon_button_small(
                s,
                p,
                format!("{key_prefix}-plus"),
                &icons::PLUS,
                "下一年",
                false,
                move |s: &mut State| s.shift_holiday_range_year(start, 1),
            ))
    };
    let progress_text = match s.holiday_range_progress {
        Some((done, total)) if total > 0 && s.holiday_range_busy => {
            let percent = (done as f32 / total as f32 * 100.0).round() as u32;
            format!("正在更新：{done}/{total} 年（{percent}%）")
        }
        Some((done, total)) if total > 0 => {
            format!("已更新 {done}/{total} 年")
        }
        _ => "选择起止年份后开始；更新中可取消。".to_string(),
    };
    let mut footer = row()
        .w_full()
        .gap(SPACE_MD)
        .center_y()
        .child(el().grow(1.0))
        .child(action_button(
            p,
            "holiday-range-close",
            "关闭",
            false,
            |s| s.close_holiday_range(),
        ));
    footer = footer.child(if s.holiday_range_busy {
        action_button(p, "holiday-range-cancel", "取消更新", false, |s| {
            s.cancel_holiday_range()
        })
    } else {
        action_button(p, "holiday-range-start", "开始更新", true, |s| {
            s.start_holiday_range()
        })
    });
    let card = col()
        .key("holiday-range-card")
        .w(480.0)
        .padding(SPACE_XXL)
        .gap(SPACE_LG)
        .child(
            text("更新节假日")
                .font(theme::style(theme::TEXT_MD_SEMIBOLD))
                .color(p.ink),
        )
        .child(
            text("按年份范围补写节假日数据（2013 至今年+1）；一次操作内共享进度与取消。")
                .font(theme::style(theme::TEXT_SMALL))
                .color(p.muted),
        )
        .child(year_row(
            "开始年份",
            "holiday-start",
            s.holiday_range_start,
            true,
        ))
        .child(year_row(
            "结束年份",
            "holiday-end",
            s.holiday_range_end,
            false,
        ))
        .child(
            text(progress_text)
                .font(theme::style(theme::TEXT_CAPTION))
                .color(if s.holiday_range_busy {
                    p.accent
                } else {
                    p.faint
                }),
        )
        .child(footer);
    modal_root(p, "holiday-range", State::close_holiday_range, card)
}

/// 项目回顾中心：待回顾项目 + 已回顾/暂缓/周期三动作（不做批量）。
pub fn review_center(s: &State, p: &Palette) -> El {
    let rows = s
        .snapshot
        .as_ref()
        .map(|snap| snap.review_due.as_slice())
        .unwrap_or(&[]);
    let mut list = col().key("review-list").w_full().gap(0.0);
    for entry in rows {
        let id = entry.project.id;
        let title = entry.project.title.clone();
        let interval = entry.project.review_interval_days.unwrap_or(0);
        let interval_days = entry.project.review_interval_days;
        let interval_label = match interval {
            0 => "关闭".to_string(),
            7 => "每周".to_string(),
            14 => "每两周".to_string(),
            30 => "每月".to_string(),
            90 => "每季度".to_string(),
            other => format!("每 {other} 天"),
        };
        let review_title = title.clone();
        list = list.child(
            row()
                .key(format!("review-{id}"))
                .w_full()
                .min_h(56.0)
                .px(SPACE_LG)
                .py(SPACE_MD)
                .gap(SPACE_MD)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text(title)
                                .font(theme::style(theme::TEXT_UI_MEDIUM))
                                .color(p.ink)
                                .truncate(),
                        )
                        .child(
                            text(format!(
                                "逾期 {} 天 · 还有 {} 件待处理 · 周期 {}",
                                entry.overdue_days, entry.open_task_count, interval_label
                            ))
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.faint),
                        ),
                )
                .child(action_button(
                    p,
                    "review-start",
                    "开始回顾",
                    false,
                    move |s| s.open_project_review(id, review_title.clone()),
                ))
                .child(action_button(
                    p,
                    "review-snooze",
                    "暂缓 7 天",
                    false,
                    move |s| s.snooze_project_review(id, 7),
                ))
                .child(action_button(
                    p,
                    "review-interval",
                    "改周期",
                    false,
                    move |s| s.cycle_project_review(id, interval_days),
                ))
                .child(action_button(
                    p,
                    "review-done",
                    "已回顾",
                    true,
                    move |s| s.mark_project_reviewed(id),
                )),
        );
    }
    if rows.is_empty() {
        list = list.child(
            col()
                .w_full()
                .py(48.0)
                .center()
                .child(
                    text("没有到期的项目回顾")
                        .font(theme::style(theme::TEXT_UI_MEDIUM))
                        .color(p.muted),
                )
                .child(
                    text("在项目编辑器里开启回顾周期后，会在这里按到期顺序列出。")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                ),
        );
    }
    let card = col()
        .key("review-card")
        .w(640.0)
        .max_h(640.0)
        .padding(SPACE_XXL)
        .gap(SPACE_MD)
        .child(
            row()
                .gap(SPACE_MD)
                .center_y()
                .child(
                    text("项目回顾")
                        .font(theme::style(theme::TEXT_MD_SEMIBOLD))
                        .color(p.ink),
                )
                .child(widgets::count_pill(p, rows.len()))
                .child(el().grow(1.0))
                .child(
                    el().key("review-close")
                        .role("button")
                        .focusable(true)
                        .label("关闭回顾")
                        .h(26.0)
                        .px(SPACE_MD)
                        .center()
                        .radius(RADIUS)
                        .hover(p.hover)
                        .on_press(|s: &mut State| s.close_review())
                        .child(
                            text("关闭")
                                .font(theme::style(theme::TEXT_CAPTION))
                                .color(p.muted),
                        ),
                ),
        )
        .child(
            col()
                .key("review-scroll")
                .w_full()
                .max_h(540.0)
                .scroll(rune::ScrollSpec::default())
                .child(list)
                .scroll_with_bar(p),
        );
    modal_root(p, "review-center", State::close_review, card)
}

/// 项目编辑器：新建/改名/改色/父项目/归档删除（删除行内二次确认）。
pub fn project_editor(s: &State, p: &Palette, dark: bool) -> El {
    let kit = s.kit(dark);
    // 与父级菜单同一份候选口径（排除自身/后代、带祖先路径），避免两处标签漂移。
    let self_uuid = s.project_edit_id.and_then(|id| {
        s.snapshot
            .as_ref()?
            .projects
            .iter()
            .find(|project| project.id == id)
            .map(|project| project.uuid.clone())
    });
    let parent_label = s
        .project_parent_uuid
        .as_deref()
        .and_then(|uuid| {
            let snapshot = s.snapshot.as_ref()?;
            logic::parent_folder_candidates(&snapshot.projects, self_uuid.as_deref())
                .into_iter()
                .find(|(candidate, _)| candidate == uuid)
                .map(|(_, label)| label)
        })
        .unwrap_or_else(|| "顶层项目".to_string());
    // 回顾周期五档（0=关闭，7=每周，14=双周，30=每月，90=每季度）；落到 project_review_api 语义入口。
    let review_index = match s.project_review_interval {
        7 => 1,
        14 => 2,
        30 => 3,
        90 => 4,
        _ => 0,
    };
    let review_segment = widgets::segmented(
        p,
        "project-review-segment",
        &["关闭", "每周", "双周", "每月", "每季度"],
        review_index,
        |s: &mut State, index| {
            s.project_review_interval = [0, 7, 14, 30, 90][index];
        },
    );
    let mut swatches = row().gap(SPACE_SM);
    for (name, hex) in SWATCHES {
        let on = s.project_color.eq_ignore_ascii_case(hex);
        let hex_owned = hex.to_string();
        swatches = swatches.child(
            el().key(format!("project-color-{name}"))
                .role("button")
                .focusable(true)
                .label(format!("项目颜色 {name}"))
                .help(format!("选择项目颜色：{name}"))
                .size(36.0, 36.0)
                .radius(18.0)
                .border(2.0, if on { p.ink } else { p.stroke })
                .fill(parse_hex(hex, p.accent))
                .hover_border(p.accent)
                .press(p.press)
                .on_press(move |s: &mut State| s.project_color = hex_owned.clone())
                .child(if on {
                    icon(&icons::CHECK, 14.0).color(p.on_accent)
                } else {
                    el()
                }),
        );
    }
    let card = col()
        .key("project-editor-card")
        .w(480.0)
        .padding(SPACE_XXL)
        .gap(SPACE_LG)
        .child(
            row()
                .gap(SPACE_MD)
                .center_y()
                .child(
                    text(if s.project_edit_id.is_some() {
                        "编辑项目"
                    } else {
                        "新建项目"
                    })
                    .font(theme::style(theme::TEXT_MD_SEMIBOLD))
                    .color(p.ink),
                )
                .child(el().grow(1.0))
                .child(widgets::kbd(p, "Esc")),
        )
        .child(
            TextInput::new(&s.project_name)
                .placeholder("项目名称")
                .width(None)
                .height(32.0)
                .on_edit(|s: &mut State| &mut s.project_name)
                .on_submit(|s: &mut State, _| s.save_project_editor())
                .build(kit)
                .key("project-name"),
        )
        .child(
            text("颜色")
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.faint),
        )
        .child(swatches)
        .child(text_field(
            p,
            kit,
            "父项目",
            el().key("project-parent")
                .role("button")
                .focusable(true)
                .label(parent_label.clone())
                .h(26.0)
                .px(SPACE_MD)
                .radius(RADIUS)
                .border(1.0, p.stroke)
                .fill(p.control)
                .hover(p.hover)
                .on_press(|s: &mut State, tx: &mut rune::Tx| s.open_project_parent_menu(tx))
                .child(icon(&icons::FOLDER, ICON_XS).color(p.muted))
                .child(
                    text(parent_label)
                        .font(theme::style(theme::TEXT_XS))
                        .color(p.ink)
                        .grow(1.0),
                )
                .child(icon(&icons::CHEVRON_DOWN, ICON_XS).color(p.faint)),
        ))
        .child(text_field(p, kit, "回顾周期", review_segment))
        .child(
            row()
                .w_full()
                .gap(SPACE_MD)
                .center_y()
                .child(if s.project_edit_id.is_some() {
                    action_button(
                        p,
                        "project-delete",
                        if s.project_confirm_delete {
                            "确认删除"
                        } else {
                            "删除项目"
                        },
                        false,
                        |s: &mut State| s.delete_project_editor(),
                    )
                } else {
                    el()
                })
                .child(el().grow(1.0))
                .child(action_button(p, "project-cancel", "取消", false, |s| {
                    s.close_project_editor()
                }))
                .child(action_button(p, "project-save", "保存", true, |s| {
                    s.save_project_editor()
                })),
        );
    modal_root(p, "project-editor", State::close_project_editor, card)
}

/// 完整新建抽屉（全视图共用）：标题/描述/日期/优先级/项目/标签/重复/子任务。
pub fn create_drawer(s: &State, p: &Palette, dark: bool) -> El {
    let kit = s.kit(dark);
    let project_label = match s.create_project {
        Some(id) => s
            .snapshot
            .as_ref()
            .and_then(|snap| snap.projects.iter().find(|proj| proj.id == id))
            .map(|proj| proj.title.clone())
            .unwrap_or_else(|| "未分组".to_string()),
        None => "未分组".to_string(),
    };
    let repeat_label = s.create_repeat.summary();

    let mut priorities = row().gap(SPACE_XS);
    for value in 0..6i32 {
        let on = s.create_priority == value;
        priorities = priorities.child(
            el().key(format!("create-priority-{value}"))
                .role("button")
                .focusable(true)
                .label(logic::PRIORITY_LABELS[value as usize])
                .h(24.0)
                .px(SPACE_MD)
                .center()
                .radius(RADIUS)
                .fill(if on { p.accent_soft() } else { p.control })
                .border(1.0, if on { p.accent } else { p.stroke })
                .hover(p.hover)
                .on_press(move |s: &mut State| s.create_priority = value)
                .child(
                    text(logic::PRIORITY_LABELS[value as usize])
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(if on {
                            p.accent
                        } else if value == 0 {
                            p.faint
                        } else {
                            p.muted
                        }),
                ),
        );
    }

    let mut labels = row().gap(SPACE_XS);
    let all_labels = s
        .snapshot
        .as_ref()
        .map(|snap| snap.labels.as_slice())
        .unwrap_or(&[]);
    for label in all_labels.iter() {
        let id = label.id;
        let on = s.create_labels.contains(&id);
        labels = labels.child(
            el().key(format!("create-label-{id}"))
                .role("checkbox")
                .focusable(true)
                .label(label.title.clone())
                .checked(on)
                .h(24.0)
                .px(SPACE_MD)
                .gap(SPACE_XS)
                .center_y()
                .radius(RADIUS_PILL)
                .fill(if on { p.accent_soft() } else { p.hover })
                .on_press(move |s: &mut State| s.toggle_create_label(id))
                .child(
                    el().size(6.0, 6.0)
                        .radius(3.0)
                        .fill(parse_hex(&label.hex_color, p.accent)),
                )
                .child(
                    text(label.title.clone())
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(if on { p.accent } else { p.muted }),
                ),
        );
    }
    if all_labels.is_empty() {
        labels = labels.child(
            text("暂无标签 · 可在下方新建")
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.faint),
        );
    }
    let label_compose = row()
        .key("create-label-compose")
        .w_full()
        .gap(SPACE_SM)
        .center_y()
        .child(
            TextInput::new(&s.create_label_input)
                .placeholder("新建标签，回车添加")
                .width(Some(190.0))
                .height(26.0)
                .on_edit(|s: &mut State| &mut s.create_label_input)
                .on_submit(|s: &mut State, _| s.create_label_inline())
                .build(kit)
                .key("create-label-input"),
        )
        .child(action_button(p, "create-label-add", "新建", false, |s| {
            s.create_label_inline()
        }));

    let header = row()
        .gap(SPACE_MD)
        .center_y()
        .child(
            text("新建任务")
                .font(theme::style(theme::TEXT_MD_SEMIBOLD))
                .color(p.ink),
        )
        .child(el().grow(1.0))
        .child(widgets::kbd(p, "Esc"));
    // 表单区独立滚动：重复编辑器展开后内容超窗高，底部「创建」必须仍可达。
    let body = col()
        .key("create-body")
        .w_full()
        .gap(SPACE_LG)
        .child(
            TextInput::new(&s.create_title)
                .placeholder("任务标题")
                .width(None)
                .height(32.0)
                .on_edit(|s: &mut State| &mut s.create_title)
                .on_submit(|s: &mut State, _| s.submit_create())
                .build(kit)
                .key("create-title"),
        )
        .child(
            TextArea::new(&s.create_desc)
                .width(None)
                .rows(3)
                .placeholder("补充说明…")
                .on_edit(|s: &mut State| &mut s.create_desc)
                .build(kit)
                .key("create-desc"),
        )
        .child(text_field(
            p,
            kit,
            "截止",
            row()
                .grow(1.0)
                .gap(SPACE_SM)
                .center_y()
                .child(
                    TextInput::new(&s.create_due)
                        .placeholder("YYYY-MM-DD HH:mm（可空）")
                        .width(None)
                        .height(28.0)
                        .on_edit(|s: &mut State| &mut s.create_due)
                        .build(kit)
                        .grow(1.0)
                        .key("create-due"),
                )
                .child(
                    el().key("create-due-pick")
                        .role("button")
                        .focusable(true)
                        .label("选择截止日期和时间")
                        .help("选择日期和时间")
                        .size(26.0, 26.0)
                        .center()
                        .radius(RADIUS)
                        .hover(p.hover)
                        .on_press(|s: &mut State| {
                            let initial =
                                crate::logic::parse_local_datetime(s.create_due.text.trim());
                            s.open_date_picker(crate::state::DateTarget::CreateDue, initial);
                        })
                        .child(icon(&icons::CALENDAR_DAYS, ICON_SM).color(p.muted)),
                ),
        ))
        .child(text_field(
            p,
            kit,
            "状态",
            widgets::segmented(
                p,
                "create-status",
                &["待办", "进行中", "已完成"],
                s.create_status.min(2) as usize,
                |s: &mut State, index| s.create_status = index.min(2) as u8,
            ),
        ))
        .child(text_field(
            p,
            kit,
            "开始",
            row()
                .grow(1.0)
                .gap(SPACE_SM)
                .center_y()
                .child(
                    TextInput::new(&s.create_start)
                        .placeholder("YYYY-MM-DD HH:mm（可空）")
                        .width(None)
                        .height(28.0)
                        .on_edit(|s: &mut State| &mut s.create_start)
                        .build(kit)
                        .grow(1.0)
                        .key("create-start"),
                )
                .child(
                    el().key("create-start-pick")
                        .role("button")
                        .focusable(true)
                        .label("选择开始日期和时间")
                        .help("选择日期和时间")
                        .size(26.0, 26.0)
                        .center()
                        .radius(RADIUS)
                        .hover(p.hover)
                        .on_press(|s: &mut State| {
                            let initial =
                                crate::logic::parse_local_datetime(s.create_start.text.trim());
                            s.open_date_picker(crate::state::DateTarget::CreateStart, initial);
                        })
                        .child(icon(&icons::CALENDAR_DAYS, ICON_SM).color(p.muted)),
                ),
        ))
        .child(text_field(
            p,
            kit,
            "预计时长",
            row().grow(1.0).gap(SPACE_SM).center_y().child(
                TextInput::new(&s.create_duration)
                    .placeholder("分钟（可空）")
                    .width(None)
                    .height(28.0)
                    .on_edit(|s: &mut State| &mut s.create_duration)
                    .build(kit)
                    .grow(1.0)
                    .key("create-duration"),
            ),
        ))
        .child(text_field(
            p,
            kit,
            "提醒",
            row()
                .grow(1.0)
                .gap(SPACE_SM)
                .center_y()
                .child(
                    el().key("create-reminder")
                        .role("button")
                        .focusable(true)
                        .label(match s.create_reminder {
                            Some(at) => crate::logic::format_local_datetime(at),
                            None => "添加提醒".to_string(),
                        })
                        .h(26.0)
                        .px(SPACE_MD)
                        .radius(RADIUS)
                        .border(1.0, p.stroke)
                        .fill(p.control)
                        .hover(p.hover)
                        .on_press(|s: &mut State, tx: &mut rune::Tx| {
                            s.open_create_reminder_menu(tx)
                        })
                        .child(icon(&icons::BELL, ICON_XS).color(p.muted))
                        .child(
                            text(match s.create_reminder {
                                Some(at) => crate::logic::format_local_datetime(at),
                                None => "添加提醒".to_string(),
                            })
                            .font(theme::style(theme::TEXT_XS))
                            .color(p.ink),
                        ),
                )
                .child(widgets::toggle(
                    p,
                    "create-reminder-constant",
                    s.create_reminder_constant,
                    "持续提醒",
                    |s: &mut State| {
                        s.create_reminder_constant = !s.create_reminder_constant;
                    },
                )),
        ))
        // 持续提醒间隔（开启时才显示；初值取设置页默认档，单次可改）。
        .child(if s.create_reminder_constant {
            const PRESETS: [i64; 6] = [1, 5, 10, 15, 30, 60];
            const LABELS: [&str; 6] = ["1 分", "5 分", "10 分", "15 分", "30 分", "60 分"];
            let index = PRESETS
                .iter()
                .position(|minutes| *minutes == s.create_reminder_interval_min)
                .unwrap_or(1);
            text_field(
                p,
                kit,
                "持续间隔",
                widgets::segmented(
                    p,
                    "create-reminder-interval",
                    &LABELS,
                    index,
                    |s: &mut State, index| {
                        s.create_reminder_interval_min = PRESETS[index];
                    },
                ),
            )
        } else {
            el()
        })
        .child(text_field(p, kit, "优先级", priorities))
        .child(text_field(
            p,
            kit,
            "项目",
            el().key("create-project")
                .role("button")
                .focusable(true)
                .label(project_label.clone())
                .h(26.0)
                .px(SPACE_MD)
                .radius(RADIUS)
                .border(1.0, p.stroke)
                .fill(p.control)
                .hover(p.hover)
                .on_press(|s: &mut State, tx: &mut rune::Tx| s.open_create_project_menu(tx))
                .child(icon(&icons::FOLDER, ICON_XS).color(p.muted))
                .child(
                    text(project_label)
                        .font(theme::style(theme::TEXT_XS))
                        .color(p.ink)
                        .grow(1.0),
                )
                .child(icon(&icons::CHEVRON_DOWN, ICON_XS).color(p.faint)),
        ))
        .child(text_field(
            p,
            kit,
            "重复",
            el().key("create-repeat")
                .role("button")
                .focusable(true)
                .label(repeat_label.clone())
                .h(26.0)
                .px(SPACE_MD)
                .center()
                .radius(RADIUS)
                .border(1.0, p.stroke)
                .fill(p.control)
                .hover(p.hover)
                .on_press(|s: &mut State| s.toggle_create_repeat())
                .child(
                    text(repeat_label)
                        .font(theme::style(theme::TEXT_XS))
                        .color(p.ink),
                ),
        ))
        .child({
            if s.create_repeat_open {
                crate::views::detail::repeat_editor(s, p, kit, "create-", "create-repeat-editor")
            } else {
                el().key("create-repeat-editor-mount")
            }
        })
        .child(text_field(
            p,
            kit,
            "标签",
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(SPACE_SM)
                .child(labels)
                .child(label_compose),
        ))
        .child(
            TextArea::new(&s.create_subtasks)
                .width(None)
                .rows(3)
                .placeholder("子任务（每行一个，可空）")
                .on_edit(|s: &mut State| &mut s.create_subtasks)
                .build(kit)
                .key("create-subtasks"),
        );
    let footer = row()
        .w_full()
        .gap(SPACE_MD)
        .justify_end()
        .child(action_button(p, "create-cancel", "取消", false, |s| {
            s.close_create()
        }))
        .child(action_button(p, "create-submit", "创建", true, |s| {
            s.submit_create()
        }));
    let card = col()
        .key("create-drawer-card")
        .w(560.0)
        .h_full()
        .padding(SPACE_XXL)
        .gap(SPACE_LG)
        .child(header)
        .child(widgets::scroll_with_bar(p, body).grow(1.0).min_h(0.0))
        .child(footer);
    drawer_root(p, "create-drawer", State::close_create, card)
}

// ── CSV / ICS 导入 ─────────────────────────────────────────────────────────

/// 导入预览弹层：预设四档（循迹 / Todoist / 滴答 / ICS）、前 50 行与统计；
/// 切换预设即按当前文件内容重解析（不写库），确认后才执行导入。
pub fn csv_import_modal(s: &State, p: &Palette) -> El {
    let state = &s.csv_import;
    const CSV_PRESETS: [&str; 4] = ["orbit", "todoist", "ticktick", "ics"];
    const CSV_LABELS: [&str; 4] = ["循迹 CSV", "Todoist", "滴答清单", "ICS 日历"];
    let preset_index = CSV_PRESETS
        .iter()
        .position(|key| *key == state.preset)
        .unwrap_or(0);
    let segment = widgets::segmented(
        p,
        "csv-preset",
        &CSV_LABELS,
        preset_index,
        |s: &mut State, index| s.set_csv_preset(CSV_PRESETS[index]),
    );

    let mut body = col().key("csv-preview").w_full().gap(0.0);
    if state.busy && state.preview.is_none() {
        body = body.child(
            row()
                .key("csv-preview-loading")
                .gap(SPACE_SM)
                .center_y()
                .py(SPACE_LG)
                .child(widgets::ring_spinner(p, s.spinner_phase(), 14.0))
                .child(
                    text("正在解析预览…")
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(p.faint),
                ),
        );
    }
    if let Some(error) = &state.error {
        body = body.child(
            text(error.clone())
                .font(theme::style(theme::TEXT_SMALL))
                .color(p.danger)
                .py(SPACE_MD)
                .wrap(),
        );
    }
    if let Some(result) = &state.result {
        let mut summary = format!(
            "导入完成：成功 {} 条 · 跳过 {} 行",
            result.success, result.skipped
        );
        if result.failed > 0 {
            summary.push_str(&format!(" · 失败 {} 条", result.failed));
        }
        body = body.child(
            col()
                .key("csv-import-result")
                .w_full()
                .gap(SPACE_XS)
                .py(SPACE_MD)
                .child(
                    text(summary)
                        .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                        .color(p.ink),
                ),
        );
        if !result.notes.is_empty() {
            let mut notes = col().key("csv-result-notes").w_full().gap(2.0);
            for note in result.notes.iter().take(20) {
                notes = notes.child(
                    text(note.clone())
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.warn)
                        .wrap(),
                );
            }
            if result.notes.len() > 20 {
                notes = notes.child(
                    text(format!("… 另有 {} 条说明", result.notes.len() - 20))
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                );
            }
            body = body.child(notes);
        }
    }
    if let Some(preview) = &state.preview {
        body = body.child(
            row()
                .key("csv-preview-stats")
                .w_full()
                .gap(SPACE_LG)
                .py(SPACE_MD)
                .child(
                    text(format!(
                        "可导入 {} · 跳过 {} · 失败 {}",
                        preview.stats.success, preview.stats.skipped, preview.stats.failed
                    ))
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.muted),
                )
                .child(
                    text(format!("预览前 {} 行", preview.rows.len()))
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                ),
        );
        if !preview.stats.notes.is_empty() {
            let mut notes = col()
                .key("csv-preview-notes")
                .w_full()
                .gap(2.0)
                .pb(SPACE_SM);
            for note in preview.stats.notes.iter().take(6) {
                notes = notes.child(
                    text(note.clone())
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.warn)
                        .wrap(),
                );
            }
            if preview.stats.notes.len() > 6 {
                notes = notes.child(
                    text(format!("… 另有 {} 条说明", preview.stats.notes.len() - 6))
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                );
            }
            body = body.child(notes);
        }
        let mut rows = col().key("csv-preview-list").w_full();
        for entry in preview.rows.iter().take(50) {
            let title = if entry.input.title.is_empty() {
                "（无标题）".to_string()
            } else {
                entry.input.title.clone()
            };
            let mut line = row()
                .key(format!("csv-row-{}", entry.source_line))
                .w_full()
                .min_h(28.0)
                .px(SPACE_SM)
                .gap(SPACE_MD)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
                .child(
                    text(format!("{}", entry.source_line))
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint)
                        .w(36.0),
                )
                .child(
                    text(title)
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(if entry.skip_reason.is_some() {
                            p.faint
                        } else {
                            p.ink
                        })
                        .grow(1.0)
                        .truncate(),
                );
            if !entry.labels.is_empty() {
                let labels = entry
                    .labels
                    .iter()
                    .map(|label| format!("#{label}"))
                    .collect::<Vec<_>>()
                    .join(" ");
                line = line
                    .child(
                        text(labels)
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.accent)
                            .max_w(140.0)
                            .truncate(),
                    )
                    .child(
                        el().key(format!("csv-row-labels-{}", entry.source_line))
                            .a11y_hidden(),
                    );
            }
            if let Some(reason) = &entry.skip_reason {
                line = line.child(
                    text(reason.clone())
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint)
                        .max_w(220.0)
                        .truncate(),
                );
            } else if let Some(project) = &entry.project_title {
                line = line.child(
                    text(project.clone())
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.muted)
                        .max_w(140.0)
                        .truncate(),
                );
            }
            rows = rows.child(line);
        }
        body = body.child(rows);
    }

    let card = col()
        .key("csv-import-card")
        .w(620.0)
        .max_h(620.0)
        .padding(SPACE_XXL)
        .gap(SPACE_MD)
        .child(
            text("导入预览")
                .font(theme::style(theme::TEXT_20_SEMIBOLD))
                .color(p.ink),
        )
        .child(
            text(state.file_name.clone())
                .font(theme::style(theme::TEXT_XS))
                .color(p.muted),
        )
        .child(segment)
        .child({
            // 导入限额单一来源在 core（`import_limits`）：不硬编码阈值，和选文件校验同口径。
            let limits = orbit_core::api::csv_import_api::import_limits();
            text(format!(
                "单文件上限 {} MB / {} 行（超出会在选择文件时拒绝导入）",
                limits.max_bytes / (1024 * 1024),
                limits.max_rows
            ))
            .font(theme::style(theme::TEXT_CAPTION))
            .color(p.faint)
        })
        .child(
            col()
                .key("csv-preview-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .max_h(320.0)
                .scroll(rune::ScrollSpec::default())
                .child(body)
                .scroll_with_bar(p),
        )
        .child({
            let progress = if state.cancelling {
                "正在取消…".to_string()
            } else if state.busy {
                match state.total {
                    Some(total) => format!("已处理 {} / {} 行", state.processed, total),
                    None => format!("已处理 {} 行", state.processed),
                }
            } else {
                String::new()
            };
            let mut footer = row()
                .w_full()
                .gap(SPACE_MD)
                .center_y()
                .child(el().grow(1.0))
                .child(
                    text(progress)
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                );
            if state.result.is_some() {
                footer = footer.child(action_button(p, "csv-cancel", "关闭", false, |s| {
                    s.close_csv_import()
                }));
            } else if state.busy {
                footer = footer.child(action_button(
                    p,
                    "csv-cancel-job",
                    if state.cancelling {
                        "正在取消…"
                    } else {
                        "取消导入"
                    },
                    false,
                    |s| s.cancel_csv_import(),
                ));
            } else {
                footer = footer.child(action_button(p, "csv-cancel", "取消", false, |s| {
                    s.close_csv_import()
                }));
                if state.preview.as_ref().is_some_and(|preview| {
                    preview.stats.success > 0 && preview.preset == state.preset
                }) {
                    footer =
                        footer.child(action_button(p, "csv-confirm", "确认导入", true, |s| {
                            s.execute_csv_import()
                        }));
                }
            }
            footer
        });
    modal_root(p, "csv-import-modal", State::close_csv_import, card)
}

/// 批量标签弹层（多选集合：勾选清单 + 确认应用）。
///
/// 行外观与设置项下拉偏好行同源（标题 + 尾随值 + 双箭头），但数据形态是多选，
/// 故交互仍是「勾选 + 应用」，不套单选玻璃菜单。
pub fn batch_labels_modal(s: &State, p: &Palette) -> El {
    let labels = s
        .snapshot
        .as_ref()
        .map(|snap| snap.labels.as_slice())
        .unwrap_or(&[]);
    let mut list = col()
        .key("batch-label-list")
        .w_full()
        .gap(2.0)
        .max_h(360.0)
        .scroll(rune::ScrollSpec::default());
    if labels.is_empty() {
        list = list.child(
            text("还没有标签")
                .font(theme::style(theme::TEXT_SMALL))
                .color(p.faint)
                .py(SPACE_XXL)
                .w_full()
                .center(),
        );
    }
    for label in labels {
        let id = label.id;
        let title = label.title.clone();
        let color = parse_hex(&label.hex_color, p.accent);
        let checked = s.batch_labels.contains(&id);
        list = list.child(
            row()
                .key(format!("batch-label-{id}"))
                .role("button")
                .label(title.clone())
                .focusable(true)
                .w_full()
                .h(38.0)
                .px(SPACE_MD)
                .gap(SPACE_MD)
                .center_y()
                .radius(RADIUS)
                .hover(p.hover)
                .press(p.press)
                .on_press(move |s: &mut State| s.toggle_batch_label(id))
                .child(
                    el().size(16.0, 16.0)
                        .radius(4.0)
                        .border(1.0, if checked { p.accent } else { p.stroke })
                        .fill(if checked { p.accent } else { NONE })
                        .center()
                        .child(if checked {
                            icon(&icons::CHECK, 11.0).color(p.on_accent)
                        } else {
                            el()
                        }),
                )
                .child(el().size(10.0, 10.0).radius(5.0).fill(color))
                .child(
                    text(title)
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(p.ink)
                        .grow(1.0)
                        .truncate(),
                ),
        );
    }
    let card = col()
        .key("batch-labels-card")
        .w(420.0)
        .padding(SPACE_XXL)
        .gap(SPACE_LG)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text("批量标签")
                        .font(theme::style(theme::TEXT_14_SEMIBOLD))
                        .color(p.ink),
                )
                .child(widgets::icon_button_small(
                    s,
                    p,
                    "batch-labels-close",
                    &icons::X,
                    "关闭",
                    false,
                    |s: &mut State| s.close_batch_labels(),
                )),
        )
        .child(
            text("勾选要保留/添加的标签；未勾选的将从所选任务移除。")
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.faint),
        )
        .child(widgets::scroll_with_bar(p, list))
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(SPACE_MD)
                .child(action_button(
                    p,
                    "batch-label-cancel",
                    "取消",
                    false,
                    |s| s.close_batch_labels(),
                ))
                .child(action_button(p, "batch-label-apply", "应用", true, |s| {
                    s.apply_batch_labels()
                })),
        );
    modal_root(p, "batch-labels-modal", State::close_batch_labels, card)
}

pub(crate) fn parse_hex(hex: &str, fallback: Color) -> Color {
    crate::theme::parse_hex_u32(hex)
        .map(crate::theme::rgb)
        .unwrap_or(fallback)
}

/// 右键「设置提醒」弹层（列表/看板/日历通用；与详情提醒区同一创建路径）。
pub fn quick_reminder_modal(s: &State, p: &Palette, dark: bool) -> El {
    let Some(editor) = &s.quick_reminder else {
        return el().key("quick-reminder-empty");
    };
    let kit = s.kit(dark);
    let mut preset_block = col().key("quick-reminder-presets").w_full().gap(SPACE_XS);
    let now = logic::now_ms();
    if let Some(task) = s
        .snapshot
        .as_ref()
        .and_then(|snap| snap.tasks.iter().find(|task| task.id == editor.task_id))
    {
        let presets: Vec<_> =
            logic::reminder_presets(task.due_date, task.start_date, task.duration_minutes)
                .into_iter()
                .filter(|(_, _, at)| *at > now)
                .collect();
        if !presets.is_empty() {
            preset_block = preset_block.child(
                text("相对时间（任务日期）")
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.faint),
            );
            for (chunk_index, chunk) in presets.chunks(2).enumerate() {
                let mut line = row().w_full().gap(SPACE_XS);
                for (index, (label, time, at)) in chunk.iter().enumerate() {
                    let at = *at;
                    let text_label = match time {
                        Some(time) => format!("{label} {time}"),
                        None => label.clone(),
                    };
                    line = line.child(
                        el().key(format!("quick-reminder-preset-{chunk_index}-{index}-{at}"))
                            .role("button")
                            .focusable(true)
                            .label(text_label.clone())
                            .h(24.0)
                            .px(SPACE_MD)
                            .center()
                            .radius(RADIUS)
                            .border(1.0, p.stroke)
                            .fill(p.control)
                            .hover(p.control_hover)
                            .press(p.press)
                            .on_press(move |s: &mut State| {
                                if let Some(editor) = s.quick_reminder.as_mut() {
                                    editor.input =
                                        rune::TextEdit::new(logic::format_local_datetime(at));
                                    editor.error = None;
                                }
                            })
                            .child(
                                text(text_label)
                                    .font(theme::style(theme::TEXT_CAPTION))
                                    .color(p.muted),
                            ),
                    );
                }
                preset_block = preset_block.child(line);
            }
        }
    }
    let card = col()
        .key("quick-reminder-card")
        .w(420.0)
        .padding(SPACE_XXL)
        .gap(SPACE_LG)
        .child(
            row()
                .w_full()
                .gap(SPACE_SM)
                .center_y()
                .child(
                    text("设置提醒")
                        .font(theme::style(theme::TEXT_MD_SEMIBOLD))
                        .color(p.ink),
                )
                .child(
                    text(format!("· {}", editor.title))
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.muted)
                        .grow(1.0)
                        .truncate(),
                )
                .child(widgets::kbd(p, "Esc")),
        )
        .child(preset_block)
        .child(
            text("提醒时间")
                .font(theme::style(theme::TEXT_SMALL))
                .color(p.muted),
        )
        .child(
            row()
                .w_full()
                .gap(SPACE_SM)
                .center_y()
                .child(
                    row().grow(1.0).min_w(0.0).child(
                        TextInput::new(&editor.input)
                            .placeholder("YYYY-MM-DD HH:mm")
                            .width(None)
                            .height(32.0)
                            .on_edit(|s: &mut State| {
                                &mut s.quick_reminder.as_mut().expect("弹层已关闭不应编辑").input
                            })
                            .on_submit(|s: &mut State, _| s.save_quick_reminder())
                            .build(kit)
                            .key("quick-reminder-input"),
                    ),
                )
                // 日历/时分弹层（与详情/新建同一个原语，Tauri DateTimePicker 同口径）。
                .child(
                    el().key("quick-reminder-pick")
                        .role("button")
                        .focusable(true)
                        .label("选择提醒时间")
                        .help("选择提醒时间")
                        .size(32.0, 32.0)
                        .center()
                        .radius(RADIUS)
                        .border(1.0, p.stroke)
                        .fill(p.control)
                        .hover(p.hover)
                        .on_press(|s: &mut State, _tx: &mut rune::Tx| {
                            let initial = s.quick_reminder.as_ref().and_then(|editor| {
                                logic::parse_local_datetime(editor.input.text.trim())
                            });
                            s.open_date_picker(crate::state::DateTarget::QuickReminder, initial);
                        })
                        .child(icon(&icons::CALENDAR_CLOCK, ICON_XS).color(p.muted)),
                ),
        )
        .child(if let Some(error) = &editor.error {
            text(error.clone())
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.danger)
        } else {
            text("保存后进入提醒队列；已在详情内创建的提醒不受影响。")
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.faint)
        })
        .child(
            row()
                .w_full()
                .gap(SPACE_MD)
                .center_y()
                .child(el().grow(1.0))
                .child(action_button(
                    p,
                    "quick-reminder-cancel",
                    "取消",
                    false,
                    |s| s.close_quick_reminder(),
                ))
                .child(action_button(
                    p,
                    "quick-reminder-save",
                    "保存",
                    true,
                    |s| s.save_quick_reminder(),
                )),
        );
    modal_root(p, "quick-reminder", State::close_quick_reminder, card)
}

/// 右键「添加评论」弹层（多行输入；空白不提交，关闭丢弃草稿）。
pub fn quick_comment_modal(s: &State, p: &Palette, dark: bool) -> El {
    let Some(editor) = &s.quick_comment else {
        return el().key("quick-comment-empty");
    };
    let kit = s.kit(dark);
    let card = col()
        .key("quick-comment-card")
        .w(420.0)
        .padding(SPACE_XXL)
        .gap(SPACE_LG)
        .child(
            row()
                .w_full()
                .gap(SPACE_SM)
                .center_y()
                .child(
                    text("添加评论")
                        .font(theme::style(theme::TEXT_MD_SEMIBOLD))
                        .color(p.ink),
                )
                .child(
                    text(format!("· {}", editor.title))
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.muted)
                        .grow(1.0)
                        .truncate(),
                )
                .child(widgets::kbd(p, "Esc")),
        )
        .child(
            TextArea::new(&editor.input)
                .plain()
                .width(None)
                .rows(5)
                .placeholder("输入评论…")
                .on_edit(|s: &mut State| {
                    &mut s.quick_comment.as_mut().expect("弹层已关闭不应编辑").input
                })
                .build(kit),
        )
        .child(
            row()
                .w_full()
                .gap(SPACE_MD)
                .center_y()
                .child(
                    text("提交后显示在详情页评论区。")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint)
                        .grow(1.0),
                )
                .child(action_button(
                    p,
                    "quick-comment-cancel",
                    "取消",
                    false,
                    |s| s.close_quick_comment(),
                ))
                .child(action_button(
                    p,
                    "quick-comment-save",
                    "保存",
                    true,
                    |s| s.save_quick_comment(),
                )),
        );
    modal_root(p, "quick-comment", State::close_quick_comment, card)
}

/// 详情删除二次确认（Tauri AlertDialog 同口径：标题 + 撤销说明 + 取消/删除）。
pub fn detail_delete_modal(s: &State, p: &Palette) -> El {
    if !s.detail_delete_open {
        return el().key("detail-delete-empty");
    }
    let title = s
        .detail_data
        .as_ref()
        .and_then(|data| data.detail.as_ref())
        .map(|detail| detail.task.title.clone())
        .unwrap_or_default();
    let card = col()
        .key("detail-delete-card")
        .w(440.0)
        .padding(SPACE_XXL)
        .gap(SPACE_LG)
        .child(
            text("删除待办")
                .font(theme::style(theme::TEXT_MD_SEMIBOLD))
                .color(p.ink),
        )
        .child(
            text(format!(
                "确定要删除「{title}」吗？删除后移入回收站，可在状态栏撤销。"
            ))
            .font(theme::style(theme::TEXT_SMALL))
            .color(p.muted),
        )
        .child(
            row()
                .w_full()
                .gap(SPACE_MD)
                .center_y()
                .child(el().grow(1.0))
                .child(action_button(
                    p,
                    "detail-delete-cancel",
                    "取消",
                    false,
                    |s| s.close_detail_delete(),
                ))
                .child(
                    el().key("detail-delete-confirm")
                        .role("button")
                        .focusable(true)
                        .label("删除")
                        .help("删除")
                        .h(CONTROL_HEIGHT)
                        .min_w(96.0)
                        .px(SPACE_XL)
                        .center()
                        .radius(RADIUS_PILL)
                        .fill(p.control)
                        .border(1.0, p.stroke)
                        .hover_fill(p.control_hover)
                        .press_fill(p.press)
                        .on_press(|s: &mut State| s.confirm_detail_delete())
                        .child(
                            text("删除")
                                .font(theme::style(theme::TEXT_UI_SEMIBOLD))
                                .color(p.danger),
                        ),
                ),
        );
    modal_root(p, "detail-delete", State::close_detail_delete, card)
}

/// 评论删除二次确认（Tauri `ConfirmPopover` 同口径：标题 + 预览 + 取消/删除）。
pub fn comment_delete_modal(s: &State, p: &Palette) -> El {
    let Some(id) = s.comment_delete_confirm else {
        return el().key("comment-delete-empty");
    };
    let preview = s
        .detail_data
        .as_ref()
        .and_then(|data| data.detail.as_ref())
        .and_then(|detail| detail.comments.iter().find(|item| item.id == id))
        .map(|item| {
            let text: String = item.content.chars().take(60).collect();
            if item.content.chars().count() > 60 {
                format!("{text}…")
            } else {
                text
            }
        })
        .unwrap_or_default();
    let card = col()
        .key("comment-delete-card")
        .w(440.0)
        .padding(SPACE_XXL)
        .gap(SPACE_LG)
        .child(
            text("删除评论")
                .font(theme::style(theme::TEXT_MD_SEMIBOLD))
                .color(p.ink),
        )
        .child(
            text(format!("确定要删除这条评论吗？\n「{preview}」"))
                .font(theme::style(theme::TEXT_SMALL))
                .color(p.muted),
        )
        .child(
            row()
                .w_full()
                .gap(SPACE_MD)
                .center_y()
                .child(el().grow(1.0))
                .child(action_button(
                    p,
                    "comment-delete-cancel",
                    "取消",
                    false,
                    |s| s.close_comment_delete(),
                ))
                .child(danger_button(p, "comment-delete-confirm", "删除", |s| {
                    s.confirm_comment_delete()
                })),
        );
    modal_root(p, "comment-delete", State::close_comment_delete, card)
}

/// 提醒删除二次确认（Tauri `ConfirmPopover` 同口径）。
pub fn reminder_delete_modal(s: &State, p: &Palette) -> El {
    let Some(id) = s.reminder_delete_confirm else {
        return el().key("reminder-delete-empty");
    };
    let label = s
        .detail_data
        .as_ref()
        .and_then(|data| data.detail.as_ref())
        .and_then(|detail| detail.reminders.iter().find(|item| item.id == id))
        .map(|item| logic::format_local_datetime(item.remind_at))
        .unwrap_or_default();
    let card = col()
        .key("reminder-delete-card")
        .w(440.0)
        .padding(SPACE_XXL)
        .gap(SPACE_LG)
        .child(
            text("删除提醒")
                .font(theme::style(theme::TEXT_MD_SEMIBOLD))
                .color(p.ink),
        )
        .child(
            text(format!("确定要删除提醒「{label}」吗？"))
                .font(theme::style(theme::TEXT_SMALL))
                .color(p.muted),
        )
        .child(
            row()
                .w_full()
                .gap(SPACE_MD)
                .center_y()
                .child(el().grow(1.0))
                .child(action_button(
                    p,
                    "reminder-delete-cancel",
                    "取消",
                    false,
                    |s| s.close_reminder_delete(),
                ))
                .child(danger_button(p, "reminder-delete-confirm", "删除", |s| {
                    s.confirm_reminder_delete()
                })),
        );
    modal_root(p, "reminder-delete", State::close_reminder_delete, card)
}

/// 危险操作确认钮（Apple 浅灰底 + ember 字，与次要钮同档面）。
fn danger_button(
    p: &Palette,
    key: &'static str,
    label: &'static str,
    action: fn(&mut State),
) -> El {
    el().key(key)
        .role("button")
        .focusable(true)
        .label(label)
        .help(label)
        .h(CONTROL_HEIGHT)
        .min_w(96.0)
        .px(SPACE_XL)
        .center()
        .radius(RADIUS_PILL)
        .fill(p.control)
        .border(1.0, p.stroke)
        .hover_fill(p.control_hover)
        .press_fill(p.press)
        .on_press(action)
        .child(
            text(label)
                .font(theme::style(theme::TEXT_UI_SEMIBOLD))
                .color(p.danger),
        )
}
