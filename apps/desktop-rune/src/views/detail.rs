//! 任务详情面板（内联右侧，默认 348 宽）：头部 + 属性盒 + 描述 + 占位分区。
//!
//! 几何照 GPUI `views/detail.rs`：头 `px20 pt20 pb12`、体 `px20 pt12 pb20 gap12`、
//! 属性盒 `p12 gap6 radius8`、值按钮高 26。

use rune::{El, col, el, icon, row, text};
use rune_kit::{TextArea, TextInput};

use crate::logic;
use crate::state::State;
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets;

pub fn render(s: &State, p: &Palette, dark: bool) -> El {
    let kit = s.kit(dark);
    let Some(id) = s.selected else {
        return col()
            .key("detail-empty")
            .w(DETAILS_WIDTH)
            .h_full()
            .fill(p.card());
    };
    let Some(task) = s
        .snapshot
        .as_ref()
        .and_then(|snap| snap.tasks.iter().find(|t| t.id == id))
    else {
        return col()
            .key("detail-empty")
            .w(DETAILS_WIDTH)
            .h_full()
            .fill(p.card());
    };
    let done = task.done != 0;
    let favorite = task.is_favorite != 0;
    let my_day = task.my_day_date == Some(logic::local_today_zero());

    let header = row()
        .key("detail-header")
        .w_full()
        .px(SPACE_XXL)
        .pt(SPACE_XXL)
        .pb(SPACE_LG)
        .gap(SPACE_MD)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
        .child(widgets::checkbox(
            p,
            "detail-check",
            done,
            format!("完成 {}", task.title),
            None,
            move |s: &mut State| s.toggle_complete(id),
        ))
        .child(
            TextInput::new(&s.detail_title)
                .plain()
                .width(Some(160.0))
                .height(32.0)
                .text_style(theme::TEXT_DETAIL_TITLE)
                .on_edit(|s: &mut State| &mut s.detail_title)
                .on_submit(|s: &mut State, _| s.save_detail())
                .on_blur(|s: &mut State, _| s.save_detail())
                .build(kit),
        )
        .child(widgets::icon_button_small(
            p,
            "detail-fav",
            &icons::STAR,
            "收藏",
            favorite,
            move |s: &mut State| s.toggle_favorite(id),
        ))
        .child(widgets::icon_button_small(
            p,
            "detail-myday",
            &icons::SUN_MEDIUM,
            "我的一天",
            my_day,
            move |s: &mut State| s.toggle_my_day(id),
        ))
        .child(widgets::icon_button_small(
            p,
            "detail-delete",
            &icons::TRASH_2,
            "删除",
            false,
            move |s: &mut State| s.delete_task(id),
        ))
        .child(widgets::icon_button_small(
            p,
            "detail-close",
            &icons::X,
            "关闭",
            false,
            |s: &mut State| s.close_detail(),
        ));

    let today = logic::local_today_zero();
    let (due_text, overdue) = logic::due_label(task.due_date, today);
    let priority = task.priority.clamp(0, 5);
    let project = task.project_id.and_then(|pid| {
        s.snapshot
            .as_ref()?
            .projects
            .iter()
            .find(|proj| proj.id == pid)
    });
    let project_name = project
        .map(|p| p.title.clone())
        .unwrap_or_else(|| "未分组".to_string());

    let properties = col()
        .key("detail-properties")
        .w_full()
        .padding(SPACE_LG)
        .gap(SPACE_SM)
        .radius(RADIUS_CARD)
        .fill(p.layer)
        .child(prop_row(
            p,
            &icons::FLAG,
            "优先级",
            logic::PRIORITY_LABELS[priority as usize],
            p.priority(priority),
            move |s: &mut State| s.set_priority(id, (priority + 1) % 6),
        ))
        .child(prop_row(
            p,
            &icons::CALENDAR,
            "截止",
            &due_text,
            if overdue { p.danger } else { p.ink },
            move |s: &mut State| s.set_due(id, Some(today_plus(1))),
        ))
        .child(prop_row(
            p,
            &icons::FOLDER,
            "项目",
            &project_name,
            p.ink,
            |_: &mut State| {},
        ))
        .child(
            row()
                .key("detail-due-actions")
                .w_full()
                .gap(SPACE_SM)
                .center_y()
                .child(small_action(
                    p,
                    "due-today",
                    "今天",
                    move |s: &mut State| s.set_due(id, Some(today_plus(0))),
                ))
                .child(small_action(
                    p,
                    "due-tomorrow",
                    "明天",
                    move |s: &mut State| s.set_due(id, Some(today_plus(1))),
                ))
                .child(small_action(
                    p,
                    "due-clear",
                    "清除日期",
                    move |s: &mut State| s.set_due(id, None),
                )),
        );

    let description = col()
        .key("detail-description")
        .w_full()
        .gap(SPACE_SM)
        .child(section_title(p, &icons::SQUARE_PEN, "描述"))
        .child(
            TextArea::new(&s.detail_desc)
                .plain()
                .width(None)
                .rows(4)
                .placeholder("补充说明…")
                .on_edit(|s: &mut State| &mut s.detail_desc)
                .on_blur(|s: &mut State, _| s.save_detail())
                .build(kit),
        );

    let meta = col()
        .key("detail-meta")
        .w_full()
        .gap(SPACE_LG)
        .child(section_title(p, &icons::LIST_TODO, "子任务"))
        .child(hint(p, "暂无子任务"))
        .child(section_title(p, &icons::BELL, "提醒"))
        .child(hint(p, "无提醒"))
        .child(section_title(p, &icons::LAYERS, "标签"))
        .child(hint(p, "暂无标签"))
        .child(section_title(p, &icons::ELLIPSIS, "评论"))
        .child(hint(p, "暂无评论"));

    col()
        .key("detail-panel")
        .w(DETAILS_WIDTH)
        .h_full()
        .fill(p.card())
        .border_sides([0.0, 0.0, 0.0, 1.0], p.stroke)
        .child(header)
        .child(
            col()
                .key("detail-scroll")
                .grow(1.0)
                .min_h(0.0)
                .scroll(rune::ScrollSpec::default())
                .px(SPACE_XXL)
                .pt(SPACE_LG)
                .pb(SPACE_XXL)
                .gap(SPACE_LG)
                .child(properties)
                .child(description)
                .child(meta),
        )
}

fn prop_row(
    p: &Palette,
    ic: &'static rune::Icon,
    label: &'static str,
    value: &str,
    value_color: rune::Color,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    row()
        .key(format!("prop-{label}"))
        .w_full()
        .gap(SPACE_SM)
        .center_y()
        .child(icon(ic, ICON_XS).color(p.muted))
        .child(text(label).font(theme::TEXT_XS).color(p.muted).w(52.0))
        .child(
            el().key(format!("prop-value-{label}"))
                .h(26.0)
                .px(SPACE_SM)
                .grow(1.0)
                .radius(RADIUS)
                .hover(p.hover)
                .on_press(on_press)
                .child(
                    text(value.to_string())
                        .font(theme::TEXT_SMALL)
                        .color(value_color)
                        .truncate(),
                ),
        )
}

fn small_action(
    p: &Palette,
    key: &'static str,
    label: &'static str,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .h(24.0)
        .px(SPACE_MD)
        .center()
        .radius(RADIUS)
        .hover(p.hover)
        .press(p.press)
        .on_press(on_press)
        .child(text(label).font(theme::TEXT_CAPTION).color(p.muted))
}

fn section_title(p: &Palette, ic: &'static rune::Icon, label: &'static str) -> El {
    row()
        .key(format!("detail-section-{label}"))
        .gap(SPACE_SM)
        .center_y()
        .child(icon(ic, ICON_SM).color(p.muted))
        .child(text(label).font(theme::TEXT_SMALL_MEDIUM).color(p.muted))
}

fn hint(p: &Palette, label: &'static str) -> El {
    text(label)
        .font(theme::TEXT_XS)
        .color(p.faint)
        .pl(SPACE_XXL)
}

fn today_plus(days: i64) -> i64 {
    logic::day_start(logic::local_today_zero()) + days * 86_400_000 + 18 * 3_600_000
}
