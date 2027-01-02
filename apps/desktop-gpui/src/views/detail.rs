//! 任务详情抽屉（M3 阶段）。
//!
//! 对齐 React 蓝本 `apps/desktop-tauri/src/features/todo/desktop/task-detail-drawer.tsx`
//! 与规格 `docs/18a-2-ui-parity-inventory-content.md` §11 的 10 区块；本批落地：
//! 标题行（完成/标题内联编辑/收藏/我的一天/复制/删除内联二次确认/关闭）、属性网格
//! （优先级/状态/项目/截止/开始/时长可写，进度/完成时间/重复只读）、描述、子任务、
//! 标签、附件、提醒/关联/评论/活动与重复规则全部接通 core。
//!
//! 隐藏约束（GPUI Kit 0.11 口径）：
//! - `InputEvent` 只有 Change / PressEnter / Focus / Blur，**没有 Escape**
//!   （gpui-base `input/base/state.rs` 里 escape 被 Input 内部消费），因此标题/描述
//!   无法经事件实现「Esc 还原」：标题 Enter 保存、描述 Ctrl+Enter 保存，失焦一律保存。
//! - `deferred` 输入框的 Entity 挂在本结构字段上，焦点由 `window.focus` 主动设置。
//! - 抽屉是 app 根 flex-col 的最后一个 child，自己用 `absolute().inset_0()` 铺满根级 overlay。
//! - 打开后异步加载（tokio Handle + cx.spawn），写库成功后 `reload_detail` + 通知 app
//!   主壳 `request_reload` 刷新列表（db-change 链保持真值收敛）。

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::logic;
use crate::service;
use crate::theme::{self, Palette, PaletteId};
use crate::ui::menu::{self as orbit_menu, MenuAlign, MenuItem as OrbitMenuItem, MenuItems};
use crate::ui::motion;
use crate::ui::skeleton;
use crate::ui::tokens::{
    FONT_SM, FONT_TINY, FONT_XS, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XL, SPACE_XS, SPACE_XXL,
};
use crate::ui::widgets::{self, ButtonKind};
use crate::views::date_picker::{DatePicker, DatePickerEvent};
use crate::views::repeat_editor::{RepeatDraft, RepeatEditor, RepeatEditorEvent};
use gpui_kit::base::ElementExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::popover::Popover;
use gpui_kit::prelude::*;
use gpui_kit::*;
use orbit_core::api::activity_log_api::{self, ActivityLogRow};
use orbit_core::api::asset_api::{self, TaskAttachmentView};
use orbit_core::api::todo_api::TodoTaskDetail;
use orbit_core::api::{business_api, todo_api};
use orbit_core::models::business::*;
use sqlx::SqlitePool;

/// 优先级六档文案（React PRIORITY_LABELS 同序）。
const PRIORITY_LABELS: [&str; 6] = ["无", "低", "中", "高", "紧急", "立即处理"];

/// 抽屉宽度：规格 max-w-xl = 576px，React 侧视觉内边距一致，取 560 留出圆角观感。
const DRAWER_WIDTH: f32 = 560.0;
/// 关联选择器候选行高 / 行距 / 视口高（px；与 render 内的列表几何同源）。
const RELATION_ROW_HEIGHT: f32 = 32.;
const RELATION_ROW_GAP: f32 = 2.;
const RELATION_VIEWPORT_HEIGHT: f32 = 224.;

/// 空更新（`TodoTaskUpdateInput` 没有 Default，只填要改的字段）。
fn empty_update() -> TodoTaskUpdateInput {
    TodoTaskUpdateInput {
        title: None,
        description: None,
        project_id: None,
        priority: None,
        status: None,
        done: None,
        done_at: None,
        due_date: None,
        start_date: None,
        repeat_after: None,
        repeat_mode: None,
        repeat_weekdays: None,
        repeat_end_type: None,
        repeat_end_param: None,
        repeat_from_done: None,
        repeat_month_mode: None,
        repeat_nth_week: None,
        percent_done: None,
        position: None,
        is_favorite: None,
        my_day_date: None,
        duration_minutes: None,
    }
}

fn mask_color() -> Hsla {
    crate::theme::modal_scrim()
}

fn hsla(hex: u32) -> Hsla {
    Hsla::from(rgb(hex))
}

/// 解析项目/标签的 `hex_color`（形如 `#3B82F6`），失败回落主题 muted 色。
fn project_color(hex: &str, fallback: Hsla) -> Hsla {
    hex.trim()
        .trim_start_matches('#')
        .parse::<u32>()
        .ok()
        .map(hsla)
        .unwrap_or(fallback)
}

/// 提醒相对档（Tauri buildReminderDueOptions + reminderEndMs 同口径）：
/// 结束时刻置组首，其后截止当天 09:00 / 截止前 1h·30m·15m，同刻去重。
fn reminder_relative_options(
    task: &orbit_core::models::business::TodoTask,
) -> Vec<(String, Option<String>, i64)> {
    logic::reminder_presets(task.due_date, task.start_date, task.duration_minutes)
}

/// 「添加提醒」菜单条目（N7：点击时构建，渲染帧不再急切拼装）。
fn reminder_menu_items(
    entity: Entity<DetailDrawer>,
    task: &orbit_core::models::business::TodoTask,
    palette: &Palette,
) -> Vec<OrbitMenuItem> {
    let now_ms = chrono::Local::now().timestamp_millis();
    let relative = reminder_relative_options(task);
    let mut items: Vec<OrbitMenuItem> = relative
        .into_iter()
        .map(|(label, hint, at)| {
            let entity = entity.clone();
            let mut item = OrbitMenuItem::new(label)
                .icon("icons/bell.svg", palette.muted)
                .on_click(move |_window, cx| {
                    entity.update(cx, |this, cx| this.add_reminder(at, cx));
                });
            if let Some(hint) = hint {
                item = item.hint(hint);
            }
            item
        })
        .collect();
    if !items.is_empty() {
        items.push(OrbitMenuItem::separator());
    }
    let options = logic::quick_datetime_options(now_ms);
    items.extend(options.into_iter().map(|option| {
        let entity = entity.clone();
        let at = option.value;
        OrbitMenuItem::new(option.label)
            .icon("icons/bell.svg", palette.muted)
            .hint(option.hint)
            .on_click(move |_window, cx| {
                entity.update(cx, |this, cx| this.add_reminder(at, cx));
            })
    }));
    items.push(OrbitMenuItem::separator());
    let entity = entity.clone();
    items.push(
        OrbitMenuItem::new("自定义日期和时间…")
            .icon("icons/calendar.svg", palette.muted)
            .on_click(move |_window, cx| {
                entity.update(cx, |this, cx| this.open_reminder_new_picker(cx));
            }),
    );
    items
}

/// 持续提醒间隔文案（与 Tauri `formatConstantInterval` 同口径：分钟/小时）。
fn format_constant_interval(ms: i64) -> String {
    let minutes = (ms / 60_000).max(1);
    if minutes % 60 == 0 {
        format!("每 {} 小时", minutes / 60)
    } else {
        format!("每 {} 分钟", minutes)
    }
}

/// 持续提醒间隔档位（与 Tauri `reminder-constant-fields.tsx` 同序）。
const REMINDER_INTERVAL_CHOICES: [i64; 6] = [1, 5, 10, 15, 30, 60];

/// 评论相对时间（Tauri `CommentsSection.relative` 同口径）：<1min 刚刚 /
/// <1h N分钟前 / <24h N小时前 / <7d N天前 / 其余 `yyyy-MM-dd`。
fn relative_time(ms: i64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis() as i64)
        .unwrap_or(ms);
    crate::date_utils::format_relative_time(ms, now)
}

/// 预计时长展示（React `formatDuration` 同口径）。
fn format_duration(minutes: Option<i64>) -> Option<String> {
    let minutes = minutes?;
    if minutes <= 0 {
        return None;
    }
    if minutes < 60 {
        Some(format!("{minutes}m"))
    } else if minutes % 60 == 0 {
        Some(format!("{}h", minutes / 60))
    } else {
        Some(format!("{}h{}m", minutes / 60, minutes % 60))
    }
}

/// 重复规则摘要（属性行展示；编辑走同行下拉菜单）。
fn repeat_summary(task: &TodoTask) -> Option<String> {
    if task.repeat_mode == 0 {
        return None;
    }
    Some(logic::repeat_label(logic::RepeatLabelInput {
        mode: task.repeat_mode,
        after: task.repeat_after,
        weekdays: task.repeat_weekdays,
        end_type: task.repeat_end_type,
        end_param: task.repeat_end_param,
        from_done: task.repeat_from_done,
        month_mode: task.repeat_month_mode,
        nth_week: task.repeat_nth_week,
    }))
}

fn status_label(status: &str) -> &'static str {
    match status {
        "pending" => "待办",
        "doing" => "进行中",
        "done" => "已完成",
        _ => "待办",
    }
}

fn status_colors(p: &Palette) -> [Hsla; 3] {
    [p.muted, p.accent, p.success()]
}

fn status_index(status: &str) -> usize {
    match status {
        "doing" => 1,
        "done" => 2,
        _ => 0,
    }
}

fn duration_options() -> Vec<(String, Option<i64>)> {
    let mut items: Vec<(String, Option<i64>)> = [15i64, 30, 45, 60, 90, 120]
        .into_iter()
        .map(|minutes| {
            (
                format_duration(Some(minutes)).unwrap_or_else(|| format!("{minutes}m")),
                Some(minutes),
            )
        })
        .collect();
    items.push(("清除".to_string(), None));
    items
}

/// 详情首屏的一次性装载结果（详情 + 选项源 + 活动 + 关联标题）。
struct DetailBundle {
    detail: TodoTaskDetail,
    projects: Vec<TodoProject>,
    labels: Vec<TodoLabel>,
    activity: Vec<ActivityLogRow>,
    /// 关联任务 id → 标题（关联行要显示对方标题；单任务几条，逐个取）。
    relation_titles: Vec<(i64, String)>,
    /// 任务附件（本地缓存状态随 `is_local_cached` 一并展示）。
    attachments: Vec<TaskAttachmentView>,
    /// 图片附件缩略图（hash → 32px 位图；只对本机已缓存的图片解码）。
    attachment_thumbs: std::collections::HashMap<String, Arc<gpui_kit::RenderImage>>,
}

/// 关联类型中文标签（与 Tauri 任务详情 RELATION_TYPE 同表）。
fn relation_type_label(kind: &str) -> &'static str {
    match kind {
        "subtask" => "子任务",
        "blocks" => "阻塞",
        "blocked_by" => "被阻塞",
        "duplicates" => "重复于",
        "duplicated_by" => "重复项",
        // `related` 是 2026-10 前移动端旧写入值的兼容别名（Tauri 同表）。
        "relates_to" | "related" => "关联",
        _ => "关联",
    }
}

async fn fetch_all(
    pool: SqlitePool,
    task_id: i64,
    attachments_dir: String,
    existing_thumbs: std::collections::HashMap<String, Arc<gpui_kit::RenderImage>>,
) -> Result<DetailBundle, String> {
    let detail = todo_api::get_todo_task_detail(&pool, task_id)
        .await
        .map_err(|error| error.to_string())?;
    let filter = ListFilter {
        page: 1,
        page_size: 1000,
        ..Default::default()
    };
    let projects = business_api::list_todo_projects(&pool, &filter)
        .await
        .map_err(|error| error.to_string())?;
    let labels = business_api::list_todo_labels(&pool, &filter)
        .await
        .map_err(|error| error.to_string())?;
    let activity = activity_log_api::list_task_activity(&pool, task_id, Some(30))
        .await
        .map_err(|error| error.to_string())?;
    let mut relation_titles = Vec::new();
    for relation in &detail.relations {
        if let Ok(other) = business_api::get_todo_task(&pool, relation.other_task_id).await {
            relation_titles.push((other.id, other.title));
        }
    }
    let attachments = asset_api::get_task_attachments(&pool, task_id)
        .await
        .unwrap_or_default();
    // 图片附件缩略图：只解码本机已缓存、且 ≤ 12MiB 的图片（与 lightbox 同限）。
    // 单任务附件上限 20，缩略图总量天然有界；读失败静默退回文件图标。
    // P12：同一 hash 的旧缩略图直接复用，字段写入后的 reload 不再重复解码。
    let mut attachment_thumbs = std::collections::HashMap::new();
    for attachment in &attachments {
        if !attachment.mime_type.starts_with("image/")
            || attachment.is_local_cached == 0
            || attachment.size_bytes > 12 * 1024 * 1024
        {
            continue;
        }
        if let Some(existing) = existing_thumbs.get(&attachment.hash) {
            attachment_thumbs.insert(attachment.hash.clone(), existing.clone());
            continue;
        }
        let path = std::path::Path::new(&attachments_dir).join(&attachment.hash);
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let Ok(image) = image::load_from_memory(&bytes) else {
            continue;
        };
        let rgba = image.into_rgba8();
        let thumb = image::imageops::thumbnail(&rgba, 32, 32);
        attachment_thumbs.insert(
            attachment.hash.clone(),
            Arc::new(gpui_kit::RenderImage::new(vec![image::Frame::new(thumb)])),
        );
    }
    Ok(DetailBundle {
        detail,
        projects,
        labels,
        activity,
        relation_titles,
        attachments,
        attachment_thumbs,
    })
}

/// 右侧任务详情抽屉。
/// 详情内联二次确认的删除目标（子任务/评论/关联各一条路径）。
#[derive(Clone, Copy, PartialEq, Eq)]
enum DetailDeleteKind {
    SubTask(i64),
    Comment(i64),
    Relation(i64),
}

impl DetailDeleteKind {
    fn id(self) -> i64 {
        match self {
            Self::SubTask(id) | Self::Comment(id) | Self::Relation(id) => id,
        }
    }

    fn aria_label(self) -> &'static str {
        match self {
            Self::SubTask(_) => "删除子任务",
            Self::Comment(_) => "删除评论",
            Self::Relation(_) => "删除关联",
        }
    }
}

/// 详情根级日期选择器的本次写回目标（R60：开始/截止/提醒新增/提醒编辑/重复结束）。
#[derive(Clone, Copy, PartialEq, Eq)]
enum DetailPickerTarget {
    Start,
    Due,
    ReminderNew,
    ReminderEdit(i64),
    RepeatEnd,
}

pub struct DetailDrawer {
    handle: tokio::runtime::Handle,
    app: gpui::WeakEntity<crate::app::OrbitApp>,
    _palette: PaletteId,
    open: bool,
    /// 内联面板模式：`true` 时 `Render` 只画面板本体（无遮罩、宽度交给宿主
    /// 容器），供 app.rs 右侧 348px 详情面板嵌入；`false` 保留全屏遮罩抽屉。
    inline: bool,
    pool: Option<SqlitePool>,
    task_id: i64,
    /// 加载代次：快速切换任务时丢弃旧响应，防止先点的任务后返回覆盖新详情。
    load_seq: u64,
    /// 详情包用 Rc 持有：render 各分区只克隆指针（原每帧 6 次深拷贝）。
    detail: Option<std::rc::Rc<TodoTaskDetail>>,
    /// 选项源同样按 Rc 持有：菜单构建闭包与渲染期只克隆指针（N1）。
    projects: std::rc::Rc<Vec<TodoProject>>,
    labels: std::rc::Rc<Vec<TodoLabel>>,
    /// 新建标签输入（回车即创建并挂到当前任务）。
    new_label: Entity<InputState>,
    /// 新建标签写库在途锁（防重复回车建出同名标签，失败保留草稿）。
    new_label_busy: bool,
    /// 正在为哪个子任务添加子级（uuid, 标题）；None = 添加到顶层。
    subtask_parent: Option<(String, String)>,
    loading: bool,
    error: Option<String>,
    show_delete_confirm: bool,
    title_draft: String,
    desc_draft: String,
    desc_editing: bool,
    title_input: Option<Entity<InputState>>,
    title_sub: Option<Subscription>,
    desc_input: Option<Entity<TextareaState>>,
    desc_sub: Option<Subscription>,
    subtask_input: Entity<InputState>,
    /// 子任务提交在途锁（防连按回车重复建；失败保留草稿）。
    subtask_busy: bool,
    /// 正在行内编辑的提醒 id（None = 不在编辑态）。
    reminder_edit: Option<i64>,
    /// 提醒编辑草稿时刻（绝对毫秒；由根级日期时间选择器回写）。
    reminder_edit_ms: Option<i64>,
    /// 提醒编辑里的「持续提醒」开关与间隔（分钟）。
    reminder_constant: bool,
    reminder_interval_min: i64,
    /// 待删除提醒的行内二次确认（None = 无）。
    reminder_confirm: Option<i64>,
    /// 子任务/评论/关联删除的行内二次确认（None = 无）。
    delete_confirm: Option<DetailDeleteKind>,
    /// 清日期（Some(true)=截止 / Some(false)=开始）的行内二次确认。
    clear_date_confirm: Option<bool>,
    /// 评论多行输入（Tauri 评论支持换行；Ctrl+Enter 或按钮提交）。
    comment_input: Entity<TextareaState>,
    /// 评论撰写态：false = 折叠为「添加评论」入口（Tauri `composing` 同口径）。
    comment_composing: bool,
    /// 评论提交在途锁（防连按 Ctrl+Enter 重复提交；失败保留草稿与撰写区）。
    comment_sending: bool,
    /// 单任务活动流（默认最近 30 条；「显示更多」扩到 core 上限 100）。
    activity: Vec<ActivityLogRow>,
    /// 活动取数档位（30 / 100；切任务复位 30）。
    activity_limit: usize,
    /// 关联任务的标题（relation.other_task_id → title），只读缓存。
    relation_titles: Vec<(i64, String)>,
    /// 「添加关联」弹层里的搜索输入框（常驻实体，展开时清零并聚焦）。
    relation_input: Entity<InputState>,
    /// 关联搜索弹层是否展开。
    relation_open: bool,
    /// 关联候选列表滚动句柄（自绘滚动条 + 滑行）。
    relation_scroll: ScrollHandle,
    /// 关联搜索代际号：防抖回调只在代际仍是最新时才回填。
    relation_generation: u64,
    /// 关联搜索防抖任务；重新输入或关闭弹层即 drop（取消）。
    relation_debounce: Option<Task<()>>,
    /// 关联搜索是否在途（弹层里显示“搜索中…”）。
    relation_loading: bool,
    /// 关联搜索结果（task_id / 标题 / 是否完成）。
    relation_results: Vec<(i64, String, bool)>,
    /// 关联候选键盘高亮下标（已剔除已关联任务后的可见行序号）。
    relation_highlight: usize,
    /// 关联搜索失败提示（独立于写库 error，改词即清）。
    relation_error: Option<SharedString>,
    /// 任务附件（含本地缓存状态）。
    attachments: Vec<TaskAttachmentView>,
    /// 图片附件缩略图（hash → 32px 位图；随附件重拉一起刷新）。
    attachment_thumbs: std::collections::HashMap<String, Arc<gpui_kit::RenderImage>>,
    /// 正在做内联二次确认的附件关联 id（None = 无）。
    attachment_confirm: Option<i64>,
    /// 图片附件应用内预览（名称 / 位图 / 原始像素宽高）。
    preview_image: Option<(String, Arc<gpui_kit::RenderImage>, u32, u32)>,
    /// 附件上传/预览进行中（防重入，按钮置灰）。
    attachment_busy: bool,
    /// 重复规则完整编辑器（内联卡片；详情与新建共用同一实体实现）。
    repeat_editor: Entity<RepeatEditor>,
    /// 重复编辑器是否展开。
    repeat_open: bool,
    /// 日期时间选择器（开始/截止/提醒/重复结束共用；`picker_target` 标记应用目标）。
    date_picker: Entity<DatePicker>,
    picker_target: DetailPickerTarget,
    /// 详情主内容滚动句柄（Argus 自绘滚动条 + 滚轮滑行）。
    scroll: ScrollHandle,
    /// 描述展示区滚动句柄（限高 256px 可滚动，Tauri `max-h-64` 同口径）。
    desc_scroll: ScrollHandle,
    /// 描述悬浮预览开关/延迟（设置页「描述预览」同步；Tauri `desc_preview_*`）。
    desc_preview_enabled: bool,
    desc_preview_delay_ms: u64,
    /// 指针是否停在描述展示区（延迟期内移开即取消）。
    desc_preview_hovered: bool,
    /// 全量 Markdown 预览浮层当前是否在屏。
    desc_preview_visible: bool,
    /// 悬停代次：延迟回调只在代次未变时弹出（移开/切任务作废）。
    desc_preview_seq: u64,
    /// 预览浮层的滚动句柄。
    desc_preview_scroll: ScrollHandle,
    /// 描述展示区左上角窗口坐标（paint 期探针写入，供浮层定位）。
    desc_bounds: std::rc::Rc<std::cell::Cell<Option<(f32, f32)>>>,
    /// 面板宽度是否已达双列属性卡阈值（prepaint 探针测量，跨档时下一帧重渲）。
    panel_wide: bool,
    subscriptions: Vec<Subscription>,
}

impl DetailDrawer {
    pub fn new(
        handle: tokio::runtime::Handle,
        app: gpui::WeakEntity<crate::app::OrbitApp>,
        palette: PaletteId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let subtask_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("添加子任务，回车确认"));
        let comment_input = cx.new(|cx| TextareaState::new(window, cx).placeholder("输入评论..."));
        let relation_input = cx.new(|cx| InputState::new(window, cx).placeholder("搜索任务标题…"));
        let new_label = cx.new(|cx| InputState::new(window, cx).placeholder("新建标签，回车添加"));
        let date_picker = cx.new(|cx| DatePicker::new(window, cx));
        let repeat_editor = cx.new(|cx| RepeatEditor::new(window, cx));
        let mut this = Self {
            handle,
            app,
            _palette: palette,
            open: false,
            inline: false,
            pool: None,
            task_id: 0,
            load_seq: 0,
            detail: None,
            projects: std::rc::Rc::new(Vec::new()),
            labels: std::rc::Rc::new(Vec::new()),
            new_label,
            new_label_busy: false,
            subtask_parent: None,
            loading: false,
            error: None,
            show_delete_confirm: false,
            title_draft: String::new(),
            desc_draft: String::new(),
            desc_editing: false,
            title_input: None,
            title_sub: None,
            desc_input: None,
            desc_sub: None,
            subtask_input,
            subtask_busy: false,
            reminder_edit: None,
            reminder_edit_ms: None,
            reminder_constant: false,
            reminder_interval_min: logic::default_constant_interval_min(
                crate::settings::load().constant_interval_ms,
            ),
            reminder_confirm: None,
            delete_confirm: None,
            clear_date_confirm: None,
            comment_input,
            comment_composing: false,
            comment_sending: false,
            activity: Vec::new(),
            activity_limit: 30,
            relation_titles: Vec::new(),
            relation_input,
            relation_open: false,
            relation_scroll: ScrollHandle::new(),
            relation_generation: 0,
            relation_debounce: None,
            relation_loading: false,
            relation_results: Vec::new(),
            relation_highlight: 0,
            relation_error: None,
            attachments: Vec::new(),
            attachment_thumbs: std::collections::HashMap::new(),
            attachment_confirm: None,
            preview_image: None,
            attachment_busy: false,
            repeat_editor: repeat_editor.clone(),
            repeat_open: false,
            date_picker: date_picker.clone(),
            picker_target: DetailPickerTarget::Due,
            scroll: ScrollHandle::new(),
            desc_scroll: ScrollHandle::new(),
            desc_preview_enabled: true,
            desc_preview_delay_ms: 800,
            desc_preview_hovered: false,
            desc_preview_visible: false,
            desc_preview_seq: 0,
            desc_preview_scroll: ScrollHandle::new(),
            desc_bounds: std::rc::Rc::new(std::cell::Cell::new(None)),
            panel_wide: false,
            subscriptions: Vec::new(),
        };
        let subscription = cx.subscribe_in(
            &this.subtask_input,
            window,
            |this, input, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    if this.error.take().is_some() {
                        cx.notify();
                    }
                }
                InputEvent::PressEnter { .. } if !input.read(cx).is_composing() => {
                    this.submit_subtask(window, cx);
                }
                _ => {}
            },
        );
        this.subscriptions.push(subscription);
        let comment_sub = cx.subscribe_in(
            &this.comment_input,
            window,
            |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) && this.error.take().is_some() {
                    cx.notify();
                }
            },
        );
        this.subscriptions.push(comment_sub);
        let label_sub = cx.subscribe_in(
            &this.new_label,
            window,
            |this, input, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    if this.error.take().is_some() {
                        cx.notify();
                    }
                }
                InputEvent::PressEnter { .. } if !input.read(cx).is_composing() => {
                    this.create_label_and_attach(window, cx);
                }
                _ => {}
            },
        );
        this.subscriptions.push(label_sub);

        let relation_sub = cx.subscribe_in(
            &this.relation_input,
            window,
            |this, _, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.schedule_relation_search(cx);
                }
            },
        );
        this.subscriptions.push(relation_sub);
        let picker_sub = cx.subscribe_in(
            &date_picker,
            window,
            |this, _, event: &DatePickerEvent, _window, cx| {
                if let DatePickerEvent::Picked(value) = event {
                    match this.picker_target {
                        DetailPickerTarget::Start => this.set_start_date(*value, cx),
                        DetailPickerTarget::Due => this.set_due_date(*value, cx),
                        DetailPickerTarget::ReminderNew => {
                            if let Some(remind_at) = *value {
                                this.add_reminder(remind_at, cx);
                            }
                        }
                        DetailPickerTarget::ReminderEdit(_) => {
                            if let Some(remind_at) = *value {
                                this.set_reminder_edit_time(remind_at, cx);
                            }
                        }
                        DetailPickerTarget::RepeatEnd => {
                            let picked = *value;
                            let editor = this.repeat_editor.clone();
                            editor.update(cx, |editor, cx| editor.set_end_date(picked, cx));
                        }
                    }
                    cx.notify();
                }
            },
        );
        this.subscriptions.push(picker_sub);
        let repeat_sub = cx.subscribe_in(
            &repeat_editor,
            window,
            |this, _, event: &RepeatEditorEvent, _window, cx| match event {
                RepeatEditorEvent::Applied(draft) => {
                    this.repeat_open = false;
                    this.set_repeat_full(*draft, cx);
                    cx.notify();
                }
                RepeatEditorEvent::Cancelled => {
                    this.repeat_open = false;
                    cx.notify();
                }
                RepeatEditorEvent::RequestEndDate(current) => {
                    this.open_repeat_end_picker(*current, cx);
                }
            },
        );
        this.subscriptions.push(repeat_sub);
        // R84：详情内各输入（标题/描述/评论/子任务/标签/关联搜索）处于 IME 组合态时，
        // Esc 只取消候选（unmark），不得取消编辑、收起评论或关闭详情。
        let ime_weak = cx.weak_entity();
        let ime_escape = cx.intercept_keystrokes(move |event, window, cx| {
            if event.keystroke.key != "escape" {
                return;
            }
            let consumed = ime_weak
                .update(cx, |this, cx| {
                    if !this.open {
                        return false;
                    }
                    let mut hit = this.title_input.as_ref().is_some_and(|input| {
                        crate::ui::field::cancel_input_composition(input, window, cx)
                    }) || this.desc_input.as_ref().is_some_and(|textarea| {
                        crate::ui::field::cancel_textarea_composition(textarea, window, cx)
                    });
                    hit |= crate::ui::field::cancel_textarea_composition(
                        &this.comment_input,
                        window,
                        cx,
                    );
                    hit |=
                        crate::ui::field::cancel_input_composition(&this.subtask_input, window, cx);
                    hit |= crate::ui::field::cancel_input_composition(&this.new_label, window, cx);
                    hit |= crate::ui::field::cancel_input_composition(
                        &this.relation_input,
                        window,
                        cx,
                    );
                    hit
                })
                .unwrap_or(false);
            if consumed {
                cx.stop_propagation();
            }
        });
        this.subscriptions.push(ime_escape);
        // R90：关联选择器键盘闭环（↑↓ 移动高亮、Enter 添加、Esc 只收浮层）。
        // 输入框把 ↑↓/Enter 绑成光标动作，必须在按键分派前拦截；输入法组合态
        // 让给候选上屏（R84 同口径）。
        let relation_weak = cx.weak_entity();
        let relation_keys = cx.intercept_keystrokes(move |event, window, cx| {
            let key = event.keystroke.key.as_str();
            if !matches!(key, "up" | "down" | "enter" | "escape") {
                return;
            }
            if event.keystroke.modifiers.control || event.keystroke.modifiers.alt {
                return;
            }
            let consumed = relation_weak
                .update(cx, |this, cx| this.handle_relation_key(key, window, cx))
                .unwrap_or(false);
            if consumed {
                cx.stop_propagation();
            }
        });
        this.subscriptions.push(relation_keys);
        this
    }

    /// 打开抽屉并异步加载详情（契约入口；window 参数保留给后续焦点管理）。
    pub fn open(
        &mut self,
        pool: SqlitePool,
        task_id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // 切换任务：评论撰写区收起并清空草稿（Tauri 以 task id 重挂载同语义）。
        self.comment_composing = false;
        self.comment_sending = false;
        self.comment_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.load_task(pool, task_id, cx);
        cx.notify();
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// 切换内联面板模式：宿主把本组件当 `Entity` 嵌进右侧详情面板时置 `true`
    /// （只画面板本体，无全屏遮罩）；独立浮层用法保持 `false`。
    pub fn set_inline(&mut self, inline: bool, cx: &mut Context<Self>) {
        if self.inline != inline {
            self.inline = inline;
            cx.notify();
        }
    }

    /// 详情内嵌日期选择器实体：宿主把它挂到根级 overlay 渲染，避免被 348px
    /// 详情卡片 `overflow_hidden` 裁切（368px 弹层需全窗遮罩）。
    pub fn date_picker_overlay(&self) -> Entity<DatePicker> {
        self.date_picker.clone()
    }

    pub fn date_picker_open(&self, cx: &App) -> bool {
        self.date_picker.read(cx).is_open()
    }

    pub fn cancel_date_picker(&mut self, cx: &mut Context<Self>) {
        self.date_picker.update(cx, |picker, cx| picker.cancel(cx));
    }

    /// 同步「详情描述悬浮预览」偏好（设置页改动即时生效，Tauri 同口径）。
    pub fn set_desc_preview(&mut self, enabled: bool, delay_ms: u64, cx: &mut Context<Self>) {
        self.desc_preview_enabled = enabled;
        self.desc_preview_delay_ms = delay_ms;
        if !enabled {
            self.reset_desc_preview();
        }
        cx.notify();
    }

    fn reset_desc_preview(&mut self) {
        self.desc_preview_hovered = false;
        self.desc_preview_visible = false;
        self.desc_preview_seq = self.desc_preview_seq.wrapping_add(1);
    }

    /// 指针进入描述展示区：满设定延迟且内容确实溢出限高时弹出全量预览。
    fn schedule_desc_preview(&mut self, cx: &mut Context<Self>) {
        self.desc_preview_hovered = true;
        self.desc_preview_seq = self.desc_preview_seq.wrapping_add(1);
        let seq = self.desc_preview_seq;
        let overflow = f32::from(self.desc_scroll.max_offset().y) > 0.5;
        if !logic::desc_preview_allowed(self.desc_preview_enabled, self.desc_editing, overflow) {
            return;
        }
        let delay = std::time::Duration::from_millis(self.desc_preview_delay_ms);
        cx.spawn(async move |this, cx| {
            if !delay.is_zero() {
                cx.background_executor().timer(delay).await;
            }
            let _ = this.update(cx, |this, cx| {
                if this.desc_preview_seq == seq
                    && this.desc_preview_hovered
                    && logic::desc_preview_allowed(
                        this.desc_preview_enabled,
                        this.desc_editing,
                        true,
                    )
                    && !this.desc_preview_visible
                {
                    this.desc_preview_scroll.set_offset(point(px(0.), px(0.)));
                    this.desc_preview_visible = true;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// 指针离开描述展示区（或进入编辑态）：作废延迟并收起预览。
    fn cancel_desc_preview(&mut self, cx: &mut Context<Self>) {
        let was_visible = self.desc_preview_visible;
        self.reset_desc_preview();
        if was_visible {
            cx.notify();
        }
    }

    /// 根级渲染：详情描述全量 Markdown 预览浮层（宿主挂到 root overlay，
    /// 避免被 348px 详情卡的 overflow_hidden 裁切）。未在屏时返回 None。
    pub fn render_desc_preview(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.desc_preview_visible || self.desc_editing {
            return None;
        }
        let detail = self.detail.as_ref()?;
        let description = detail
            .task
            .description
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())?;
        let p = Palette::current(cx);
        let viewport = window.viewport_size();
        let (desc_x, desc_y) = self
            .desc_bounds
            .get()
            .unwrap_or((f32::from(viewport.width) - 368., 160.));
        let (left, top, width, max_height) = logic::desc_preview_layout(
            desc_x,
            desc_y,
            f32::from(viewport.width),
            f32::from(viewport.height),
        );
        let scroll = self.desc_preview_scroll.clone();
        let card = div()
            .id("detail-desc-preview")
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(width))
            .max_h(px(max_height))
            .flex()
            .flex_col()
            .rounded(px(crate::theme::radius_menu()))
            .border_1()
            .border_color(p.stroke)
            .bg(p.flyout)
            .shadow(crate::ui::motion::dialog_shadow(p.dark))
            .text_color(p.ink)
            .occlude()
            .track_scroll(&scroll)
            .overflow_y_scroll()
            .child(
                div()
                    .p(px(SPACE_MD))
                    .text_size(crate::theme::font(13.))
                    .child(crate::views::markdown::render_markdown(
                        description,
                        &p,
                        13.,
                    )),
            )
            .with_animation(
                "detail-desc-preview-enter",
                Animation::new(crate::ui::motion::duration(crate::ui::motion::BASE))
                    .with_easing(crate::ui::motion::ease_out()),
                move |card, delta| card.opacity(delta).left(px(left - (1. - delta) * 4.)),
            );
        Some(card.into_any_element())
    }

    fn load_task(&mut self, pool: SqlitePool, task_id: i64, cx: &mut Context<Self>) {
        self.pool = Some(pool.clone());
        if self.task_id != task_id {
            self.scroll.set_offset(point(px(0.), px(0.)));
            self.desc_scroll.set_offset(point(px(0.), px(0.)));
        }
        self.task_id = task_id;
        self.load_seq = self.load_seq.wrapping_add(1);
        let load_seq = self.load_seq;
        self.open = true;
        self.loading = true;
        self.error = None;
        self.activity_limit = 30;
        // 切换任务时保留上一份详情做视觉占位（R2：不闪 loading）；写路径有
        // `self.loading` 守卫，加载完成前不会把操作落到旧任务上。
        self.relation_open = false;
        self.relation_generation = self.relation_generation.wrapping_add(1);
        self.relation_debounce = None;
        self.relation_loading = false;
        self.relation_results.clear();
        self.relation_highlight = 0;
        self.show_delete_confirm = false;
        self.title_draft.clear();
        self.desc_draft.clear();
        self.desc_editing = false;
        self.comment_composing = false;
        self.comment_sending = false;
        self.subtask_busy = false;
        self.reset_desc_preview();
        self.title_input = None;
        self.title_sub = None;
        self.desc_input = None;
        self.desc_sub = None;
        self.reminder_edit = None;
        self.reminder_edit_ms = None;
        self.reminder_confirm = None;
        self.clear_date_confirm = None;
        self.reminder_constant = false;
        self.reminder_interval_min =
            logic::default_constant_interval_min(crate::settings::load().constant_interval_ms);
        self.repeat_open = false;
        self.new_label_busy = false;

        let handle = self.handle.clone();
        cx.spawn(async move |this, cx| {
            let loaded = handle
                .spawn(async move {
                    fetch_all(
                        pool,
                        task_id,
                        crate::service::attachments_dir(),
                        std::collections::HashMap::new(),
                    )
                    .await
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, move |this, cx| {
                // P1 审计：切换任务后旧响应直接丢弃（不覆盖新任务详情）。
                if this.load_seq != load_seq {
                    return;
                }
                this.loading = false;
                match loaded {
                    Ok(bundle) => {
                        this.title_draft = bundle.detail.task.title.clone();
                        this.desc_draft =
                            bundle.detail.task.description.clone().unwrap_or_default();
                        this.detail = Some(std::rc::Rc::new(bundle.detail));
                        this.projects = std::rc::Rc::new(bundle.projects);
                        this.labels = std::rc::Rc::new(bundle.labels);
                        this.activity = bundle.activity;
                        this.relation_titles = bundle.relation_titles;
                        this.attachments = bundle.attachments;
                        this.attachment_thumbs = bundle.attachment_thumbs;
                        this.error = None;
                    }
                    Err(error) => {
                        this.error = Some(error);
                        this.detail = None;
                        this.projects = std::rc::Rc::new(Vec::new());
                        this.labels = std::rc::Rc::new(Vec::new());
                        this.activity.clear();
                        this.relation_titles.clear();
                        this.attachments.clear();
                        this.attachment_thumbs.clear();
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 写库成功后重拉详情（保草稿：正在编辑的标题/描述不覆盖）。
    fn reload_detail(&mut self, cx: &mut Context<Self>) {
        let Some(task_id) = self.detail.as_ref().map(|detail| detail.task.id) else {
            return;
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let handle = self.handle.clone();
        let load_seq = self.load_seq;
        // P12：复用当前缩略图（按 hash），reload 只解码新增图片。
        let existing_thumbs = self.attachment_thumbs.clone();
        cx.spawn(async move |this, cx| {
            let loaded = handle
                .spawn(async move {
                    fetch_all(
                        pool,
                        task_id,
                        crate::service::attachments_dir(),
                        existing_thumbs,
                    )
                    .await
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, move |this, cx| {
                if this.load_seq != load_seq {
                    return;
                }
                match loaded {
                    Ok(bundle) => {
                        if this.title_input.is_none() {
                            this.title_draft = bundle.detail.task.title.clone();
                        }
                        if !this.desc_editing {
                            this.desc_draft =
                                bundle.detail.task.description.clone().unwrap_or_default();
                        }
                        this.detail = Some(std::rc::Rc::new(bundle.detail));
                        this.projects = std::rc::Rc::new(bundle.projects);
                        this.labels = std::rc::Rc::new(bundle.labels);
                        this.activity = bundle.activity;
                        this.relation_titles = bundle.relation_titles;
                        this.attachments = bundle.attachments;
                        this.attachment_thumbs = bundle.attachment_thumbs;
                        // 不在这里清 `error`：写失败路径先写 error 再 reload_detail 对账，
                        // 成功重载会把失败提示立即抹掉。清错由各成功路径显式负责。
                    }
                    Err(error) => this.error = Some(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 通知主壳刷新列表（db-change 语义的等价入口）。
    fn reload_app(&self, cx: &mut Context<Self>) {
        let _ = self.app.update(cx, |app, cx| app.request_reload(cx));
    }

    /// Esc 的最近层回退：先还原正在编辑的标题/描述，再收图片预览/附件确认/
    /// 删除确认，最后才关详情。输入框内部的 Esc 动作会 `propagate`，根级
    /// `on_key_down` 能收到；这里必须排在关闭详情之前，否则一次 Esc 直接丢抽屉。
    fn handle_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.title_input.is_some() {
            self.cancel_title_edit(cx);
            return;
        } else if self.desc_editing {
            self.cancel_desc_edit(cx);
            return;
        } else if self.comment_composing {
            // Esc 只收评论撰写区，不关详情（Tauri 评论输入框同口径）。
            self.collapse_comment(window, cx);
            return;
        } else if self.relation_open {
            // Esc 只收关联选择器，不关详情（R90 键盘闭环；焦点不在输入框时同样兜底）。
            self.set_relation_open(false, window, cx);
            return;
        } else if self.preview_image.is_some() {
            self.preview_image = None;
        } else if self.delete_confirm.is_some() {
            self.delete_confirm = None;
        } else if self.attachment_confirm.is_some() {
            self.attachment_confirm = None;
        } else if self.show_delete_confirm {
            self.show_delete_confirm = false;
        } else {
            self.close(cx);
            return;
        }
        cx.notify();
    }

    /// 关闭并释放本次任务的详情数据（宿主切页/切换任务时调用）。
    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.close_inner(cx, true);
    }

    /// 宿主切页内部关闭：只清数据，不回调 `OrbitApp` 的选中态。
    ///
    /// 调用点在 `OrbitApp::update` 内部（切换页面），若再 `app.update` 会撞
    /// 同一实体的双重借用；宿主那里已经同步清掉 selected_task/details_open。
    pub fn close_silent(&mut self, cx: &mut Context<Self>) {
        self.close_inner(cx, false);
    }

    fn close_inner(&mut self, cx: &mut Context<Self>, notify_app: bool) {
        self.open = false;
        self.pool = None;
        self.detail = None;
        self.loading = false;
        self.error = None;
        self.projects = std::rc::Rc::new(Vec::new());
        self.labels = std::rc::Rc::new(Vec::new());
        self.task_id = 0;
        self.new_label_busy = false;
        self.show_delete_confirm = false;
        self.title_draft.clear();
        self.desc_draft.clear();
        self.desc_editing = false;
        self.comment_composing = false;
        self.comment_sending = false;
        self.subtask_busy = false;
        self.reset_desc_preview();
        self.title_input = None;
        self.title_sub = None;
        self.desc_input = None;
        self.desc_sub = None;
        self.activity.clear();
        self.activity_limit = 30;
        self.attachments.clear();
        self.attachment_thumbs.clear();
        // 内联面板关闭即清掉宿主选中态（否则 348 容器留着空白）。
        if notify_app {
            let _ = self
                .app
                .update(cx, |app, cx| app.clear_detail_selection(cx));
        }
        cx.notify();
    }

    /// 统一写路径：tokio 执行 -> 失败写 error -> 重拉详情 + 通知主壳。
    fn spawn_write<F, Fut>(&self, cx: &mut Context<Self>, work: F)
    where
        F: FnOnce(SqlitePool) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = Result<(), String>> + Send + 'static,
    {
        self.spawn_write_then(cx, work, |this, cx| {
            // 写成功后重拉详情（子任务/标签/提醒/评论/完成态/重复规则）并通知主壳
            // 刷新快照，避免按钮看似无反应、直到重开详情才看到结果。
            this.reload_detail(cx);
            this.reload_app(cx);
            cx.notify();
        });
    }

    /// 同 `spawn_write`，成功时走 `on_ok`；纯字段写用它做详情局部 patch，
    /// 不再 `fetch_all` 重拉 6 类查询（P2）。
    fn spawn_write_then<F, Fut, P>(&self, cx: &mut Context<Self>, work: F, on_ok: P)
    where
        F: FnOnce(SqlitePool) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = Result<(), String>> + Send + 'static,
        P: FnOnce(&mut Self, &mut Context<Self>) + 'static,
    {
        if self.loading {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let handle = self.handle.clone();
        let mut on_ok = Some(on_ok);
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { work(pool).await })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, |this, cx| match result {
                Err(error) => {
                    this.error = Some(error);
                    this.reload_detail(cx);
                }
                Ok(()) => {
                    this.error = None;
                    if let Some(on_ok) = on_ok.take() {
                        on_ok(this, cx);
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn update_task(&mut self, input: TodoTaskUpdateInput, cx: &mut Context<Self>) {
        let task_id = self.task_id;
        // 单字段编辑进撤销栈（Ctrl+Z）：快照本次 patch 涉及的字段原值
        // （Tauri `task-detail-drawer.tsx` 的 UNDOABLE_FIELDS 同白名单）。
        let undo_before = self.undo_before(&input);
        // 重复规则/位置变更会派生行或影响排序，必须整包重拉；其余字段走局部 patch。
        let pure = input.repeat_after.is_none()
            && input.repeat_mode.is_none()
            && input.repeat_weekdays.is_none()
            && input.repeat_end_type.is_none()
            && input.repeat_end_param.is_none()
            && input.repeat_from_done.is_none()
            && input.repeat_month_mode.is_none()
            && input.repeat_nth_week.is_none()
            && input.position.is_none();
        if !pure {
            let patch = input.clone();
            self.spawn_write(cx, move |pool| async move {
                business_api::update_todo_task(&pool, task_id, &patch)
                    .await
                    .map(|_| ())
                    .map_err(|error| error.to_string())
            });
            return;
        }
        let patch = input.clone();
        let app = self.app.clone();
        self.spawn_write_then(
            cx,
            move |pool| async move {
                business_api::update_todo_task(&pool, task_id, &input)
                    .await
                    .map(|_| ())
                    .map_err(|error| error.to_string())
            },
            move |this, cx| {
                this.apply_detail_patch(&patch, cx);
                // 主壳收敛：快照乐观 patch + 5s 自写抑制，事件泵不再拉 50k 快照。
                let before = undo_before;
                let _ = app.update(cx, |app, cx| {
                    app.apply_detail_write(task_id, &patch, cx);
                    if let Some(before) = before {
                        app.push_field_edit_undo(task_id, before);
                    }
                });
            },
        );
    }

    /// 快照本次字段写涉及的原值（白名单与 Tauri 同：标题/描述/优先级/
    /// 截止/开始/项目/我的一天/收藏）。返回 None 表示本次无字段可撤销。
    fn undo_before(&self, input: &TodoTaskUpdateInput) -> Option<TodoTaskUpdateInput> {
        let task = &self.detail.as_ref()?.task;
        let mut before = service::empty_task_update();
        let mut touched = false;
        if input.title.is_some() {
            before.title = Some(task.title.clone());
            touched = true;
        }
        if input.description.is_some() {
            before.description = Some(task.description.clone());
            touched = true;
        }
        if input.priority.is_some() {
            before.priority = Some(task.priority);
            touched = true;
        }
        if input.due_date.is_some() {
            before.due_date = Some(task.due_date);
            touched = true;
        }
        if input.start_date.is_some() {
            before.start_date = Some(task.start_date);
            touched = true;
        }
        if input.project_id.is_some() {
            before.project_id = Some(task.project_id);
            touched = true;
        }
        if input.my_day_date.is_some() {
            before.my_day_date = Some(task.my_day_date);
            touched = true;
        }
        if input.is_favorite.is_some() {
            before.is_favorite = Some(task.is_favorite);
            touched = true;
        }
        touched.then_some(before)
    }

    /// 详情局部 patch：只把本次写入的字段应用到已载详情，不重拉项目/标签/
    /// 活动/关联/附件（它们不随字段写变化）。
    fn apply_detail_patch(&mut self, input: &TodoTaskUpdateInput, cx: &mut Context<Self>) {
        let Some(current) = &self.detail else {
            return;
        };
        let mut detail = (**current).clone();
        let task = &mut detail.task;
        if let Some(title) = &input.title {
            task.title = title.clone();
        }
        if let Some(description) = &input.description {
            task.description = description.clone();
        }
        if let Some(project_id) = input.project_id {
            task.project_id = project_id;
        }
        if let Some(priority) = input.priority {
            task.priority = priority;
        }
        if let Some(status) = &input.status {
            task.status = status.clone();
        }
        if let Some(done) = input.done {
            task.done = done;
        }
        if let Some(done_at) = input.done_at {
            task.done_at = done_at;
        }
        if let Some(due) = input.due_date {
            task.due_date = due;
        }
        if let Some(start) = input.start_date {
            task.start_date = start;
        }
        if let Some(minutes) = input.duration_minutes {
            task.duration_minutes = minutes;
        }
        if let Some(percent) = input.percent_done {
            task.percent_done = percent;
        }
        if let Some(favorite) = input.is_favorite {
            task.is_favorite = favorite;
        }
        if let Some(my_day) = input.my_day_date {
            task.my_day_date = my_day;
        }
        self.detail = Some(std::rc::Rc::new(detail));
        cx.notify();
    }

    fn set_priority(&mut self, priority: i32, cx: &mut Context<Self>) {
        let mut input = empty_update();
        input.priority = Some(priority);
        self.update_task(input, cx);
    }

    fn set_status(&mut self, status: &str, cx: &mut Context<Self>) {
        if status == "done" {
            // 完成状态走完成引擎：done/done_at/续排下一期；只写 status 会脏行。
            let task_id = self.task_id;
            self.spawn_write(cx, move |pool| async move {
                todo_api::complete_todo_task(&pool, task_id)
                    .await
                    .map(|_| ())
                    .map_err(|error| error.to_string())
            });
            return;
        }
        let mut input = empty_update();
        input.status = Some(status.to_string());
        // 从「已完成」切回其它状态：清完成标记（Tauri 同口径）。
        input.done = Some(0);
        input.done_at = Some(None);
        self.update_task(input, cx);
    }

    fn set_project(&mut self, project_id: Option<i64>, cx: &mut Context<Self>) {
        let mut input = empty_update();
        input.project_id = Some(project_id);
        self.update_task(input, cx);
    }

    /// 打开日期时间选择器（due = true 写截止，false 写开始纯日期）。
    fn open_date_picker(&mut self, due: bool, cx: &mut Context<Self>) {
        self.picker_target = if due {
            DetailPickerTarget::Due
        } else {
            DetailPickerTarget::Start
        };
        let current = if due {
            self.detail.as_ref().and_then(|detail| detail.task.due_date)
        } else {
            self.detail
                .as_ref()
                .and_then(|detail| detail.task.start_date)
        };
        let title = if due { "截止日期" } else { "开始日期" };
        self.date_picker.update(cx, |picker, cx| {
            if due {
                picker.open(current, title, cx);
            } else {
                picker.open_date_only(current, title, cx);
            }
        });
        cx.notify();
    }

    /// 提醒新增「自定义…」：根级日历+时分选择器，确定后直接建提醒。
    fn open_reminder_new_picker(&mut self, cx: &mut Context<Self>) {
        self.picker_target = DetailPickerTarget::ReminderNew;
        let initial = Some(chrono::Local::now().timestamp_millis() + 3_600_000);
        self.date_picker
            .update(cx, |picker, cx| picker.open(initial, "提醒时间", cx));
        cx.notify();
    }

    /// 提醒行内编辑的时间触发钮：根级日历+时分选择器回写草稿时刻。
    fn open_reminder_edit_picker(&mut self, id: i64, cx: &mut Context<Self>) {
        self.picker_target = DetailPickerTarget::ReminderEdit(id);
        let current = self.reminder_edit_ms;
        self.date_picker
            .update(cx, |picker, cx| picker.open(current, "提醒时间", cx));
        cx.notify();
    }

    /// 重复规则结束日期：根级纯日期选择器（落库 23:59:59 由编辑器归一）。
    fn open_repeat_end_picker(&mut self, current: Option<i64>, cx: &mut Context<Self>) {
        self.picker_target = DetailPickerTarget::RepeatEnd;
        self.date_picker.update(cx, |picker, cx| {
            picker.open_date_only(current, "结束日期", cx)
        });
        cx.notify();
    }

    fn set_due_date(&mut self, due_date: Option<i64>, cx: &mut Context<Self>) {
        let mut input = empty_update();
        input.due_date = Some(due_date);
        self.update_task(input, cx);
    }

    fn set_start_date(&mut self, start_date: Option<i64>, cx: &mut Context<Self>) {
        let mut input = empty_update();
        // Tauri 开始日期为纯日期语义（T00:00:00）：日期选择器可能带默认 18:00，
        // 写回前归一到本地零点，避免时间轴/重复规则把「日期」读成「时刻」。
        input.start_date = Some(start_date.map(crate::date_utils::start_of_day));
        self.update_task(input, cx);
    }

    /// 设置页「持续提醒默认间隔」变更时同步到已打开详情（仅影响后续新增提醒）。
    pub fn apply_constant_interval_default(&mut self, minutes: i64, cx: &mut Context<Self>) {
        if self.reminder_edit.is_none() {
            self.reminder_interval_min = minutes.clamp(1, 1440);
            cx.notify();
        }
    }

    fn set_duration(&mut self, minutes: Option<i64>, cx: &mut Context<Self>) {
        let mut input = empty_update();
        input.duration_minutes = Some(minutes);
        self.update_task(input, cx);
    }

    /// 重复规则：`mode` 0=不重复 / 1=天 / 2=周 / 3=月 / 4=年；
    /// `weekdays` 是 bit0=周一 … bit6=周日的掩码（仅每周档使用）。
    fn set_repeat(&mut self, mode: i32, after: i64, weekdays: i32, cx: &mut Context<Self>) {
        // 快捷预设 = 基础语义：扩展字段清零（与 Tauri RepeatEditor.pick 同口径）。
        self.set_repeat_full(
            RepeatDraft {
                mode,
                after: after.max(1),
                weekdays,
                ..Default::default()
            },
            cx,
        );
    }

    /// 完整重复规则写入（模式/间隔/星期/结束方式/按完成日/月高级语义）。
    fn set_repeat_full(&mut self, draft: RepeatDraft, cx: &mut Context<Self>) {
        let mut input = empty_update();
        input.repeat_mode = Some(draft.mode);
        input.repeat_after = Some(if draft.mode == 0 {
            0
        } else {
            draft.after.max(1)
        });
        input.repeat_weekdays = Some(draft.weekdays);
        input.repeat_end_type = Some(draft.end_type);
        input.repeat_end_param = Some(draft.end_param);
        input.repeat_from_done = Some(draft.from_done);
        input.repeat_month_mode = Some(draft.month_mode);
        input.repeat_nth_week = Some(draft.nth_week);
        self.update_task(input, cx);
    }

    fn toggle_my_day(&mut self, cx: &mut Context<Self>) {
        let Some(task) = self.detail.as_ref().map(|detail| detail.task.clone()) else {
            return;
        };
        let today = logic::today_zero();
        let next = if task.my_day_date == Some(today) {
            None
        } else {
            Some(today)
        };
        let mut input = empty_update();
        input.my_day_date = Some(next);
        self.update_task(input, cx);
    }

    fn toggle_favorite(&mut self, cx: &mut Context<Self>) {
        let Some(task) = self.detail.as_ref().map(|detail| detail.task.clone()) else {
            return;
        };
        let mut input = empty_update();
        input.is_favorite = Some(if task.is_favorite != 0 { 0 } else { 1 });
        self.update_task(input, cx);
    }

    fn toggle_done(&mut self, cx: &mut Context<Self>) {
        let Some(task) = self.detail.as_ref().map(|detail| detail.task.clone()) else {
            return;
        };
        if task.done != 0 {
            let mut input = empty_update();
            input.status = Some("pending".to_string());
            input.done = Some(0);
            input.done_at = Some(None);
            self.update_task(input, cx);
        } else {
            let task_id = task.id;
            self.spawn_write(cx, move |pool| async move {
                todo_api::complete_todo_task(&pool, task_id)
                    .await
                    .map(|_| ())
                    .map_err(|error| error.to_string())
            });
        }
    }

    /// 任一详情输入框持有键盘焦点时返回 true（宿主的根级 Ctrl+Z 据此让位，
    /// 交给 InputState 的字段级 undo）。
    pub fn has_text_focus(&self, window: &Window, cx: &App) -> bool {
        let Some(focused) = window.focused(cx) else {
            return false;
        };
        let inputs: [&Entity<InputState>; 3] =
            [&self.subtask_input, &self.relation_input, &self.new_label];
        if inputs
            .iter()
            .any(|input| input.read(cx).focus_handle(cx) == focused)
        {
            return true;
        }
        if self.comment_input.read(cx).focus_handle(cx) == focused {
            return true;
        }
        if self
            .title_input
            .as_ref()
            .is_some_and(|input| input.read(cx).focus_handle(cx) == focused)
        {
            return true;
        }
        if self
            .desc_input
            .as_ref()
            .is_some_and(|input| input.read(cx).focus_handle(cx) == focused)
        {
            return true;
        }
        self.date_picker.read(cx).has_text_focus(window, cx)
            || self.repeat_editor.read(cx).has_text_focus(window, cx)
    }

    fn begin_title_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.title_draft.clone();
        let state = cx.new(|cx| {
            let mut input = InputState::new(window, cx).placeholder("任务标题");
            input.set_value(title, window, cx);
            input
        });
        let subscription = cx.subscribe_in(
            &state,
            window,
            |this, input, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) && input.read(cx).is_composing() {
                    return;
                }
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    this.commit_title(cx);
                }
            },
        );
        let focus = state.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        self.title_input = Some(state);
        self.title_sub = Some(subscription);
        cx.notify();
    }

    fn commit_title(&mut self, cx: &mut Context<Self>) {
        let Some(task) = self.detail.as_ref().map(|detail| detail.task.clone()) else {
            return;
        };
        let value = self
            .title_input
            .as_ref()
            .map(|state| state.read(cx).value().trim().to_string())
            .unwrap_or_else(|| self.title_draft.trim().to_string());
        self.title_input = None;
        self.title_sub = None;
        if value.is_empty() || value == task.title {
            self.title_draft = task.title;
            cx.notify();
            return;
        }
        let mut input = empty_update();
        input.title = Some(value.clone());
        self.title_draft = value;
        self.update_task(input, cx);
    }

    /// Esc 取消标题编辑：丢弃草稿并还原任务标题（不写库）。
    fn cancel_title_edit(&mut self, cx: &mut Context<Self>) {
        self.title_input = None;
        self.title_sub = None;
        if let Some(task) = self.detail.as_ref().map(|detail| detail.task.title.clone()) {
            self.title_draft = task;
        }
        cx.notify();
    }

    fn begin_desc_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reset_desc_preview();
        let text = self.desc_draft.clone();
        let state = cx.new(|cx| {
            let mut input = TextareaState::new(window, cx).placeholder("添加描述…");
            input.set_value(text, window, cx);
            input
        });
        let subscription = cx.subscribe_in(
            &state,
            window,
            |this, input, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { secondary, .. } => {
                    if *secondary && !input.read(cx).is_composing() {
                        this.commit_description(window, cx);
                    }
                }
                InputEvent::Blur => this.commit_description(window, cx),
                InputEvent::Change => {
                    // 实时 5000 字符上限（Tauri textarea maxLength）：超限即钳回。
                    let value = input.read(cx).value().to_string();
                    if value.chars().count() > logic::DESCRIPTION_MAX_CHARS {
                        let clamped = logic::clamp_description(&value);
                        input.update(cx, |state, cx| state.set_value(clamped, window, cx));
                    }
                    cx.notify();
                }
                _ => {}
            },
        );
        let focus = state.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        self.desc_editing = true;
        self.desc_input = Some(state);
        self.desc_sub = Some(subscription);
        cx.notify();
    }

    fn commit_description(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(task) = self.detail.as_ref().map(|detail| detail.task.clone()) else {
            return;
        };
        let current = task.description.clone().unwrap_or_default();
        let value = self
            .desc_input
            .as_ref()
            .map(|state| state.read(cx).value().to_string())
            .unwrap_or_else(|| self.desc_draft.clone());
        let value = value.trim().to_string();
        let value = logic::clamp_description(&value);
        self.desc_editing = false;
        self.desc_input = None;
        self.desc_sub = None;
        if value == current.trim() {
            self.desc_draft = current;
            cx.notify();
            return;
        }
        self.desc_draft = value.clone();
        let mut input = empty_update();
        input.description = Some(if value.is_empty() { None } else { Some(value) });
        self.update_task(input, cx);
    }

    /// Esc 取消描述编辑：丢弃草稿并还原任务描述（不写库）。
    fn cancel_desc_edit(&mut self, cx: &mut Context<Self>) {
        self.desc_editing = false;
        self.desc_input = None;
        self.desc_sub = None;
        if let Some(task) = self
            .detail
            .as_ref()
            .map(|detail| detail.task.description.clone().unwrap_or_default())
        {
            self.desc_draft = task;
        }
        cx.notify();
    }

    /// 活动「显示更多」：30 档扩到 core clamp 上限 100（整列表替换，非追加分页）。
    fn load_activity_more(&mut self, cx: &mut Context<Self>) {
        if self.activity_limit >= 100 {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let task_id = self.task_id;
        let handle = self.handle.clone();
        self.activity_limit = 100;
        cx.spawn(async move |this, cx| {
            let rows = handle
                .spawn(async move {
                    activity_log_api::list_task_activity(&pool, task_id, Some(100))
                        .await
                        .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match rows {
                    Ok(rows) => this.activity = rows,
                    Err(error) => {
                        this.activity_limit = 30;
                        this.error = Some(format!("加载更多活动失败：{error}"));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn submit_subtask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.subtask_busy || self.loading {
            return;
        }
        let value = self.subtask_input.read(cx).value().trim().to_string();
        if value.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let task_id = self.task_id;
        let handle = self.handle.clone();
        let parent_uuid = self.subtask_parent.as_ref().map(|(uuid, _)| uuid.clone());
        let submit_parent = parent_uuid.clone();
        let submitted = value.clone();
        self.subtask_busy = true;
        self.error = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = handle
                .spawn(async move {
                    business_api::create_todo_subtask(
                        &pool,
                        &TodoSubtaskCreateInput {
                            task_id,
                            title: submitted,
                            position: None,
                            parent_uuid: submit_parent,
                        },
                    )
                    .await
                    .map(|_| ())
                    .map_err(|error| error.to_string())
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update_in(cx, |this, window, cx| {
                this.subtask_busy = false;
                match result {
                    Ok(()) => {
                        this.error = None;
                        // 在途期间改过内容/父级则保留新草稿与新父级，不覆盖用户后续输入。
                        if this.subtask_input.read(cx).value().trim() == value {
                            this.subtask_input
                                .update(cx, |state, cx| state.set_value("", window, cx));
                        }
                        if this.subtask_parent.as_ref().map(|(uuid, _)| uuid.clone()) == parent_uuid
                        {
                            this.subtask_parent = None;
                        }
                        this.reload_detail(cx);
                        this.reload_app(cx);
                    }
                    Err(error) => {
                        this.error = Some(format!("添加子任务失败：{error}"));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn set_subtask_done(&mut self, subtask_id: i64, done: bool, cx: &mut Context<Self>) {
        self.spawn_write(cx, move |pool| async move {
            todo_api::toggle_todo_subtask_done(&pool, subtask_id, done)
                .await
                .map_err(|error| error.to_string())
        });
    }

    /// 删除子任务（软删；子任务树由 core 一并处理）。
    /// 删除动作：未确认时画删除图标，确认态换成「说明 + 取消 / 删除」行内控件。
    #[allow(clippy::too_many_arguments)]
    fn delete_action(
        &self,
        p: &Palette,
        kind: DetailDeleteKind,
        prefix: &'static str,
        icon: &'static str,
        reveal_group: Option<SharedString>,
        note: Option<SharedString>,
        delete: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = *p;
        let id = kind.id();
        if self.delete_confirm == Some(kind) {
            let cancel: SharedString = format!("{prefix}-del-cancel-{id}").into();
            let confirm: SharedString = format!("{prefix}-del-ok-{id}").into();
            let cancel_click = cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.delete_confirm = None;
                cx.notify();
            });
            let confirm_click = cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.delete_confirm = None;
                delete(this, cx);
            });
            div()
                .flex()
                .items_center()
                .gap(px(SPACE_XS))
                // Tauri ConfirmPopover 的 description：删除对象与连带范围。
                .when_some(note, |row, note| {
                    row.child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(crate::theme::font(11.))
                            .text_color(p.muted)
                            .child(note),
                    )
                })
                .child(
                    widgets::button_small(&p, cancel, "取消", widgets::ButtonKind::Ghost)
                        .on_click(cancel_click),
                )
                .child(
                    widgets::button_small(&p, confirm, "删除", widgets::ButtonKind::Danger)
                        .on_click(confirm_click),
                )
                .into_any_element()
        } else {
            let button = widgets::icon_button(&p, (prefix, id as usize), icon, 20., false)
                .aria_label(kind.aria_label())
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.delete_confirm = Some(kind);
                    cx.notify();
                }));
            match reveal_group {
                // Tauri 同口径：行内删除只在行 hover/focus 时显现。
                Some(group) => div()
                    .opacity(0.)
                    .group_hover(group, |style| style.opacity(1.))
                    .child(button)
                    .into_any_element(),
                None => button.into_any_element(),
            }
        }
    }

    fn delete_subtask(&mut self, subtask_id: i64, cx: &mut Context<Self>) {
        self.spawn_write(cx, move |pool| async move {
            business_api::delete_todo_subtask(&pool, subtask_id)
                .await
                .map_err(|error| error.to_string())
        });
    }

    /// 子任务上提为独立任务。
    fn promote_subtask(&mut self, subtask_id: i64, cx: &mut Context<Self>) {
        self.spawn_write(cx, move |pool| async move {
            todo_api::promote_todo_subtask(&pool, subtask_id)
                .await
                .map(|_| ())
                .map_err(|error| error.to_string())
        });
    }

    /// 嵌套子任务提到顶层（同任务内换 parent；`parent_uuid: Some(None)` 三态）。
    fn lift_subtask(&mut self, subtask_id: i64, cx: &mut Context<Self>) {
        self.spawn_write(cx, move |pool| async move {
            business_api::update_todo_subtask(
                &pool,
                subtask_id,
                &TodoSubtaskUpdateInput {
                    title: None,
                    done: None,
                    done_at: None,
                    position: None,
                    parent_uuid: Some(None),
                },
            )
            .await
            .map(|_| ())
            .map_err(|error| error.to_string())
        });
    }

    fn attach_label(&mut self, label_id: i64, cx: &mut Context<Self>) {
        let task_id = self.task_id;
        self.spawn_write(cx, move |pool| async move {
            business_api::create_todo_task_label(
                &pool,
                &TodoTaskLabelCreateInput { task_id, label_id },
            )
            .await
            .map(|_| ())
            .map_err(|error| error.to_string())
        });
    }

    /// 新建标签并立即挂到当前任务（Tauri 标签弹层内的「新建标签」同语义）。
    ///
    /// 同名标签直接复用并挂接，不重复建行；写库在途防重入，输入仅成功清空，
    /// 失败保留草稿并写全局错误条以便原样重试。
    fn create_label_and_attach(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.new_label_busy || self.loading {
            return;
        }
        let title = self.new_label.read(cx).value().trim().to_string();
        if title.is_empty() {
            return;
        }
        if let Some(existing) = self
            .labels
            .iter()
            .find(|label| label.title.trim().eq_ignore_ascii_case(&title))
        {
            let label_id = existing.id;
            let attached = self
                .detail
                .as_ref()
                .is_some_and(|detail| detail.labels.iter().any(|item| item.label.id == label_id));
            self.new_label
                .update(cx, |state, cx| state.set_value("", window, cx));
            self.error = None;
            if attached {
                cx.notify();
            } else {
                self.attach_label(label_id, cx);
            }
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        const LABEL_COLORS: [&str; 8] = [
            "#3B82F6", "#10B981", "#F59E0B", "#EF4444", "#8B5CF6", "#EC4899", "#14B8A6", "#F97316",
        ];
        let color = LABEL_COLORS[self.labels.len() % LABEL_COLORS.len()].to_string();
        let task_id = self.task_id;
        let handle = self.handle.clone();
        let create_title = title.clone();
        self.new_label_busy = true;
        self.error = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = handle
                .spawn(async move {
                    let label = business_api::create_todo_label(
                        &pool,
                        &TodoLabelCreateInput {
                            title: create_title,
                            hex_color: Some(color),
                        },
                    )
                    .await
                    .map_err(|error| error.to_string())?;
                    business_api::create_todo_task_label(
                        &pool,
                        &TodoTaskLabelCreateInput {
                            task_id,
                            label_id: label.id,
                        },
                    )
                    .await
                    .map_err(|error| error.to_string())?;
                    Ok::<_, String>(label)
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update_in(cx, |this, window, cx| {
                this.new_label_busy = false;
                match result {
                    Ok(label) => {
                        std::rc::Rc::make_mut(&mut this.labels).push(label);
                        this.error = None;
                        // 在途期间改过名称则保留新草稿，不覆盖用户后续输入。
                        if this.new_label.read(cx).value().trim() == title {
                            this.new_label
                                .update(cx, |state, cx| state.set_value("", window, cx));
                        }
                        this.reload_detail(cx);
                        this.reload_app(cx);
                    }
                    Err(error) => this.error = Some(format!("新建标签失败：{error}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn detach_label(&mut self, task_label_id: i64, cx: &mut Context<Self>) {
        self.spawn_write(cx, move |pool| async move {
            business_api::delete_todo_task_label(&pool, task_label_id)
                .await
                .map_err(|error| error.to_string())
        });
    }

    // ------------------------------------------------------------------
    // 提醒 / 评论 / 关联（详情元数据写路径）
    // ------------------------------------------------------------------

    /// 添加提醒：`remind_at` 是绝对毫秒（菜单先算好「1 小时后 / 今晚 18:00 / 明早 09:00」）。
    fn add_reminder(&mut self, remind_at: i64, cx: &mut Context<Self>) {
        let task_id = self.task_id;
        let constant_interval_ms =
            logic::normalize_constant_interval_ms(crate::settings::load().constant_interval_ms);
        self.spawn_write(cx, move |pool| async move {
            business_api::create_todo_reminder(
                &pool,
                &TodoReminderCreateInput {
                    task_id,
                    remind_at,
                    is_constant: 0,
                    constant_interval_ms,
                },
            )
            .await
            .map(|_| ())
            .map_err(|error| error.to_string())
        });
    }

    fn delete_reminder(&mut self, id: i64, cx: &mut Context<Self>) {
        self.spawn_write(cx, move |pool| async move {
            business_api::delete_todo_reminder(&pool, id)
                .await
                .map_err(|error| error.to_string())
        });
    }

    /// 进入提醒编辑态：回填草稿时刻/持续设置（时间由根级日历选择器修改）。
    fn begin_reminder_edit(
        &mut self,
        id: i64,
        remind_at: i64,
        is_constant: i32,
        interval_ms: i64,
        cx: &mut Context<Self>,
    ) {
        self.reminder_edit = Some(id);
        self.reminder_edit_ms = Some(remind_at);
        self.reminder_constant = is_constant != 0;
        self.reminder_interval_min = (interval_ms / 60_000).clamp(1, 1440);
        self.reminder_confirm = None;
        self.error = None;
        cx.notify();
    }

    /// 编辑态选择/改选提醒时刻：同步收起上次「请选择提醒时间」过期提示。
    fn set_reminder_edit_time(&mut self, remind_at: i64, cx: &mut Context<Self>) {
        self.reminder_edit_ms = Some(remind_at);
        self.error = None;
        cx.notify();
    }

    fn cancel_reminder_edit(&mut self, cx: &mut Context<Self>) {
        self.reminder_edit = None;
        self.reminder_edit_ms = None;
        self.error = None;
        cx.notify();
    }

    /// 保存提醒编辑：core 无 update 路径，编辑=删旧建新（Tauri 04 §3.4 同口径）。
    fn save_reminder_edit(&mut self, cx: &mut Context<Self>) {
        let Some(old_id) = self.reminder_edit else {
            return;
        };
        let Some(remind_at) = self.reminder_edit_ms else {
            self.error = Some("请选择提醒时间".to_string());
            cx.notify();
            return;
        };
        self.reminder_edit = None;
        self.reminder_edit_ms = None;
        let task_id = self.task_id;
        let is_constant = i32::from(self.reminder_constant);
        let constant_interval_ms = self.reminder_interval_min * 60_000;
        self.spawn_write(cx, move |pool| async move {
            business_api::delete_todo_reminder(&pool, old_id)
                .await
                .map_err(|error| error.to_string())?;
            business_api::create_todo_reminder(
                &pool,
                &TodoReminderCreateInput {
                    task_id,
                    remind_at,
                    is_constant,
                    constant_interval_ms,
                },
            )
            .await
            .map(|_| ())
            .map_err(|error| error.to_string())
        });
    }

    /// 行内「持续」徽标点击：无 update 路径，删旧建新（时刻与间隔保留）。
    fn toggle_reminder_constant(
        &mut self,
        id: i64,
        remind_at: i64,
        is_constant: i32,
        interval_ms: i64,
        cx: &mut Context<Self>,
    ) {
        let task_id = self.task_id;
        let next = if is_constant == 0 { 1 } else { 0 };
        let constant_interval_ms = interval_ms.clamp(60_000, 86_400_000);
        self.spawn_write(cx, move |pool| async move {
            business_api::delete_todo_reminder(&pool, id)
                .await
                .map_err(|error| error.to_string())?;
            business_api::create_todo_reminder(
                &pool,
                &TodoReminderCreateInput {
                    task_id,
                    remind_at,
                    is_constant: next,
                    constant_interval_ms,
                },
            )
            .await
            .map(|_| ())
            .map_err(|error| error.to_string())
        });
    }

    /// 提醒行内编辑器（时间草稿 + 持续提醒开关/间隔档 + 取消/保存）。
    fn reminder_editor(
        &self,
        p: &Palette,
        id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let entity = cx.entity();
        let interval_label = format_constant_interval(self.reminder_interval_min * 60_000);
        let time_text = self
            .reminder_edit_ms
            .map(crate::date_utils::format_date_time)
            .unwrap_or_else(|| "选择时间".to_string());
        let time_selected = self.reminder_edit_ms;
        let mut quick_items: Vec<OrbitMenuItem> = Vec::new();
        if let Some(detail) = self.detail.as_ref() {
            for (label, hint, at) in reminder_relative_options(&detail.task) {
                let entity = entity.clone();
                let mut item = OrbitMenuItem::new(label)
                    .icon("icons/bell.svg", p.muted)
                    .checked(time_selected == Some(at))
                    .on_click(move |_window, cx| {
                        entity.update(cx, |this, cx| {
                            this.set_reminder_edit_time(at, cx);
                        });
                    });
                if let Some(hint) = hint {
                    item = item.hint(hint);
                }
                quick_items.push(item);
            }
        }
        if !quick_items.is_empty() {
            quick_items.push(OrbitMenuItem::separator());
        }
        let now_ms = chrono::Local::now().timestamp_millis();
        for option in logic::quick_datetime_options(now_ms) {
            let entity = entity.clone();
            let at = option.value;
            quick_items.push(
                OrbitMenuItem::new(option.label)
                    .icon("icons/bell.svg", p.muted)
                    .hint(option.hint)
                    .checked(time_selected == Some(at))
                    .on_click(move |_window, cx| {
                        entity.update(cx, |this, cx| {
                            this.set_reminder_edit_time(at, cx);
                        });
                    }),
            );
        }
        let mut editor = div()
            .flex()
            .flex_col()
            .gap(px(SPACE_XS))
            .p(px(SPACE_SM))
            .rounded(px(crate::theme::radius_control()))
            .border_1()
            .border_color(p.stroke)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_SM))
                    .child(
                        div()
                            .id(("reminder-edit-time", id as usize))
                            .role(Role::Button)
                            .aria_label("选择提醒时间")
                            .tab_index(0)
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_XS))
                            .h(px(28.))
                            .px(px(SPACE_SM))
                            .rounded(px(crate::theme::radius_control()))
                            .border_1()
                            .border_color(p.stroke)
                            .focus_visible(move |style| style.border_color(p.accent))
                            .bg(p.control)
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.ink)
                            .cursor_pointer()
                            .hover(move |style| style.bg(p.hover))
                            .child(widgets::icon("icons/calendar.svg", 13., p.muted))
                            .child(time_text)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.open_reminder_edit_picker(id, cx);
                            })),
                    )
                    .child(Self::menu_button(
                        Button::new(("reminder-edit-quick", id as usize))
                            .secondary()
                            .compact()
                            .rounded(px(crate::theme::radius_control()))
                            .label("快捷"),
                        quick_items,
                        MenuAlign::End,
                        cx,
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_SM))
                    .child({
                        let current = self.reminder_constant;
                        let next = !current;
                        crate::ui::toggle::toggle(
                            p,
                            format!("reminder-constant-{id}"),
                            current,
                            "持续提醒",
                            window,
                            cx,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.reminder_constant = next;
                                cx.notify();
                            },
                        ))
                    })
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child("持续提醒（未完成则按间隔再提醒）"),
                    ),
            );
        if self.reminder_constant {
            let interval = self.reminder_interval_min;
            let entity = entity.clone();
            let items: Vec<OrbitMenuItem> = REMINDER_INTERVAL_CHOICES
                .iter()
                .map(|minutes| {
                    let minutes = *minutes;
                    let selected = minutes == interval;
                    let entity = entity.clone();
                    OrbitMenuItem::new(format!("{minutes} 分钟"))
                        .checked(selected)
                        .on_click(move |_window, cx| {
                            entity.update(cx, |this, cx| {
                                this.reminder_interval_min = minutes;
                                cx.notify();
                            });
                        })
                })
                .collect();
            editor = editor.child(Self::menu_button(
                Button::new(("reminder-interval", id as usize))
                    .secondary()
                    .compact()
                    .rounded(px(crate::theme::radius_control()))
                    .label(interval_label),
                items,
                MenuAlign::Start,
                cx,
            ));
        }
        editor
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(SPACE_XS))
                    .child(
                        widgets::button(
                            p,
                            ("reminder-cancel", id as usize),
                            "取消",
                            ButtonKind::Ghost,
                        )
                        .h(px(24.))
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| this.cancel_reminder_edit(cx),
                        )),
                    )
                    .child(
                        widgets::button(
                            p,
                            ("reminder-save", id as usize),
                            "保存",
                            ButtonKind::Primary,
                        )
                        .h(px(24.))
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| this.save_reminder_edit(cx),
                        )),
                    ),
            )
            .into_any_element()
    }

    /// 提交评论（Enter；输入框内容非空才写库）。
    fn submit_comment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.comment_sending || self.loading {
            return;
        }
        let content = self.comment_input.read(cx).value().trim().to_string();
        if content.is_empty() {
            if self.error.as_deref() != Some("请输入评论内容") {
                self.error = Some("请输入评论内容".into());
                cx.notify();
            }
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let task_id = self.task_id;
        let handle = self.handle.clone();
        let submitted = content.clone();
        self.comment_sending = true;
        self.error = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = handle
                .spawn(async move {
                    business_api::create_todo_comment(
                        &pool,
                        &TodoCommentCreateInput {
                            task_id,
                            content: submitted,
                        },
                    )
                    .await
                    .map(|_| ())
                    .map_err(|error| error.to_string())
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update_in(cx, |this, window, cx| {
                this.comment_sending = false;
                match result {
                    Ok(()) => {
                        this.error = None;
                        // 在途期间改过评论则保留新草稿；成功才收起撰写区并清空。
                        if this.comment_input.read(cx).value().trim() == content {
                            this.comment_input
                                .update(cx, |state, cx| state.set_value("", window, cx));
                        }
                        this.comment_composing = false;
                        let _ = this.app.update(cx, |app, cx| app.focus_root(window, cx));
                        this.reload_detail(cx);
                        this.reload_app(cx);
                    }
                    Err(error) => {
                        this.error = Some(format!("提交评论失败：{error}"));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 展开评论撰写区并聚焦输入框。
    fn begin_comment_compose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.comment_composing = true;
        self.comment_sending = false;
        let handle = self.comment_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    /// 收起评论撰写区（Esc / 取消 / 提交后；Tauri `collapse` 同口径），归还根焦点。
    fn collapse_comment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 提交在途期间不收撰写区、不清草稿（成功由提交回调收起，失败保留可重试）。
        if self.comment_sending {
            return;
        }
        self.comment_composing = false;
        self.comment_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        let _ = self.app.update(cx, |app, cx| app.focus_root(window, cx));
        cx.notify();
    }

    fn delete_comment(&mut self, id: i64, cx: &mut Context<Self>) {
        self.spawn_write(cx, move |pool| async move {
            business_api::delete_todo_comment(&pool, id)
                .await
                .map_err(|error| error.to_string())
        });
    }

    /// 关联选择浮层：点「添加关联」打开并聚焦搜索框；关闭/成功后清空关键字。
    fn set_relation_open(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.relation_open == open {
            return;
        }
        self.relation_open = open;
        self.relation_generation = self.relation_generation.wrapping_add(1);
        self.relation_debounce = None;
        self.relation_loading = false;
        self.relation_results.clear();
        self.relation_highlight = 0;
        self.relation_error = None;
        self.relation_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        if open {
            let handle = self.relation_input.read(cx).focus_handle(cx);
            window.focus(&handle, cx);
        }
        cx.notify();
    }

    /// 关联搜索：输入变更后 300ms 防抖查一次（与全局搜索同口径，只取任务组），
    /// 并剔除自身；已关联任务在渲染时再过滤，避免选择过程中结果闪动。
    fn schedule_relation_search(&mut self, cx: &mut Context<Self>) {
        if !self.relation_open {
            return;
        }
        let keyword = self.relation_input.read(cx).value().trim().to_string();
        self.relation_generation = self.relation_generation.wrapping_add(1);
        let generation = self.relation_generation;
        self.relation_debounce = None;
        self.relation_results.clear();
        self.relation_highlight = 0;
        self.relation_error = None;
        self.relation_loading = false;

        if keyword.is_empty() {
            cx.notify();
            return;
        }

        let Some(pool) = self.pool.clone() else {
            cx.notify();
            return;
        };
        let service = self.handle.clone();
        let self_id = self.task_id;
        self.relation_loading = true;
        cx.notify();

        self.relation_debounce = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(300))
                .await;

            // 醒来先看代际：期间又输入过就不再发请求。
            let latest = this
                .update(&mut *cx, |this, _| this.relation_generation == generation)
                .unwrap_or(false);
            if !latest {
                return;
            }

            let result = service
                .spawn(async move {
                    business_api::search_all(&pool, &keyword, 8)
                        .await
                        .map(|result| {
                            result
                                .tasks
                                .into_iter()
                                .filter(|task| task.id != self_id)
                                .map(|task| (task.id, task.title, task.done != 0))
                                .collect::<Vec<_>>()
                        })
                        .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(format!("搜索失败：{error}")));

            this.update(cx, |this, cx| {
                if this.relation_generation != generation {
                    return;
                }
                this.relation_loading = false;
                match result {
                    Ok(rows) => {
                        this.relation_results = rows;
                        this.relation_highlight = 0;
                    }
                    Err(message) => {
                        this.relation_results.clear();
                        this.relation_highlight = 0;
                        this.relation_error = Some(message.into());
                    }
                }
                cx.notify();
            })
            .ok();
        }));
    }

    /// 关联候选（按当前详情已关联集合剔除后的可见行）。
    fn relation_candidates(&self) -> Vec<(i64, String, bool)> {
        let related: std::collections::HashSet<i64> = self
            .detail
            .as_ref()
            .map(|detail| {
                detail
                    .relations
                    .iter()
                    .map(|relation| relation.other_task_id)
                    .collect()
            })
            .unwrap_or_default();
        self.relation_results
            .iter()
            .filter(|(id, _, _)| !related.contains(id))
            .cloned()
            .collect()
    }

    /// 关联选择器键盘闭环：↑↓ 移动高亮并滚动跟随，Enter 添加高亮候选，Esc 只收浮层。
    /// 仅在浮层展开、搜索框持有焦点且输入法未组合时接管按键。
    fn handle_relation_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.relation_open {
            return false;
        }
        if !self
            .relation_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
        {
            return false;
        }
        if self.relation_input.read(cx).is_composing() {
            return false;
        }
        match key {
            "escape" => {
                self.set_relation_open(false, window, cx);
                true
            }
            "up" | "down" => {
                let rows = self.relation_candidates();
                if rows.is_empty() {
                    return true;
                }
                let delta = if key == "down" { 1 } else { -1 };
                if let Some(next) =
                    logic::next_cursor_index(Some(self.relation_highlight), rows.len(), delta)
                {
                    self.relation_highlight = next;
                    let current = f32::from(self.relation_scroll.offset().y);
                    let offset = logic::keep_index_visible(
                        current,
                        next,
                        rows.len(),
                        RELATION_ROW_HEIGHT,
                        RELATION_ROW_GAP,
                        RELATION_VIEWPORT_HEIGHT,
                    );
                    self.relation_scroll.set_offset(point(px(0.), px(offset)));
                }
                cx.notify();
                true
            }
            "enter" => {
                let rows = self.relation_candidates();
                if let Some(id) = rows.get(self.relation_highlight).map(|(id, _, _)| *id) {
                    self.add_relation(id, window, cx);
                }
                true
            }
            _ => false,
        }
    }

    fn add_relation(&mut self, other_task_id: i64, window: &mut Window, cx: &mut Context<Self>) {
        self.set_relation_open(false, window, cx);
        let task_id = self.task_id;
        self.spawn_write(cx, move |pool| async move {
            business_api::create_todo_task_relation(
                &pool,
                &TodoTaskRelationCreateInput {
                    task_id,
                    other_task_id,
                    relation_type: "related".to_string(),
                },
            )
            .await
            .map(|_| ())
            .map_err(|error| error.to_string())
        });
    }

    fn delete_relation(&mut self, id: i64, cx: &mut Context<Self>) {
        self.spawn_write(cx, move |pool| async move {
            business_api::delete_todo_task_relation(&pool, id)
                .await
                .map_err(|error| error.to_string())
        });
    }

    // ------------------------------------------------------------------
    // 附件（core asset_api；与 React AttachmentsSection 同口径）
    // ------------------------------------------------------------------

    /// 选择文件并挂载附件：rfd 原生对话框在后台线程打开，文件路径直传 core
    /// （core 按块读盘算 hash，不把整份文件搬进 UI 内存）。
    fn pick_attachment(&mut self, cx: &mut Context<Self>) {
        if self.attachment_busy {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let task_id = self.task_id;
        let handle = self.handle.clone();
        let dir = crate::service::attachments_dir();
        self.attachment_busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move { rfd::FileDialog::new().set_title("添加附件").pick_file() })
                .await;
            let Some(path) = picked else {
                let _ = this.update(cx, |this, cx| {
                    this.attachment_busy = false;
                    cx.notify();
                });
                return;
            };
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| "附件".to_string());
            let mime = crate::logic::mime_from_name(&name).to_string();
            let result = handle
                .spawn(async move {
                    asset_api::add_task_attachment_from_path(
                        &pool, &dir, task_id, &name, &mime, &path,
                    )
                    .await
                    .map(|_| ())
                    .map_err(|error| error.to_string())
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, move |this, cx| {
                this.attachment_busy = false;
                if let Err(error) = result {
                    this.error = Some(format!("附件上传失败：{error}"));
                } else {
                    this.error = None;
                }
                this.reload_detail(cx);
                this.reload_app(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 剪贴板图片直接挂为附件（Tauri 详情 Ctrl+V 粘贴同语义）。
    fn paste_clipboard_attachment(&mut self, cx: &mut Context<Self>) {
        if self.attachment_busy {
            return;
        }
        let Some(item) = cx.read_from_clipboard() else {
            return;
        };
        let Some(ClipboardEntry::Image(image)) = item
            .entries
            .into_iter()
            .find(|entry| matches!(entry, ClipboardEntry::Image(_)))
        else {
            return;
        };
        let (extension, mime) = match image.format {
            ImageFormat::Png => ("png", "image/png"),
            ImageFormat::Jpeg => ("jpg", "image/jpeg"),
            ImageFormat::Webp => ("webp", "image/webp"),
            ImageFormat::Gif => ("gif", "image/gif"),
            ImageFormat::Bmp => ("bmp", "image/bmp"),
            _ => ("png", "image/png"),
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let task_id = self.task_id;
        let handle = self.handle.clone();
        let dir = crate::service::attachments_dir();
        let name = format!(
            "粘贴图片-{}.{}",
            chrono::Local::now().format("%Y%m%d-%H%M%S"),
            extension
        );
        let bytes = image.bytes;
        self.attachment_busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    asset_api::add_task_attachment(&pool, &dir, task_id, &name, mime, &bytes)
                        .await
                        .map(|_| ())
                        .map_err(|error| error.to_string())
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, move |this, cx| {
                this.attachment_busy = false;
                if let Err(error) = result {
                    this.error = Some(format!("粘贴图片失败：{error}"));
                } else {
                    this.error = None;
                }
                this.reload_detail(cx);
                this.reload_app(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 系统文件拖入附件区：逐个走内容寻址上传。
    fn add_attachment_paths(&mut self, paths: Vec<std::path::PathBuf>, cx: &mut Context<Self>) {
        if self.attachment_busy || paths.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let task_id = self.task_id;
        let handle = self.handle.clone();
        let dir = crate::service::attachments_dir();
        self.attachment_busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    let mut result = Ok(());
                    for path in paths {
                        let name = path
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "附件".to_string());
                        let mime = crate::logic::mime_from_name(&name).to_string();
                        if let Err(error) = asset_api::add_task_attachment_from_path(
                            &pool, &dir, task_id, &name, &mime, &path,
                        )
                        .await
                        {
                            result = Err(error.to_string());
                            break;
                        }
                    }
                    result
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, move |this, cx| {
                this.attachment_busy = false;
                if let Err(error) = result {
                    this.error = Some(format!("拖入附件失败：{error}"));
                } else {
                    this.error = None;
                }
                this.reload_detail(cx);
                this.reload_app(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 附件未缓存时手动触发一次云同步（Tauri 附件行「立即同步」同语义）。
    fn sync_attachments_now(&mut self, cx: &mut Context<Self>) {
        if let Some(app) = self.app.upgrade() {
            app.update(cx, |app, cx| app.sync_now(cx));
            self.error = None;
            cx.notify();
        } else {
            self.error = Some("无法触发同步：宿主已关闭".to_string());
            cx.notify();
        }
    }

    /// 打开附件：图片 ≤12MB 走应用内预览；其余（或超大图片）导出到数据目录
    /// cache 后交系统默认程序（与 React lightbox 阈值一致，避免大图顶穿内存）。
    fn open_attachment(&mut self, att: TaskAttachmentView, cx: &mut Context<Self>) {
        if att.is_local_cached == 0 {
            self.error = Some("附件尚未从云端同步到本机，请稍后等待后台同步。".to_string());
            cx.notify();
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let handle = self.handle.clone();
        let dir = crate::service::attachments_dir();
        let hash = att.hash.clone();
        let name = att.original_name.clone();
        let is_image = att.mime_type.starts_with("image/");
        if is_image && att.size_bytes <= 12 * 1024 * 1024 {
            cx.spawn(async move |this, cx| {
                let bytes = handle
                    .spawn(async move {
                        asset_api::read_task_attachment(&pool, &dir, &hash)
                            .await
                            .map_err(|error| error.to_string())
                    })
                    .await
                    .map_err(|error| error.to_string())
                    .and_then(|result| result);
                let bytes = match bytes {
                    Ok(bytes) => bytes,
                    Err(message) => {
                        let _ = this.update(cx, |this, cx| {
                            this.error = Some(format!("打开附件失败：{message}"));
                            cx.notify();
                        });
                        return;
                    }
                };
                let decoded = cx
                    .background_executor()
                    .spawn(async move {
                        image::load_from_memory(&bytes).ok().map(|image| {
                            let rgba = image.into_rgba8();
                            let (width, height) = rgba.dimensions();
                            (rgba, width, height)
                        })
                    })
                    .await;
                this.update(cx, move |this, cx| {
                    match decoded {
                        Some((rgba, width, height)) => {
                            this.preview_image = Some((
                                name,
                                Arc::new(gpui_kit::RenderImage::new(vec![image::Frame::new(rgba)])),
                                width,
                                height,
                            ));
                        }
                        None => this.error = Some("图片解码失败（格式不受支持）".to_string()),
                    }
                    cx.notify();
                })
                .ok();
            })
            .detach();
            return;
        }

        let extension = name
            .rsplit_once('.')
            .map(|(_, ext)| format!(".{ext}"))
            .unwrap_or_default();
        let cache_dir = crate::service::resolve_data_dir().join("cache");
        let _ = std::fs::create_dir_all(&cache_dir);
        let short_hash: String = hash.chars().take(12).collect();
        let target = cache_dir.join(format!("orbit-preview-{short_hash}{extension}"));
        let target_for_open = target.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    asset_api::export_task_attachment(&pool, &dir, &hash, &target)
                        .await
                        .map_err(|error| error.to_string())
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, move |this, cx| {
                match result {
                    Ok(_) => open_path_with_shell(&target_for_open),
                    Err(error) => this.error = Some(format!("打开附件失败：{error}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn remove_attachment(&mut self, link_id: i64, cx: &mut Context<Self>) {
        self.attachment_confirm = None;
        self.spawn_write(cx, move |pool| async move {
            asset_api::remove_task_attachment(&pool, link_id)
                .await
                .map_err(|error| error.to_string())
        });
    }

    /// 附件区：行内展示文件名/大小/本地缓存状态，点击预览，行尾删除（内联确认）。
    fn render_attachments(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let busy = self.attachment_busy;
        let _ = busy;
        let add = widgets::icon_button(p, "attachment-add", "icons/plus.svg", 14., false)
            .aria_label("添加附件")
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.pick_attachment(cx);
            }));
        let drop_highlight = p.accent_soft();
        let mut section = Self::section_card(p)
            .on_drop(cx.listener(
                |this, paths: &std::sync::Arc<gpui_kit::ExternalPaths>, _window, cx| {
                    this.add_attachment_paths(paths.0.to_vec(), cx);
                },
            ))
            .drag_over::<std::sync::Arc<gpui_kit::ExternalPaths>>(move |style, _, _, _| {
                style.bg(drop_highlight)
            })
            .child(Self::section_header(
                p,
                "icons/paperclip.svg",
                "附件",
                Some(add.into_any_element()),
            ))
            // Tauri 附件区同一句可发现性提示：支持点击 +、拖放与 Ctrl+V 粘贴，并明示上限。
            .child(Self::muted_hint(
                p,
                "点击 + 选择文件、拖放文件到此区或 Ctrl+V 粘贴截图（单任务 20 个，单文件 50MB）",
            ));

        if self.attachments.is_empty() {
            section = section.child(Self::muted_hint(p, "暂无附件"));
            return section.into_any_element();
        }

        for att in self.attachments.clone() {
            let link_id = att.link_id;
            let local = att.is_local_cached != 0;
            let is_image = att.mime_type.starts_with("image/");
            let size_label = if local {
                crate::logic::format_size(att.size_bytes)
            } else {
                "未同步".to_string()
            };
            let att_for_open = att.clone();
            // 本机已缓存的图片出 28px 缩略图；未缓存/非图片退回文件图标。
            let icon_slot: AnyElement =
                if is_image && let Some(thumb) = self.attachment_thumbs.get(&att.hash).cloned() {
                    img(thumb)
                        .w(px(28.))
                        .h(px(28.))
                        .rounded(px(4.))
                        .into_any_element()
                } else {
                    widgets::icon(
                        if is_image {
                            "icons/file-image.svg"
                        } else {
                            "icons/file.svg"
                        },
                        14.,
                        p.muted,
                    )
                    .into_any_element()
                };
            let mut row = div()
                .id(("attachment-row", link_id as usize))
                .flex()
                .items_center()
                .gap(px(SPACE_SM))
                .rounded(px(crate::theme::radius_control()))
                .px(px(SPACE_SM))
                .py(px(SPACE_XS))
                .cursor_pointer()
                .hover(|style| style.bg(p.hover))
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.attachment_confirm = None;
                    this.open_attachment(att_for_open.clone(), cx);
                }))
                .child(icon_slot)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(if local { p.ink } else { p.muted })
                        .child(att.original_name.clone()),
                )
                .child(
                    div()
                        .text_size(crate::theme::font(10.))
                        .text_color(if local { p.faint } else { p.muted })
                        .child(size_label),
                );
            if !local {
                row = row.child(
                    widgets::button_small(
                        p,
                        SharedString::from(format!("attachment-sync-{link_id}")),
                        "立即同步",
                        widgets::ButtonKind::Ghost,
                    )
                    .on_click(cx.listener(
                        |this, _: &ClickEvent, _window, cx| {
                            cx.stop_propagation();
                            this.sync_attachments_now(cx);
                        },
                    )),
                );
            }

            if self.attachment_confirm == Some(link_id) {
                row = row
                    .child(
                        Button::new("attachment-remove-cancel")
                            .ghost()
                            .h(px(24.))
                            .px(px(SPACE_MD))
                            .text_size(crate::theme::font(FONT_XS))
                            .label("取消")
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.attachment_confirm = None;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("attachment-remove-confirm")
                            .danger()
                            .h(px(24.))
                            .px(px(SPACE_MD))
                            .text_size(crate::theme::font(FONT_XS))
                            .label("删除")
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.remove_attachment(link_id, cx);
                            })),
                    );
            } else {
                row = row.child(
                    widgets::icon_button(
                        p,
                        ("attachment-remove", link_id as usize),
                        "icons/trash.svg",
                        14.,
                        false,
                    )
                    .aria_label("删除附件")
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _window, cx| {
                            this.attachment_confirm = Some(link_id);
                            cx.notify();
                        },
                    )),
                );
            }
            section = section.child(row);
        }
        section.into_any_element()
    }

    fn duplicate_task(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(task_id) = self.detail.as_ref().map(|detail| detail.task.id) else {
            return;
        };
        let handle = self.handle.clone();
        let pool_for_open = pool.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    todo_api::duplicate_todo_task(&pool, task_id)
                        .await
                        .map_err(|error| error.to_string())
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, move |this, cx| {
                match result {
                    Ok(task) => this.load_task(pool_for_open, task.id, cx),
                    Err(error) => this.error = Some(error),
                }
                this.reload_app(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn delete_task(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let task_id = self.task_id;
        let handle = self.handle.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    business_api::delete_todo_task(&pool, task_id)
                        .await
                        .map_err(|error| error.to_string())
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => this.close(cx),
                    Err(error) => {
                        this.error = Some(error);
                        cx.notify();
                    }
                }
                this.reload_app(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn retry(&mut self, cx: &mut Context<Self>) {
        let (Some(pool), task_id) = (self.pool.clone(), self.task_id) else {
            return;
        };
        self.load_task(pool, task_id, cx);
        cx.notify();
    }

    // ------------------------------------------------------------------
    // 渲染辅助（纯样式，颜色/间距全取 Palette 与 tokens）
    // ------------------------------------------------------------------

    /// Apple 内嵌分组卡：18pt 同心 tile 圆角 + hairline；底色与预览框外层一致（p.layer），
    /// 不再另铺灰底，避免卡片区域与面板背景出现色差。
    fn section_card(p: &Palette) -> Div {
        div()
            .flex()
            .flex_col()
            .p(px(12.))
            .rounded(px(crate::theme::radius_tile()))
            .border_1()
            .border_color(p.stroke)
            .bg(p.layer)
    }

    #[allow(clippy::too_many_arguments)]
    fn icon_action<F>(
        &self,
        p: &Palette,
        id: &'static str,
        icon: &'static str,
        color: Hsla,
        active_background: Option<Hsla>,
        cx: &mut Context<Self>,
        handler: F,
    ) -> AnyElement
    where
        F: Fn(&mut Self, &mut Context<Self>) + 'static,
    {
        let foreground = p.ink;
        let accessible: SharedString = match id {
            "detail-star" => "收藏".into(),
            "detail-my-day" => "我的一天".into(),
            "detail-copy" => "复制任务".into(),
            "detail-trash" => "删除任务".into(),
            "detail-close" => "关闭详情".into(),
            _ => id.into(),
        };
        // Arke：头部安静图标动作 26×26、无边框，hover 才出浅底；删除用红色警示底。
        let destructive = id == "detail-trash";
        let hover_bg = if destructive {
            p.danger.opacity(0.1)
        } else {
            p.hover
        };
        let hover_fg = if destructive { p.danger } else { foreground };
        let base = div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .size(px(26.))
            .rounded(px(crate::theme::radius_control()))
            .bg(p.hover.opacity(0.))
            .cursor_pointer()
            .text_color(color)
            .role(Role::Button)
            .aria_label(accessible)
            .hover(move |style| style.bg(hover_bg).text_color(hover_fg));
        let mut button = widgets::keyboard_focus(base, p.accent);
        if let Some(background) = active_background {
            button = button.bg(background);
        }
        button
            .child(widgets::glyph(icon, 16.))
            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                handler(this, cx);
            }))
            .into_any_element()
    }

    /// 清日期的行内二次确认（危险动作只换这一行控件，不弹外部小窗）。
    fn clear_date_confirm_row(
        p: &Palette,
        prefix: &'static str,
        due: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = *p;
        let cancel: SharedString = format!("{prefix}-clear-cancel").into();
        let confirm: SharedString = format!("{prefix}-clear-ok").into();
        let cancel_click = cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.clear_date_confirm = None;
            cx.notify();
        });
        let confirm_click = cx.listener(move |this, _: &ClickEvent, _window, cx| {
            this.clear_date_confirm = None;
            if due {
                this.set_due_date(None, cx);
            } else {
                this.set_start_date(None, cx);
            }
        });
        div()
            .flex()
            .items_center()
            .gap(px(SPACE_XS))
            .child(
                div()
                    .text_size(crate::theme::font(11.))
                    .text_color(p.muted)
                    .child("确认清除？"),
            )
            .child(
                widgets::button_small(&p, cancel, "取消", widgets::ButtonKind::Ghost)
                    .on_click(cancel_click),
            )
            .child(
                widgets::button_small(&p, confirm, "清除", widgets::ButtonKind::Danger)
                    .on_click(confirm_click),
            )
            .into_any_element()
    }

    /// 属性卡单行骨架：14px 图标 + 标签 + 右对齐值区（Tauri `InfoRow` 同构）。
    ///
    /// 值区 `flex_1 + justify_end`，因此无论标签长短，值都贴齐行右缘；
    /// 可编辑行（[`Self::property_row`]）与只读行共用本骨架保证同列对齐。
    fn property_row_base(
        p: &Palette,
        icon: &'static str,
        label: &'static str,
        value: AnyElement,
    ) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(SPACE_MD))
            .h(px(30.))
            .px(px(SPACE_SM))
            .min_w_0()
            .child(widgets::icon(icon, 14., p.muted))
            .child(
                div()
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child(label),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(SPACE_SM))
                    .overflow_hidden()
                    .child(value),
            )
    }

    /// 属性值：可选彩色圆点 + 单行文本（有值 13px medium ink，空值 muted normal）。
    fn property_value(p: &Palette, dot: Option<Hsla>, text: String, muted: bool) -> AnyElement {
        let mut value = div()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(SPACE_SM))
            .min_w_0();
        if let Some(color) = dot {
            value = value.child(widgets::priority_dot(color).flex_shrink_0());
        }
        value
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(crate::theme::font(13.))
                    .font_weight(if muted {
                        FontWeight::NORMAL
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if muted { p.muted } else { p.ink })
                    .child(text),
            )
            .into_any_element()
    }

    /// 只读属性行（进度 / 完成时间）：与可编辑行同几何，但不带 hover/指针。
    fn property_row_readonly(
        p: &Palette,
        icon: &'static str,
        label: &'static str,
        value: AnyElement,
    ) -> AnyElement {
        Self::property_row_base(p, icon, label, value).into_any_element()
    }

    /// 可编辑属性行：整行即触发区（hover 浅底 / Tab + Enter/Space / UIA Click），
    /// 菜单贴行下沿并右对齐值区（对齐 Tauri Popover align=end）；双列下右缘贴本列
    /// 右缘，不压到右列，单列下落在右侧值下方而非卡片左缘。
    fn property_row<F>(
        p: &Palette,
        id: &'static str,
        icon: &'static str,
        label: &'static str,
        value: AnyElement,
        builder: F,
        cx: &mut Context<Self>,
    ) -> AnyElement
    where
        F: Fn(Entity<DetailDrawer>, MenuItems) -> MenuItems + 'static,
    {
        let bounds = orbit_menu::trigger_bounds();
        let slot = bounds.clone();
        let entity = cx.entity();
        let builder = std::rc::Rc::new(builder);
        let (click_entity, click_builder, click_bounds) =
            (entity.clone(), builder.clone(), bounds.clone());
        let (key_entity, key_builder, key_bounds) =
            (entity.clone(), builder.clone(), bounds.clone());
        let (a11y_entity, a11y_builder, a11y_bounds) = (entity, builder, bounds);
        Self::property_row_base(p, icon, label, value)
            .id(id)
            .role(Role::Button)
            .aria_label(label)
            .tab_index(0)
            .cursor_pointer()
            .rounded(px(crate::theme::radius_control()))
            .hover(move |style| style.bg(p.on_card(p.hover_strong)))
            .focus_visible(move |style| {
                style
                    .bg(p.on_card(p.hover_strong))
                    .shadow(motion::focus_ring(p.accent))
            })
            .on_prepaint(move |rect, _window, _cx| slot.set(Some(rect)))
            .on_click(cx.listener(move |_this, _: &ClickEvent, window, cx| {
                // N7：属性菜单在点击时才拼装，渲染期不再急切构建整份条目。
                let items = click_builder(click_entity.clone(), MenuItems::default()).into_vec();
                orbit_menu::open_global(
                    orbit_menu::trigger_anchor_end(&click_bounds, window),
                    items,
                    window,
                    cx,
                );
            }))
            .on_key_down(cx.listener(move |_this, event: &KeyDownEvent, window, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                    let items = key_builder(key_entity.clone(), MenuItems::default()).into_vec();
                    orbit_menu::open_global(
                        orbit_menu::trigger_anchor_end(&key_bounds, window),
                        items,
                        window,
                        cx,
                    );
                }
            }))
            .on_a11y_action(AccessibleAction::Click, move |_, window, cx| {
                let items = a11y_builder(a11y_entity.clone(), MenuItems::default()).into_vec();
                orbit_menu::open_global(
                    orbit_menu::trigger_anchor_end(&a11y_bounds, window),
                    items,
                    window,
                    cx,
                );
            })
            .into_any_element()
    }

    /// 任意按钮 + Argus 菜单：点击在根级 MenuHost 打开。
    fn menu_button(
        button: Button,
        items: Vec<OrbitMenuItem>,
        align: MenuAlign,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        Self::menu_button_lazy(button, align, move || items.clone(), cx)
    }

    /// 菜单条目惰性构建：渲染帧只挂回调，点击时才拼装（N7）。
    fn menu_button_lazy<F>(
        button: Button,
        align: MenuAlign,
        builder: F,
        cx: &mut Context<Self>,
    ) -> AnyElement
    where
        F: Fn() -> Vec<OrbitMenuItem> + 'static,
    {
        let trigger_bounds = orbit_menu::trigger_bounds();
        let slot = trigger_bounds.clone();
        button
            .on_prepaint(move |bounds, _window, _cx| slot.set(Some(bounds)))
            .on_click(cx.listener(move |_this, _: &ClickEvent, window, cx| {
                orbit_menu::open_global(
                    orbit_menu::trigger_anchor_aligned(&trigger_bounds, window, align),
                    builder(),
                    window,
                    cx,
                );
            }))
            .into_any_element()
    }

    fn section_header(
        p: &Palette,
        icon: &'static str,
        title: &'static str,
        trailing: Option<AnyElement>,
    ) -> AnyElement {
        let mut row = div()
            .flex()
            .items_center()
            .gap(px(SPACE_SM))
            .mb(px(SPACE_MD))
            .child(widgets::icon(icon, 14., p.muted))
            .child(
                div()
                    .text_size(crate::theme::font(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.muted)
                    .child(title),
            );
        if let Some(trailing) = trailing {
            row = row.child(div().flex_1()).child(trailing);
        }
        row.into_any_element()
    }

    fn muted_hint(p: &Palette, text: impl Into<SharedString>) -> AnyElement {
        // 空态占位弱一档（faint）：只提示「这里还没有内容」，不与真实行抢注意力。
        div()
            .text_size(crate::theme::font(FONT_XS))
            .text_color(p.faint)
            .child(text.into())
            .into_any_element()
    }

    // ------------------------------------------------------------------
    // 渲染：标题行
    // ------------------------------------------------------------------

    fn render_header(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(detail) = self.detail.clone() else {
            return div().into_any_element();
        };
        // N1：借用 Rc 内的任务，渲染期不再整包深拷贝。
        let task = &detail.task;
        let done = task.done != 0;
        let priority_color = if task.priority > 0 {
            theme::priority_color(task.priority)
        } else {
            p.stroke_strong
        };

        // 与列表行同款勾选框（18px / 未完成按优先级描边 / 完成主蓝实底白勾），
        // 避免详情与列表两处完成态样式各画一套。
        let done_button = widgets::checkbox(p, done, priority_color)
            .id("detail-done")
            .flex_shrink_0()
            .cursor_pointer()
            .role(Role::CheckBox)
            .aria_toggled(done.into())
            .aria_label("完成任务")
            .tab_index(0)
            .focus_visible(move |style| style.shadow(motion::focus_ring(p.accent)))
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.toggle_done(cx);
            }));

        let title_area = if let Some(state) = self.title_input.clone() {
            div()
                .flex_1()
                .min_w_0()
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                    if event.keystroke.key == "escape" {
                        this.cancel_title_edit(cx);
                        cx.stop_propagation();
                    }
                }))
                .child(
                    crate::ui::field::input(&state)
                        .appearance(false)
                        .bordered(false)
                        .accessibility_id("detail-title-input")
                        .aria_label("任务标题")
                        .text_size(crate::theme::font(p.detail_title_size()))
                        .h(px(32.)),
                )
                .into_any_element()
        } else {
            let mut title = div()
                .id("detail-title")
                .flex_1()
                .min_w_0()
                .mx(px(-SPACE_XS))
                .px(px(SPACE_XS))
                .rounded(px(crate::theme::radius_control()))
                .cursor_pointer()
                .hover(move |style| style.bg(p.on_card(p.hover_strong)))
                .role(Role::Button)
                .aria_label("编辑任务标题")
                .tab_index(0)
                .focus_visible(move |style| style.bg(p.accent_soft()))
                .text_size(crate::theme::font(p.detail_title_size()))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if done { p.muted } else { p.ink })
                // 窄面板（348）下标题最多三行再省略：优先级动作占用头部宽度后
                // 单行会只剩几个字，三行容纳常见中文标题，又不无限撑高头部。
                .line_clamp(3)
                .child(task.title.clone())
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.begin_title_edit(window, cx);
                }));
            if done {
                title = title.line_through();
            }
            title.into_any_element()
        };

        let in_my_day = task.my_day_date == Some(logic::today_zero());
        let favorite = task.is_favorite != 0;
        let star = crate::ui::tooltip::trigger(
            "tip-detail-star",
            if favorite { "取消收藏" } else { "收藏" },
            self.icon_action(
                p,
                "detail-star",
                "icons/star.svg",
                if favorite {
                    Hsla::from(rgb(crate::theme::favorite_hex()))
                } else {
                    p.muted
                },
                None,
                cx,
                |this, cx| this.toggle_favorite(cx),
            ),
            cx,
        )
        .into_any_element();
        let sunrise = crate::ui::tooltip::trigger(
            "tip-detail-my-day",
            if in_my_day {
                "移出我的一天"
            } else {
                "加入我的一天"
            },
            self.icon_action(
                p,
                "detail-my-day",
                "icons/sunrise.svg",
                if in_my_day {
                    Hsla::from(rgb(crate::theme::my_day_hex()))
                } else {
                    p.muted
                },
                None,
                cx,
                |this, cx| this.toggle_my_day(cx),
            ),
            cx,
        )
        .into_any_element();
        let copy = crate::ui::tooltip::trigger(
            "tip-detail-copy",
            "复制任务",
            self.icon_action(
                p,
                "detail-copy",
                "icons/copy.svg",
                p.muted,
                None,
                cx,
                |this, cx| this.duplicate_task(cx),
            ),
            cx,
        )
        .into_any_element();
        let trash = crate::ui::tooltip::trigger(
            "tip-detail-trash",
            "删除任务",
            self.icon_action(
                p,
                "detail-trash",
                "icons/trash.svg",
                p.muted,
                None,
                cx,
                |this, cx| {
                    this.show_delete_confirm = true;
                    cx.notify();
                },
            ),
            cx,
        )
        .into_any_element();
        let close = crate::ui::tooltip::trigger(
            "tip-detail-close",
            "关闭详情",
            self.icon_action(
                p,
                "detail-close",
                "icons/x.svg",
                p.muted,
                None,
                cx,
                |this, cx| this.close(cx),
            ),
            cx,
        )
        .into_any_element();

        // 任务级动作与面板级关闭之间加一条细竖线：删除不再紧挨关闭，降低误触。
        let actions = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(2.))
            .child(star)
            .child(sunrise)
            .child(copy)
            .child(trash)
            .child(
                div()
                    .w(px(1.))
                    .h(px(14.))
                    .mx(px(2.))
                    .flex_shrink_0()
                    .bg(p.stroke),
            )
            .child(close);

        let title_row = div()
            .flex()
            .items_center()
            .gap(px(SPACE_MD))
            .child(done_button)
            .child(title_area)
            .child(actions);

        let mut header = div()
            .flex_shrink_0()
            .px(px(SPACE_XL))
            .pt(px(SPACE_XL))
            .pb(px(SPACE_LG))
            .flex()
            .flex_col()
            .gap(px(SPACE_LG))
            .child(title_row);

        if self.show_delete_confirm {
            let confirm = div()
                .flex()
                .items_center()
                .gap(px(SPACE_SM))
                .px(px(SPACE_MD))
                .py(px(SPACE_XS))
                .rounded(px(crate::theme::radius_control()))
                .bg(p.danger.opacity(0.12))
                .child(
                    div()
                        .flex_1()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.danger)
                        .child("确认删除该任务？删除后进入回收站，5 秒内可撤销。"),
                )
                .child(
                    Button::new("detail-delete-confirm")
                        .danger()
                        .h(px(24.))
                        .px(px(SPACE_MD))
                        .text_size(crate::theme::font(FONT_XS))
                        .label("删除")
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.delete_task(cx);
                        })),
                )
                .child(
                    Button::new("detail-delete-cancel")
                        .ghost()
                        .h(px(24.))
                        .px(px(SPACE_MD))
                        .text_size(crate::theme::font(FONT_XS))
                        .label("取消")
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.show_delete_confirm = false;
                            cx.notify();
                        })),
                );
            header = header.child(confirm);
        }

        header.into_any_element()
    }

    // ------------------------------------------------------------------
    // 渲染：属性网格
    // ------------------------------------------------------------------

    fn render_properties(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(detail) = self.detail.clone() else {
            return div().into_any_element();
        };
        // N1：任务按引用读；选项源为 Rc，克隆只加引用计数。
        let task = &detail.task;
        let projects = self.projects.clone();

        let priority = task.priority.clamp(0, 5);
        let priority_cell = Self::property_row(
            p,
            "detail-priority",
            "icons/flag.svg",
            "优先级",
            Self::property_value(
                p,
                Some(theme::priority_color(priority)),
                PRIORITY_LABELS[priority as usize].to_string(),
                priority == 0,
            ),
            move |entity, mut menu| {
                for index in 0..6i32 {
                    let entity = entity.clone();
                    menu = menu.item(
                        OrbitMenuItem::new(PRIORITY_LABELS[index as usize])
                            .icon("icons/circle.svg", theme::priority_color(index))
                            .checked(priority == index)
                            .on_click(move |_window, cx| {
                                entity.update(cx, |this, cx| this.set_priority(index, cx));
                            }),
                    );
                }
                menu
            },
            cx,
        );

        let status = task.status.clone();
        let colors = status_colors(p);
        let current_status = status_index(&status);
        let status_cell = Self::property_row(
            p,
            "detail-status",
            "icons/list-todo.svg",
            "状态",
            Self::property_value(
                p,
                Some(colors[current_status]),
                status_label(&status).to_string(),
                false,
            ),
            move |entity, mut menu| {
                for (index, (key, label)) in
                    [("pending", "待办"), ("doing", "进行中"), ("done", "已完成")]
                        .into_iter()
                        .enumerate()
                {
                    let entity = entity.clone();
                    menu = menu.item(
                        OrbitMenuItem::new(label)
                            .icon("icons/circle.svg", colors[index])
                            .checked(current_status == index)
                            .on_click(move |_window, cx| {
                                entity.update(cx, |this, cx| this.set_status(key, cx));
                            }),
                    );
                }
                menu
            },
            cx,
        );

        let project_entries: Vec<(Option<i64>, String, Hsla)> =
            std::iter::once((None, "未分组".to_string(), p.muted))
                .chain(projects.iter().map(|project| {
                    (
                        Some(project.id),
                        project.title.clone(),
                        project_color(&project.hex_color, p.muted),
                    )
                }))
                .collect();
        let current_project = task.project_id;
        let (project_title, project_dot) = project_entries
            .iter()
            .find(|(id, _, _)| *id == current_project)
            .map(|(_, title, color)| (title.clone(), *color))
            .unwrap_or_else(|| ("未分组".to_string(), p.muted));
        let project_cell = Self::property_row(
            p,
            "detail-project",
            "icons/folder.svg",
            "项目",
            Self::property_value(
                p,
                Some(project_dot),
                project_title,
                current_project.is_none(),
            ),
            move |entity, mut menu| {
                for (id, title, color) in project_entries.clone() {
                    let entity = entity.clone();
                    menu = menu.item(
                        OrbitMenuItem::new(title)
                            .icon("icons/circle.svg", color)
                            .checked(current_project == id)
                            .on_click(move |_window, cx| {
                                entity.update(cx, |this, cx| this.set_project(id, cx));
                            }),
                    );
                }
                menu
            },
            cx,
        );

        let due = task.due_date;
        let due_value = if self.clear_date_confirm == Some(true) {
            Self::clear_date_confirm_row(p, "due", true, cx)
        } else {
            Self::property_value(
                p,
                None,
                due.map(crate::date_utils::format_date_time)
                    .unwrap_or_else(|| "未设置".to_string()),
                due.is_none(),
            )
        };
        let due_cell = Self::property_row(
            p,
            "detail-due",
            "icons/calendar.svg",
            "截止",
            due_value,
            move |entity, mut menu| {
                // Tauri `kind="datetime"`：一小时后 / 今晚 22:00 / 明天 09:00 / 下周一 09:00。
                let now = chrono::Local::now().timestamp_millis();
                for option in logic::quick_datetime_options(now) {
                    let entity = entity.clone();
                    let value = option.value;
                    menu = menu.item(
                        OrbitMenuItem::new(option.label)
                            .hint(option.hint)
                            .checked(due == Some(value))
                            .on_click(move |_window, cx| {
                                entity.update(cx, |this, cx| {
                                    this.set_due_date(Some(value), cx);
                                });
                            }),
                    );
                }
                let clear_entity = entity.clone();
                menu = menu.item(OrbitMenuItem::new("清除").on_click(move |_window, cx| {
                    clear_entity.update(cx, |this, cx| {
                        // 清空不可撤销地丢日期：行内二次确认后再写。
                        this.clear_date_confirm = Some(true);
                        cx.notify();
                    });
                }));
                let entity = entity.clone();
                menu = menu.item(OrbitMenuItem::new("自定义…").on_click(move |_window, cx| {
                    entity.update(cx, |this, cx| this.open_date_picker(true, cx));
                }));
                menu
            },
            cx,
        );

        let start = task.start_date;
        let start_value = if self.clear_date_confirm == Some(false) {
            Self::clear_date_confirm_row(p, "start", false, cx)
        } else {
            Self::property_value(
                p,
                None,
                start
                    // 开始日期是日期级字段（本地零点），显示 yyyy-MM-dd（Tauri 同口径）。
                    .map(crate::date_utils::format_ymd)
                    .unwrap_or_else(|| "未设置".to_string()),
                start.is_none(),
            )
        };
        let start_cell = Self::property_row(
            p,
            "detail-start",
            "icons/clock.svg",
            "开始",
            start_value,
            move |entity, mut menu| {
                // Tauri `kind="date"`：日期级字段落本地零点（今天/明天/下周一）。
                let now = chrono::Local::now().timestamp_millis();
                for option in logic::quick_date_options(now) {
                    let entity = entity.clone();
                    let value = option.value;
                    menu = menu.item(
                        OrbitMenuItem::new(option.label)
                            .hint(option.hint)
                            .checked(start == Some(value))
                            .on_click(move |_window, cx| {
                                entity.update(cx, |this, cx| {
                                    this.set_start_date(Some(value), cx);
                                });
                            }),
                    );
                }
                let clear_entity = entity.clone();
                menu = menu.item(OrbitMenuItem::new("清除").on_click(move |_window, cx| {
                    clear_entity.update(cx, |this, cx| {
                        this.clear_date_confirm = Some(false);
                        cx.notify();
                    });
                }));
                let entity = entity.clone();
                menu = menu.item(OrbitMenuItem::new("自定义…").on_click(move |_window, cx| {
                    entity.update(cx, |this, cx| this.open_date_picker(false, cx));
                }));
                menu
            },
            cx,
        );

        let duration = task.duration_minutes;
        let duration_text = format_duration(duration).unwrap_or_else(|| "未设置".to_string());
        let duration_cell = Self::property_row(
            p,
            "detail-duration",
            "icons/timer.svg",
            "时长",
            Self::property_value(p, None, duration_text, duration.is_none()),
            move |entity, mut menu| {
                for (label, value) in duration_options() {
                    let entity = entity.clone();
                    menu = menu.item(
                        OrbitMenuItem::new(label)
                            .checked(duration == value)
                            .on_click(move |_window, cx| {
                                entity.update(cx, |this, cx| this.set_duration(value, cx));
                            }),
                    );
                }
                menu
            },
            cx,
        );

        let progress = task.percent_done;
        let progress_text = if progress > 0.0 {
            format!("{}%", progress.round() as i32)
        } else {
            "—".to_string()
        };
        let progress_cell = Self::property_row_readonly(
            p,
            "icons/percent.svg",
            "进度",
            Self::property_value(p, None, progress_text, progress <= 0.0),
        );

        let done_at = task.done_at;
        let done_text = done_at
            .map(crate::date_utils::format_date_time)
            .unwrap_or_else(|| "—".to_string());
        let finished_cell = Self::property_row_readonly(
            p,
            "icons/check.svg",
            "完成时间",
            Self::property_value(p, None, done_text, done_at.is_none()),
        );

        let repeat_text = repeat_summary(task).unwrap_or_else(|| "不重复".to_string());
        let repeat_muted = task.repeat_mode == 0;
        let repeat_mode = task.repeat_mode;
        // 菜单构建闭包要求 'static：只拷贝小字段，不整包 clone。
        let repeat_weekdays = task.repeat_weekdays;
        let repeat_editor_draft = RepeatDraft::from_task(task);
        let mut repeat_value = div()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(SPACE_SM))
            .min_w_0()
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(crate::theme::font(13.))
                    .font_weight(if repeat_muted {
                        FontWeight::NORMAL
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if repeat_muted { p.muted } else { p.ink })
                    .child(repeat_text),
            );
        let repeat_preview_input = logic::RepeatLabelInput {
            mode: task.repeat_mode,
            after: task.repeat_after,
            weekdays: task.repeat_weekdays,
            end_type: task.repeat_end_type,
            end_param: task.repeat_end_param,
            from_done: task.repeat_from_done,
            month_mode: task.repeat_month_mode,
            nth_week: task.repeat_nth_week,
        };
        if let Some(next) = logic::next_repeat_preview(
            repeat_preview_input,
            task.due_date,
            chrono::Local::now().timestamp_millis(),
        ) {
            repeat_value = repeat_value.child(
                div()
                    .flex_shrink_0()
                    .px(px(SPACE_SM))
                    .py(px(1.))
                    .rounded(px(crate::theme::radius_control()))
                    .bg(p.accent_soft())
                    .text_size(crate::theme::font(10.))
                    .text_color(p.accent)
                    .child(format!("下次 {next}")),
            );
        }
        let repeat_cell = Self::property_row(
            p,
            "detail-repeat",
            "icons/repeat.svg",
            "重复",
            repeat_value.into_any_element(),
            move |entity, mut menu| {
                for (mode, label) in [
                    (0, "不重复"),
                    (1, "每天"),
                    (2, "每周"),
                    (3, "每月"),
                    (4, "每年"),
                ] {
                    let entity = entity.clone();
                    menu = menu.item(
                        OrbitMenuItem::new(label)
                            .checked(repeat_mode == mode)
                            .on_click(move |_window, cx| {
                                entity.update(cx, |this, cx| {
                                    this.set_repeat(mode, 1, if mode == 2 { 1 } else { 0 }, cx)
                                });
                            }),
                    );
                }
                menu = menu.item(OrbitMenuItem::separator());
                for (bit, label) in [
                    (1, "每周一"),
                    (2, "每周二"),
                    (4, "每周三"),
                    (8, "每周四"),
                    (16, "每周五"),
                    (32, "每周六"),
                    (64, "每周日"),
                ] {
                    let entity = entity.clone();
                    menu = menu.item(
                        OrbitMenuItem::new(label)
                            .checked(repeat_mode == 2 && repeat_weekdays == bit)
                            .on_click(move |_window, cx| {
                                entity.update(cx, |this, cx| this.set_repeat(2, 1, bit, cx));
                            }),
                    );
                }
                menu = menu.item(OrbitMenuItem::separator());
                let entity = entity.clone();
                menu = menu.item(OrbitMenuItem::new("完整规则…").on_click(move |window, cx| {
                    entity.update(cx, |this, cx| {
                        this.repeat_open = true;
                        let editor = this.repeat_editor.clone();
                        editor.update(cx, |editor, cx| {
                            editor.set_draft(repeat_editor_draft, window, cx)
                        });
                        cx.notify();
                    });
                }));
                menu
            },
            cx,
        );

        let cells: Vec<AnyElement> = vec![
            priority_cell,
            status_cell,
            project_cell,
            duration_cell,
            due_cell,
            start_cell,
            progress_cell,
            finished_cell,
            repeat_cell,
        ];
        let mut grid = div().flex().flex_col().gap(px(2.));
        // 行内清日期确认（「确认清除？取消/清除」）需要整行宽度，弹出期间退回单列。
        if self.panel_wide && self.clear_date_confirm.is_none() {
            // 宽面板两列网格（语义成对）：优先级/状态、项目/时长、截止/开始、
            // 进度/完成时间；末尾「重复」含「下次」徽标，独占整行避免挤压截断。
            let mut cells = cells.into_iter();
            while let Some(left) = cells.next() {
                let row = match cells.next() {
                    Some(right) => div()
                        .flex()
                        .items_center()
                        .gap(px(SPACE_XL))
                        .child(div().flex_1().min_w_0().child(left))
                        .child(div().flex_1().min_w_0().child(right)),
                    None => div()
                        .flex()
                        .items_center()
                        .child(div().flex_1().min_w_0().child(left)),
                };
                grid = grid.child(row);
            }
        } else {
            grid = grid.children(cells);
        }

        Self::section_card(p)
            // 属性卡内边距收一档（12→8）：行 hover 浅底更贴近卡片边缘，信息密度更高。
            .p(px(SPACE_MD))
            .child(grid)
            .when(self.repeat_open, |card| {
                card.child(self.repeat_editor.clone())
            })
            .into_any_element()
    }

    // ------------------------------------------------------------------
    // 渲染：描述
    // ------------------------------------------------------------------

    fn render_description(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(detail) = self.detail.clone() else {
            return div().into_any_element();
        };
        let description = detail.task.description.as_deref().unwrap_or_default();
        // 纯展示的 StyledText 不可选中；提供一键复制原文作为兜底（P2 打磨项）。
        // 复制文本在点击时才从最新详情取，避免每帧为按钮克隆整段描述。
        let copy_trailing = (!description.trim().is_empty() && !self.desc_editing).then(|| {
            widgets::icon_button(p, "detail-desc-copy", widgets::icons::COPY, 24., false)
                .aria_label("复制描述")
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    if let Some(text) = this
                        .detail
                        .as_ref()
                        .and_then(|detail| detail.task.description.as_deref())
                    {
                        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                            text.to_string(),
                        ));
                    }
                }))
                .into_any_element()
        });
        let mut section = Self::section_card(p).child(Self::section_header(
            p,
            "icons/square-pen.svg",
            "描述",
            copy_trailing,
        ));

        if self.desc_editing {
            if let Some(state) = self.desc_input.clone() {
                let draft_count = state.read(cx).value().chars().count();
                section = section
                    .child(
                        div()
                            .relative()
                            .rounded(px(crate::theme::radius_control()))
                            .border_1()
                            .border_color(p.stroke)
                            .bg(p.control)
                            .p(px(SPACE_SM))
                            .child(crate::ui::field::control_edge(p))
                            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                                if event.keystroke.key == "escape" {
                                    this.cancel_desc_edit(cx);
                                    cx.stop_propagation();
                                }
                            }))
                            .child(
                                Textarea::new(&state)
                                    .appearance(false)
                                    .bordered(false)
                                    .text_size(crate::theme::font(13.))
                                    .h(px(96.)),
                            ),
                    )
                    .child(
                        div()
                            .mt(px(SPACE_XS))
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(crate::theme::font(11.))
                            .text_color(p.muted)
                            .child("Ctrl+Enter 保存 · Esc 取消并还原")
                            .child(format!("{draft_count}/{}", logic::DESCRIPTION_MAX_CHARS)),
                    );
            }
        } else if description.trim().is_empty() {
            section = section.child(
                div()
                    .id("detail-desc-empty")
                    .role(Role::Button)
                    .aria_label("添加描述")
                    .tab_index(0)
                    .flex()
                    .items_center()
                    .gap(px(SPACE_SM))
                    .h(px(32.))
                    .px(px(SPACE_SM))
                    .mx(px(-SPACE_SM))
                    .rounded(px(crate::theme::radius_control()))
                    .cursor_pointer()
                    .text_size(crate::theme::font(13.))
                    .text_color(p.faint)
                    .hover(move |style| style.bg(p.on_card(p.hover_strong)).text_color(p.ink))
                    .focus_visible(move |style| {
                        style
                            .bg(p.on_card(p.hover_strong))
                            .text_color(p.ink)
                            .shadow(motion::focus_ring(p.accent))
                    })
                    .child(widgets::glyph("icons/plus.svg", 13.))
                    .child("添加描述")
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.begin_desc_edit(window, cx);
                    }))
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                            cx.stop_propagation();
                            this.begin_desc_edit(window, cx);
                        }
                    })),
            );
        } else {
            // 外层 relative 承托 paint 期坐标探针：描述区溢出且有悬停时，
            // 根级预览浮层按该左上角窗口坐标贴左侧弹出（Tauri 同口径）。
            let bounds_cell = self.desc_bounds.clone();
            section = section.child(
                div()
                    .relative()
                    .child(
                        div()
                            .id("detail-desc")
                            .role(Role::Button)
                            .aria_label("点击编辑描述（支持 Markdown）")
                            .tab_index(0)
                            .cursor_pointer()
                            .rounded(px(crate::theme::radius_control()))
                            // 负外边距抵消内边距：正文仍贴齐分区标题左缘，hover 浅底向外扩一档。
                            .mx(px(-SPACE_XS))
                            .px(px(SPACE_XS))
                            .py(px(SPACE_XS))
                            .max_h(px(256.))
                            .track_scroll(&self.desc_scroll)
                            .overflow_y_scroll()
                            .hover(move |style| style.bg(p.on_card(p.hover_strong)))
                            .focus_visible(move |style| {
                                style
                                    .bg(p.on_card(p.hover_strong))
                                    .shadow(motion::focus_ring(p.accent))
                            })
                            .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
                                if *hovered {
                                    this.schedule_desc_preview(cx);
                                } else {
                                    this.cancel_desc_preview(cx);
                                }
                            }))
                            .child(crate::views::markdown::render_markdown(description, p, 13.))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.begin_desc_edit(window, cx);
                            }))
                            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                                if event.keystroke.key == "enter" || event.keystroke.key == "space"
                                {
                                    this.begin_desc_edit(window, cx);
                                    cx.stop_propagation();
                                }
                            })),
                    )
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, _, _| {
                                bounds_cell.set(Some((
                                    f32::from(bounds.origin.x),
                                    f32::from(bounds.origin.y),
                                )));
                            },
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_0(),
                    ),
            );
        }

        section.into_any_element()
    }

    // ------------------------------------------------------------------
    // 渲染：子任务
    // ------------------------------------------------------------------

    fn render_subtasks(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(detail) = self.detail.clone() else {
            return div().into_any_element();
        };
        let done_count = detail.subtasks.iter().filter(|item| item.done != 0).count();
        let total = detail.subtasks.len();
        let badge = widgets::count_pill(p, format!("{done_count}/{total}")).into_any_element();
        let mut section = Self::section_card(p).child(Self::section_header(
            p,
            "icons/list-todo.svg",
            "子任务",
            Some(badge),
        ));

        let mut list = div().flex().flex_col().gap(px(2.));
        for row in logic::flatten_subtask_tree(&detail.subtasks) {
            let subtask = &detail.subtasks[row.index];
            let done = subtask.done != 0;
            let depth = row.depth;
            let subtask_id = subtask.id;
            let child_uuid = subtask.uuid.clone();
            let child_title = subtask.title.clone();
            // 与详情头/列表同款勾选框（16px 档）：未完成描边、完成主蓝实底白勾。
            let checkbox = widgets::checkbox_sized(p, done, p.stroke_strong, 16.)
                .id(SharedString::from(format!("subtask-check-{subtask_id}")))
                .flex_shrink_0()
                .cursor_pointer()
                .role(Role::CheckBox)
                .aria_toggled(done.into())
                .aria_label("完成子任务")
                .tab_index(0)
                .focus_visible(move |style| style.shadow(motion::focus_ring(p.accent)))
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.set_subtask_done(subtask_id, !done, cx);
                }));
            let mut label = div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(crate::theme::font(FONT_SM))
                .text_color(if done { p.muted } else { p.ink })
                .child(subtask.title.clone());
            if done {
                label = label.line_through();
            }
            list = list.child(
                div()
                    .group(SharedString::from(format!("sub-row-{subtask_id}")))
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .pl(px(depth as f32 * 14.0 + 4.0))
                    .pr(px(SPACE_XS))
                    .py(px(3.))
                    .rounded(px(crate::theme::radius_control()))
                    .hover(move |style| style.bg(p.hover))
                    .child(checkbox)
                    .child(label)
                    .when(depth > 0, |row| {
                        row.child(
                            widgets::icon_button(
                                p,
                                ("sub-lift", subtask_id as usize),
                                "icons/corner-up-left.svg",
                                20.,
                                false,
                            )
                            .aria_label("提到顶层")
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, _window, cx| {
                                    this.lift_subtask(subtask_id, cx)
                                },
                            )),
                        )
                    })
                    .child(
                        widgets::icon_button(
                            p,
                            ("sub-add-child", subtask_id as usize),
                            "icons/plus.svg",
                            20.,
                            false,
                        )
                        .aria_label("添加子任务")
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, window, cx| {
                                this.subtask_parent =
                                    Some((child_uuid.clone(), child_title.clone()));
                                let handle = this.subtask_input.read(cx).focus_handle(cx);
                                window.focus(&handle, cx);
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        widgets::icon_button(
                            p,
                            ("sub-promote", subtask_id as usize),
                            "icons/arrow-up.svg",
                            20.,
                            false,
                        )
                        .aria_label("升级为独立任务")
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.promote_subtask(subtask_id, cx)
                            },
                        )),
                    )
                    .child(self.delete_action(
                        p,
                        DetailDeleteKind::SubTask(subtask_id),
                        "sub-delete",
                        widgets::icons::TRASH,
                        Some(SharedString::from(format!("sub-row-{subtask_id}"))),
                        Some({
                            let child_count = detail
                                .subtasks
                                .iter()
                                .filter(|child| {
                                    child.parent_uuid.as_deref() == Some(subtask.uuid.as_str())
                                })
                                .count();
                            if child_count > 0 {
                                format!("其下 {child_count} 个子任务一并删除，无法恢复").into()
                            } else {
                                SharedString::from("删除后无法恢复")
                            }
                        }),
                        move |this, cx| this.delete_subtask(subtask_id, cx),
                        cx,
                    )),
            );
        }
        section = section.child(list);

        let mut add_row = div()
            .flex()
            .items_center()
            .gap(px(SPACE_SM))
            .px(px(SPACE_SM))
            .py(px(2.))
            .rounded(px(crate::theme::radius_control()))
            .border_1()
            .border_color(p.stroke);
        if let Some((_, parent_title)) = &self.subtask_parent {
            add_row = add_row.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .h(px(18.))
                    .px(px(6.))
                    .rounded(px(crate::theme::radius_pill()))
                    .bg(p.accent_soft())
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.accent)
                    .child(format!("为「{parent_title}」添加子级"))
                    .child(
                        div()
                            .id("subtask-parent-clear")
                            .rounded(px(crate::theme::radius_pill()))
                            .cursor_pointer()
                            .hover(move |style| style.bg(p.hover))
                            .child(widgets::glyph("icons/x.svg", 10.))
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.subtask_parent = None;
                                cx.notify();
                            })),
                    ),
            );
        }
        add_row = add_row
            .child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child(widgets::glyph("icons/plus.svg", 13.)),
            )
            .child(
                crate::ui::field::input(&self.subtask_input)
                    .appearance(false)
                    .bordered(false)
                    .text_size(crate::theme::font(13.))
                    .h(px(26.)),
            );
        section = section.child(add_row);

        section.into_any_element()
    }

    // ------------------------------------------------------------------
    // 渲染：标签
    // ------------------------------------------------------------------

    fn render_labels(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(detail) = self.detail.clone() else {
            return div().into_any_element();
        };
        let all_labels = self.labels.clone();
        let attached: Vec<(i64, String, Hsla)> = detail
            .labels
            .iter()
            .map(|item| {
                (
                    item.task_label_id,
                    item.label.title.clone(),
                    project_color(&item.label.hex_color, p.muted),
                )
            })
            .collect();

        let mut section =
            Self::section_card(p).child(Self::section_header(p, "icons/tag.svg", "标签", None));

        let mut chips = div().flex().flex_wrap().items_center().gap(px(SPACE_SM));
        for (task_label_id, title, color) in attached.clone() {
            // 与列表行内标签 chip 同款：项目色浅底 + 深字，高度统一 22，右侧 × 只在行内。
            chips = chips.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_XS))
                    .h(px(22.))
                    .pl(px(SPACE_MD))
                    .pr(px(2.))
                    .rounded(px(crate::theme::radius_chip()))
                    .bg(p.tag_bg(color))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.tag_fg(color))
                            .child(title.clone()),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("chip-remove-{task_label_id}")))
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(16.))
                            .rounded(px(crate::theme::radius_chip()))
                            .cursor_pointer()
                            .text_color(p.tag_fg(color))
                            .hover(move |style| style.bg(p.hover_strong).text_color(p.ink))
                            .child(widgets::glyph("icons/x.svg", 10.))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.detach_label(task_label_id, cx);
                            })),
                    ),
            );
        }
        {
            let entity = cx.entity();
            let labels_for_menu = all_labels.clone();
            let detail_for_menu = detail.clone();
            // N7：标签菜单点击时才构建（此前每帧遍历全部标签并克隆条目）。
            chips = chips.child(Self::menu_button_lazy(
                Button::new("detail-add-label")
                    .outline()
                    .h(px(24.))
                    .px(px(SPACE_SM))
                    .text_size(crate::theme::font(FONT_XS))
                    .label("+ 标签"),
                MenuAlign::Start,
                move || {
                    let mut menu = MenuItems::default();
                    for label in labels_for_menu.iter().cloned() {
                        let entity = entity.clone();
                        let task_label_id = detail_for_menu
                            .labels
                            .iter()
                            .find(|item| item.label.id == label.id)
                            .map(|item| item.task_label_id);
                        menu = menu.item(
                            OrbitMenuItem::new(label.title.clone())
                                .icon(
                                    "icons/circle.svg",
                                    project_color(&label.hex_color, hsla(0x000000).opacity(0.4)),
                                )
                                .checked(task_label_id.is_some())
                                .on_click(move |_window, cx| {
                                    entity.update(cx, |this, cx| {
                                        if let Some(task_label_id) = task_label_id {
                                            this.detach_label(task_label_id, cx);
                                        } else {
                                            this.attach_label(label.id, cx);
                                        }
                                    });
                                }),
                        );
                    }
                    menu.into_vec()
                },
                cx,
            ));
        }
        section = section.child(chips);
        // 新建标签输入与「子任务」添加行同款：整行描边输入框 + 尾部回车提示，
        // 不再是一条 200px 孤立小框旁边飘一句说明。
        section = section.child(
            div()
                .mt(px(SPACE_SM))
                .flex()
                .items_center()
                .gap(px(SPACE_SM))
                .px(px(SPACE_SM))
                .py(px(2.))
                .rounded(px(crate::theme::radius_control()))
                .border_1()
                .border_color(p.stroke)
                .child(widgets::icon("icons/tag.svg", 12., p.muted))
                .child(
                    div().flex_1().min_w_0().child(
                        crate::ui::field::input(&self.new_label)
                            .appearance(false)
                            .bordered(false)
                            .text_size(crate::theme::font(FONT_XS))
                            .h(px(26.)),
                    ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.faint)
                        .child(if self.new_label_busy {
                            "添加中…"
                        } else {
                            "回车创建"
                        }),
                ),
        );
        section.into_any_element()
    }

    // ------------------------------------------------------------------
    // 渲染：提醒 / 关联 / 评论 / 活动（均接通 core 写路径）
    // ------------------------------------------------------------------

    fn render_meta_sections(
        &mut self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(detail) = self.detail.clone() else {
            return div().into_any_element();
        };
        let now_ms = chrono::Local::now().timestamp_millis();
        // Tauri 提醒行：重复任务的多条提醒都带重复规则徽标（看不出适用周期的歧义）。
        let repeat_text = repeat_summary(&detail.task);

        // 提醒：快捷档（1 小时后 / 今晚 18:00 / 明早 09:00）+ 每条可编辑/删。
        // 编辑态=删旧建新（core 无 update 路径，Tauri 04 §3.4 同口径），时间/持续开关/
        // 间隔档都在行内改；删除走行内二次确认（与附件行同款）。
        let reminder_menu = {
            let entity = cx.entity();
            let detail_for_menu = detail.clone();
            let menu_palette = *p;
            crate::ui::tooltip::trigger(
                "tip-add-reminder",
                "添加提醒",
                Self::menu_button_lazy(
                    Button::new("add-reminder")
                        .ghost()
                        .compact()
                        .rounded(px(crate::theme::radius_control()))
                        .icon(widgets::icon(widgets::icons::PLUS, 13., p.muted)),
                    MenuAlign::End,
                    move || {
                        reminder_menu_items(entity.clone(), &detail_for_menu.task, &menu_palette)
                    },
                    cx,
                ),
                cx,
            )
            .into_any_element()
        };

        let mut reminders = Self::section_card(p).child(Self::section_header(
            p,
            "icons/bell.svg",
            "提醒",
            Some(reminder_menu),
        ));
        if detail.reminders.is_empty() && self.reminder_edit.is_none() {
            reminders = reminders.child(Self::muted_hint(p, "无提醒"));
        }
        if !detail.reminders.is_empty() {
            reminders = reminders.child(div());
        }
        for reminder in &detail.reminders {
            let id = reminder.id;
            let remind_at = reminder.remind_at;
            let is_constant = reminder.is_constant;
            let interval_ms = reminder.constant_interval_ms;
            if self.reminder_edit == Some(id) {
                reminders = reminders.child(self.reminder_editor(p, id, window, cx));
                continue;
            }
            if self.reminder_confirm == Some(id) {
                reminders = reminders.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(SPACE_SM))
                        .py(px(2.))
                        .child(
                            div()
                                .flex_1()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.ink)
                                .child(format!(
                                    "删除 {} 的提醒？",
                                    crate::date_utils::format_date_time(remind_at)
                                )),
                        )
                        .child(
                            widgets::button(
                                p,
                                ("reminder-confirm-cancel", id as usize),
                                "取消",
                                ButtonKind::Ghost,
                            )
                            .h(px(22.))
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, _, cx| {
                                    this.reminder_confirm = None;
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            widgets::button(
                                p,
                                ("reminder-confirm-delete", id as usize),
                                "删除",
                                ButtonKind::Danger,
                            )
                            .h(px(22.))
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, _, cx| {
                                    this.reminder_confirm = None;
                                    this.delete_reminder(id, cx);
                                },
                            )),
                        ),
                );
                continue;
            }
            let fired = detail.task.done == 0 && remind_at <= now_ms;
            let mut row = div()
                .group(SharedString::from(format!("reminder-row-{id}")))
                .flex()
                .items_center()
                .gap(px(SPACE_SM))
                .py(px(2.))
                .child(widgets::icon(
                    "icons/bell.svg",
                    12.,
                    if fired { p.danger } else { p.muted },
                ))
                .child(
                    div()
                        .id(("edit-reminder", id as usize))
                        .role(Role::Button)
                        .aria_label(SharedString::from(format!(
                            "编辑提醒 {}",
                            crate::date_utils::format_date_time(remind_at)
                        )))
                        .tab_index(0)
                        .flex_1()
                        .min_w_0()
                        .text_size(crate::theme::font(12.))
                        .text_color(if fired { p.danger } else { p.ink })
                        .rounded(px(crate::theme::radius_control()))
                        .focus_visible(move |style| style.bg(p.hover))
                        .child(crate::date_utils::format_date_time(remind_at))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.begin_reminder_edit(id, remind_at, is_constant, interval_ms, cx)
                        })),
                );
            if is_constant != 0 {
                row = row.child(
                    div()
                        .id(("toggle-reminder-constant", id as usize))
                        .role(Role::Button)
                        .aria_label("持续提醒")
                        .aria_toggled(true.into())
                        .tab_index(0)
                        .px(px(6.))
                        .py(px(1.))
                        .rounded(px(crate::theme::radius_control()))
                        .bg(p.control)
                        .text_size(crate::theme::font(10.))
                        .text_color(p.warn)
                        .focus_visible(move |style| style.bg(p.hover))
                        .child(format!("持续 · {}", format_constant_interval(interval_ms)))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.toggle_reminder_constant(
                                id,
                                remind_at,
                                is_constant,
                                interval_ms,
                                cx,
                            )
                        })),
                );
            }
            if let Some(repeat) = &repeat_text {
                row = row.child(
                    div()
                        .px(px(6.))
                        .py(px(1.))
                        .rounded(px(crate::theme::radius_control()))
                        .bg(p.accent_soft())
                        .text_size(crate::theme::font(10.))
                        .text_color(p.accent)
                        .child(repeat.clone()),
                );
            }
            row = row.child(
                div()
                    .opacity(0.)
                    .group_hover(SharedString::from(format!("reminder-row-{id}")), |style| {
                        style.opacity(1.)
                    })
                    .child(
                        widgets::icon_button(
                            p,
                            ("del-reminder", id as usize),
                            widgets::icons::TRASH,
                            20.,
                            false,
                        )
                        .aria_label("删除提醒")
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.reminder_confirm = Some(id);
                                cx.notify();
                            },
                        )),
                    ),
            );
            reminders = reminders.child(row);
        }

        // 关联：点「添加关联」弹搜索浮层（与 Tauri RelationsSection 同口径：
        // 输入防抖搜任务、点选即建关联；R90 起支持 ↑↓/Enter/Esc 键盘闭环）；
        // 已关联任务从候选里剔除。
        let picker_rows = self.relation_candidates();
        let picker_highlight = self
            .relation_highlight
            .min(picker_rows.len().saturating_sub(1));
        let picker_error = self.relation_error.clone();
        let picker_empty = self.relation_input.read(cx).value().trim().is_empty();
        let picker_loading = self.relation_loading;
        let relation_menu = {
            // 浮层内容按 ElementId 持久化在 PopoverState 里，闭包必须 'static，
            // 因此调色板按值捕获（Palette 为 Copy）。
            let picker_palette = *p;
            let relation_input = self.relation_input.clone();
            let picker_entity = cx.entity();
            let relation_scroll = self.relation_scroll.clone();
            let picker_entity_id = picker_entity.entity_id();
            Popover::new("relation-picker")
                .open(self.relation_open)
                .on_open_change(cx.listener(|this, open: &bool, window, cx| {
                    this.set_relation_open(*open, window, cx)
                }))
                .trigger(crate::ui::tooltip::trigger(
                    "tip-add-relation",
                    "关联任务",
                    Button::new("add-relation")
                        .ghost()
                        .compact()
                        .rounded(px(crate::theme::radius_control()))
                        .icon(widgets::icon(widgets::icons::PLUS, 13., p.muted)),
                    cx,
                ))
                .content(move |_state, _window, _cx| {
                    let mut body = div().flex().flex_col().gap(px(SPACE_XS)).w(px(288.));
                    body = body.child(
                        div()
                            .h(px(28.))
                            .flex()
                            .items_center()
                            .px(px(SPACE_SM))
                            .rounded(px(crate::theme::radius_control()))
                            .border_1()
                            .border_color(picker_palette.stroke)
                            .child(
                                div().flex_1().min_w_0().child(
                                    crate::ui::field::input(&relation_input)
                                        .appearance(false)
                                        .bordered(false),
                                ),
                            ),
                    );
                    let mut list = div()
                        .max_h(px(RELATION_VIEWPORT_HEIGHT))
                        .flex()
                        .flex_col()
                        .gap(px(RELATION_ROW_GAP))
                        .id("relation-picker-list")
                        .track_scroll(&relation_scroll)
                        .overflow_y_scroll();
                    if picker_empty {
                        list = list.child(Self::muted_hint(&picker_palette, "输入关键词搜索任务"));
                    } else if picker_loading {
                        list = list.child(
                            crate::ui::spinner::spinner_text(&picker_palette, "搜索中…")
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(picker_palette.faint),
                        );
                    } else if let Some(error) = picker_error.clone() {
                        list = list.child(
                            div()
                                .px(px(SPACE_SM))
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(picker_palette.danger)
                                .child(error),
                        );
                    } else if picker_rows.is_empty() {
                        list = list.child(Self::muted_hint(&picker_palette, "没有可关联的任务"));
                    }
                    for (index, (id, title, done)) in picker_rows.iter().enumerate() {
                        let entity = picker_entity.clone();
                        let row_palette = picker_palette;
                        let id = *id;
                        let highlighted = index == picker_highlight;
                        let title: SharedString = title.clone().into();
                        list = list.child(
                            div()
                                .id(("relation-candidate", id as usize))
                                .h(px(RELATION_ROW_HEIGHT))
                                .flex()
                                .items_center()
                                .gap(px(SPACE_SM))
                                .px(px(SPACE_SM))
                                .rounded(px(crate::theme::radius_control()))
                                .cursor_pointer()
                                .when(highlighted, |row| row.bg(row_palette.accent_soft()))
                                .hover(move |style| style.bg(row_palette.hover))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(crate::theme::font(13.))
                                        .text_color(row_palette.ink)
                                        .child(title),
                                )
                                .when(*done, |row| {
                                    row.child(
                                        div()
                                            .text_size(crate::theme::font(11.))
                                            .text_color(row_palette.faint)
                                            .child("已完成"),
                                    )
                                })
                                .on_click(move |_, window: &mut Window, cx: &mut App| {
                                    entity.update(cx, |this, cx| this.add_relation(id, window, cx));
                                }),
                        );
                    }
                    body.child(crate::ui::scrollbar::scrolled(
                        &relation_scroll,
                        crate::ui::smooth_scroll::glide_key("detail-relation-picker"),
                        picker_palette.dark,
                        picker_entity_id,
                        "relation-picker-scrollbar",
                        list,
                    ))
                })
                .into_any_element()
        };

        let mut relations = Self::section_card(p).child(Self::section_header(
            p,
            "icons/link.svg",
            "关联",
            Some(relation_menu),
        ));
        if detail.relations.is_empty() {
            relations = relations.child(Self::muted_hint(p, "无关联任务"));
        }
        for relation in &detail.relations {
            let id = relation.id;
            let other_id = relation.other_task_id;
            let type_label = relation_type_label(&relation.relation_type);
            let title = self
                .relation_titles
                .iter()
                .find(|(other_id, _)| *other_id == relation.other_task_id)
                .map(|(_, title)| title.clone())
                .unwrap_or_else(|| format!("#{}", relation.other_task_id));
            let relation_note: SharedString = format!("与「{title}」双向解除").into();
            relations = relations.child(
                div()
                    .group(SharedString::from(format!("relation-row-{id}")))
                    .flex()
                    .items_center()
                    .gap(px(SPACE_SM))
                    .py(px(2.))
                    .child(widgets::icon("icons/link.svg", 12., p.muted))
                    .child(
                        div()
                            .text_size(crate::theme::font(11.))
                            .text_color(p.muted)
                            .child(type_label),
                    )
                    .child(
                        div()
                            .id(("relation-open", id as usize))
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .cursor_pointer()
                            .text_size(crate::theme::font(12.))
                            .text_color(p.ink)
                            .hover(move |style| style.text_color(p.accent))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                let _ = this
                                    .app
                                    .update(cx, |app, cx| app.reveal_task(other_id, window, cx));
                            }))
                            .child(title),
                    )
                    .child(self.delete_action(
                        p,
                        DetailDeleteKind::Relation(id),
                        "del-relation",
                        widgets::icons::X,
                        Some(SharedString::from(format!("relation-row-{id}"))),
                        Some(relation_note),
                        move |this, cx| this.delete_relation(id, cx),
                        cx,
                    )),
            );
        }

        let mut comments = Self::section_card(p).child(Self::section_header(
            p,
            "icons/message-square.svg",
            "评论",
            None,
        ));
        if detail.comments.is_empty() {
            comments = comments.child(Self::muted_hint(p, "还没有评论"));
        }
        for comment in &detail.comments {
            let id = comment.id;
            comments = comments.child(
                div()
                    .group(SharedString::from(format!("comment-row-{id}")))
                    .flex()
                    .items_start()
                    .gap(px(SPACE_SM))
                    .py(px(SPACE_XS))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(crate::theme::font(13.))
                                    .text_color(p.ink)
                                    .child(comment.content.clone()),
                            )
                            .child(
                                div()
                                    .text_size(crate::theme::font(11.))
                                    .text_color(p.muted)
                                    .child(relative_time(comment.created_at)),
                            ),
                    )
                    .child(self.delete_action(
                        p,
                        DetailDeleteKind::Comment(id),
                        "del-comment",
                        widgets::icons::TRASH,
                        Some(SharedString::from(format!("comment-row-{id}"))),
                        Some({
                            let preview: String = comment.content.chars().take(20).collect();
                            let ellipsis = if comment.content.chars().count() > 20 {
                                "…"
                            } else {
                                ""
                            };
                            format!("删除「{preview}{ellipsis}」，无法恢复").into()
                        }),
                        move |this, cx| this.delete_comment(id, cx),
                        cx,
                    )),
            );
        }
        if self.comment_composing {
            comments = comments.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_XS))
                    .mt(px(SPACE_XS))
                    .child(
                        div()
                            .rounded(px(crate::theme::radius_control()))
                            .border_1()
                            .border_color(p.stroke)
                            .bg(p.control)
                            .p(px(SPACE_SM))
                            .child(
                                Textarea::new(&self.comment_input)
                                    .appearance(false)
                                    .bordered(false)
                                    .text_size(crate::theme::font(13.))
                                    .h(px(64.)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(crate::theme::font(11.))
                                    .text_color(p.muted)
                                    .child("Ctrl+Enter 发送 · Esc 取消"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(SPACE_SM))
                                    .child(
                                        widgets::button(
                                            p,
                                            "comment-cancel",
                                            "取消",
                                            ButtonKind::Secondary,
                                        )
                                        .h(px(28.))
                                        .on_click(
                                            cx.listener(|this, _: &ClickEvent, window, cx| {
                                                this.collapse_comment(window, cx)
                                            }),
                                        ),
                                    )
                                    .child(
                                        if self.comment_sending {
                                            widgets::button_busy(
                                                p,
                                                "comment-submit",
                                                "提交评论",
                                                "提交中…",
                                                true,
                                                ButtonKind::Ghost,
                                            )
                                        } else {
                                            widgets::button(
                                                p,
                                                "comment-submit",
                                                "提交评论",
                                                ButtonKind::Ghost,
                                            )
                                        }
                                        .h(px(28.))
                                        .on_click(
                                            cx.listener(|this, _: &ClickEvent, window, cx| {
                                                this.submit_comment(window, cx)
                                            }),
                                        ),
                                    ),
                            ),
                    )
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        if event.keystroke.key == "escape" {
                            cx.stop_propagation();
                            this.collapse_comment(window, cx);
                        } else if event.keystroke.key == "enter"
                            && event.keystroke.modifiers.control
                        {
                            this.submit_comment(window, cx);
                            cx.stop_propagation();
                        }
                    })),
            );
        } else {
            comments = comments.child(
                div()
                    .id("comment-compose-open")
                    .role(Role::Button)
                    .aria_label("添加评论")
                    .tab_index(0)
                    .mt(px(SPACE_XS))
                    .flex()
                    .items_center()
                    .h(px(36.))
                    .px(px(SPACE_SM))
                    .rounded(px(crate::theme::radius_control()))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.control)
                    .cursor_pointer()
                    .text_size(crate::theme::font(13.))
                    .text_color(p.muted)
                    .hover(move |style| style.bg(p.hover).text_color(p.ink))
                    .focus_visible(move |style| style.border_color(p.accent))
                    .child("添加评论")
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.begin_comment_compose(window, cx)
                    }))
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                            cx.stop_propagation();
                            this.begin_comment_compose(window, cx);
                        }
                    })),
            );
        }

        let mut activity = Self::section_card(p).child(Self::section_header(
            p,
            "icons/activity.svg",
            "活动",
            None,
        ));
        if self.activity.is_empty() {
            activity = activity.child(Self::muted_hint(p, "暂无活动记录"));
        }
        for row in &self.activity {
            activity =
                activity.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(SPACE_SM))
                        .py(px(2.))
                        .text_size(crate::theme::font(12.))
                        .child(div().flex_1().min_w_0().text_color(p.muted).child(
                            SharedString::from(logic::describe_activity(&row.action, &row.detail)),
                        ))
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_size(crate::theme::font(11.))
                                .text_color(p.faint)
                                .child(crate::date_utils::format_date_time(row.created_at)),
                        ),
                );
        }
        // 命中档位上限时诚实提示；30 档给「显示更多」，100 档（core clamp 上限）只提示。
        if self.activity.len() >= self.activity_limit {
            let at_max = self.activity_limit >= 100;
            activity = activity.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_SM))
                    .pt(px(2.))
                    .text_size(crate::theme::font(12.))
                    .text_color(p.muted)
                    .child(format!("仅显示最近 {} 条操作", self.activity_limit))
                    .when(!at_max, |row| {
                        row.child(
                            widgets::link_button(p, "activity-more", "显示更多").on_click(
                                cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    this.load_activity_more(cx)
                                }),
                            ),
                        )
                    }),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(SPACE_LG))
            .child(reminders)
            .child(relations)
            .child(comments)
            .child(activity)
            .into_any_element()
    }

    // ------------------------------------------------------------------
    // 渲染：内容主体（loading / error / 完整详情）
    // ------------------------------------------------------------------

    fn render_content(
        &mut self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.loading && self.detail.is_none() {
            let p = *p;
            let loading = div()
                .flex()
                .flex_col()
                .gap(px(SPACE_LG))
                .px(px(SPACE_XL))
                .pt(px(SPACE_LG))
                .w_full()
                .child(skeleton::line(&p, SPACE_XXL * 8., SPACE_LG))
                .child(skeleton::block(&p, SPACE_XXL * 12., SPACE_XXL * 2.))
                .child(skeleton::line(&p, SPACE_XXL * 10., SPACE_MD))
                .child(skeleton::line(&p, SPACE_XXL * 14., SPACE_MD))
                .child(skeleton::line(&p, SPACE_XXL * 7., SPACE_MD));
            return div()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(skeleton::pulse("detail-loading", loading))
                .into_any_element();
        }

        if self.detail.is_none() {
            let error = self
                .error
                .clone()
                .unwrap_or_else(|| "加载任务详情失败".to_string());
            return div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(SPACE_LG))
                .px(px(SPACE_XXL))
                .child(
                    div()
                        .text_size(crate::theme::font(13.))
                        .text_color(p.danger)
                        .child(error),
                )
                .child(
                    Button::new("detail-retry")
                        .primary()
                        .h(px(32.))
                        .px(px(14.))
                        .rounded(px(crate::theme::radius_menu()))
                        .text_size(crate::theme::font(13.))
                        .label("重试")
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.retry(cx);
                        })),
                )
                .into_any_element();
        }

        let mut body = div()
            .id("detail-scroll")
            .flex_1()
            .min_h_0()
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(SPACE_LG))
            .px(px(SPACE_XL))
            .pt(px(SPACE_LG))
            .pb(px(SPACE_XL));

        if let Some(error) = self.error.clone() {
            body = body.child(
                div()
                    .rounded(px(crate::theme::radius_control()))
                    .bg(p.danger.opacity(0.12))
                    .px(px(SPACE_MD))
                    .py(px(SPACE_SM))
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.danger)
                    .child(error),
            );
        }

        body = body.child(self.render_properties(p, cx));
        body = body.child(self.render_description(p, cx));
        body = body.child(self.render_subtasks(p, cx));
        body = body.child(self.render_labels(p, cx));
        body = body.child(self.render_attachments(p, cx));
        body = body.child(self.render_meta_sections(p, window, cx));
        let scrolled = crate::ui::scrollbar::scrolled(
            &self.scroll,
            crate::ui::smooth_scroll::glide_key("detail"),
            p.dark,
            cx.entity().entity_id(),
            "detail-scrollbar",
            body,
        )
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .w_full();
        if crate::theme::reduced_motion() {
            return scrolled.into_any_element();
        }
        let reveal_key = (self.task_id as u64)
            .wrapping_mul(1_000_003)
            .wrapping_add(self.load_seq);
        scrolled
            .with_animation(
                ("detail-reveal", reveal_key),
                // R74：错峰时钟线性（每项局部进度自带 ease-out）。
                Animation::new(motion::duration(Duration::from_millis(
                    motion::REVEAL_TOTAL_MS,
                ))),
                move |element, delta| {
                    let local = motion::reveal_progress_or(delta, 0, false);
                    element
                        .opacity(motion::reveal_opacity(local))
                        .top(px(motion::reveal_offset(local)))
                },
            )
            .into_any_element()
    }

    /// 只渲染面板本体（标题行 + 内容），不铺遮罩。
    ///
    /// 内联模式铺满宿主容器（宽度由 app.rs 的 348px 详情面板决定）；
    /// 独立模式按 `DRAWER_WIDTH` 固定在抽屉右侧。`Render` 与宿主共用本方法。
    pub fn render_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current(cx);
        let header = self.render_header(&p, cx);
        let content = self.render_content(&p, window, cx);
        // 面板实际宽度探针：属性卡按可用宽度在单列/双列间切换（logic::detail_properties_wide）。
        // prepaint 处于绘制阶段，cx.notify 会被丢弃，因此跨档时排到下一帧再通知自身重渲。
        let rendered_wide = self.panel_wide;
        let weak = cx.entity().downgrade();
        let width_probe = move |bounds: Bounds<Pixels>, window: &mut Window, _cx: &mut App| {
            let measured = logic::detail_properties_wide(f32::from(bounds.size.width));
            if measured == rendered_wide {
                return;
            }
            window.on_next_frame(move |_window, cx| {
                let _ = weak.update(cx, |this, cx| {
                    if this.panel_wide != measured {
                        this.panel_wide = measured;
                        cx.notify();
                    }
                });
            });
        };
        let panel = div()
            .h_full()
            .flex()
            .flex_col()
            .bg(p.layer)
            .text_color(p.ink)
            .on_prepaint(width_probe)
            .child(header)
            .child(content);
        let panel = if self.loading && self.detail.is_some() {
            panel.block_mouse_except_scroll()
        } else {
            panel
        };
        if self.inline {
            panel.w_full().into_any_element()
        } else {
            panel
                .relative()
                .w(px(DRAWER_WIDTH))
                .border_l_1()
                .border_color(p.stroke)
                .into_any_element()
        }
    }
}

impl Render for DetailDrawer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
        }

        let panel = self.render_panel(window, cx);
        let lightbox = self
            .preview_image
            .as_ref()
            .map(|(name, image, width, height)| {
                let max_width = 316.0_f32;
                let scale = (max_width / *width as f32)
                    .min(420.0 / *height as f32)
                    .min(1.0);
                let w = (*width as f32 * scale).max(1.0);
                let h = (*height as f32 * scale).max(1.0);
                let name = name.clone();
                div()
                    .id("detail-lightbox")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .bg(Hsla::from(rgb(0x000000)).opacity(0.72))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(SPACE_MD))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, _window, cx| {
                            this.preview_image = None;
                            cx.notify();
                        }),
                    )
                    .child(img(image.clone()).w(px(w)).h(px(h)))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(Hsla::from(rgb(0xFFFFFF)))
                            .child(SharedString::from(name)),
                    )
                    .into_any_element()
            });

        if self.inline {
            let mut root = div()
                .relative()
                .w_full()
                .h_full()
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        this.handle_escape(window, cx);
                    } else if event.keystroke.modifiers.control && event.keystroke.key == "v" {
                        this.paste_clipboard_attachment(cx);
                    }
                }))
                .child(panel);
            if let Some(lightbox) = lightbox {
                root = root.child(lightbox);
            }
            return root.into_any_element();
        }

        // 独立浮层模式：左侧半透明遮罩（点击关闭）+ 右侧固定宽抽屉。
        let mask = div()
            .id("detail-mask")
            .absolute()
            .inset_0()
            .occlude()
            .bg(mask_color())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _window, cx| this.close(cx)),
            );

        let mut root = div()
            .absolute()
            .inset_0()
            .flex()
            .justify_end()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    this.handle_escape(window, cx);
                } else if event.keystroke.modifiers.control && event.keystroke.key == "v" {
                    this.paste_clipboard_attachment(cx);
                }
            }))
            .child(mask)
            .child(panel)
            .child(self.date_picker.clone());
        if let Some(lightbox) = lightbox {
            root = root.child(lightbox);
        }
        root.into_any_element()
    }
}

/// 系统默认程序打开文件（附件预览导出后用；仅 Windows 目标）。
#[cfg(target_os = "windows")]
fn open_path_with_shell(path: &std::path::Path) {
    use std::os::windows::ffi::OsStrExt as _;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let verb: Vec<u16> = "open\0".encode_utf16().collect();
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            wide.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

#[cfg(not(target_os = "windows"))]
fn open_path_with_shell(_path: &std::path::Path) {}
