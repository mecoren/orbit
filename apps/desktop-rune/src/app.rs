//! 根视图：标题栏 48 + 侧栏 248/52 + 纸面 + 详情 348（无状态栏/顶部页签）。
//!
//! 几何照 `apps/desktop-gpui/src/app.rs`（Arke 基线，GPUI 为唯一真值）：
//! 1280×832 下 `48 + 内容 784 = 832`；纸面右/下留 `paper_gap` 4、圆角 8；
//! 待办页自带 44 高页面工具行。数据由 `state::setup/poll` 驱动；本文件只做装配与事件转发。

use rune::{Color, Cx, El, col, el, icon, row, text};
use rune_kit::TextInput;

use crate::logic;
use crate::state::{self, Boot, Page, QuickView, State, ThemeMode, ViewMode};
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets::{self, NONE, ScrollWithBar};
use crate::views;

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    // 可访问性偏好：减少动效（系统跟随 + 应用内三态覆盖；停播自定义动效）、
    // 文本缩放（与字号档相乘）、提高对比度（强化描边/弱化文字）。
    let reduced_motion = s.reduce_motion_pref.resolve(cx.is_reduced_motion());
    s.reduced_motion.set(reduced_motion);
    crate::theme::set_motion_reduced(reduced_motion);
    crate::theme::set_system_text_scale(cx.system_text_scale());
    let dark = s.theme_mode.resolve(cx.system_dark());
    // Mica 档（DWM 接受且窗口未强制不透明）：窗口底透明、卡片走半透明 layer；
    // 不支持的机器保持实色底，不会出现透明黑窗（Argus supports_backdrop 同判据）。
    let backdrop_active = cx.window_backdrop().is_active() && !cx.system_reduced_transparency();
    let increased_contrast = cx.system_increased_contrast();
    s.kit_contrast.set(increased_contrast);
    s.kit_backdrop.set(backdrop_active);
    let p = if backdrop_active {
        s.palette(cx.system_dark()).with_backdrop()
    } else {
        s.palette(cx.system_dark())
    };
    let p = if increased_contrast {
        p.with_increased_contrast()
    } else {
        p
    };
    cx.focus_ring(2.0, 2.0, p.accent);
    // 桌面口径：tooltip 用主题色底 + 白字（AGENTS「悬浮提示统一主题色底白字」）。
    cx.help_look(
        rune::HelpLook::system(dark)
            .fill(p.accent)
            .ink(p.on_accent)
            .radius(RADIUS_MENU)
            .padding(SPACE_MD, 2.0)
            .max_width(Some(crate::ui::tokens::TOOLTIP_MAX_WIDTH))
            .fade(0.167, 0.083, 1.0)
            .side(rune::Side::Top),
    );
    let insets = cx.chrome_insets();
    let (viewport_w, _) = cx.window_size();
    let search_width = (viewport_w * 0.30).clamp(280.0, 480.0);

    let body = match &s.boot {
        Boot::Checking => boot_page(&p, s.spinner_phase(), "正在打开本地数据库…"),
        Boot::Unlock => unlock_page(s, &p, dark),
        Boot::Failed(error) => boot_failed_page(&p, error),
        Boot::Ready => shell_body(s, &p, dark),
    };

    // 单一稳定根：浮层作为兄弟追加，绝不重新包一层带 key 的父节点——
    // Rune 身份按 key 路径计算，包一层会让壳/列表/焦点/滚动全部重挂载（F1）。
    let mut root = col()
        .key("orbit-root")
        .w_full()
        .h_full()
        .fill(p.background)
        .child(titlebar(s, cx, &p, dark, insets, search_width))
        .child(body);
    if s.palette_open {
        root = root.child(palette_overlay(s, &p, dark));
    } else if s.search_open {
        root = root.child(search_overlay(s, &p, dark));
    }
    // 标签管理 / 筛选器编辑是页内瞬态弹层，压在最上层（含命令面板与搜索）。
    // 全部模态/抽屉收进一个常驻宿主：关闭时子节点被移除，由 `child_exit` 播
    // 167ms 逆进场（scale .96 + 淡出）；宿主无填充/无命中层，未开弹层时点击穿透。
    let mut modal_layers: Vec<El> = Vec::new();
    if s.label_editor.open {
        modal_layers.push(views::dialogs::label_manager(s, &p, dark));
    }
    if s.filter_editor.open {
        modal_layers.push(views::dialogs::filter_editor(s, &p, dark));
    }
    if s.batch_labels_open {
        modal_layers.push(views::dialogs::batch_labels_modal(s, &p));
    }
    if s.create_open {
        modal_layers.push(views::dialogs::create_drawer(s, &p, dark));
    }
    if s.project_editor_open {
        modal_layers.push(views::dialogs::project_editor(s, &p, dark));
    }
    if s.review_open {
        modal_layers.push(views::dialogs::review_center(s, &p));
    }
    if s.weekly_review.open {
        modal_layers.push(views::review::weekly_review_modal(s, &p));
    }
    if s.plan_day.open {
        modal_layers.push(views::review::plan_day_modal(s, &p, dark));
    }
    if s.triage.open {
        modal_layers.push(views::review::triage_modal(s, &p));
    }
    if s.csv_import.open {
        modal_layers.push(views::dialogs::csv_import_modal(s, &p));
    }
    if s.shortcut_help_open {
        modal_layers.push(shortcut_help_modal(&p));
    }
    if s.view_options_open {
        modal_layers.push(view_options_modal(s, &p));
    }
    // 右键弹层先压栈：其中的「选择提醒时间」再把日期弹层压到其上（否则被盖住）。
    if s.quick_reminder.is_some() {
        modal_layers.push(views::dialogs::quick_reminder_modal(s, &p, dark));
    }
    if s.quick_comment.is_some() {
        modal_layers.push(views::dialogs::quick_comment_modal(s, &p, dark));
    }
    if s.date_picker.open {
        modal_layers.push(views::date_picker::overlay(s, &p, dark));
    }
    if s.calendar_day_popup.is_some() {
        modal_layers.push(views::calendar::day_popup_overlay(s, &p));
    }
    if s.theme_editor_open {
        modal_layers.push(views::dialogs::theme_editor_modal(s, &p, dark));
    }
    if s.danger.is_some() {
        modal_layers.push(views::dialogs::danger_modal(s, &p));
    }
    if s.simple_confirm.is_some() {
        modal_layers.push(views::dialogs::simple_confirm_modal(s, &p));
    }
    if s.create_discard {
        modal_layers.push(views::dialogs::discard_create_modal(s, &p));
    }
    if s.detail_delete_open {
        modal_layers.push(views::dialogs::detail_delete_modal(s, &p));
    }
    if s.comment_delete_confirm.is_some() {
        modal_layers.push(views::dialogs::comment_delete_modal(s, &p));
    }
    if s.reminder_delete_confirm.is_some() {
        modal_layers.push(views::dialogs::reminder_delete_modal(s, &p));
    }
    if s.holiday_range_open {
        modal_layers.push(views::dialogs::holiday_range_modal(s, &p));
    }
    root = root.child(
        el().key("modal-layer-host")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .child_exit(rune::Transition::scale(0.96).combined(rune::Transition::opacity()))
            // Argus 退场拆分：缩放 167ms settle(0,0,0,1)、淡出 100ms 线性（两条 lane 独立）。
            .child_exit_motion(rune::Curve::tween(
                0.167,
                rune::Easing::cubic(0.0, 0.0, 0.0, 1.0),
            ))
            .child_exit_opacity_motion(rune::Curve::tween(0.10, rune::Easing::LINEAR))
            .children(modal_layers),
    );
    if s.attachment_preview.is_some() {
        root = root.child(attachment_preview_overlay(s, &p));
    }
    // 描述悬浮预览：贴着描述块左侧（详情栏在右），高度封顶 60% 视口可滚。
    if s.desc_preview_open && !s.detail_desc_editing {
        root = root.child(desc_preview_overlay(s, &p));
    }
    if !s.toasts.is_empty() {
        root = root.child(toast_overlay(s, &p));
    }
    // 菜单宿主常驻：Argus 口径「进场 167ms 淡入、关闭立即移除」。
    // 宿主无填充/无命中层，未开菜单时点击穿透。
    root = root.child(
        el().key("popup-menu-host")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .children(popup_menu_layers(s, &p, dark)),
    );
    // 窗控组始终最上层（Argus deferred caption）：弹层/抽屉的 scrim 不吞关闭钮。
    root = root.child(caption_group(s, cx, &p, insets, viewport_w));
    if s.exit_sync {
        root = root.child(exit_sync_overlay(s, &p));
    }
    root
}

/// 退出前同步遮罩：全屏 scrim + 居中卡（同步完成后自动关窗退出）。
fn exit_sync_overlay(s: &State, p: &Palette) -> El {
    el().key("exit-sync-overlay")
        .role("dialog")
        .label("正在同步云端")
        .modal_trap()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(p.scrim)
        .child(
            col()
                .w_full()
                .h_full()
                .items_center()
                .justify_center()
                .child(
                    col()
                        .w(340.0)
                        .padding(SPACE_XXXL)
                        .gap(SPACE_MD)
                        .items_center()
                        .radius(RADIUS_CARD)
                        .border(1.0, p.stroke_strong)
                        .fill(p.flyout)
                        .shadow(16.0, 32.0, p.scrim)
                        .transition(
                            rune::Transition::scale(0.96).combined(rune::Transition::opacity()),
                        )
                        .transition_motion(
                            rune::Curve::tween(0.2, rune::Easing::EASE_OUT),
                            rune::Anim::INSTANT,
                        )
                        .child(widgets::ring_spinner(p, s.spinner_phase(), 24.0))
                        .child(
                            text("正在同步云端…")
                                .font(theme::style(theme::TEXT_14_SEMIBOLD))
                                .color(p.ink),
                        )
                        .child(
                            text("完成后将自动退出（最多等待 15 秒）")
                                .font(theme::style(theme::TEXT_SMALL))
                                .color(p.muted),
                        ),
                ),
        )
}

/// 应用内浮层菜单层：卡面/行高/阴影与 Argus 菜单同源（`rune_kit::Menu`），
/// 由 `App::in_window_popup_menus` 把右键与文本菜单统一路由到此。
///
/// 在库内适配器（`Menu::from_popup_menu`）的公共面之外补两处 Argus 规格：
/// 行图标（按动作 id/标题映射 lucide）与危险行红字；进场 167ms scale .96 + fade
/// （退场即时，与 GPUI `ui/menu.rs` 同口径）。锚定改为在浮层里放一个
/// `{key}-trigger` 占位件——库内定位/翻转/焦点返回/子菜单键盘全保持原逻辑。
fn popup_menu_layers(s: &State, p: &Palette, dark: bool) -> Vec<El> {
    use std::cell::RefCell;
    use std::rc::Rc;

    let Some(req) = s.popup.clone() else {
        return Vec::new();
    };
    let key = "orbit-popup-menu";
    let mut layer = Vec::new();
    let anchor_key = match req.anchor() {
        rune::PopupAnchor::Key(key) => Some(key.clone()),
        rune::PopupAnchor::Point(..) => None,
    };
    // 锚点占位件：库内菜单按 `{key}-trigger` 解析几何（下方弹出 + 4 间隙）。
    let (x, y, w, h) = match req.anchor_rect() {
        Some([x, y, w, _h]) if req.positioned().is_some() => (x, y, w, 0.0),
        Some([x, y, w, h]) => (x, y, w, h),
        None => {
            let point = req.point();
            (point.x, point.y, 0.0, 0.0)
        }
    };
    layer.push(
        el().key(format!("{key}-trigger"))
            .absolute(x, y)
            .size(w, h)
            .unmirrored()
            .a11y_hidden(),
    );

    let open_path: Rc<RefCell<Vec<usize>>> = req.submenu_open_path();
    let current_open = open_path.borrow().clone();
    let entries = menu_entries(
        key,
        req.menu().entries(),
        &[],
        &current_open,
        &open_path,
        &anchor_key,
        p,
    );

    let close_open = open_path.clone();
    let close_focus = anchor_key.clone();
    let mut menu = rune_kit::Menu::new(key)
        .label(rune::labels::label(rune::Label::ContextMenu))
        .placement(rune_kit::Placement::BottomStart)
        .gutter(
            if req.anchor_rect().is_some() && req.positioned().is_none() {
                4.0
            } else {
                0.0
            },
        )
        .min_width(req.min_width().max(220.0))
        .open(req.is_open())
        .padding(SPACE_XS)
        .separator_spacing(4.0, 4.0)
        .inner_border(1.0)
        .border_color(p.stroke_strong)
        .surface_fill(p.flyout)
        .on_close_tx(move |s: &mut State, tx: &mut rune::Tx| {
            close_open.borrow_mut().clear();
            s.popup = None;
            tx.resolve_popup_menu(None);
            if let Some(key) = close_focus.as_deref() {
                tx.focus(key, false);
            }
        });
    for entry in entries {
        menu = match entry {
            rune_kit::MenuEntry::Item(item) => menu.item(*item),
            rune_kit::MenuEntry::Separator => menu.separator(),
            rune_kit::MenuEntry::Label(label) => menu.group_label(label),
            rune_kit::MenuEntry::Custom(row) => menu.custom(row),
        };
    }
    let before = layer.len();
    menu.build_overlay(s.menu_kit(dark), &mut layer);
    // 进场 167ms 淡入（Argus 菜单只做 opacity，不做卡面缩放）；退场即时。
    for overlay in &mut layer[before..] {
        let element = std::mem::replace(overlay, el());
        *overlay = element
            .transition(rune::Transition::opacity())
            .transition_motion(
                rune::Curve::tween(0.167, rune::Easing::EASE_OUT),
                rune::Anim::INSTANT,
            );
    }
    layer
}

/// 菜单条目映射：库内 `PopupEntry` → `MenuEntry`，补图标/危险行/勾选/快捷键。
fn menu_entries(
    menu_key: &str,
    entries: &[rune::PopupEntry],
    prefix: &[usize],
    current_open: &[usize],
    open_path: &std::rc::Rc<std::cell::RefCell<Vec<usize>>>,
    anchor_key: &Option<String>,
    p: &Palette,
) -> Vec<rune_kit::MenuEntry> {
    entries
        .iter()
        .enumerate()
        .map(|(index, entry)| match entry {
            rune::PopupEntry::Separator => rune_kit::MenuEntry::Separator,
            rune::PopupEntry::Item(item) => {
                let id = item.id().to_owned();
                let title = item.title().to_owned();
                let mut row = rune_kit::MenuItem::new(title.clone())
                    .key(format!("{menu_key}-item-{id}"))
                    .disabled(!item.is_enabled());
                // 与 Argus 菜单同槽语义：勾选行的前置槽画 Check，不再叠加动作图标
                // （库内 checked + icon 会同时画勾槽与内容图标，标签右移 24）。
                if !item.is_checked() {
                    if let Some(glyph) = menu_icon(&id, &title) {
                        // 图标 16 走 lead：行内 padding 12 + 16 + gap 8，标签左缘与
                        // Argus（10 + 16 + 10）同为 36；无图标条目补 16 等宽占位。
                        row = row.lead(icon(glyph, 16.0).color(if menu_danger(&id) {
                            p.danger
                        } else {
                            p.muted
                        }));
                    } else {
                        row = row.lead(el().size(16.0, 16.0));
                    }
                }
                if menu_danger(&id) {
                    row = row.danger(true);
                }
                if item.is_checked() {
                    row = row.checked(true);
                }
                if let Some(shortcut) = item.key_equivalent_shortcut() {
                    row =
                        row.shortcut(shortcut.menu_keycaps().join(if cfg!(target_os = "macos") {
                            ""
                        } else {
                            "+"
                        }));
                }
                if let Some(access) = item.access_key_char() {
                    row = row.access_key(access);
                }
                let picked = id;
                let clear = std::rc::Rc::clone(open_path);
                let focus = anchor_key.clone();
                rune_kit::MenuEntry::item(row.on_select_tx(
                    move |s: &mut State, tx: &mut rune::Tx| {
                        clear.borrow_mut().clear();
                        s.popup = None;
                        tx.resolve_popup_menu(Some(&picked));
                        if let Some(key) = focus.as_deref() {
                            tx.focus(key, false);
                        }
                    },
                ))
            }
            rune::PopupEntry::Submenu {
                title,
                menu,
                enabled,
                ..
            } => {
                let mut path = Vec::with_capacity(prefix.len() + 1);
                path.extend_from_slice(prefix);
                path.push(index);
                let is_open = *enabled && current_open.starts_with(&path);
                let sub_entries = menu_entries(
                    menu_key,
                    menu.entries(),
                    &path,
                    current_open,
                    open_path,
                    anchor_key,
                    p,
                );
                let sub_key = {
                    let mut key = format!("{menu_key}-sub");
                    for part in &path {
                        key.push('-');
                        key.push_str(&part.to_string());
                    }
                    key
                };
                let mut row = rune_kit::MenuItem::new(title.clone())
                    .key(sub_key)
                    .disabled(!*enabled);
                if let Some(glyph) = menu_icon("", title) {
                    row = row.lead(icon(glyph, 16.0).color(p.muted));
                }
                let path: std::rc::Rc<[usize]> = std::rc::Rc::from(path);
                let toggle_open = std::rc::Rc::clone(open_path);
                let toggle_path = std::rc::Rc::clone(&path);
                let click_open = std::rc::Rc::clone(open_path);
                let click_path = path;
                rune_kit::MenuEntry::item(
                    row.submenu(sub_entries, is_open)
                        .on_submenu(move |_: &mut State, open: bool| {
                            let mut current = toggle_open.borrow_mut();
                            if open {
                                current.clear();
                                current.extend_from_slice(&toggle_path);
                            } else if current.starts_with(&toggle_path) {
                                current.truncate(toggle_path.len() - 1);
                            }
                        })
                        .on_select(move |_: &mut State| {
                            let mut current = click_open.borrow_mut();
                            if current.starts_with(&click_path) {
                                current.truncate(click_path.len() - 1);
                            } else {
                                current.clear();
                                current.extend_from_slice(&click_path);
                            }
                        }),
                )
            }
            _ => rune_kit::MenuEntry::Separator,
        })
        .collect()
}

/// 动作 id/标题 → 行图标（Argus 菜单行 16 图标位）。
pub(crate) fn menu_icon(id: &str, title: &str) -> Option<&'static rune::Icon> {
    if let Some(view) = id.strip_prefix("view:") {
        return Some(match view {
            "list" => &icons::LIST,
            "board" => &icons::COLUMNS_3,
            "calendar" => &icons::CALENDAR,
            "table" => &icons::TABLE,
            "matrix" => &icons::LAYOUT_GRID,
            _ => &icons::LAYERS,
        });
    }
    let icon = match id {
        "toggle" => &icons::CIRCLE_CHECK,
        "fav" => &icons::STAR,
        "myday" => &icons::SUN_MEDIUM,
        "duplicate" => &icons::COPY,
        "delete" => &icons::TRASH_2,
        "edit" | "save_as" => &icons::SQUARE_PEN,
        "child" | "new" | "new-project" => &icons::PLUS,
        "hide-done" | "apply" => &icons::CHECK,
        "review" => &icons::CLOCK,
        "weekly" => &icons::CALENDAR_DAYS,
        "plan-day" => &icons::SUN_MEDIUM,
        "triage" => &icons::INBOX,
        "reminder" => &icons::BELL,
        "comment" => &icons::MESSAGE_SQUARE,
        "stats" => &icons::BAR_CHART_3,
        "trash" => &icons::TRASH_2,
        "refresh" => &icons::REFRESH_CW,
        "settings" | "manage" => &icons::SETTINGS,
        "about" => &icons::INFO,
        _ if id.starts_with("priority:") => &icons::FLAG,
        _ if id == "due:clear" => &icons::X,
        _ if id.starts_with("due:") => &icons::CALENDAR,
        _ if id.starts_with("project:")
            || id.starts_with("parent:")
            || id.starts_with("batch-project") =>
        {
            &icons::FOLDER
        }
        _ => match title {
            "视图" => &icons::LAYERS,
            "优先级" => &icons::FLAG,
            "截止日期" => &icons::CALENDAR,
            "移动到项目" => &icons::FOLDER,
            "标签" => &icons::TAG,
            _ => {
                if title.contains("删除") || title.contains("清空") {
                    &icons::TRASH_2
                } else if title.contains("收藏") {
                    &icons::STAR
                } else if title.contains("完成") {
                    &icons::CIRCLE_CHECK
                } else if title.contains("今天") || title.contains("明天") {
                    &icons::CALENDAR
                } else {
                    return None;
                }
            }
        },
    };
    Some(icon)
}

/// 危险行（红字）：仅破坏性或断开类动作，日期「清除日期」不算。
pub(crate) fn menu_danger(id: &str) -> bool {
    matches!(
        id,
        "delete" | "batch-delete" | "clear-all" | "disconnect" | "quit"
    )
}

/// 右下角轻提示栈：380 宽、gap 8、最多 4 条；悬停暂停计时。
fn toast_overlay(s: &State, p: &Palette) -> El {
    // Argus：宽 380，但不得超出视口（左右各留 20）。
    let toast_w = 380.0f32.min((s.viewport_w - 40.0).max(240.0));
    let mut stack = col()
        .key("toast-stack")
        .justify_end()
        .items_end()
        .gap(SPACE_MD);
    for toast in &s.toasts {
        let id = toast.id;
        let task_id = toast.task_id;
        let (kind_icon, kind_color) = match toast.kind {
            crate::state::ToastKind::Success => (&icons::CIRCLE_CHECK, p.accent),
            crate::state::ToastKind::Error => (&icons::TRIANGLE_ALERT, p.danger),
            crate::state::ToastKind::Info => (&icons::INFO, p.accent),
        };
        stack = stack.child(
            row()
                .key(format!("toast-{id}"))
                .role("alert")
                .label(toast.title.clone().unwrap_or_else(|| toast.message.clone()))
                .w(toast_w)
                .min_h(44.0)
                .px(SPACE_LG)
                .py(SPACE_MD)
                .gap(SPACE_MD)
                .center_y()
                .radius(RADIUS_CARD)
                .border(1.0, p.stroke_strong)
                .fill(p.flyout)
                // Argus toast：进 250ms（上移 16 + 淡入）；出 167ms（左移 24 + 淡出）。
                .transition(rune::Transition::asymmetric(
                    rune::Transition::offset(0.0, 16.0).combined(rune::Transition::opacity()),
                    rune::Transition::offset(-24.0, 0.0).combined(rune::Transition::opacity()),
                ))
                .transition_motion(
                    rune::Curve::tween(0.25, rune::Easing::EASE_OUT),
                    rune::Curve::tween(0.167, rune::Easing::EASE_IN),
                )
                .on_press(move |s: &mut State| {
                    s.remove_toast(id);
                    if let Some(task_id) = task_id {
                        s.open_detail(task_id);
                    }
                })
                .on_hover_change(move |s: &mut State, inside: bool, _: &mut rune::Tx| {
                    if let Some(toast) = s.toasts.iter_mut().find(|toast| toast.id == id) {
                        toast.hovered = inside;
                        if !inside {
                            toast.until = crate::state::now_seconds() + 2.5;
                        }
                    }
                })
                .child(
                    el().mt(2.0)
                        .child(icon(kind_icon, ICON_MD).color(kind_color)),
                )
                .child({
                    // 标题（提醒条 = 任务名）+ 正文 + 动作行；无标题时正文占满（Argus 口径）。
                    let mut body = col().grow(1.0).min_w(0.0);
                    if let Some(title) = &toast.title {
                        body = body.child(
                            text(title.clone())
                                .font(theme::style(theme::TEXT_UI_MEDIUM))
                                .color(p.ink)
                                .truncate(),
                        );
                        body = body.child(
                            text(toast.message.clone())
                                .font(theme::style(theme::TEXT_SMALL))
                                .color(p.muted)
                                .mt(3.0)
                                .truncate(),
                        );
                    } else {
                        body = body.child(
                            text(toast.message.clone())
                                .font(theme::style(theme::TEXT_SMALL))
                                .color(p.ink)
                                .truncate(),
                        );
                    }
                    if !toast.actions.is_empty() {
                        let mut actions = row().gap(SPACE_SM).mt(SPACE_MD);
                        for (index, (label, action)) in toast.actions.iter().enumerate() {
                            let action = action.clone();
                            actions = actions.child(
                                el().key(format!("toast-action-{id}-{index}"))
                                    .role("button")
                                    .focusable(true)
                                    .label(label.clone())
                                    .h(22.0)
                                    .px(SPACE_MD)
                                    .center()
                                    .radius(RADIUS)
                                    .border(1.0, p.stroke)
                                    .fill(p.control)
                                    .hover(p.control_hover)
                                    .press(p.press)
                                    .on_press(move |s: &mut State| {
                                        s.remove_toast(id);
                                        match action.clone() {
                                            crate::state::ToastAction::OpenTask(task_id) => {
                                                s.open_detail(task_id);
                                            }
                                            crate::state::ToastAction::SnoozeReminder {
                                                reminder,
                                                minutes,
                                            } => s.snooze_due_reminder(reminder, minutes),
                                            crate::state::ToastAction::UndoPurge => {
                                                s.undo_pending_purge()
                                            }
                                            crate::state::ToastAction::UndoProjectDelete => {
                                                s.undo_project_delete()
                                            }
                                        }
                                    })
                                    .child(
                                        text(label.clone())
                                            .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                                            .color(p.ink),
                                    ),
                            );
                        }
                        body = body.child(actions);
                    }
                    body
                })
                .child(widgets::icon_button_small(
                    s,
                    p,
                    format!("toast-close-{id}"),
                    &icons::X,
                    "关闭提示",
                    false,
                    move |s: &mut State| s.remove_toast(id),
                )),
        );
    }
    el().key("toast-layer")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .child(
            col()
                .w_full()
                .h_full()
                .justify_end()
                .items_end()
                .pr(SPACE_XXL)
                .pb(40.0)
                .child(stack),
        )
}

/// 附件图片 lightbox：scrim 点击关闭；卡面 820×600、顶栏名称 + 关闭，图片 Fit 居中。
fn attachment_preview_overlay(s: &State, p: &Palette) -> El {
    let Some((hash, name)) = &s.attachment_preview else {
        return el();
    };
    let body = match s.attachment_thumbs.get(hash) {
        Some(image) => el()
            .key("attachment-preview-image")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .pixels_fit(image.pixels(), rune::SurfaceFit::Fit),
        None => el()
            .w_full()
            .grow(1.0)
            .center()
            .child(widgets::ring_spinner(p, s.spinner_phase(), 28.0)),
    };
    el().key("attachment-preview")
        .role("dialog")
        .label(name.clone())
        .modal_trap()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(p.scrim)
        .on_press(|s: &mut State| s.close_attachment_preview())
        .child(
            el().w_full().h_full().center().child(
                col()
                    .key("attachment-preview-card")
                    .w(820.0)
                    .h(600.0)
                    .max_w(820.0)
                    .radius(RADIUS_CARD)
                    .border(1.0, p.stroke_strong)
                    .fill(p.flyout)
                    .clip_rounded(RADIUS_CARD)
                    // 卡面吞掉点击，避免点图关掉 lightbox。
                    .on_press(|_: &mut State| {})
                    .child(
                        row()
                            .w_full()
                            .h(40.0)
                            .px(SPACE_LG)
                            .gap(SPACE_SM)
                            .center_y()
                            .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
                            .child(
                                text(name.clone())
                                    .font(theme::style(theme::TEXT_UI_MEDIUM))
                                    .color(p.ink)
                                    .grow(1.0)
                                    .truncate(),
                            )
                            .child(widgets::icon_button_small(
                                s,
                                p,
                                "attachment-preview-close",
                                &icons::X,
                                "关闭预览",
                                false,
                                |s: &mut State| s.close_attachment_preview(),
                            )),
                    )
                    .child(
                        col()
                            .w_full()
                            .grow(1.0)
                            .min_h(0.0)
                            .padding(SPACE_MD)
                            .child(body),
                    ),
            ),
        )
}

/// 描述悬浮预览浮层：贴描述块左侧，宽 400、高封顶 60% 视口（内部可滚）。
fn desc_preview_overlay(s: &State, p: &Palette) -> El {
    let Some(rect) = s.desc_rect.get() else {
        return el().key("desc-preview-empty");
    };
    let card_w = 400.0f32.min((s.viewport_w - s.detail_width - 32.0).max(240.0));
    let max_h = (s.viewport_h * 0.6).max(160.0);
    let x = (rect[0] - card_w - 8.0).max(8.0);
    let y = rect[1].min((s.viewport_h - max_h - 8.0).max(56.0));
    el().key("desc-preview-overlay")
        .absolute(x, y)
        .w(card_w)
        .max_h(max_h)
        .radius(RADIUS_CARD)
        .border(1.0, p.stroke_strong)
        .fill(p.flyout)
        .clip_rounded(RADIUS_CARD)
        .scroll(rune::ScrollSpec::default())
        .scroll_with_bar(p)
        .child(
            el().w_full()
                .padding(SPACE_MD)
                .child(crate::views::markdown::render(
                    &s.detail_desc.text,
                    p,
                    theme::FONT_SM,
                )),
        )
}

/// 全局搜索浮层几何（1:1 移植 `apps/desktop-gpui/src/views/search.rs`：卡宽 560、
/// 顶部 84、输入行 44、结果行 40、结果区 360、空态 140、底栏 32）。
const SEARCH_CARD_WIDTH: f32 = 560.0;
const SEARCH_CARD_TOP: f32 = 84.0;
const SEARCH_INPUT_HEIGHT: f32 = 44.0;
const SEARCH_RESULT_HEIGHT: f32 = 40.0;
const SEARCH_RESULTS_MAX_HEIGHT: f32 = 360.0;
const SEARCH_STATUS_HEIGHT: f32 = 140.0;
const SEARCH_FOOTER_HEIGHT: f32 = 32.0;
const SEARCH_FILTER_ROW_HEIGHT: f32 = 36.0;

fn search_overlay(s: &State, p: &Palette, dark: bool) -> El {
    if let Some(error) = &s.search_error {
        return search_card(
            s,
            p,
            dark,
            search_error_status(p, error),
            String::new(),
            false,
        );
    }
    let keyword = s.search.text.trim().to_string();
    if keyword.is_empty() {
        // 空输入：展示跨会话最近搜索（可点重搜/清空）；无历史保留提示空态。
        if s.recent_searches.is_empty() {
            return search_card(
                s,
                p,
                dark,
                search_status(p, "输入关键字搜索任务、项目、评论或标签"),
                String::new(),
                false,
            );
        }
        let count_label = format!("{} 条最近搜索", s.recent_searches.len());
        return search_card(s, p, dark, search_history(s, p), count_label, false);
    }
    let Some(result) = &s.search_results else {
        let body = if s.search_pending.is_some() {
            search_loading(s, p)
        } else {
            search_status_loading(s, p, "正在搜索…")
        };
        return search_card(s, p, dark, body, String::new(), false);
    };
    let all_hits = s.search_hits();
    let filtered = state::filter_search_hits(&all_hits, s.search_filter);
    let selected = s.search_selected.min(filtered.len().saturating_sub(1));
    let mut rows = col().key("search-results").w_full().gap(0.0);
    let mut index = 0usize;
    let group = |rows: El, title: &str, count: usize| -> El {
        if count == 0 {
            return rows;
        }
        rows.child(
            row()
                .key(format!("search-group-{title}"))
                .w_full()
                .h(GROUP_HEADER_HEIGHT)
                .px(SPACE_XXL)
                .center_y()
                .child(
                    text(format!("{title} · {count}"))
                        .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                        .color(p.muted),
                ),
        )
    };
    let show_tasks = matches!(
        s.search_filter,
        state::SearchFilter::All | state::SearchFilter::Task
    );
    let show_projects = matches!(
        s.search_filter,
        state::SearchFilter::All | state::SearchFilter::Project
    );
    let show_comments = matches!(
        s.search_filter,
        state::SearchFilter::All | state::SearchFilter::Comment
    );
    let show_labels = matches!(
        s.search_filter,
        state::SearchFilter::All | state::SearchFilter::Label
    );
    if show_tasks && !result.tasks.is_empty() {
        rows = group(rows, "任务", result.tasks.len());
        for task in &result.tasks {
            let idx = index;
            index += 1;
            let on = idx == selected;
            let id = task.id;
            let done = task.done != 0;
            rows = rows.child(
                row()
                    .key(format!("search-task-{}", task.id))
                    .role("button")
                    .focusable(true)
                    .label(task.title.to_string())
                    .w_full()
                    .h(SEARCH_RESULT_HEIGHT)
                    .px(SPACE_XXL)
                    .gap(SPACE_SM)
                    .center_y()
                    .fill(if on { p.sidebar_active() } else { NONE })
                    .hover(p.hover)
                    .press(p.press)
                    .on_press(move |s: &mut State| {
                        s.search_selected = idx;
                        s.activate_search();
                    })
                    .child(icon(&icons::LIST_TODO, ICON_MD).color(p.muted))
                    .child(
                        widgets::highlighted_text(
                            &task.title,
                            &keyword,
                            theme::style(theme::TEXT_SMALL),
                            p.ink,
                            p.accent,
                        )
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                    )
                    .child(widgets::icon_button_small(
                        s,
                        p,
                        format!("search-done-{id}"),
                        &icons::CIRCLE_CHECK,
                        if done { "取消完成" } else { "完成任务" },
                        done,
                        move |s: &mut State| s.search_toggle_task(id),
                    ))
                    .child(widgets::icon_button_small(
                        s,
                        p,
                        format!("search-delete-{id}"),
                        &icons::TRASH_2,
                        "删除任务",
                        false,
                        move |s: &mut State| s.search_delete_task(id),
                    ))
                    .child(
                        el().shrink().child(
                            text(if done { "已完成" } else { "任务" })
                                .font(theme::style(theme::TEXT_CAPTION))
                                .color(p.faint)
                                .truncate(),
                        ),
                    ),
            );
        }
    }
    if show_projects && !result.projects.is_empty() {
        rows = group(rows, "项目", result.projects.len());
        for project in &result.projects {
            let idx = index;
            index += 1;
            let on = idx == selected;
            // 对齐 Tauri 全局搜索：项目图标与标题按项目色着色（无项目色回落 muted）。
            let tint = parse_hex(&project.hex_color, p.muted);
            rows = rows.child(
                row()
                    .key(format!("search-project-{}", project.id))
                    .role("button")
                    .focusable(true)
                    .label(project.title.clone())
                    .w_full()
                    .h(SEARCH_RESULT_HEIGHT)
                    .px(SPACE_XXL)
                    .gap(SPACE_MD)
                    .center_y()
                    .fill(if on { p.sidebar_active() } else { NONE })
                    .hover(p.hover)
                    .press(p.press)
                    .on_press(move |s: &mut State| {
                        s.search_selected = idx;
                        s.activate_search();
                    })
                    .child(icon(&icons::FOLDER, ICON_MD).color(tint))
                    .child(
                        widgets::highlighted_text(
                            &project.title,
                            &keyword,
                            theme::style(theme::TEXT_SMALL),
                            tint,
                            p.accent,
                        )
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                    )
                    .child(
                        text("项目")
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.faint),
                    ),
            );
        }
    }
    if show_comments && !result.comments.is_empty() {
        rows = group(rows, "评论", result.comments.len());
        for comment in &result.comments {
            let idx = index;
            index += 1;
            let on = idx == selected;
            rows = rows.child(
                row()
                    .key(format!("search-comment-{}", comment.comment_id))
                    .role("button")
                    .focusable(true)
                    .label(comment.content.clone())
                    .w_full()
                    .h(SEARCH_RESULT_HEIGHT)
                    .px(SPACE_XXL)
                    .gap(SPACE_MD)
                    .center_y()
                    .fill(if on { p.sidebar_active() } else { NONE })
                    .hover(p.hover)
                    .press(p.press)
                    .on_press(move |s: &mut State| {
                        s.search_selected = idx;
                        s.activate_search();
                    })
                    .child(icon(&icons::MESSAGE_SQUARE, ICON_MD).color(p.muted))
                    .child(
                        widgets::highlighted_text(
                            &comment.content,
                            &keyword,
                            theme::style(theme::TEXT_SMALL),
                            p.ink,
                            p.accent,
                        )
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                    )
                    .child(
                        el().max_w(180.0).child(
                            text(comment.task_title.clone())
                                .font(theme::style(theme::TEXT_CAPTION))
                                .color(p.faint)
                                .truncate(),
                        ),
                    ),
            );
        }
    }
    if show_labels {
        let labels: Vec<(i64, String, String)> = s
            .snapshot
            .as_ref()
            .map(|snapshot| {
                all_hits
                    .iter()
                    .filter_map(|hit| match hit {
                        state::SearchHit::Label(id) => snapshot
                            .labels
                            .iter()
                            .find(|label| label.id == *id)
                            .map(|label| (label.id, label.title.clone(), label.hex_color.clone())),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        if !labels.is_empty() {
            rows = group(rows, "标签", labels.len());
            for (label_id, title, hex) in labels {
                let idx = index;
                index += 1;
                let on = idx == selected;
                let tint = parse_hex(&hex, p.muted);
                rows = rows.child(
                    row()
                        .key(format!("search-label-{label_id}"))
                        .role("button")
                        .focusable(true)
                        .label(title.clone())
                        .w_full()
                        .h(SEARCH_RESULT_HEIGHT)
                        .px(SPACE_XXL)
                        .gap(SPACE_MD)
                        .center_y()
                        .fill(if on { p.sidebar_active() } else { NONE })
                        .hover(p.hover)
                        .press(p.press)
                        .on_press(move |s: &mut State| {
                            s.search_selected = idx;
                            s.activate_search();
                        })
                        .child(icon(&icons::TAG, ICON_MD).color(tint))
                        .child(
                            widgets::highlighted_text(
                                &title,
                                &keyword,
                                theme::style(theme::TEXT_SMALL),
                                tint,
                                p.accent,
                            )
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate(),
                        )
                        .child(
                            text("标签")
                                .font(theme::style(theme::TEXT_CAPTION))
                                .color(p.faint),
                        ),
                );
            }
        }
    }
    let filter_row = search_filter_chips(s, p, &all_hits);
    let body = if filtered.is_empty() {
        col()
            .key("search-body")
            .w_full()
            .child(filter_row)
            .child(search_status(p, "该分类下没有匹配结果"))
    } else {
        col().key("search-body").w_full().child(filter_row).child(
            col()
                .key("search-list")
                .w_full()
                .max_h(SEARCH_RESULTS_MAX_HEIGHT - SEARCH_FILTER_ROW_HEIGHT)
                .scroll(rune::ScrollSpec::default())
                .child(rows)
                .scroll_with_bar(p),
        )
    };
    let count_label = if filtered.len() == all_hits.len() {
        format!("{} 个结果", all_hits.len())
    } else {
        format!("{} / {} 项", filtered.len(), all_hits.len())
    };
    search_card(s, p, dark, body, count_label, true)
}

/// 搜索 2.0 分类过滤条：全部/任务/项目/评论/标签 + 各类计数；可点击或浮层内 Ctrl+1…5。
fn search_filter_chips(s: &State, p: &Palette, hits: &[state::SearchHit]) -> El {
    let mut chips = row()
        .key("search-filter-row")
        .w_full()
        .px(SPACE_XXL)
        .py(SPACE_SM)
        .gap(SPACE_XS)
        .center_y()
        .flex_wrap();
    for (index, filter) in state::SearchFilter::ALL.into_iter().enumerate() {
        let active = s.search_filter == filter;
        let count = state::search_filter_count(hits, filter);
        chips = chips.child(
            el().key(format!("search-filter-{index}"))
                .role("button")
                .label(format!("{} {} 条", filter.label(), count))
                .help(format!("{}（{} 条）", filter.label(), count))
                .focusable(true)
                .h(CHIP_HEIGHT)
                .px(SPACE_MD)
                .center_y()
                .radius(RADIUS_PILL)
                .fill(if active { p.accent_soft() } else { NONE })
                .hover(if active { p.accent_soft() } else { p.hover })
                .press(p.press)
                .on_press(move |s: &mut State| s.set_search_filter(filter))
                .child(
                    text(format!("{} {}", filter.label(), count))
                        .font(theme::style(if active {
                            theme::TEXT_CAPTION_MEDIUM
                        } else {
                            theme::TEXT_CAPTION
                        }))
                        .color(if active { p.accent } else { p.muted }),
                ),
        );
    }
    col()
        .key("search-filter-shell")
        .w_full()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
        .child(chips)
}

/// 空输入时的最近搜索：分组头（含清空）+ 可点历史行。
fn search_history(s: &State, p: &Palette) -> El {
    let last = s.recent_searches.len().saturating_sub(1);
    let selected = s.search_selected.min(last);
    let mut list = col().key("search-history-list").w_full().gap(0.0).child(
        row()
            .key("search-history-header")
            .w_full()
            .h(GROUP_HEADER_HEIGHT)
            .px(SPACE_XXL)
            .center_y()
            .justify_between()
            .child(
                text("最近搜索")
                    .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                    .color(p.muted),
            )
            .child(
                el().key("search-history-clear")
                    .role("button")
                    .focusable(true)
                    .label("清空搜索历史")
                    .help("清空搜索历史")
                    .h(22.0)
                    .px(SPACE_SM)
                    .center_y()
                    .radius(RADIUS)
                    .hover(p.hover)
                    .press(p.press)
                    .on_press(|s: &mut State| s.clear_search_history())
                    .child(
                        text("清空")
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.muted),
                    ),
            ),
    );
    for (index, term) in s.recent_searches.iter().enumerate() {
        let on = index == selected;
        list = list.child(
            row()
                .key(format!("search-history-{index}"))
                .role("button")
                .focusable(true)
                .label(term.clone())
                .w_full()
                .h(SEARCH_RESULT_HEIGHT)
                .px(SPACE_XXL)
                .gap(SPACE_MD)
                .center_y()
                .fill(if on { p.sidebar_active() } else { NONE })
                .hover(p.hover)
                .press(p.press)
                .on_press(move |s: &mut State| s.apply_search_history(index))
                .child(icon(&icons::CLOCK, ICON_MD).color(p.faint))
                .child(
                    text(term.clone())
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(p.ink)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                ),
        );
    }
    col()
        .key("search-history")
        .w_full()
        .max_h(SEARCH_RESULTS_MAX_HEIGHT)
        .scroll(rune::ScrollSpec::default())
        .child(list)
        .scroll_with_bar(p)
}

/// 搜索加载骨架（对齐 GPUI search 2.0：分组头 + 三行图标块/标题条，按相位呼吸）。
fn search_loading(s: &State, p: &Palette) -> El {
    let phase = s.spinner_phase();
    let mut rows = col()
        .key("search-loading")
        .w_full()
        .py(SPACE_XL)
        .px(SPACE_XXL)
        .gap(SPACE_MD)
        .child(
            row()
                .h(GROUP_HEADER_HEIGHT - SPACE_MD)
                .center_y()
                .child(widgets::skeleton_bar(p, 64.0, phase)),
        );
    for width in [220.0, 168.0, 252.0] {
        rows = rows.child(
            row()
                .w_full()
                .h(SEARCH_RESULT_HEIGHT)
                .gap(SPACE_MD)
                .center_y()
                .child(widgets::skeleton_bar(p, ICON_MD, phase))
                .child(widgets::skeleton_bar(p, width, phase)),
        );
    }
    rows
}

/// 空态/加载/错误占位：固定 140 高居中（与 GPUI `status_row` 同口径）。
fn search_status(p: &Palette, message: &'static str) -> El {
    col()
        .key("search-status")
        .w_full()
        .h(SEARCH_STATUS_HEIGHT)
        .center()
        .child(
            text(message)
                .font(theme::style(theme::TEXT_SMALL))
                .color(p.muted),
        )
}

/// 搜索等待态：HyperOS 环 + 点 + 文案（替代纯文字「正在搜索…」）。
fn search_status_loading(s: &State, p: &Palette, message: &'static str) -> El {
    col()
        .key("search-status")
        .w_full()
        .h(SEARCH_STATUS_HEIGHT)
        .center()
        .child(
            row()
                .gap(SPACE_SM)
                .center_y()
                .child(widgets::ring_spinner(p, s.spinner_phase(), 14.0))
                .child(
                    text(message)
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(p.muted),
                ),
        )
}

fn search_error_status(p: &Palette, error: &str) -> El {
    col()
        .key("search-error")
        .w_full()
        .h(SEARCH_STATUS_HEIGHT)
        .center()
        .gap(SPACE_XS)
        .child(
            text("搜索出错，请重试")
                .font(theme::style(theme::TEXT_SMALL))
                .color(p.danger),
        )
        .child(
            text(error.to_string())
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.muted)
                .max_w(440.0)
                .truncate(),
        )
}

/// 搜索卡：输入行 44 + 分隔线 + 结果区（含分类过滤）+ 分隔线 + 底栏 32。
fn search_card(
    s: &State,
    p: &Palette,
    dark: bool,
    body: El,
    count_label: String,
    show_all: bool,
) -> El {
    el().key("search-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(p.scrim)
        .transition(rune::Transition::opacity())
        .transition_motion(
            rune::Curve::tween(0.16, rune::Easing::EASE_OUT),
            rune::Anim::INSTANT,
        )
        .on_press(|s: &mut State| s.close_search())
        .child(
            col()
                .w_full()
                .h_full()
                .pt(SEARCH_CARD_TOP)
                .items_center()
                .child(
                    col()
                        .key("search-card")
                        .role("dialog")
                        .label("全局搜索")
                        .modal_trap()
                        .w(SEARCH_CARD_WIDTH)
                        .max_h(
                            SEARCH_INPUT_HEIGHT
                                + 2.0
                                + SEARCH_FILTER_ROW_HEIGHT
                                + SEARCH_RESULTS_MAX_HEIGHT.max(SEARCH_STATUS_HEIGHT)
                                + SEARCH_FOOTER_HEIGHT,
                        )
                        .radius(RADIUS_CARD)
                        .border(1.0, p.stroke)
                        .fill(p.flyout)
                        .shadow(16.0, 32.0, p.scrim)
                        .clip_rounded(RADIUS_CARD)
                        .transition(
                            rune::Transition::opacity()
                                .combined(rune::Transition::offset(0.0, 8.0)),
                        )
                        .transition_motion(
                            rune::Curve::tween(0.2, rune::Easing::EASE_OUT),
                            rune::Anim::INSTANT,
                        )
                        .on_press(|_: &mut State| {})
                        .child(
                            row()
                                .key("search-input-row")
                                .w_full()
                                .h(SEARCH_INPUT_HEIGHT)
                                .px(SPACE_XXL)
                                .gap(SPACE_MD)
                                .center_y()
                                .child(icon(&icons::SEARCH, ICON_MD).color(p.faint))
                                .child(
                                    TextInput::new(&s.search)
                                        .placeholder("搜索任务、项目、评论或标签")
                                        .plain()
                                        .width(None)
                                        .height(24.0)
                                        .on_edit(|s: &mut State| &mut s.search)
                                        .on_change(|s: &mut State, _| s.search_edited())
                                        .on_submit(|s: &mut State, tx| {
                                            s.flush_search();
                                            s.activate_search();
                                            tx.request_poll();
                                        })
                                        .build(s.kit(dark))
                                        .key("search-overlay-input"),
                                )
                                .child(widgets::kbd(p, "Esc")),
                        )
                        .child(
                            el().key("search-divider-top")
                                .w_full()
                                .h(1.0)
                                .fill(p.stroke),
                        )
                        .child(body)
                        .child(
                            el().key("search-divider-bottom")
                                .w_full()
                                .h(1.0)
                                .fill(p.stroke),
                        )
                        .child({
                            let mut footer = row()
                                .key("search-footer")
                                .w_full()
                                .h(SEARCH_FOOTER_HEIGHT)
                                .px(SPACE_XXL)
                                .gap(SPACE_MD)
                                .center_y()
                                .child(
                                    text("↑↓ 选择 · Enter 打开 · Esc 关闭")
                                        .font(theme::style(theme::TEXT_CAPTION))
                                        .color(p.muted)
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .truncate(),
                                );
                            if show_all {
                                footer = footer.child(
                                    el().key("search-show-all")
                                        .role("button")
                                        .focusable(true)
                                        .label("在列表中查看全部")
                                        .help("在列表中查看全部（Ctrl+Enter）")
                                        .h(22.0)
                                        .px(SPACE_SM)
                                        .center_y()
                                        .radius(RADIUS)
                                        .hover(p.hover)
                                        .press(p.press)
                                        .on_press(|s: &mut State| s.show_all_search_in_list())
                                        .child(
                                            text("在列表中查看全部")
                                                .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                                                .color(p.accent),
                                        ),
                                );
                            }
                            if !count_label.is_empty() {
                                footer = footer.child(
                                    text(count_label)
                                        .font(theme::style(theme::TEXT_CAPTION))
                                        .color(p.muted)
                                        .shrink(),
                                );
                            }
                            footer
                        }),
                ),
        )
}

/// 命令面板分组头：px12 / pt8 / pb6 / 11px 弱化字（GPUI command_palette 同款）。
fn palette_group_header(p: &Palette, label: &str, key: &str) -> El {
    col()
        .key(key)
        .w_full()
        .px(SPACE_LG)
        .pt(SPACE_MD)
        .pb(SPACE_SM)
        .child(
            text(label)
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.faint),
        )
}

fn palette_overlay(s: &State, p: &Palette, dark: bool) -> El {
    let rows = s.palette_rows();
    let query = s.palette_query.text.trim();
    let mut list = col().key("palette-list").w_full().gap(0.0);
    let mut recent_header = false;
    let mut current_group: Option<u8> = None;
    for (pos, &hit) in rows.iter().enumerate() {
        let selected = pos == s.palette_selected.min(rows.len().saturating_sub(1));
        match hit {
            state::PaletteHit::Command(idx) => {
                let spec = &state::COMMANDS[idx];
                let label = spec.label;
                let group = spec.group;
                let shortcut = spec.shortcut;
                if current_group != Some(group) {
                    current_group = Some(group);
                    list = list.child(palette_group_header(
                        p,
                        state::COMMAND_GROUPS[group as usize],
                        &format!("palette-group-{group}-{pos}"),
                    ));
                }
                let ranges = if query.is_empty() {
                    Vec::new()
                } else {
                    logic::fuzzy_match(query, label, spec.keywords)
                        .map(|matched| matched.label_ranges)
                        .unwrap_or_default()
                };
                list = list.child(
                    row()
                        .key(format!("palette-row-{idx}"))
                        .role("button")
                        .label(label)
                        .help(label)
                        .focusable(true)
                        .w_full()
                        .h(36.0)
                        .px(SPACE_LG)
                        .gap(SPACE_MD)
                        .center_y()
                        .radius(RADIUS)
                        .fill(if selected { p.accent_soft() } else { NONE })
                        .hover(p.hover)
                        .press(p.press)
                        .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                            s.run_command(idx, tx);
                        })
                        .child(
                            widgets::highlighted_spans(
                                label,
                                ranges,
                                theme::style(theme::TEXT_SMALL),
                                if selected { p.accent } else { p.ink },
                                p.accent,
                            )
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate(),
                        )
                        .child(if shortcut.is_empty() {
                            el()
                        } else {
                            widgets::kbd(p, shortcut)
                        }),
                );
            }
            state::PaletteHit::Recent(id) => {
                if !recent_header {
                    recent_header = true;
                    list = list.child(palette_group_header(p, "最近任务", "palette-recent-header"));
                }
                let title = s
                    .palette_recent
                    .iter()
                    .find(|(task_id, _)| *task_id == id)
                    .map(|(_, title)| title.clone())
                    .unwrap_or_default();
                let recent_label = format!("打开最近任务 {title}");
                let ranges = if query.is_empty() {
                    Vec::new()
                } else {
                    logic::fuzzy_match(query, &title, "")
                        .map(|matched| matched.label_ranges)
                        .unwrap_or_else(|| logic::highlight_ranges(&title, query))
                };
                list = list.child(
                    row()
                        .key(format!("palette-recent-{id}"))
                        .role("button")
                        .label(recent_label.clone())
                        .help(recent_label)
                        .focusable(true)
                        .w_full()
                        .h(36.0)
                        .px(SPACE_LG)
                        .gap(SPACE_MD)
                        .center_y()
                        .radius(RADIUS)
                        .fill(if selected { p.accent_soft() } else { NONE })
                        .hover(p.hover)
                        .press(p.press)
                        .on_press(move |s: &mut State, _: &mut rune::Tx| {
                            s.open_recent_from_palette(id);
                        })
                        .child(icon(&icons::CLOCK, ICON_XS).color(if selected {
                            p.accent
                        } else {
                            p.faint
                        }))
                        .child(
                            widgets::highlighted_spans(
                                title,
                                ranges,
                                theme::style(theme::TEXT_SMALL),
                                if selected { p.accent } else { p.ink },
                                p.accent,
                            )
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate(),
                        ),
                );
            }
        }
    }
    if rows.is_empty() {
        list = list.child(
            col()
                .key("palette-empty")
                .w_full()
                .py(SPACE_XXL)
                .gap(SPACE_XS)
                .center()
                .child(
                    text("没有匹配的命令")
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(p.muted),
                )
                .child(
                    text("试试输入动作、视图或设置名称")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                ),
        );
    }

    el().key("palette-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(p.scrim)
        .transition(rune::Transition::opacity())
        .transition_motion(
            rune::Curve::tween(0.16, rune::Easing::EASE_OUT),
            rune::Anim::INSTANT,
        )
        .on_press(|s: &mut State| s.close_palette())
        .child(
            col().w_full().h_full().pt(96.0).items_center().child(
                col()
                    .key("palette-card")
                    .role("dialog")
                    .label("命令面板")
                    .modal_trap()
                    .w(560.0)
                    .max_h(454.0)
                    .radius(RADIUS_CARD)
                    .border(1.0, p.stroke)
                    .fill(p.flyout)
                    .shadow(16.0, 32.0, p.scrim)
                    .clip_rounded(RADIUS_CARD)
                    .transition(
                        rune::Transition::opacity().combined(rune::Transition::offset(0.0, 8.0)),
                    )
                    .transition_motion(
                        rune::Curve::tween(0.2, rune::Easing::EASE_OUT),
                        rune::Anim::INSTANT,
                    )
                    .on_press(|_: &mut State| {})
                    .child(
                        row()
                            .key("palette-input-row")
                            .w_full()
                            .h(44.0)
                            .px(SPACE_XL)
                            .gap(SPACE_MD)
                            .center_y()
                            .child(icon(&icons::SEARCH, ICON_MD).color(p.faint))
                            .child(
                                TextInput::new(&s.palette_query)
                                    .placeholder("搜索命令…")
                                    .plain()
                                    .width(None)
                                    .height(24.0)
                                    .on_edit(|s: &mut State| &mut s.palette_query)
                                    .on_change(|s: &mut State, _| s.palette_selected = 0)
                                    .on_submit(|s: &mut State, tx| s.run_selected_command(tx))
                                    .build(s.kit(dark))
                                    .key("palette-input"),
                            )
                            .child(widgets::kbd(p, "Esc")),
                    )
                    .child(
                        col()
                            .key("palette-results")
                            .w_full()
                            .max_h(380.0)
                            .scroll(rune::ScrollSpec::default())
                            .px(SPACE_XS)
                            .pb(SPACE_XS)
                            .child(list)
                            .scroll_with_bar(p),
                    )
                    .child(
                        row()
                            .key("palette-footer")
                            .w_full()
                            .h(30.0)
                            .px(SPACE_LG)
                            .gap(SPACE_LG)
                            .center_y()
                            .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
                            .child(
                                text("↑↓ 选择")
                                    .font(theme::style(theme::TEXT_CAPTION))
                                    .color(p.faint),
                            )
                            .child(
                                text("Enter 执行")
                                    .font(theme::style(theme::TEXT_CAPTION))
                                    .color(p.faint),
                            )
                            .child(
                                text("Esc 关闭")
                                    .font(theme::style(theme::TEXT_CAPTION))
                                    .color(p.faint),
                            ),
                    ),
            ),
        )
}

// ── 标题栏 ───────────────────────────────────────────────────────────────────

/// 同步按钮提示（Tauri `sync-status-button` 同口径）：未配置 → 配置同步；
/// 已配置 → 上次同步时间；开启定时同步时附下次自动同步时间。
fn sync_help_text(s: &State, sync_configured: bool) -> String {
    if !sync_configured {
        return "配置同步".to_string();
    }
    let Some(ledger) = &s.sync_ledger else {
        return "立即同步".to_string();
    };
    if ledger.last_synced_at <= 0 {
        return "立即同步".to_string();
    }
    let last = logic::format_local_datetime(ledger.last_synced_at);
    if s.sync_auto_sync && s.sync_interval > 0 {
        let next = ledger.last_synced_at + s.sync_interval * 60_000;
        format!(
            "立即同步（上次同步 {last} · 下次自动同步 {}）",
            logic::format_local_datetime(next)
        )
    } else {
        format!("立即同步（上次同步 {last}）")
    }
}

/// 同步进行中的标题栏徽标：阶段文案 + 百分比 + 取消钮（替代云图标按钮）。
fn sync_status_pill(s: &State, p: &Palette) -> El {
    row()
        .key("sync-progress")
        .role("status")
        .label(&s.sync_stage)
        .h(CONTROL_HEIGHT)
        .max_w(240.0)
        .px(SPACE_SM)
        .gap(SPACE_XS)
        .center_y()
        .radius(RADIUS_PILL)
        .fill(p.accent_soft())
        .help(&s.sync_stage)
        .child(widgets::ring_spinner(p, s.spinner_phase(), 12.0))
        .child(
            text(if s.sync_percent > 0 {
                format!("{} {}%", s.sync_stage, s.sync_percent)
            } else {
                s.sync_stage.clone()
            })
            .font(theme::style(theme::TEXT_MICRO))
            .color(p.accent)
            .truncate(),
        )
        .child(
            el().key("sync-cancel")
                .role("button")
                .focusable(true)
                .label("取消同步")
                .size(20.0, 20.0)
                .center()
                .radius(RADIUS_PILL)
                .hover(p.hover)
                .on_press(|s: &mut State| s.cancel_sync())
                .child(icon(&icons::X, 10.0).color(p.accent)),
        )
}

fn titlebar(
    s: &State,
    cx: &mut Cx<State>,
    p: &Palette,
    dark: bool,
    insets: rune::ChromeInsets,
    search_width: f32,
) -> El {
    let (viewport_w, _) = cx.window_size();
    // 搜索框按窗口居中（GPUI chrome.rs：30% 视口宽、clamp 280–480）。
    let actions_reserved = 4.0 * CONTROL_HEIGHT
        + 3.0 * 2.0
        + insets.trailing.max(CAPTION_EDGE_PADDING)
        + 4.0 * CAPTION_BUTTON_WIDTH
        + 3.0 * CAPTION_BUTTON_GAP;
    let center_avail =
        (viewport_w - s.sidebar_effective_width() - actions_reserved).max(search_width + SPACE_LG);
    let search_left = ((viewport_w - search_width) / 2.0 - s.sidebar_effective_width())
        .clamp(SPACE_MD, (center_avail - search_width).max(SPACE_MD));
    let sync_configured = s
        .settings_data
        .as_ref()
        .is_some_and(|data| data.sync_config.is_some());
    let theme_icon = match s.theme_mode {
        ThemeMode::System => &icons::MONITOR,
        ThemeMode::Light => &icons::SUN,
        ThemeMode::Dark => &icons::MOON,
    };
    row()
        .key("titlebar")
        .w_full()
        .h(TITLE_BAR_HEIGHT)
        .fill(p.background)
        .center_y()
        // 整条标题栏可拖拽（含搜索框两侧空白）；搜索框/动作钮/窗控子区自行
        // no_window_drag，双击最大化与右键窗口菜单交给 rune 的 window_drag。
        .window_drag()
        .child(brand(s, p))
        .child(
            row()
                .key("titlebar-center")
                .grow(1.0)
                .min_w(0.0)
                .justify_start()
                .pl(search_left)
                .pr(SPACE_LG)
                .child({
                    let focused = s.search.focused;
                    let filled = !s.search.text.trim().is_empty();
                    row()
                        .key("global-search")
                        .no_window_drag()
                        .w(search_width)
                        .h(CONTROL_HEIGHT)
                        .pl(SPACE_TEN)
                        .pr(SPACE_SM)
                        .gap(SPACE_MD)
                        .center_y()
                        .radius(RADIUS)
                        // GPUI 搜索框：白底/control 面 + 1px 细线；聚焦或已填充描边转强调色。
                        .border(
                            1.0,
                            if focused || filled {
                                p.accent
                            } else {
                                p.stroke
                            },
                        )
                        .fill(if filled { p.accent_soft() } else { p.control })
                        .hover_fill(if focused || filled {
                            if filled { p.accent_soft() } else { p.control }
                        } else {
                            p.control_hover
                        })
                        .child(icon(&icons::SEARCH, ICON_MD).color(if filled {
                            p.accent
                        } else {
                            p.muted
                        }))
                        .child(
                            // TextInput 自带 w_full 根节点：必须放进可收缩的 flex 槽
                            //（grow + min_w 0），否则会按百分比占满整行把图标与右侧提示挤出父容器。
                            el().grow(1.0).min_w(0.0).center_y().child(
                                TextInput::new(&s.search)
                                    .placeholder("搜索任务名称、项目或标签")
                                    .plain()
                                    .width(None)
                                    .height(24.0)
                                    .on_edit(|s: &mut State| &mut s.search)
                                    .on_change(|s: &mut State, _| s.search_edited())
                                    .build(s.kit(dark))
                                    .key("search-input"),
                            ),
                        )
                        .child(if filled {
                            el().key("search-clear")
                                .role("button")
                                .focusable(true)
                                .label("清空搜索")
                                .size(20.0, 20.0)
                                .center()
                                .radius(RADIUS_PILL)
                                .hover(p.hover)
                                .press(p.press)
                                .on_press(|s: &mut State, tx: &mut rune::Tx| {
                                    s.search = rune::TextEdit::new("");
                                    s.rebuild_rows();
                                    s.update_search();
                                    tx.focus("search-input", false);
                                })
                                .child(icon(&icons::X, ICON_XS).color(p.faint))
                        } else if focused {
                            el()
                        } else {
                            widgets::kbd_hint(p, "Ctrl+F")
                        })
                }),
        )
        .child(
            row()
                .key("titlebar-actions")
                .no_window_drag()
                .gap(2.0)
                .pr(insets.trailing.max(CAPTION_EDGE_PADDING)
                    + 4.0 * CAPTION_BUTTON_WIDTH
                    + 3.0 * CAPTION_BUTTON_GAP)
                .center_y()
                .child(if s.sync_running {
                    sync_status_pill(s, p)
                } else {
                    widgets::toolbar_icon_button(
                        p,
                        "sync",
                        &icons::CLOUD,
                        sync_help_text(s, sync_configured),
                        sync_configured,
                        s.icon_pose("sync"),
                        |s: &mut State, _tx: &mut rune::Tx| {
                            if s.settings_data
                                .as_ref()
                                .and_then(|data| data.sync_config.as_ref())
                                .is_some()
                            {
                                s.run_sync_now();
                            } else {
                                // 深链进同步分区并定位「服务器地址」设置行。
                                s.locate_setting(5, "服务器地址");
                            }
                        },
                    )
                })
                .child(widgets::toolbar_icon_button(
                    p,
                    "refresh",
                    &icons::REFRESH_CW,
                    "刷新",
                    false,
                    s.icon_pose("refresh"),
                    |s: &mut State, _| s.reload(),
                ))
                .child(widgets::toolbar_icon_button(
                    p,
                    "theme",
                    theme_icon,
                    s.theme_mode.label(),
                    s.theme_mode != ThemeMode::System,
                    s.icon_pose("theme"),
                    |s: &mut State, _| {
                        s.theme_mode = s.theme_mode.cycle();
                        state::save_prefs(s);
                    },
                ))
                .child(widgets::toolbar_icon_button(
                    p,
                    "sidebar-toggle",
                    &icons::PANEL_LEFT,
                    if s.sidebar_collapsed {
                        "展开侧栏"
                    } else {
                        "折叠侧栏"
                    },
                    s.sidebar_collapsed,
                    s.icon_pose("sidebar-toggle"),
                    |s: &mut State, _| {
                        s.toggle_sidebar_collapsed();
                        state::save_prefs(s);
                    },
                )),
        )
}

/// 窗控组（Arke caption）：32×32 圆角钮、间距 2、贴右 8、垂直居中于 48 标题栏。
fn caption_group(
    s: &State,
    cx: &mut Cx<State>,
    p: &Palette,
    insets: rune::ChromeInsets,
    viewport_w: f32,
) -> El {
    let group_w = 4.0 * CAPTION_BUTTON_WIDTH + 3.0 * CAPTION_BUTTON_GAP;
    row()
        .key("caption-group")
        .no_window_drag()
        .gap(CAPTION_BUTTON_GAP)
        .absolute(
            viewport_w - group_w - insets.trailing.max(CAPTION_EDGE_PADDING),
            0.0,
        )
        .h(TITLE_BAR_HEIGHT)
        .center_y()
        .child(
            el().key("window-pin")
                .role("button")
                .label(if s.window_pinned {
                    "取消置顶"
                } else {
                    "置顶窗口"
                })
                .help(if s.window_pinned {
                    "取消置顶"
                } else {
                    "置顶窗口"
                })
                .focusable(false)
                .size(CAPTION_BUTTON_WIDTH, CAPTION_BUTTON_HEIGHT)
                .radius(RADIUS)
                .center()
                .fill(NONE)
                .hover_fill(p.hover_strong)
                .press_fill(p.press)
                .no_window_drag()
                .hover_group()
                .on_hover_change(widgets::icon_hover_play("window-pin".to_string()))
                .on_press(|s: &mut State, _: &mut rune::Tx| s.toggle_window_pinned())
                .child({
                    let rest = if s.window_pinned { p.accent } else { p.muted };
                    let hover = if s.window_pinned { p.accent } else { p.ink };
                    let glyph = icon(&icons::PIN, ICON_MD).color(rest).group_color(hover);
                    match s.icon_pose("window-pin") {
                        Some(pose) => glyph.transform_matrix(pose.matrix()),
                        None => glyph,
                    }
                }),
        )
        .child(caption_button(
            p,
            "caption-min",
            &icons::MINUS,
            "最小化",
            false,
            |_: &mut State, tx: &mut rune::Tx| tx.minimize(),
        ))
        .child(caption_button(
            p,
            "caption-max",
            if cx.is_maximized() {
                &icons::COPY
            } else {
                &icons::SQUARE
            },
            if cx.is_maximized() {
                "还原"
            } else {
                "最大化"
            },
            false,
            |_: &mut State, tx: &mut rune::Tx| tx.toggle_maximized(),
        ))
        .child(caption_button(
            p,
            "caption-close",
            &icons::X,
            "关闭",
            true,
            |_: &mut State, tx: &mut rune::Tx| tx.close_window(),
        ))
}
fn sidebar_resize_handle(_s: &State, p: &Palette) -> El {
    el().key("sidebar-resize")
        .w(5.0)
        .h_full()
        .hover(p.hover)
        .on_drag(
            |s: &mut State, drag: &mut rune::Drag, _: &mut rune::Tx| match drag.phase {
                rune::Phase::Down => s.begin_sidebar_resize(),
                rune::Phase::Up => s.commit_sidebar_resize(),
                _ => s.apply_sidebar_resize(drag.dx),
            },
        )
}

/// 自绘窗控按钮（Arke caption）：32×32 圆角 8、图标 16；非关闭档 hover 强洗底，
/// 关闭档 hover 走主题 danger 底 + on_danger 图标（不照搬 Windows 固定红）。
fn caption_button(
    p: &Palette,
    key: &'static str,
    ic: &'static rune::Icon,
    name: &'static str,
    close: bool,
    on_press: impl Fn(&mut State, &mut rune::Tx) + 'static,
) -> El {
    let mut button = el()
        .key(key)
        .role("button")
        .label(name)
        .help(name)
        .focusable(false)
        .size(CAPTION_BUTTON_WIDTH, CAPTION_BUTTON_HEIGHT)
        .radius(RADIUS)
        .center()
        .fill(NONE)
        .no_window_drag()
        .hover_group()
        .on_press(on_press);
    if close {
        button = button
            .hover_fill(p.danger)
            .press_fill(Color { a: 0.9, ..p.danger })
            .child(icon(ic, ICON_MD).color(p.muted).group_color(p.on_danger));
    } else {
        button = button
            .hover_fill(p.hover_strong)
            .press_fill(p.press)
            .child(icon(ic, ICON_MD).color(p.muted));
    }
    button
}

fn brand(s: &State, p: &Palette) -> El {
    let collapsed = s.sidebar_collapsed;
    let mut brand = row()
        .key("brand")
        .w(if collapsed {
            NAV_RAIL_WIDTH
        } else {
            s.sidebar_width
        })
        .h_full()
        .pl(if collapsed { 0.0 } else { SPACE_XL })
        .gap(SPACE_TEN)
        .center_y()
        .window_drag();
    if collapsed {
        brand = brand.justify_center();
    }
    let mark = match &s.brand_icon {
        Some(icon) => el()
            .key("brand-mark")
            .size(ICON_BRAND, ICON_BRAND)
            .pixels_fit(icon.pixels(), rune::SurfaceFit::Fit),
        // 解码完成前的兜底：与旧版一致的圆环 + 圆点。
        None => el()
            .key("brand-mark")
            .size(ICON_BRAND, ICON_BRAND)
            .radius(ICON_BRAND / 2.0)
            .border(2.0, p.accent)
            .center()
            .child(el().size(6.0, 6.0).radius(3.0).fill(p.accent)),
    };
    let mut brand = brand.child(mark);
    if !collapsed {
        brand = brand.child(text("循迹").font(theme::style(theme::TEXT_UI)).color(p.ink));
    }
    brand
}

// ── 侧栏 ─────────────────────────────────────────────────────────────────────

fn shell_body(s: &State, p: &Palette, dark: bool) -> El {
    let mut shell =
        row()
            .key("shell-body")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(if s.sidebar_collapsed {
                sidebar_rail(s, p)
            } else {
                sidebar(s, p)
            });
    if !s.sidebar_collapsed {
        shell = shell.child(sidebar_resize_handle(s, p));
    }
    let shell = shell.child(page_area(s, p, dark));
    if let Some(error) = &s.error {
        row()
            .key("shell-with-error")
            .w_full()
            .child(shell)
            .child(error_banner(p, error))
    } else {
        shell
    }
}

/// 活动行布局观察：跨 section 指示条按窗口 y 弹簧移动（只挂当前活动行）。
fn observe_sidebar_active(mut e: El, active: bool) -> El {
    if active {
        e = e.on_layout(|s: &mut State, rect: [f32; 4]| {
            if s.sidebar_active_rect.get() != Some(rect) {
                s.sidebar_active_rect.set(Some(rect));
            }
        });
    }
    e
}

fn sidebar(s: &State, p: &Palette) -> El {
    let counts = |q: QuickView| -> i64 {
        let Some(snap) = &s.snapshot else {
            return 0;
        };
        match q {
            QuickView::MyDay => snap.myday,
            QuickView::All => snap.all,
            QuickView::Undone => snap.undone,
            QuickView::Done => snap.done,
            QuickView::Today => snap.today,
            QuickView::Planned => snap.planned,
            QuickView::Week => snap.week,
            QuickView::Favorite => snap.favorite,
        }
    };

    let mut views = col()
        .key("sidebar-views")
        .w_full()
        .gap(2.0)
        .pt(SPACE_MD)
        .pb(SPACE_MD);
    views = views.child(widgets::nav_section::<State>(p, "视图", None));
    // 跨 section 单条指示条在侧栏根统一绘制（见 sidebar 末尾）；这里只记录几何。
    let quick_active = if s.page == Page::Todo && s.project_filter.is_none() {
        QuickView::ALL.iter().position(|q| *q == s.quick)
    } else {
        None
    };
    let review_active = quick_active.is_none() && s.review_open;
    for q in QuickView::ALL {
        let active = quick_active.is_some_and(|index| QuickView::ALL[index] == q);
        let count = counts(q);
        let key = format!("quick-{}", q.key());
        let pose = s.icon_pose(&key);
        views = views.child(observe_sidebar_active(
            widgets::nav_row_motion_ex(
                p,
                key,
                quick_icon(q),
                q.label(),
                (count > 0).then_some(count),
                active,
                false,
                pose,
                move |s: &mut State| s.set_quick(q),
            ),
            active,
        ));
    }
    // 项目回顾入口：待回顾项目数即徽标（与 GPUI 侧栏同口径）。
    let review_due = s
        .snapshot
        .as_ref()
        .map(|snap| snap.review_due.len())
        .unwrap_or(0);
    let review_pose = s.icon_pose("nav-review");
    views = views.child(observe_sidebar_active(
        widgets::nav_row_motion_ex(
            p,
            "nav-review",
            &icons::CLOCK,
            "回顾",
            (review_due > 0).then_some(review_due as i64),
            review_active,
            false,
            review_pose,
            |s: &mut State| s.show_review(),
        ),
        review_active,
    ));

    let mut projects = col().key("sidebar-projects").w_full().gap(2.0).pt(SPACE_MD);
    projects = projects.child(widgets::nav_section::<State>(p, "项目", None));
    if let Some(snap) = &s.snapshot {
        let (rows, project_drag_ids) = project_tree_cached(s, snap, false);
        // 未分组参与项目序列排序（R47，Tauri project-sidebar 同口径）：位置按前驱项目 id
        // 持久化，默认最前；拖拽序列 = 可见项目 + 未分组占位（SIDEBAR_UNGROUPED_ID）。
        let insert_at = logic::sidebar_ungrouped_insert_index(&project_drag_ids, s.ungrouped_after);
        let mut ids: Vec<i64> = project_drag_ids.as_ref().clone();
        ids.insert(insert_at.min(ids.len()), logic::SIDEBAR_UNGROUPED_ID);
        let drag_ids = std::rc::Rc::new(ids);
        let insert_at = insert_at.min(rows.len());
        for combined in 0..=rows.len() {
            if combined == insert_at {
                let active = s.project_filter == Some(None);
                projects = projects.child(observe_sidebar_active(
                    project_row_plain(
                        p,
                        "未分组",
                        p.faint,
                        snap.ungrouped_undone,
                        active,
                        drag_ids.clone(),
                    ),
                    active,
                ));
            } else {
                let project_index = if combined < insert_at {
                    combined
                } else {
                    combined - 1
                };
                if let Some(row) = rows.get(project_index) {
                    let active = s.project_filter == Some(Some(row.id));
                    projects = projects.child(observe_sidebar_active(
                        project_row(p, row, active, combined, drag_ids.clone()),
                        active,
                    ));
                }
            }
        }
        let (archived, archived_drag_ids) = project_tree_cached(s, snap, true);
        if !archived.is_empty() {
            projects = projects.child(
                row()
                    .key("sidebar-archived-toggle")
                    .role("button")
                    .label(if s.archived_open {
                        "折叠已归档项目"
                    } else {
                        "展开已归档项目"
                    })
                    .help(if s.archived_open {
                        "折叠已归档项目"
                    } else {
                        "展开已归档项目"
                    })
                    .focusable(true)
                    .w_full()
                    .h(NAV_ROW_HEIGHT)
                    .mx(NAV_INSET)
                    .px(SPACE_LG)
                    .gap(SPACE_XS)
                    .center_y()
                    .radius(RADIUS_MENU)
                    .hover(p.hover)
                    .press(p.press)
                    .on_press(|s: &mut State| s.toggle_archived_projects())
                    .child(
                        text("已归档")
                            .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                            .color(p.faint)
                            .grow(1.0),
                    )
                    .child(widgets::count_pill(p, archived.len()))
                    .child(
                        icon(
                            if s.archived_open {
                                &icons::CHEVRON_DOWN
                            } else {
                                &icons::CHEVRON_RIGHT
                            },
                            ICON_XS,
                        )
                        .color(p.faint),
                    ),
            );
            if s.archived_open {
                let drag_ids = archived_drag_ids;
                for (index, row) in archived.iter().enumerate() {
                    let active = s.project_filter == Some(Some(row.id));
                    projects = projects.child(project_row(p, row, active, index, drag_ids.clone()));
                }
            }
        }
    }

    let mut filters = col().key("sidebar-filters").w_full().gap(2.0).pt(SPACE_MD);
    filters = filters.child(widgets::nav_section::<State>(
        p,
        "筛选器",
        Some((&icons::PLUS, "新建筛选器", |s: &mut State| {
            s.open_filter_editor()
        })),
    ));
    // 借用快照切片：侧栏每帧不 clone 整表（F 个筛选器的字符串分配）。
    let saved_filters: &[orbit_core::models::business::TodoSavedFilter] = s
        .snapshot
        .as_ref()
        .map(|snap| snap.saved_filters.as_slice())
        .unwrap_or(&[]);
    // 筛选器区同样用一条绝对弹簧条（不再逐行画）。
    let active_filter_index = s
        .active_filter
        .as_ref()
        .and_then(|(fid, _, _)| saved_filters.iter().position(|filter| filter.id == *fid));
    let _ = active_filter_index;
    for filter in saved_filters {
        let id = filter.id;
        let title = filter.name.as_str();
        // 条件借用快照（F 个筛选器不再逐帧克隆条件集合）；摘要只在构造 help 时格式化。
        let conditions = s
            .snapshot
            .as_ref()
            .and_then(|snap| snap.filter_conditions.get(&filter.id))
            .and_then(Option::as_ref);
        let broken = conditions.is_none();
        let active = s
            .active_filter
            .as_ref()
            .is_some_and(|(fid, _, _)| *fid == id);
        let filter_row = observe_sidebar_active(
            row()
                .key(format!("filter-{id}"))
                .role("button")
                .label(title)
                .help(
                    conditions
                        .map(logic::saved_filter_summary)
                        .unwrap_or_else(|| "条件损坏，点击管理修复".to_string()),
                )
                .focusable(true)
                .h(NAV_ROW_HEIGHT)
                .mx(NAV_INSET)
                .px(SPACE_MD)
                .gap(SPACE_TEN)
                .center_y()
                .radius(RADIUS_MENU)
                .fill(if active { p.accent } else { NONE })
                .hover_fill(if active { p.accent } else { p.hover })
                .press_fill(p.press)
                .on_press(move |s: &mut State| s.apply_saved_filter(id))
                .on_secondary_press(move |s: &mut State, press, tx| {
                    s.open_filter_menu(id, press, tx)
                })
                .child(
                    el().size(26.0, 26.0)
                        .radius(8.0)
                        .center()
                        .fill(if active {
                            Color {
                                a: 0.16,
                                ..p.on_accent
                            }
                        } else {
                            p.card_soft()
                        })
                        .child(icon(&icons::FILTER, ICON_MD).color(if active {
                            p.on_accent
                        } else {
                            p.muted
                        })),
                )
                .child(
                    text(if broken {
                        format!("{title}（条件损坏）")
                    } else {
                        title.to_string()
                    })
                    .font(theme::style(if active {
                        theme::TEXT_UI_MEDIUM
                    } else {
                        theme::TEXT_UI
                    }))
                    .color(if active { p.on_accent } else { p.ink })
                    .grow(1.0)
                    .truncate(),
                )
                .child(
                    el().key(format!("filter-edit-{id}"))
                        .role("button")
                        .label(format!("编辑筛选器 {title}"))
                        .help("编辑筛选器")
                        .focusable(true)
                        .size(22.0, 22.0)
                        .center()
                        .radius(RADIUS_INNER)
                        .fill(if active {
                            Color {
                                a: 0.12,
                                ..p.on_accent
                            }
                        } else {
                            NONE
                        })
                        .hover(if active {
                            Color {
                                a: 0.18,
                                ..p.on_accent
                            }
                        } else {
                            p.hover
                        })
                        .press(p.press)
                        .on_press(move |s: &mut State| s.begin_filter_edit(id))
                        .child(icon(&icons::SQUARE_PEN, 12.0).color(if active {
                            p.on_accent
                        } else {
                            p.muted
                        })),
                ),
            active,
        );
        filters = filters.child(filter_row);
    }

    // 侧栏直接铺在窗口底上（GPUI Arke 口径）：无外层卡片/外边距，
    // 导航行自带左右 8 内缩、高 32；选中态中性纸面 + hairline。
    col()
        .key("sidebar")
        .w(s.sidebar_width)
        .h_full()
        .on_layout(|s: &mut State, rect: [f32; 4]| {
            if s.sidebar_root_rect.get() != rect {
                s.sidebar_root_rect.set(rect);
            }
        })
        .child(
            col()
                .key("sidebar-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(rune::ScrollSpec::default())
                .child(views)
                .child(projects)
                .child(filters)
                .scroll_with_bar(p),
        )
        .child(
            row()
                .key("sidebar-footer")
                .w_full()
                .shrink()
                .gap(2.0)
                .px(NAV_INSET)
                .pt(SPACE_XS)
                .pb(theme::paper_gap())
                .center_y()
                .child(widgets::foot_icon_button(
                    s,
                    p,
                    "footer-settings",
                    &icons::SETTINGS,
                    "设置",
                    s.page == Page::Settings,
                    |s: &mut State| s.page = Page::Settings,
                ))
                .child(widgets::foot_icon_button(
                    s,
                    p,
                    "footer-about",
                    &icons::INFO,
                    "关于",
                    s.page == Page::About,
                    |s: &mut State| s.page = Page::About,
                ))
                .child(widgets::foot_icon_button(
                    s,
                    p,
                    "footer-stats",
                    &icons::BAR_CHART_3,
                    "统计",
                    s.page == Page::Stats,
                    |s: &mut State| s.page = Page::Stats,
                ))
                .child(el().grow(1.0))
                .child(widgets::foot_icon_button(
                    s,
                    p,
                    "footer-trash",
                    &icons::TRASH_2,
                    "回收站",
                    s.page == Page::Trash,
                    |s: &mut State| s.open_trash(),
                )),
        )
}

struct SidebarProject {
    id: i64,
    title: String,
    hex: String,
    count: i64,
    depth: usize,
    has_children: bool,
    archived: bool,
    collapsed: bool,
    review_due: bool,
}

struct ProjectTreeEntry {
    fingerprint: u64,
    rows: std::rc::Rc<Vec<SidebarProject>>,
    drag_ids: std::rc::Rc<Vec<i64>>,
}

thread_local! {
    /// 侧栏项目树缓存：`[活动, 已归档]` 两个槽，按项目树输入指纹失效
    /// （跨快照复用：仅任务字段变化、项目结构与计数不变的快照不再重建树）。
    // bounded-by-lifecycle: 固定两槽，键变化即整体替换。
    static PROJECT_TREE_CACHE: std::cell::RefCell<[Option<ProjectTreeEntry>; 2]> =
        const { std::cell::RefCell::new([None, None]) };
}

#[cfg(test)]
thread_local! {
    /// 测试用重建计数（仅本线程；配合 headless Runtime 观察缓存是否复用）。
    static PROJECT_TREE_BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn project_tree_builds() -> usize {
    PROJECT_TREE_BUILDS.with(|count| count.get())
}

/// 折叠集指纹（集合很小；排序后混入，避免依赖 HashSet 迭代顺序）。
fn collapsed_hash(collapsed: &std::collections::HashSet<i64>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut ids: Vec<i64> = collapsed.iter().copied().collect();
    ids.sort_unstable();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    ids.hash(&mut hasher);
    hasher.finish()
}

/// 项目树输入指纹：项目集（顺序/id/标题/颜色/父级）+ 每项目未完成计数 + 折叠集 +
/// 归档槽。任务字段变化导致的新快照（`snapshot_gen` 变）若指纹一致直接复用旧树；
/// 项目增删改、改名/换色/挪父级、计数变化或折叠变化才重建。
fn project_tree_fingerprint(
    snap: &crate::service::Snapshot,
    archived: bool,
    collapsed: u64,
) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    archived.hash(&mut hasher);
    collapsed.hash(&mut hasher);
    let mut due_ids: Vec<i64> = snap
        .review_due
        .iter()
        .map(|status| status.project.id)
        .collect();
    due_ids.sort_unstable();
    due_ids.hash(&mut hasher);
    let source = if archived {
        &snap.archived_projects
    } else {
        &snap.projects
    };
    source.len().hash(&mut hasher);
    for project in source {
        project.id.hash(&mut hasher);
        project.title.hash(&mut hasher);
        project.hex_color.hash(&mut hasher);
        project.parent_uuid.hash(&mut hasher);
        snap.project_undone
            .get(&project.id)
            .copied()
            .unwrap_or(0)
            .hash(&mut hasher);
    }
    hasher.finish()
}

/// 带缓存的 `project_tree`：按输入指纹复用树与拖拽 id 表，侧栏逐帧重绘不再重建
/// 两级 HashMap、也不再复制项目标题/颜色；仅任务字段变化的快照直接命中旧树。
fn project_tree_cached(
    s: &State,
    snap: &crate::service::Snapshot,
    archived: bool,
) -> (std::rc::Rc<Vec<SidebarProject>>, std::rc::Rc<Vec<i64>>) {
    let slot = archived as usize;
    let fingerprint =
        project_tree_fingerprint(snap, archived, collapsed_hash(&s.collapsed_projects));
    PROJECT_TREE_CACHE.with(|cache| {
        if let Some(entry) = &cache.borrow()[slot]
            && entry.fingerprint == fingerprint
        {
            return (entry.rows.clone(), entry.drag_ids.clone());
        }
        #[cfg(test)]
        PROJECT_TREE_BUILDS.with(|count| count.set(count.get() + 1));
        let rows = std::rc::Rc::new(project_tree(snap, &s.collapsed_projects, archived));
        let drag_ids: std::rc::Rc<Vec<i64>> =
            std::rc::Rc::new(rows.iter().map(|row| row.id).collect());
        cache.borrow_mut()[slot] = Some(ProjectTreeEntry {
            fingerprint,
            rows: rows.clone(),
            drag_ids: drag_ids.clone(),
        });
        (rows, drag_ids)
    })
}

/// 项目树拍平（按 parent_uuid 建层级；折叠节点的后代不输出）。
fn project_tree(
    snap: &crate::service::Snapshot,
    collapsed: &std::collections::HashSet<i64>,
    archived: bool,
) -> Vec<SidebarProject> {
    let source = if archived {
        &snap.archived_projects
    } else {
        &snap.projects
    };
    let ids_by_uuid: std::collections::HashMap<&str, i64> = source
        .iter()
        .map(|project| (project.uuid.as_str(), project.id))
        .collect();
    let mut children: std::collections::HashMap<Option<i64>, Vec<usize>> =
        std::collections::HashMap::new();
    for (index, project) in source.iter().enumerate() {
        let parent = project
            .parent_uuid
            .as_deref()
            .and_then(|uuid| ids_by_uuid.get(uuid).copied());
        children.entry(parent).or_default().push(index);
    }
    let review_due: std::collections::HashSet<i64> = snap
        .review_due
        .iter()
        .map(|status| status.project.id)
        .collect();
    #[allow(clippy::too_many_arguments)]
    fn walk(
        source: &[orbit_core::models::business::TodoProject],
        children: &std::collections::HashMap<Option<i64>, Vec<usize>>,
        collapsed: &std::collections::HashSet<i64>,
        counts: &std::collections::HashMap<i64, i64>,
        review_due: &std::collections::HashSet<i64>,
        archived: bool,
        parent: Option<i64>,
        depth: usize,
        out: &mut Vec<SidebarProject>,
    ) {
        let Some(indices) = children.get(&parent) else {
            return;
        };
        for &index in indices {
            let project = &source[index];
            let has_children = children.contains_key(&Some(project.id));
            out.push(SidebarProject {
                id: project.id,
                title: project.title.clone(),
                hex: project.hex_color.clone(),
                count: counts.get(&project.id).copied().unwrap_or(0),
                depth,
                has_children,
                archived,
                collapsed: collapsed.contains(&project.id),
                review_due: review_due.contains(&project.id),
            });
            if has_children && !collapsed.contains(&project.id) {
                walk(
                    source,
                    children,
                    collapsed,
                    counts,
                    review_due,
                    archived,
                    Some(project.id),
                    depth + 1,
                    out,
                );
            }
        }
    }
    let mut out = Vec::new();
    walk(
        source,
        &children,
        collapsed,
        &snap.project_undone,
        &review_due,
        archived,
        None,
        0,
        &mut out,
    );
    out
}

fn project_row(
    p: &Palette,
    project: &SidebarProject,
    active: bool,
    index: usize,
    drag_ids: std::rc::Rc<Vec<i64>>,
) -> El {
    let id = project.id;
    let color = parse_hex(&project.hex, p.accent);
    let collapsed = project.collapsed;
    let title = project.title.as_str();
    let row_count = drag_ids.len();
    let mut line = row()
        .key(format!("project-{id}"))
        .role("button")
        .label(title)
        .help(title.to_string())
        .focusable(true)
        .h(PROJECT_ROW_HEIGHT)
        .mx(NAV_INSET)
        .pl(SPACE_MD + project.depth as f32 * 14.0)
        .pr(SPACE_MD)
        .gap(SPACE_SM)
        .center_y()
        .radius(RADIUS_MENU)
        .fill(if active { p.accent } else { NONE })
        .hover_fill(if active { p.accent } else { p.hover })
        .press_fill(p.press)
        .on_press(move |s: &mut State| s.set_project(Some(id)))
        .on_secondary_press(move |s: &mut State, press, tx| s.open_project_menu(id, press, tx))
        .on_drag(
            move |s: &mut State, drag: &mut rune::Drag, _: &mut rune::Tx| {
                let step = PROJECT_ROW_HEIGHT + 2.0;
                if drag.phase == rune::Phase::Up {
                    if drag.cancelled() {
                        s.drag_project = None;
                        s.drag_project_steps = 0;
                        return;
                    }
                    let steps = (drag.dy / step).round() as i32;
                    let target = (index as i32 + steps).clamp(0, row_count.saturating_sub(1) as i32)
                        as usize;
                    if drag_ids.get(target).copied() == Some(id) {
                        s.drag_project = None;
                        s.drag_project_steps = 0;
                    } else if let Some(over_id) = drag_ids.get(target).copied()
                        && over_id == logic::SIDEBAR_UNGROUPED_ID
                    {
                        s.commit_sidebar_reorder(&drag_ids, id, over_id);
                    } else if let Some(over_id) = drag_ids.get(target).copied() {
                        s.commit_project_drag(id, over_id, drag.dx);
                    }
                } else {
                    s.drag_project_by(id, drag.dy);
                }
            },
        );
    if project.has_children {
        let caret = if collapsed {
            &icons::CHEVRON_RIGHT
        } else {
            &icons::CHEVRON_DOWN
        };
        line = line.child(
            el().key(format!("project-caret-{id}"))
                .role("button")
                .focusable(true)
                .label(if collapsed {
                    "展开项目"
                } else {
                    "折叠项目"
                })
                .help(if collapsed {
                    "展开项目"
                } else {
                    "折叠项目"
                })
                .size(18.0, 22.0)
                .center()
                .radius(RADIUS_INNER)
                .hover(if active {
                    Color {
                        a: 0.16,
                        ..p.on_accent
                    }
                } else {
                    p.hover
                })
                .press(p.press)
                .on_press(move |s: &mut State| s.toggle_project_collapse(id))
                .child(icon(caret, 12.0).color(if active { p.on_accent } else { p.faint })),
        );
    } else {
        line = line.child(el().size(18.0, 1.0));
    }
    line.child(
        el().size(26.0, 26.0)
            .radius(8.0)
            .center()
            .fill(if active {
                Color {
                    a: 0.16,
                    ..p.on_accent
                }
            } else {
                p.card_soft()
            })
            .child(icon(&icons::FOLDER, 15.0).color(if active {
                p.on_accent
            } else if project.archived {
                p.faint
            } else {
                color
            })),
    )
    .child(
        text(title)
            .font(theme::style(if active {
                theme::TEXT_UI_MEDIUM
            } else {
                theme::TEXT_UI
            }))
            .color(if active {
                p.on_accent
            } else if project.archived {
                p.faint
            } else {
                p.ink
            })
            .grow(1.0)
            .truncate(),
    )
    .child(if project.review_due {
        let title_for_review = project.title.clone();
        el().key(format!("project-review-{id}"))
            .role("button")
            .label(format!("{} 待回顾", project.title))
            .help("该回顾了 · 点击开始项目回顾")
            .focusable(true)
            .h(18.0)
            .px(SPACE_SM)
            .center()
            .radius(RADIUS_PILL)
            .fill(if active {
                Color {
                    a: 0.18,
                    ..p.on_accent
                }
            } else {
                Color { a: 0.14, ..p.warn }
            })
            .hover(if active {
                Color {
                    a: 0.28,
                    ..p.on_accent
                }
            } else {
                Color { a: 0.22, ..p.warn }
            })
            .press(p.press)
            .on_press(move |s: &mut State| s.open_project_review(id, title_for_review.clone()))
            .child(
                text("待回顾")
                    .font(theme::style(theme::TEXT_MICRO))
                    .color(if active { p.on_accent } else { p.warn }),
            )
    } else {
        el()
    })
    .child(if project.archived {
        el().key(format!("project-unarchive-{id}"))
            .role("button")
            .focusable(true)
            .label("取消归档")
            .help("取消归档")
            .h(20.0)
            .px(SPACE_SM)
            .center()
            .radius(RADIUS)
            .hover(if active {
                Color {
                    a: 0.16,
                    ..p.on_accent
                }
            } else {
                p.hover
            })
            .press(p.press)
            .on_press(move |s: &mut State| s.set_project_archived(id, false))
            .child(
                text("取消归档")
                    .font(theme::style(theme::TEXT_MICRO))
                    .color(p.muted),
            )
    } else {
        text(project.count.to_string())
            .font(theme::style(theme::TEXT_CAPTION))
            .color(if active {
                Color {
                    a: 0.78,
                    ..p.on_accent
                }
            } else {
                p.faint
            })
    })
}

fn project_row_plain(
    p: &Palette,
    title: &str,
    color: Color,
    count: i64,
    active: bool,
    drag_ids: std::rc::Rc<Vec<i64>>,
) -> El {
    let id = logic::SIDEBAR_UNGROUPED_ID;
    let row_count = drag_ids.len();
    let index = drag_ids
        .iter()
        .position(|candidate| *candidate == id)
        .unwrap_or(0);
    row()
        .key("project-ungrouped")
        .role("button")
        .label(title.to_string())
        .help(title.to_string())
        .focusable(true)
        .h(PROJECT_ROW_HEIGHT)
        .mx(NAV_INSET)
        .pl(SPACE_MD + 20.0)
        .pr(SPACE_MD)
        .gap(SPACE_SM)
        .center_y()
        .radius(RADIUS_MENU)
        .fill(if active { p.accent } else { NONE })
        .hover_fill(if active { p.accent } else { p.hover })
        .press_fill(p.press)
        .on_press(|s: &mut State| s.set_project(None))
        .on_drag(
            move |s: &mut State, drag: &mut rune::Drag, _: &mut rune::Tx| {
                let step = PROJECT_ROW_HEIGHT + 2.0;
                if drag.phase == rune::Phase::Up {
                    if drag.cancelled() {
                        s.drag_project = None;
                        s.drag_project_steps = 0;
                        return;
                    }
                    let steps = (drag.dy / step).round() as i32;
                    let target = (index as i32 + steps).clamp(0, row_count.saturating_sub(1) as i32)
                        as usize;
                    if drag_ids.get(target).copied() == Some(id) {
                        s.drag_project = None;
                        s.drag_project_steps = 0;
                    } else if let Some(over_id) = drag_ids.get(target).copied() {
                        s.commit_sidebar_reorder(&drag_ids, id, over_id);
                    }
                } else {
                    s.drag_project_by(id, drag.dy);
                }
            },
        )
        .child(
            el().size(26.0, 26.0)
                .radius(8.0)
                .center()
                .fill(if active {
                    Color {
                        a: 0.16,
                        ..p.on_accent
                    }
                } else {
                    p.card_soft()
                })
                .child(icon(&icons::INBOX, 15.0).color(if active { p.on_accent } else { color })),
        )
        .child(
            text(title.to_string())
                .font(theme::style(if active {
                    theme::TEXT_UI_MEDIUM
                } else {
                    theme::TEXT_UI
                }))
                .color(if active { p.on_accent } else { p.ink })
                .grow(1.0)
                .truncate(),
        )
        .child(
            text(count.to_string())
                .font(theme::style(theme::TEXT_CAPTION))
                .color(if active {
                    Color {
                        a: 0.78,
                        ..p.on_accent
                    }
                } else {
                    p.faint
                }),
        )
}

fn sidebar_rail(s: &State, p: &Palette) -> El {
    // 中段（快捷视图 / 未分组 / 回顾 / 全部项目 / 保存筛选器）整列可滚动：
    // 项目超过 rail 高度时仍可达（GPUI `rail-scroll` 同口径），底部动作固定。
    let mut middle = col()
        .key("rail-scroll-content")
        .w_full()
        .items_center()
        .gap(2.0);
    for q in QuickView::ALL {
        let active = s.page == Page::Todo && s.project_filter.is_none() && s.quick == q;
        middle = middle.child(col().key(format!("rail-{}", q.key())).my(2.0).child(
            widgets::icon_button(
                s,
                p,
                format!("rail-btn-{}", q.key()),
                quick_icon(q),
                q.label(),
                active,
                move |s: &mut State| s.set_quick(q),
            ),
        ));
    }
    middle = middle.child(el().key("rail-sep").w(24.0).h(1.0).my(4.0).fill(p.stroke));
    middle = middle
        .child(widgets::icon_button(
            s,
            p,
            "rail-ungrouped",
            &icons::INBOX,
            "未分组",
            s.page == Page::Todo && s.project_filter == Some(None),
            |s: &mut State| s.set_project(None),
        ))
        .child(widgets::icon_button(
            s,
            p,
            "rail-review",
            &icons::FOLDER_SYNC,
            "回顾",
            s.review_open,
            |s: &mut State| s.show_review(),
        ));
    if let Some(snapshot) = &s.snapshot {
        for project in &snapshot.projects {
            let id = project.id;
            let title = project.title.clone();
            let color = parse_hex(&project.hex_color, p.accent);
            let active = s.page == Page::Todo && s.project_filter == Some(Some(id));
            let key = format!("rail-project-{id}");
            middle = middle.child(
                el().key(key)
                    .role("button")
                    .label(title.clone())
                    .help(title)
                    .focusable(true)
                    .size(36.0, 36.0)
                    .center()
                    .radius(RADIUS)
                    .fill(if active { p.accent_soft() } else { NONE })
                    .hover_fill(if active { p.accent_soft() } else { p.hover })
                    .press_fill(p.press)
                    .on_press(move |s: &mut State| s.set_project(Some(id)))
                    .child(icon(&icons::FOLDER, ICON_MD).color(if active {
                        p.accent
                    } else {
                        color
                    })),
            );
        }
        for filter in &snapshot.saved_filters {
            let id = filter.id;
            let title = filter.name.clone();
            let active = s
                .active_filter
                .as_ref()
                .is_some_and(|(fid, _, _)| *fid == id);
            middle = middle.child(
                el().key(format!("rail-filter-{id}"))
                    .role("button")
                    .label(title.clone())
                    .help(title)
                    .focusable(true)
                    .size(36.0, 36.0)
                    .center()
                    .radius(RADIUS)
                    .fill(if active { p.accent_soft() } else { NONE })
                    .hover_fill(if active { p.accent_soft() } else { p.hover })
                    .press_fill(p.press)
                    .on_press(move |s: &mut State| s.apply_saved_filter(id))
                    .child(icon(&icons::FILTER, ICON_MD).color(if active {
                        p.accent
                    } else {
                        p.muted
                    })),
            );
        }
    }
    // GPUI 折叠轨：w 52、外内边距 4、项目/筛选 36×36 圆角 8、选中 accent_soft + accent。
    col()
        .key("sidebar-rail")
        .w(NAV_RAIL_WIDTH)
        .h_full()
        .padding(SPACE_XS)
        .child(
            col()
                .key("sidebar-rail-card")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .items_center()
                .pt(SPACE_SM)
                .pb(SPACE_SM)
                .gap(2.0)
                .child(widgets::icon_button(
                    s,
                    p,
                    "rail-expand",
                    &icons::PANEL_LEFT_OPEN,
                    "展开侧栏",
                    false,
                    |s: &mut State| {
                        s.toggle_sidebar_collapsed();
                        state::save_prefs(s);
                    },
                ))
                .child(
                    col()
                        .key("rail-scroll")
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .items_center()
                        .scroll(rune::ScrollSpec::default())
                        .child(middle)
                        .scroll_with_bar(p),
                )
                .child(widgets::icon_button(
                    s,
                    p,
                    "rail-trash",
                    &icons::TRASH_2,
                    "回收站",
                    s.page == Page::Trash,
                    |s: &mut State| s.open_trash(),
                ))
                .child(widgets::icon_button(
                    s,
                    p,
                    "rail-stats",
                    &icons::BAR_CHART_3,
                    "统计",
                    s.page == Page::Stats,
                    |s: &mut State| s.page = Page::Stats,
                ))
                .child(widgets::icon_button(
                    s,
                    p,
                    "rail-settings",
                    &icons::SETTINGS,
                    "设置",
                    s.page == Page::Settings,
                    |s: &mut State| s.page = Page::Settings,
                )),
        )
}

pub(crate) fn quick_icon(q: QuickView) -> &'static rune::Icon {
    // 与 GPUI `QuickView::icon()` 一一对应（All=list-todo / Undone=circle-dot /
    // Today=calendar-days / Planned=calendar-clock / Week=calendar-range）。
    match q {
        QuickView::MyDay => &icons::SUNRISE,
        QuickView::All => &icons::LIST_TODO,
        QuickView::Undone => &icons::CIRCLE_DOT,
        QuickView::Done => &icons::CIRCLE_CHECK,
        QuickView::Today => &icons::CALENDAR_DAYS,
        QuickView::Planned => &icons::CALENDAR_CLOCK,
        QuickView::Week => &icons::CALENDAR_RANGE,
        QuickView::Favorite => &icons::STAR,
    }
}

// ── 页面区 ───────────────────────────────────────────────────────────────────

fn page_area(s: &State, p: &Palette, dark: bool) -> El {
    // 页面入场：12px 上滑、180ms（GPUI `PAGE_ENTER_SHIFT` / `motion::SLOW`）。
    // 只有 Page 切换才重播入场；快捷视图/项目/筛选切换原地更新（GPUI 同口径）。
    let page_key = format!("page-{:?}", s.page);
    let mut page_el = el().key(page_key).w_full().h_full();
    if !s.reduced_motion.get() {
        page_el = page_el
            .transition(rune::Transition::offset(0.0, 12.0))
            .transition_motion(
                rune::Curve::tween(0.18, rune::Easing::cubic(0.33, 1.0, 0.68, 1.0)),
                rune::Anim::INSTANT,
            );
    }
    // 纸面（GPUI `paper`）：右/下留 `paper_gap`、圆角 `paper_radius`、1px stroke、
    // `layer` 底 + 轻投影；内容直接铺满纸面，底部不再挂状态栏。
    let paper = col()
        .key("page-paper")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .mr(theme::paper_gap())
        .mb(theme::paper_gap())
        .radius(theme::paper_radius())
        .border(1.0, p.stroke)
        .fill(p.layer)
        .shadow(
            0.0,
            4.0,
            Color {
                a: if p.dark { 0.18 } else { 0.06 },
                ..crate::theme::rgb(0x000000)
            },
        )
        .clip_rounded(theme::paper_radius())
        .child(page_el.child(match s.page {
            Page::Todo => todo_page(s, p, dark),
            Page::Stats => views::stats::render(s, p),
            Page::Trash => views::trash::render(s, p),
            Page::Settings => views::settings::render(s, p, dark),
            Page::About => views::settings::about_page(s, p),
        }));
    row()
        .key("page-area")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .child(paper)
}

fn todo_page(s: &State, p: &Palette, dark: bool) -> El {
    let mut content = row()
        .key("todo-content")
        .grow(1.0)
        .min_h(0.0)
        .pt(SPACE_LG)
        .pb(SPACE_LG)
        .gap(SPACE_TEN);
    // GPUI 表格直接铺满纸面（纸面内无额外水平留白）；其余视图保留 12 内距。
    if s.view_mode != ViewMode::Table {
        content = content.px(SPACE_LG);
    }
    content = content.child(match s.view_mode {
        ViewMode::List => views::list::render(s, p, dark),
        ViewMode::Board => views::board::render(s, p),
        ViewMode::Calendar => views::calendar::render(s, p),
        ViewMode::Table => views::table::render(s, p),
        ViewMode::Matrix => views::matrix::render(s, p),
    });
    // 方向感知视图揭示：切换主视图后 280ms 弹簧横向滑入（减弱动效/无方向为 0）。
    let reveal_dx = s.view_reveal_offset();
    if reveal_dx != 0.0 {
        content = content.transform_matrix([1.0, 0.0, 0.0, 1.0, reveal_dx, 0.0]);
    }
    let detail_overlay = s.detail_overlay_active();
    if s.detail_open && !detail_overlay {
        content = content.child(views::detail::render(s, p, dark));
    }
    let mut page = col()
        .key("todo-page")
        .w_full()
        .h_full()
        .child(page_action_bar(s, p));
    if let Some(bar) = views::list::batch_bar(s, p) {
        page = page.child(
            el().key("batch-bar-wrap")
                .w_full()
                .px(SPACE_LG)
                .pb(SPACE_SM)
                .child(bar),
        );
    }
    // 列表卡内部自带今日条（GPUI `list_card` 同口径）；其余视图仍在页级承载。
    if s.view_mode != ViewMode::List
        && let Some(strip) = today_strip(s, p, dark)
    {
        page = page.child(strip);
    }
    page = page.child(content);
    // 窄窗详情覆盖：不挤压列表触发横向滚动，浮在内容右侧（宽窗仍并排）。
    if detail_overlay {
        page = page.child(
            el().key("detail-overlay-host")
                .pin(None, Some(0.0), Some(0.0), Some(0.0))
                .child(views::detail::render(s, p, dark)),
        );
    }
    // 所有待办视图统一底部居中悬浮快速添加（多选批量条占用底部时让位隐藏）。
    if !s.multi_mode {
        page = page.child(views::list::quick_add_floating(s, p, dark));
    }
    page
}

/// 今日上下文条（GPUI `app/todo_page.rs::today_strip`）：Callout 浅蓝块，
/// 8 圆角 / mx 8 / my 6 / min_h 32 / px 12 / py 6 / gap 10；三项皆空隐藏。
pub(crate) fn today_strip(s: &State, p: &Palette, dark: bool) -> Option<El> {
    let snapshot = s.snapshot.as_ref()?;
    // 今日条聚合按快照代际取缓存（50k 行逐帧全扫会拖慢首帧与滚动）。
    let load = match &s.today_load_cache {
        Some((generation, cached)) if *generation == s.snapshot_gen => cached.clone(),
        _ => logic::today_load(&snapshot.tasks),
    };
    let budget = logic::parse_capacity_budget(&s.capacity_input.text);
    if load.done_today == 0 && load.load_minutes == 0 && budget.is_none() {
        return None;
    }
    let (level, _) = logic::capacity_status(load.load_minutes, budget);
    let hint_color = match level {
        logic::CapacityLevel::Over => p.danger,
        logic::CapacityLevel::Tight => p.warn,
        _ => p.muted,
    };
    let tip = match level {
        logic::CapacityLevel::Over => "已超出每日容量，考虑顺延部分任务或延长预算",
        logic::CapacityLevel::Tight => "接近每日容量上限",
        _ => "今日排程量按未完成任务的预计时长合计（未设时长不计）",
    };
    let kit = s.kit(dark);
    let done_color = if load.done_today > 0 { p.ok } else { p.muted };
    Some(
        row()
            .key("today-strip")
            .mx(SPACE_MD)
            .my(6.0)
            .min_h(32.0)
            .px(SPACE_LG)
            .py(6.0)
            .gap(10.0)
            .center_y()
            .radius(RADIUS)
            .fill(p.accent_soft())
            .child(icon(&icons::INFO, ICON_MD).color(p.accent))
            .child(
                row()
                    .key("today-done")
                    .gap(4.0)
                    .center_y()
                    .help("今天完成的任务数（本地日界）")
                    .child(icon(&icons::CIRCLE_CHECK, ICON_SM).color(p.ok))
                    .child(
                        text("今日已达成")
                            .font(theme::style(theme::TEXT_XS))
                            .color(p.muted),
                    )
                    .child(
                        text(load.done_today.to_string())
                            .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                            .color(done_color),
                    )
                    .child(text("项").font(theme::style(theme::TEXT_XS)).color(p.muted)),
            )
            .child(el().size(1.0, 12.0).fill(Color {
                a: 0.20,
                ..p.accent
            }))
            .child(
                row()
                    .key("today-capacity")
                    .gap(4.0)
                    .center_y()
                    .help(tip)
                    .child(icon(&icons::CLOCK, ICON_SM).color(hint_color))
                    .child(
                        text(logic::capacity_hint(load.load_minutes, budget))
                            .font(theme::style(theme::TEXT_XS))
                            .color(hint_color),
                    ),
            )
            .child(el().grow(1.0))
            .child(
                text("每日容量")
                    .font(theme::style(theme::TEXT_XS))
                    .color(p.muted),
            )
            .child(
                row()
                    .key("capacity-field")
                    .w(64.0)
                    .h(22.0)
                    .px(6.0)
                    .center_y()
                    .radius(RADIUS)
                    .border(1.0, p.stroke)
                    .fill(p.card())
                    .child(
                        TextInput::new(&s.capacity_input)
                            .placeholder(logic::DEFAULT_CAPACITY_MINUTES.to_string())
                            .width(Some(50.0))
                            .height(20.0)
                            .on_edit(|s: &mut State| &mut s.capacity_input)
                            .on_change(|s: &mut State, _| crate::state::save_prefs(s))
                            .on_submit(|s: &mut State, _| crate::state::save_prefs(s))
                            .build(kit)
                            .key("capacity-budget"),
                    ),
            )
            .child(
                text("min")
                    .font(theme::style(theme::TEXT_XS))
                    .color(p.muted),
            ),
    )
}

fn page_action_bar(s: &State, p: &Palette) -> El {
    let track_bg = if p.dark {
        p.background
    } else {
        p.on_card(Color { a: 0.06, ..p.ink })
    };
    let mut views = row()
        .key("view-segment")
        .h(CONTROL_HEIGHT)
        .padding(2.0)
        .gap(2.0)
        .radius(RADIUS)
        .fill(track_bg);
    // Arke 分段：32 高轨道 / 28 高纯图标选项（16 图标 + 左右 8）/ 6 圆角选中片 +
    // 轻阴影（GPUI `ui/segmented.rs` 同口径），250ms 弹簧滑移。
    let active_index = ViewMode::ALL
        .iter()
        .position(|mode| *mode == s.view_mode)
        .unwrap_or(0);
    let segment_spring = if s.reduced_motion.get() {
        rune::Spring::NONE
    } else {
        rune::Spring::new(0.25, 0.0)
    };
    let thumb_bg = if p.dark {
        theme::mix(p.layer, p.ink, 0.08)
    } else {
        p.card()
    };
    let mut pill = el()
        .key("view-segment-pill")
        .absolute(2.0 + active_index as f32 * 34.0, 2.0)
        .size(32.0, 28.0)
        .radius(6.0)
        .fill(thumb_bg)
        .motion(segment_spring);
    pill = pill.shadow(
        0.0,
        1.0,
        theme::rgba(0x000000, if p.dark { 0.30 } else { 0.08 }),
    );
    views = views.child(pill);
    for (key, ic, mode) in [
        ("view-list", &icons::LIST, ViewMode::List),
        ("view-board", &icons::COLUMNS_3, ViewMode::Board),
        ("view-calendar", &icons::CALENDAR, ViewMode::Calendar),
        ("view-table", &icons::TABLE, ViewMode::Table),
        ("view-matrix", &icons::LAYOUT_GRID, ViewMode::Matrix),
    ] {
        let on = s.view_mode == mode;
        // 图标一次性 hover 动效（Argus `segmented` 选项同口径）：指针进入播一次。
        let glyph = icon(ic, ICON_MD).color(if on { p.ink } else { p.muted });
        let glyph = match s.icon_pose(key) {
            Some(pose) => glyph.transform_matrix(pose.matrix()),
            None => glyph,
        };
        views = views.child(
            el().key(key)
                .role("button")
                .label(mode.label())
                .help(mode.label())
                .focusable(true)
                .size(32.0, 28.0)
                .radius(6.0)
                .center()
                .hover(if on { NONE } else { p.hover })
                .press(p.press)
                .on_hover_change(widgets::icon_hover_play(key.to_string()))
                .on_press(move |s: &mut State| s.set_view_mode(mode))
                .child(glyph),
        );
    }

    // GPUI `page_bar`：44 高、坐纸面上、pl list_inset / pr 12、无底部分隔线。
    let mut bar = row()
        .key("page-actions")
        .w_full()
        .h(PAGE_ACTION_HEIGHT)
        .pl(theme::list_inset())
        .pr(SPACE_LG)
        .center_y()
        .justify_between();
    // 待办页：「全部任务」标题组并入「新建」所在工具行左侧（卡头不再单占一行）。
    if s.page == Page::Todo {
        bar = bar.child(views::list::selection_heading(s, p));
    }
    bar.child(el().grow(1.0).min_w(16.0).h_full().window_drag())
        .child(
            row()
                .key("page-actions-trailing")
                .gap(2.0)
                .center_y()
                .child(primary_button(
                    p,
                    "new-task",
                    &icons::PLUS,
                    "新建",
                    |s: &mut State, tx: &mut rune::Tx| s.open_create(tx),
                ))
                .child(ghost_button(
                    p,
                    "templates",
                    &icons::LAYERS,
                    "模板",
                    |s: &mut State, tx: &mut rune::Tx| {
                        s.open_templates_menu(tx);
                    },
                ))
                .child(views)
                .child({
                    let active = s.table_sort != crate::state::TableSort::Manual
                        || s.status_filter != 0
                        || s.priority_filter.is_some()
                        || s.label_filter.is_some();
                    widgets::toolbar_icon_button(
                        p,
                        "sort-filter",
                        &icons::ARROW_UP_DOWN,
                        "排序与筛选",
                        active,
                        s.icon_pose("sort-filter"),
                        |s: &mut State, tx: &mut rune::Tx| s.open_sort_filter_menu(tx),
                    )
                })
                .child(widgets::toolbar_icon_button(
                    p,
                    "multi-toggle",
                    &icons::SQUARE,
                    "多选",
                    s.multi_mode,
                    s.icon_pose("multi-toggle"),
                    |s: &mut State, _| {
                        s.multi_mode = !s.multi_mode;
                        s.multi.clear();
                    },
                ))
                .child(widgets::toolbar_icon_button(
                    p,
                    "toggle-details",
                    &icons::PANEL_LEFT,
                    "任务详情",
                    s.detail_open,
                    s.icon_pose("toggle-details"),
                    |s: &mut State, _| {
                        // 侧栏弹出时再次点击同一开关 = 收起返回；关闭时连清 selected/detail 状态。
                        if s.detail_open {
                            s.close_detail();
                        } else {
                            s.detail_open = true;
                        }
                    },
                ))
                .child(widgets::v_divider(p))
                .child(widgets::toolbar_icon_button(
                    p,
                    "page-more",
                    &icons::ELLIPSIS,
                    "更多",
                    false,
                    s.icon_pose("page-more"),
                    |s: &mut State, tx: &mut rune::Tx| s.open_page_menu(tx),
                )),
        )
}

fn primary_button<S: 'static>(
    p: &Palette,
    key: impl Into<String>,
    ic: &'static rune::Icon,
    name: &'static str,
    on_press: impl Fn(&mut S, &mut rune::Tx) + 'static,
) -> El {
    row()
        .key(key.into())
        .role("button")
        .label(name)
        .help(name)
        .focusable(true)
        .h(CONTROL_HEIGHT)
        .px(SPACE_XL)
        .gap(SPACE_MD)
        .center_y()
        .radius(RADIUS)
        // Arke 主操作：实心强调色、8 圆角、14 MEDIUM。
        .fill(p.accent)
        .hover(theme::mix(p.accent, p.on_accent, 0.08))
        .press(theme::mix(p.accent, p.on_accent, 0.14))
        .on_press(on_press)
        .child(icon(ic, ICON_SM).color(p.on_accent))
        .child(
            text(name)
                .font(theme::style(theme::TEXT_UI_MEDIUM))
                .color(p.on_accent),
        )
}

fn ghost_button<S: 'static>(
    p: &Palette,
    key: impl Into<String>,
    ic: &'static rune::Icon,
    name: &'static str,
    on_press: impl Fn(&mut S, &mut rune::Tx) + 'static,
) -> El {
    row()
        .key(key.into())
        .role("button")
        .label(name)
        .help(name)
        .focusable(true)
        .h(CONTROL_HEIGHT)
        .px(SPACE_LG)
        .gap(SPACE_MD)
        .center_y()
        .radius(RADIUS)
        .hover(p.hover)
        .press(p.press)
        .on_press(on_press)
        .child(icon(ic, ICON_SM).color(p.ink))
        .child(
            text(name)
                .font(theme::style(theme::TEXT_UI_MEDIUM))
                .color(p.ink),
        )
}

fn error_banner(p: &Palette, error: &str) -> El {
    row()
        .key("error-banner")
        .w(360.0)
        .px(SPACE_MD)
        .py(SPACE_SM)
        .radius(RADIUS)
        .fill(Color {
            a: 0.12,
            ..p.danger
        })
        .child(
            text(error.to_string())
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.danger),
        )
}

// ── 启动 / 解锁 ──────────────────────────────────────────────────────────────

fn boot_page(p: &Palette, phase: f64, message: &'static str) -> El {
    col().key("boot-page").w_full().grow(1.0).center().child(
        widgets::card(p)
            .w(380.0)
            .padding(SPACE_XXXL)
            .gap(SPACE_MD)
            .items_center()
            .child(widgets::ring_spinner(p, phase, 24.0))
            .child(
                text(message)
                    .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                    .color(p.ink),
            ),
    )
}

fn boot_failed_page(p: &Palette, error: &str) -> El {
    col().key("boot-failed").w_full().grow(1.0).center().child(
        widgets::card(p)
            .w(380.0)
            .padding(SPACE_XXXL)
            .gap(SPACE_MD)
            .child(icon(&icons::TRIANGLE_ALERT, 24.0).color(p.danger))
            .child(
                text("打开本地数据库失败")
                    .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                    .color(p.ink),
            )
            .child(
                text(error.to_string())
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.muted)
                    .wrap(),
            ),
    )
}

/// 视图选项浮层：布局 5 档 + 界面密度 3 档 + 隐藏已完成 / 显示详情；
/// 键盘 Up/Down 循环、Home/End、Enter 应用、Esc 关闭（on_key 与鼠标同一状态路径）。
fn view_options_modal(s: &State, p: &Palette) -> El {
    let selected = s
        .view_options_selected
        .min(crate::state::VIEW_OPTIONS_FOCUS_COUNT - 1);
    let mut list = col().key("view-options-list").w_full().gap(2.0);
    let mut index = 0usize;
    list = list.child(view_options_section(p, "布局"));
    for mode in ViewMode::ALL {
        let slot = index;
        index += 1;
        list = list.child(view_option_row(
            p,
            format!("view-opt-{slot}"),
            mode.label(),
            s.view_mode == mode,
            selected == slot,
            move |s: &mut State| s.activate_view_option(slot),
        ));
    }
    list = list.child(view_options_section(p, "界面密度"));
    for density in theme::Density::ALL {
        let slot = index;
        index += 1;
        list = list.child(view_option_row(
            p,
            format!("view-opt-{slot}"),
            density.label(),
            s.density == density,
            selected == slot,
            move |s: &mut State| s.activate_view_option(slot),
        ));
    }
    list = list.child(view_options_section(p, "显示"));
    let hide_slot = index;
    index += 1;
    let hide_label = if s.hide_completed {
        "隐藏已完成 · 开"
    } else {
        "隐藏已完成 · 关"
    };
    list = list.child(view_option_row(
        p,
        format!("view-opt-{hide_slot}"),
        hide_label,
        s.hide_completed,
        selected == hide_slot,
        move |s: &mut State| s.activate_view_option(hide_slot),
    ));
    let detail_slot = index;
    let detail_label = if s.detail_open {
        "显示详情面板 · 开"
    } else {
        "显示详情面板 · 关"
    };
    list = list.child(view_option_row(
        p,
        format!("view-opt-{detail_slot}"),
        detail_label,
        s.detail_open,
        selected == detail_slot,
        move |s: &mut State| s.activate_view_option(detail_slot),
    ));
    views::dialogs::modal_root(
        p,
        "view-options",
        State::close_view_options,
        col()
            .w(360.0)
            .padding(SPACE_XXL)
            .gap(SPACE_MD)
            .child(
                text("视图选项")
                    .font(theme::style(theme::TEXT_20_SEMIBOLD))
                    .color(p.ink),
            )
            .child(
                text("↑↓ 选择 · Enter 应用 · Esc 关闭")
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.muted),
            )
            .child(list),
    )
}

fn view_options_section(p: &Palette, label: &str) -> El {
    row().w_full().px(SPACE_MD).pt(SPACE_MD).pb(SPACE_XS).child(
        text(label.to_string())
            .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
            .color(p.muted),
    )
}

fn view_option_row(
    p: &Palette,
    key: String,
    label: &str,
    active: bool,
    focused: bool,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let mut option = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .w_full()
        .h(36.0)
        .px(SPACE_MD)
        .gap(SPACE_SM)
        .center_y()
        .radius(RADIUS)
        .hover(p.hover)
        .press(p.press)
        .on_press(on_press)
        .child(
            text(label.to_string())
                .font(theme::style(if active {
                    theme::TEXT_UI_MEDIUM
                } else {
                    theme::TEXT_UI
                }))
                .color(if active || focused { p.accent } else { p.ink })
                .grow(1.0),
        );
    if active {
        option = option.child(icon(&icons::CHECK, ICON_SM).color(p.accent));
    }
    if focused {
        option = option.fill(p.accent_soft()).border(1.0, p.accent);
    }
    option
}

/// `?` 快捷键手册：按 `SHORTCUT_GROUPS` 分组只读列表，Esc / ? 关闭。
fn shortcut_help_modal(p: &Palette) -> El {
    let mut list = col().key("shortcut-help-list").w_full().gap(0.0);
    for (group_index, (title, rows)) in crate::state::SHORTCUT_GROUPS.iter().enumerate() {
        list = list.child(
            row()
                .key(format!("shortcut-help-group-{group_index}"))
                .w_full()
                .px(SPACE_XS)
                .pt(SPACE_MD)
                .pb(SPACE_XS)
                .child(
                    text(*title)
                        .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                        .color(p.muted),
                ),
        );
        for (keys, label) in *rows {
            list = list.child(
                row()
                    .w_full()
                    .min_h(28.0)
                    .gap(SPACE_MD)
                    .center_y()
                    .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
                    .child(widgets::kbd(p, keys))
                    .child(
                        text(*label)
                            .font(theme::style(theme::TEXT_SMALL))
                            .color(p.ink)
                            .grow(1.0)
                            .wrap(),
                    ),
            );
        }
    }
    views::dialogs::modal_root(
        p,
        "shortcut-help",
        |s: &mut State| s.shortcut_help_open = false,
        col()
            .w(520.0)
            .max_h(560.0)
            .padding(SPACE_XXL)
            .gap(SPACE_MD)
            .child(
                text("快捷键")
                    .font(theme::style(theme::TEXT_20_SEMIBOLD))
                    .color(p.ink),
            )
            .child(
                text("输入框聚焦时文本键优先给输入层；弹层打开时 Esc 先关弹层。")
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.muted),
            )
            .child(
                col()
                    .key("shortcut-help-scroll")
                    .w_full()
                    .max_h(420.0)
                    .scroll(rune::ScrollSpec::default())
                    .child(list)
                    .scroll_with_bar(p),
            ),
    )
}

fn unlock_page(s: &State, p: &Palette, dark: bool) -> El {
    col().key("unlock-page").w_full().grow(1.0).center().child(
        widgets::card(p)
            .w(380.0)
            .padding(SPACE_XXXL)
            .gap(SPACE_LG)
            .items_center()
            .child(
                el().size(40.0, 40.0)
                    .radius(RADIUS_CARD)
                    .fill(p.accent_soft())
                    .center()
                    .child(icon(&icons::LOCK, 20.0).color(p.accent)),
            )
            .child(
                text("解锁循迹")
                    .font(theme::style(theme::TEXT_20_SEMIBOLD))
                    .color(p.ink),
            )
            .child(
                text("输入主密码以打开本地加密数据库。")
                    .font(theme::style(theme::TEXT_SMALL))
                    .color(p.muted),
            )
            .child(
                TextInput::new(&s.password)
                    .placeholder("主密码")
                    .secure()
                    .width(None)
                    .height(CONTROL_HEIGHT)
                    .on_edit(|s: &mut State| &mut s.password)
                    .on_submit(|s: &mut State, _| s.unlock())
                    .build(s.kit(dark))
                    .key("password-input"),
            )
            .child(row().w_full().justify_end().child(primary_button(
                p,
                "unlock",
                &icons::LOCK,
                "解锁",
                |s: &mut State, _| s.unlock(),
            ))),
    )
}

fn parse_hex(raw: &str, fallback: Color) -> Color {
    let raw = raw.trim().trim_start_matches('#');
    if raw.len() != 6 {
        return fallback;
    }
    u32::from_str_radix(raw, 16)
        .map(theme::rgb)
        .unwrap_or(fallback)
}
