//! 标签管理弹层：列表 / 新建 / 改名 / 改色 / 删除。
//!
//! 口径（与 React 版 `label-manager.tsx` 一致）：
//! 1. **删除是软删**：core `delete_todo_label` 走通用 soft delete，任务上的
//!    关联行随级联清理；回收站只保留任务，标签不进回收站列表。
//! 2. **颜色是离散色板**：与桌面 `color_palette` 同一组预设，不做自由取色
//!    （自由取色只在「外观 → 自定义主题」出现）。
//! 3. **不做批量操作**：标签量级小，逐行编辑即可。

use gpui_kit::ScrollHandle;
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, ClickEvent, Context, Entity, EventEmitter, FocusHandle, FontWeight, Hsla,
    KeyDownEvent, Role, SharedString, Subscription, Window, div, px,
};
use orbit_core::api::business_api;
use orbit_core::models::business::{TodoLabel, TodoLabelCreateInput, TodoLabelUpdateInput};
use sqlx::SqlitePool;
use tokio::runtime::Handle;

use crate::theme::Palette;
use crate::ui::modal::{self, ModalClose, ModalMotion};
use crate::ui::tokens::*;
use crate::ui::widgets::{self, ButtonKind};

/// 弹层宽度（规格 480）。
const SHEET_WIDTH: f32 = 480.;
/// 标签行高。
const LABEL_ROW_HEIGHT: f32 = 40.;
/// 预设色板（与 `color_palette` 前 12 色同源，覆盖项目与标签的常用色）。
const SWATCHES: [(&str, u32); 12] = [
    ("蓝", 0x3B82F6),
    ("靛", 0x6366F1),
    ("紫", 0x8B5CF6),
    ("粉", 0xEC4899),
    ("红", 0xEF4444),
    ("橙", 0xF97316),
    ("琥珀", 0xF59E0B),
    ("黄", 0xEAB308),
    ("绿", 0x22C55E),
    ("青", 0x14B8A6),
    ("天蓝", 0x0EA5E9),
    ("灰", 0x64748B),
];

/// 弹层事件。
#[derive(Debug, Clone)]
pub enum LabelManagerEvent {
    /// 标签发生增删改（宿主应 reload 以刷新快速添加解析与详情标签栏）。
    Changed,
    /// A9：请求宿主持久化删除（弹层先本地摘行，宿主挂 5s 撤销窗）。
    DeleteRequested { label: TodoLabel, index: usize },
    /// 用户关闭弹层。
    Closed,
}

/// 标签管理弹层。
pub struct LabelManager {
    service: Handle,
    pool: Option<SqlitePool>,
    open: bool,
    labels: Vec<TodoLabel>,
    loading: bool,
    message: Option<SharedString>,
    /// 新建/编辑的标题输入。
    title_input: Entity<InputState>,
    /// 当前选中的色值（新建或编辑中的行）。
    selected_color: u32,
    /// 正在编辑的标签 id（`None` = 新建模式）。
    editing: Option<i64>,
    /// 行内二次确认删除的标签 id。
    confirm_delete: Option<i64>,
    /// 卡面焦点陷阱（Tab 循环不逃出弹层）。
    focus: FocusHandle,
    /// 标签列表滚动句柄（自绘滚动条 + 滑行）。
    scroll: ScrollHandle,
    /// R76：进出场姿态时钟（与根级对话框同源，退场窗结束后才释放数据）。
    motion: ModalMotion,
    /// 写入在途锁：提交期间忽略重复点击 / 回车，防止连建同名标签或重复更新。
    busy: bool,
    /// 新建 / 编辑输入的订阅（输入即清过期校验红条、回车提交）。
    _input_sub: Option<Subscription>,
    /// R84：IME 组合态 Esc 守卫订阅（标签名输入用）。
    _ime_sub: Option<Subscription>,
}

impl LabelManager {
    pub fn new(service: Handle, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("标签名称"));
        let input_sub = cx.subscribe_in(
            &title,
            window,
            |this, input, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    // 开始修正输入即收起上一次校验/提交错误，避免过期红条滞留。
                    if this.message.take().is_some() {
                        cx.notify();
                    }
                }
                InputEvent::PressEnter { .. } if !input.read(cx).is_composing() => {
                    this.submit(window, cx);
                }
                _ => {}
            },
        );
        let weak = cx.weak_entity();
        let ime_sub = cx.intercept_keystrokes(move |event, window, cx| {
            if event.keystroke.key != "escape" {
                return;
            }
            let consumed = weak
                .update(cx, |this, cx| {
                    this.open
                        && crate::ui::field::cancel_input_composition(&this.title_input, window, cx)
                })
                .unwrap_or(false);
            if consumed {
                cx.stop_propagation();
            }
        });
        Self {
            service,
            pool: None,
            open: false,
            labels: Vec::new(),
            loading: false,
            message: None,
            title_input: title,
            selected_color: SWATCHES[0].1,
            editing: None,
            confirm_delete: None,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            motion: ModalMotion::default(),
            busy: false,
            _input_sub: Some(input_sub),
            _ime_sub: Some(ime_sub),
        }
    }

    /// 打开弹层并载入标签。
    pub fn open(&mut self, pool: SqlitePool, window: &mut Window, cx: &mut Context<Self>) {
        self.pool = Some(pool);
        self.motion.open();
        self.open = true;
        self.editing = None;
        self.message = None;
        self.title_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.refresh(cx);
        // 打开即接管焦点：focus_trap 激活，Esc 由卡片收到后再卸载。
        window.focus(&self.focus, cx);
    }

    /// 关闭弹层：进入 100ms 退场窗，到期后在 [`ModalClose::finish_modal_close`] 收口。
    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.begin_modal_close(cx);
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// 载入标签列表。
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.loading = true;
        cx.notify();
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let loaded = handle
                .spawn(async move {
                    business_api::list_todo_labels(
                        &pool,
                        &orbit_core::models::business::ListFilter {
                            page: 1,
                            page_size: 200,
                            ..Default::default()
                        },
                    )
                    .await
                    .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.loading = false;
                match loaded {
                    Ok(labels) => this.labels = labels,
                    Err(error) => this.message = Some(error.into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 提交新建或编辑：在途防重入，失败保留草稿与编辑态以便原样重试。
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let title = self.title_input.read(cx).value().trim().to_string();
        if title.is_empty() {
            self.message = Some("请输入标签名称".into());
            cx.notify();
            return;
        }
        let color = format!("#{:06X}", self.selected_color);
        let editing = self.editing;
        self.busy = true;
        self.message = None;
        cx.notify();
        let handle = self.service.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = handle
                .spawn(async move {
                    match editing {
                        Some(id) => business_api::update_todo_label(
                            &pool,
                            id,
                            &TodoLabelUpdateInput {
                                title: Some(title),
                                hex_color: Some(color),
                            },
                        )
                        .await
                        .map(|_| ()),
                        None => business_api::create_todo_label(
                            &pool,
                            &TodoLabelCreateInput {
                                title,
                                hex_color: Some(color),
                            },
                        )
                        .await
                        .map(|_| ()),
                    }
                    .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update_in(cx, |this, window, cx| {
                this.busy = false;
                match result {
                    Ok(()) => {
                        this.message = None;
                        this.editing = None;
                        this.selected_color = SWATCHES[0].1;
                        this.title_input
                            .update(cx, |state, cx| state.set_value("", window, cx));
                        cx.emit(LabelManagerEvent::Changed);
                        this.refresh(cx);
                    }
                    Err(error) => this.message = Some(error.into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 取消编辑：回到新建模式并清空标题输入（避免陷入只能保存的死路）。
    fn cancel_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.editing = None;
        self.message = None;
        self.selected_color = SWATCHES[0].1;
        self.title_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }

    /// 单标签一键改色（Tauri `changeColor` 同口径：不进入编辑态，点色即保存）。
    fn change_color(&mut self, id: i64, hex: u32, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let color = format!("#{hex:06X}");
        if let Some(label) = self.labels.iter_mut().find(|label| label.id == id) {
            label.hex_color = color.clone();
        }
        let handle = self.service.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    business_api::update_todo_label(
                        &pool,
                        id,
                        &TodoLabelUpdateInput {
                            title: None,
                            hex_color: Some(color),
                        },
                    )
                    .await
                    .map(|_| ())
                    .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.message = None;
                        cx.emit(LabelManagerEvent::Changed);
                        this.refresh(cx);
                    }
                    Err(error) => this.message = Some(error.into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 删除标签：本地先摘行并交给宿主延迟提交（A9：5 秒撤销窗，Tauri 同口径）。
    fn delete(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(index) = self.labels.iter().position(|label| label.id == id) else {
            return;
        };
        let label = self.labels.remove(index);
        self.confirm_delete = None;
        cx.emit(LabelManagerEvent::DeleteRequested { label, index });
        cx.notify();
    }

    /// 撤销删除：按原索引放回弹层列表（宿主同时恢复快照）。
    pub fn restore_label(&mut self, label: TodoLabel, index: usize, cx: &mut Context<Self>) {
        let at = index.min(self.labels.len());
        self.labels.insert(at, label);
        cx.notify();
    }

    /// 进入编辑态：回填标题与颜色。
    fn begin_edit(&mut self, label: &TodoLabel, window: &mut Window, cx: &mut Context<Self>) {
        self.editing = Some(label.id);
        self.selected_color = parse_hex(&label.hex_color).unwrap_or(SWATCHES[0].1);
        self.title_input.update(cx, |state, cx| {
            state.set_value(label.title.clone(), window, cx)
        });
        cx.notify();
    }
}

impl ModalClose for LabelManager {
    fn modal_motion(&mut self) -> &mut ModalMotion {
        &mut self.motion
    }

    fn finish_modal_close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            // P-P2-25：退场窗结束后释放标签全集。
            self.labels.clear();
            self.editing = None;
            self.confirm_delete = None;
            self.pool = None;
            cx.emit(LabelManagerEvent::Closed);
            cx.notify();
        }
    }
}

impl EventEmitter<LabelManagerEvent> for LabelManager {}

impl Render for LabelManager {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
        }
        let p = Palette::current(cx);

        let mut list = div()
            .id("label-list")
            .flex()
            .flex_col()
            .max_h(px(260.))
            .track_scroll(&self.scroll)
            .overflow_y_scroll();
        if self.labels.is_empty() {
            list = list.child(
                div()
                    .py(px(SPACE_XL))
                    .flex()
                    .justify_center()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child(if self.loading {
                        crate::ui::spinner::spinner_text(&p, "正在载入标签…")
                    } else {
                        div().child("还没有标签")
                    }),
            );
        } else {
            for label in self.labels.clone() {
                list = list.child(self.render_row(&p, &label, cx));
            }
        }

        // 色板：进入键盘焦点链（Tab 可达 + Enter/Space 激活 + 焦点环）。
        let mut swatches = div().flex().flex_wrap().gap(px(SPACE_SM));
        for (name, hex) in SWATCHES {
            let color = Hsla::from(gpui_kit::rgb(hex));
            let selected = self.selected_color == hex;
            let swatch = div()
                .id(("swatch", hex as usize))
                .role(Role::Button)
                .aria_label(SharedString::from(format!("新建标签颜色：{name}")))
                .size(px(22.))
                .rounded(px(11.))
                .bg(color)
                .border_2()
                .border_color(if selected { p.ink } else { p.stroke })
                .hover(move |style| style.border_color(p.ink))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.selected_color = hex;
                    cx.notify();
                }));
            swatches = swatches.child(widgets::keyboard_focus(swatch, p.accent));
        }

        let mut body = div().flex().flex_col().gap(px(SPACE_LG)).w_full();
        body = body.child(crate::ui::scrollbar::scrolled(
            &self.scroll,
            crate::ui::smooth_scroll::glide_key("label-manager"),
            p.dark,
            cx.entity().entity_id(),
            "label-manager-scrollbar",
            list,
        ));
        let mut editor_row = div()
            .flex()
            .items_center()
            .gap(px(SPACE_MD))
            .child(
                div()
                    .id("label-title-input")
                    .debug_selector(|| "label-title-input".into())
                    .flex_1()
                    .h(px(32.))
                    .rounded(px(crate::theme::radius_control()))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.control)
                    .px(px(SPACE_SM))
                    .flex()
                    .items_center()
                    .child(
                        crate::ui::field::input(&self.title_input)
                            .appearance(false)
                            .bordered(false),
                    ),
            )
            .child(
                widgets::button_busy(
                    &p,
                    "label-submit",
                    if self.editing.is_some() {
                        "保存"
                    } else {
                        "添加"
                    },
                    if self.editing.is_some() {
                        "保存中…"
                    } else {
                        "添加中…"
                    },
                    self.busy,
                    ButtonKind::Primary,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.submit(window, cx))),
            );
        if self.editing.is_some() {
            editor_row = editor_row.child(
                widgets::button(&p, "label-cancel-edit", "取消编辑", ButtonKind::Ghost).on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| this.cancel_edit(window, cx)),
                ),
            );
        }
        body = body.child(editor_row);
        body = body.child(swatches);
        if self.editing.is_some() {
            body = body.child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child("正在编辑已有标签：改完点「保存」，或点「取消编辑」返回新建。"),
            );
        }
        if let Some(message) = &self.message {
            body = body.child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.danger)
                    .child(message.clone()),
            );
        }
        body = body.child(
            div().flex().justify_end().child(
                widgets::button(&p, "label-close", "关闭", ButtonKind::Secondary)
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.close(cx))),
            ),
        );

        div()
            .id("label-manager-overlay")
            .absolute()
            .inset_0()
            // 模态层 occlude 截断命中测试：滚动事件不得穿透到背后列表。
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(modal::scrim_bg(&p, &self.motion))
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.close(cx)))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                if event.keystroke.key == "escape" {
                    this.close(cx);
                    cx.stop_propagation();
                }
            }))
            .child(modal::animated_card(
                &self.motion,
                "label-manager-card",
                div()
                    .id("label-manager-card")
                    .focus_trap("label-manager-dialog", &self.focus)
                    .role(Role::Dialog)
                    .aria_label("标签管理")
                    .w(px(SHEET_WIDTH))
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_LG))
                    .rounded(px(crate::theme::radius_card()))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.flyout)
                    .p(px(SPACE_XXL))
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_LG))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.ink)
                                    .child("标签管理"),
                            )
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.muted)
                                    .child(
                                        "标签用于跨项目的横向归类；删除后任务上的该标签一并移除。",
                                    ),
                            ),
                    )
                    .child(body),
            ))
            .into_any_element()
    }
}

impl LabelManager {
    /// 单个标签行：色点 + 名称 + 编辑/删除（删除先做行内二次确认）。
    fn render_row(&self, p: &Palette, label: &TodoLabel, cx: &mut Context<Self>) -> AnyElement {
        let color = Hsla::from(gpui_kit::rgb(
            parse_hex(&label.hex_color).unwrap_or(0x64748B),
        ));
        let label_for_edit = label.clone();
        let id = label.id;
        let row = div()
            .flex()
            .items_center()
            .gap(px(SPACE_MD))
            .h(px(LABEL_ROW_HEIGHT))
            .px(px(SPACE_SM))
            .rounded(px(crate::theme::radius_control()))
            .hover(|style| style.bg(p.hover))
            .child(div().size(px(10.)).rounded(px(5.)).bg(color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(crate::theme::font(FONT_SM))
                    .text_color(p.ink)
                    .child(SharedString::from(label.title.clone())),
            );
        if self.confirm_delete == Some(id) {
            return row
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.danger)
                        .child("删除后任务上的该标签一并移除"),
                )
                .child(
                    widgets::button(
                        p,
                        ("label-del-cancel", id as usize),
                        "取消",
                        ButtonKind::Ghost,
                    )
                    .on_click(cx.listener(
                        |this, _: &ClickEvent, _window, cx| {
                            this.confirm_delete = None;
                            cx.notify();
                        },
                    )),
                )
                .child(
                    widgets::button(
                        p,
                        ("label-del-confirm", id as usize),
                        "确认删除",
                        ButtonKind::DangerGhost,
                    )
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _window, cx| {
                            this.confirm_delete = None;
                            this.delete(id, cx);
                        },
                    )),
                )
                .into_any_element();
        }
        let row = row
            .child(
                widgets::button(p, ("label-edit", id as usize), "编辑", ButtonKind::Ghost)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.begin_edit(&label_for_edit, window, cx)
                    })),
            )
            .child(
                widgets::button(p, ("label-del", id as usize), "删除", ButtonKind::Ghost).on_click(
                    cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.confirm_delete = Some(id);
                        cx.notify();
                    }),
                ),
            );
        // 单标签色板：点色即改色（Tauri label-manager 同行色板同口径），并进入键盘焦点链。
        let current_hex = parse_hex(&label.hex_color).unwrap_or(0);
        let mut swatch_row = div().flex().items_center().gap(px(SPACE_XS)).pl(px(18.));
        for (name, hex) in SWATCHES {
            let selected = current_hex == hex;
            let swatch = div()
                .id((
                    "label-swatch",
                    (id as usize).wrapping_mul(1009) ^ hex as usize,
                ))
                .role(Role::Button)
                .aria_label(SharedString::from(format!(
                    "将「{}」设为{}",
                    label.title, name
                )))
                .size(px(18.))
                .rounded(px(9.))
                .bg(Hsla::from(gpui_kit::rgb(hex)))
                .border_2()
                .border_color(if selected { p.ink } else { p.stroke })
                .hover(move |style| style.border_color(p.ink))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.change_color(id, hex, cx);
                }));
            swatch_row = swatch_row.child(widgets::keyboard_focus(swatch, p.accent));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .pb(px(4.))
            .child(row)
            .child(swatch_row)
            .into_any_element()
    }
}

/// `#RRGGBB` → u32；非法值返回 `None`。
fn parse_hex(text: &str) -> Option<u32> {
    let value = text.trim().trim_start_matches('#');
    if value.len() != 6 {
        return None;
    }
    u32::from_str_radix(value, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_hex_accepts_rrggbb() {
        assert_eq!(parse_hex("#3B82F6"), Some(0x3B82F6));
        assert_eq!(parse_hex("22C55E"), Some(0x22C55E));
        assert_eq!(parse_hex(" #ef4444 "), Some(0xEF4444));
    }

    #[test]
    fn parse_hex_rejects_bad_values() {
        assert_eq!(parse_hex("#FFF"), None);
        assert_eq!(parse_hex("gggggg"), None);
        assert_eq!(parse_hex(""), None);
    }
}
