//! 四象限（Eisenhower）视图。
//!
//! 拆自 `app.rs`（R5）：格头与任务行渲染，分桶逻辑在 logic::matrix_quadrant。

use super::*;

impl OrbitApp {
    pub(super) fn matrix_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        let indices = self.visible_indices_shared();
        if indices.is_empty() {
            return widgets::sheet()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(self.today_strip(&p, cx))
                .child(widgets::empty_state(
                    &p,
                    icons::MATRIX,
                    "暂无任务",
                    "点击底部「＋」快速记录，四象限帮你排好先后",
                ))
                .into_any_element();
        }
        let today_end = date_utils::start_of_day(self.now_ms()) + DAY_MS;
        // P7：四象限分桶与行高只在可见下标换代 / 跨日时重算；存快照下标，
        // 渲染时按当前快照借任务（内容 patch 无需重建分桶）。
        {
            let mut cache = self.matrix_cache.borrow_mut();
            let stale = !cache.as_ref().is_some_and(|cached| {
                std::rc::Rc::ptr_eq(&cached.indices, &indices) && cached.today_end == today_end
            });
            if stale {
                let tasks = self.snapshot_tasks();
                let mut quadrants: [Vec<usize>; 4] = Default::default();
                for &task_index in indices.iter() {
                    let Some(task) = tasks.get(task_index) else {
                        continue;
                    };
                    let Some(index) = logic::matrix_quadrant(task, today_end) else {
                        continue;
                    };
                    quadrants[index].push(task_index);
                }
                let quadrants = quadrants.map(std::rc::Rc::new);
                let sizes = quadrants.each_ref().map(|indices| {
                    std::rc::Rc::new(
                        (0..indices.len())
                            .map(|_| size(px(1280.), px(50.)))
                            .collect::<Vec<_>>(),
                    )
                });
                let heights = sizes
                    .each_ref()
                    .map(|rows| rows.iter().map(|row| f32::from(row.height)).sum::<f32>());
                *cache = Some(MatrixCache {
                    indices: indices.clone(),
                    today_end,
                    quadrants,
                    sizes,
                    heights,
                });
            }
        }
        let matrix_cache = self.matrix_cache.borrow();
        let matrix_cache = matrix_cache.as_ref().expect("矩阵缓存已建立");
        let quadrant_counts = [
            matrix_cache.quadrants[0].len(),
            matrix_cache.quadrants[1].len(),
            matrix_cache.quadrants[2].len(),
            matrix_cache.quadrants[3].len(),
        ];
        // 象限色取 Palette 语义色：暗色主题下不再使用固定深色导致标题/色条不可见。
        let labels = [
            ("重要且紧急", p.danger, "Ⅰ"),
            ("重要不紧急", p.accent, "Ⅱ"),
            ("不重要但紧急", p.warn, "Ⅲ"),
            ("不重要不紧急", p.muted, "Ⅳ"),
        ];
        let mut grid: Vec<AnyElement> = Vec::new();
        // 帧级时钟：四个象限的可见行共用一次 `now`（旧实现每行各调一次）。
        let frame_now = self.now_ms();
        for (index, (label, quadrant_color, roman)) in labels.into_iter().enumerate() {
            let indices = matrix_cache.quadrants[index].clone();
            let sizes = matrix_cache.sizes[index].clone();
            let list = v_virtual_list(
                cx.entity(),
                ("matrix-list", index),
                sizes,
                move |this, range, _window, cx| {
                    range
                        .map(|row| this.matrix_task_row(&p, indices[row], frame_now, cx))
                        .collect::<Vec<_>>()
                },
            )
            .track_scroll(&self.matrix_scrolls[index])
            .flex_1()
            .min_h_0()
            .w_full();
            let matrix_key = crate::ui::smooth_scroll::glide_key("matrix");
            let content_height: f32 = matrix_cache.heights[index];
            let body: AnyElement = if quadrant_counts[index] == 0 {
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .pb(px(16.))
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted.opacity(0.7))
                    .child("暂无任务")
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(crate::ui::scrollbar::wheel_glide(
                        &self.matrix_scrolls[index],
                        &self.matrix_scrolls[index],
                        cx.entity().entity_id(),
                        matrix_key,
                    ))
                    .child(list)
                    .child(
                        crate::ui::scrollbar::scrollbar(
                            ("matrix-scrollbar", index),
                            &self.matrix_scrolls[index],
                            p.dark,
                        )
                        .content(px(content_height))
                        .glide_key(matrix_key),
                    )
                    .into_any_element()
            };
            grid.push(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .rounded(px(crate::theme::radius_card()))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.card())
                    .overflow_hidden()
                    .child(div().h(px(3.)).w_full().flex_shrink_0().bg(quadrant_color))
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .px(px(12.))
                            .pt(px(8.))
                            .pb(px(4.))
                            .child(
                                div()
                                    .size(px(18.))
                                    .flex_shrink_0()
                                    .rounded(px(crate::theme::radius_pill()))
                                    .bg(quadrant_color.opacity(0.18))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(crate::theme::font(FONT_TINY))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(quadrant_color)
                                    .child(roman),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(crate::theme::font(FONT_SM))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.ink)
                                    .child(label),
                            )
                            .child(div().flex_1())
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.muted)
                                    .child(quadrant_counts[index].to_string()),
                            ),
                    )
                    .child(body)
                    .into_any_element(),
            );
        }

        let mut rows: Vec<AnyElement> = Vec::new();
        let mut top = div().flex().gap(px(10.)).flex_1().min_h_0();
        top = top.child(grid.remove(0)).child(grid.remove(0));
        let mut bottom = div().flex().gap(px(10.)).flex_1().min_h_0();
        bottom = bottom.child(grid.remove(0)).child(grid.remove(0));
        rows.push(top.into_any_element());
        rows.push(bottom.into_any_element());

        widgets::sheet()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(self.today_strip(&p, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .p(px(12.))
                    .flex_1()
                    .min_h_0()
                    .children(rows),
            )
            .into_any_element()
    }
    /// 四象限虚拟列表单行（Tauri `MatrixRow` 同口径：50 高、勾选就地完成、
    /// 元信息行、收藏 hover 显现、Enter/Space 打开详情）。
    pub(super) fn matrix_task_row(
        &self,
        p: &Palette,
        task_index: usize,
        now: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(task) = self.snapshot_tasks().get(task_index) else {
            return div().into_any_element();
        };
        let p = *p;
        let id = task.id;
        let done = task.done != 0;
        let favorite = task.is_favorite != 0;
        let overdue = !done && task.due_date.is_some_and(|due| due < now);
        let project = task
            .project_id
            .and_then(|pid| self.project_map_shared().get(&pid).cloned());
        let labels = self.task_labels_shared(id);
        let label_total = labels.total;
        let has_reminder = self
            .snapshot
            .as_ref()
            .is_some_and(|snapshot| snapshot.reminder_task_ids.contains(&id));
        let due_label = task
            .due_date
            .map(|due| date_utils::format_due_label(due, now));
        let percent = task.percent_done;
        let has_meta = !labels.is_empty()
            || project.is_some()
            || has_reminder
            || due_label.is_some()
            || (percent > 0. && percent < 100.);
        let priority_ring = if task.priority > 0 {
            theme::priority_color(task.priority)
        } else {
            p.muted.opacity(0.4)
        };
        let group = SharedString::from(format!("matrix-row-{id}"));

        let mut content = div()
            .flex()
            .flex_col()
            .justify_center()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .truncate()
                    .text_size(crate::theme::font(13.))
                    .when(done, |style| style.line_through().text_color(p.muted))
                    .child(task.title.clone()),
            );
        if has_meta {
            let mut meta = div()
                .mt(px(2.))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(crate::theme::font(FONT_TINY))
                .text_color(if overdue { p.danger } else { p.muted });
            for (label_title, label_color) in labels.iter() {
                meta = meta.child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(3.))
                        .child(
                            div()
                                .size(px(6.))
                                .rounded(px(crate::theme::radius_pill()))
                                .bg(*label_color),
                        )
                        .child(label_title.clone()),
                );
            }
            if label_total > 2 {
                meta = meta.child(format!("+{}", label_total - 2));
            }
            if let Some((title, color)) = project {
                meta = meta.child(
                    div()
                        .flex_shrink_0()
                        .max_w(px(110.))
                        .truncate()
                        .text_color(color)
                        .child(title),
                );
            }
            if has_reminder {
                meta = meta.child(widgets::icon("icons/bell.svg", 11., p.muted));
            }
            if let Some(due) = due_label {
                meta = meta.child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .child(widgets::icon(icons::CLOCK, 10., p.muted))
                        .child(due),
                );
            }
            if percent > 0. && percent < 100. {
                meta = meta.child(format!("{percent:.0}%"));
            }
            content = content.child(meta);
        }

        let row = div()
            .id(("matrix-task", id as usize))
            .group(group.clone())
            .relative()
            .flex()
            .items_center()
            .gap(px(10.))
            .h(px(50.))
            .px(px(12.))
            .border_b_1()
            .border_color(p.stroke.opacity(0.3))
            .role(Role::Button)
            .aria_label(SharedString::from(format!(
                "{}任务：{}",
                if done { "已完成" } else { "未完成" },
                task.title
            )))
            .tab_index(0)
            .focus_visible(move |style| style.bg(p.accent_soft()))
            .hover(move |style| style.bg(p.hover))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.select_task(id, window, cx);
            }))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    this.select_task(id, window, cx);
                    cx.stop_propagation();
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.open_task_menu(id, MenuAnchor::Point(event.position), window, cx);
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id(("matrix-check", id as usize))
                    .flex_shrink_0()
                    .flex()
                    .on_click(cx.listener(move |this, event: &ClickEvent, _window, cx| {
                        cx.stop_propagation();
                        let shift = match event {
                            ClickEvent::Mouse(click) => click.down.modifiers.shift,
                            _ => false,
                        };
                        if shift {
                            this.select_range(id, cx);
                            this.sync_views(cx);
                        } else {
                            this.toggle_task(id, done, cx);
                        }
                    }))
                    .child(widgets::checkbox_sized(&p, done, priority_ring, 18.)),
            )
            .child(content)
            .child(
                div()
                    .flex_shrink_0()
                    .opacity(if favorite { 1. } else { 0. })
                    .group_hover(
                        group,
                        move |style| {
                            if favorite { style } else { style.opacity(1.) }
                        },
                    )
                    .child(
                        widgets::icon_button(
                            &p,
                            ("matrix-fav", id as usize),
                            icons::STAR,
                            24.,
                            favorite,
                        )
                        .when(favorite, |style| {
                            style.text_color(Hsla::from(rgb(crate::theme::favorite_hex())))
                        })
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                cx.stop_propagation();
                                this.set_favorite(id, !favorite, cx);
                            },
                        )),
                    ),
            );
        // R72 跨视图完成反馈：刚完成的四象限行与列表行同口径浅底淡出一次。
        if let Some(seq) = self.completion_flash_seq(id, done) {
            let accent = p.accent;
            return row
                .with_animation(
                    ("matrix-completion-flash", seq),
                    Animation::new(motion::duration(std::time::Duration::from_millis(
                        motion::POP_MS,
                    )))
                    .with_easing(motion::spring_ease()),
                    move |row, delta| {
                        let progress = motion::spring_progress(delta);
                        row.bg(accent.opacity(0.20 * motion::flash_opacity(progress)))
                    },
                )
                .into_any_element();
        }
        row.into_any_element()
    }
}
