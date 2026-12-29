//! 设置页共享原语（A4）：分组标题/脚注、68px 设置行、标题列、只读信息行、
//! 分节小标题与空态行。
//!
//! 布局按 Arke `settings_panel/rows.rs` 口径（卡外分组标题 + 卡内 min-h 行 +
//! 左侧 20px 图标列）；设置页各分区不再各自拼装行结构，间距/字号/分隔线
//! 口径集中在这里，后续新增设置项直接复用。

use std::cell::RefCell;

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::Palette;

use super::tokens::{
    FONT_SM, FONT_TINY, FONT_XS, ICON_MD, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XL, SPACE_XS,
    SPACE_XXS,
};
use super::widgets;

/// 行标题列宽。
pub(crate) const LABEL_WIDTH: f32 = 132.0;

/// 14 个设置分区名（顺序与 `SettingsSection::ALL` 一致，搜索分组用）。
pub const SETTINGS_SECTIONS: [&str; 14] = [
    "外观",
    "数据",
    "待办",
    "日历",
    "安全",
    "同步",
    "备份",
    "快捷键",
    "模板",
    "冲突记录",
    "通知",
    "诊断",
    "测试数据",
    "关于",
];

/// 设置搜索目录：`(分区索引, 标题)`；覆盖全部经行原语渲染的固定设置项。
pub const SETTINGS_CATALOG: &[(u8, &str)] = &[
    // 外观
    (0, "主题模式"),
    (0, "字体家族"),
    (0, "字号"),
    (0, "字重"),
    (0, "界面密度"),
    (0, "减弱动态效果"),
    // 数据
    (1, "数据目录"),
    (1, "数据库"),
    (1, "回收站"),
    (1, "开机自启"),
    (1, "平台能力"),
    (1, "附件缓存"),
    (1, "明文导出"),
    (1, "明文风险"),
    (1, "日历导出"),
    (1, "CSV 导入"),
    (1, "数据库维护"),
    (1, "云端孤儿附件"),
    // 待办
    (2, "默认视图"),
    (2, "排序方式"),
    (2, "已完成"),
    (2, "回收站保留"),
    (2, "描述预览"),
    (2, "预览延迟"),
    (2, "持续提醒"),
    (2, "每日摘要"),
    (2, "摘要时刻"),
    (2, "今日摘要预览"),
    // 日历
    (3, "内置节假日"),
    (3, "上次更新"),
    (3, "上次尝试"),
    (3, "连续失败"),
    (3, "更新时机"),
    (3, "按年补写"),
    (3, "补写范围"),
    // 安全
    (4, "主密码"),
    (4, "修改"),
    (4, "清除主密码"),
    (4, "启用加密"),
    (4, "当前密码"),
    (4, "新密码"),
    (4, "确认新密码"),
    // 同步
    (5, "协议"),
    (5, "同步账本"),
    (5, "上次同步"),
    (5, "推送水位线"),
    (5, "拉取水位线"),
    (5, "远端清单"),
    (5, "本机设备"),
    (5, "同步密码"),
    (5, "修改同步密码"),
    (5, "确认"),
    (5, "密钥方案"),
    (5, "密钥包"),
    (5, "云端重加密"),
    (5, "服务器"),
    (5, "存储桶"),
    (5, "区域"),
    (5, "用户名"),
    (5, "密码"),
    (5, "根路径"),
    (5, "间隔(分钟)"),
    (5, "自动同步"),
    (5, "随改同步"),
    (5, "退出时同步"),
    (5, "超时(秒)"),
    (5, "跳过 TLS 校验"),
    (5, "会话令牌"),
    (5, "操作"),
    (5, "确认断开"),
    // 备份
    (6, "自动备份"),
    (6, "备份时刻"),
    (6, "每小时分钟"),
    (6, "星期几"),
    (6, "月份"),
    (6, "每月日期"),
    (6, "保留策略"),
    (6, "副本"),
    (6, "下次备份"),
    (6, "设备"),
    (6, "立即备份"),
    (6, "备份文件"),
    (6, "云端文件"),
    // 快捷键
    (7, "命令面板"),
    (7, "新建任务"),
    (7, "全局搜索"),
    (7, "撤销删除"),
    (7, "帮助面板"),
    (7, "列表导航"),
    (7, "任务详情"),
    // 模板
    (8, "模板"),
    (8, "新建模板"),
    (8, "名称"),
    (8, "标题"),
    (8, "备注"),
    (8, "优先级"),
    (8, "截止偏移"),
    (8, "子任务"),
    // 冲突记录
    (9, "冲突记录"),
    (9, "筛选"),
    (9, "清空记录"),
    // 通知
    (10, "通知历史"),
    (10, "记录数"),
    (10, "提醒"),
    // 诊断
    (11, "数据库体积"),
    (11, "墓碑行数"),
    (11, "本地未使用附件"),
    (11, "数据库维护"),
    (11, "孤儿数据桶"),
    (11, "单向同步"),
    (11, "采集结果"),
    (11, "日志目录"),
    (11, "最新日志"),
    (11, "日志清单"),
    (11, "日志可读性"),
    (11, "平台"),
    (11, "系统"),
    (11, "Mica 支持"),
    (11, "系统透明效果"),
    (11, "请求材质"),
    (11, "设置文件"),
    // 测试数据
    (12, "测试数据"),
    (12, "播种"),
    (12, "清除示例数据"),
    // 关于
    (13, "应用版本"),
    (13, "版本"),
    (13, "运行时"),
    (13, "检查更新"),
    (13, "更新日志"),
    (13, "开源许可"),
    (13, "开源组件"),
    (13, "来源"),
    (13, "设备 ID"),
];

/// 搜索折叠：小写，土耳其 `İ`/`ı` 统一折成 `i`（Argus `search_fold::fold` 同口径）。
pub fn fold_search(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            'İ' | 'ı' => out.push('i'),
            _ => out.extend(ch.to_lowercase()),
        }
    }
    out
}

/// 把查询拆成归一化 token（空白分隔、大小写折叠、空 token 丢弃）。
pub fn parse_query(query: &str) -> Vec<String> {
    query
        .split_whitespace()
        .map(fold_search)
        .filter(|token| !token.is_empty())
        .collect()
}

fn normalize_text(text: &str) -> (String, Option<String>) {
    let lower = fold_search(text);
    if lower.chars().any(char::is_whitespace) {
        let compact: String = lower.chars().filter(|ch| !ch.is_whitespace()).collect();
        (lower, Some(compact))
    } else {
        (lower, None)
    }
}

fn normalized_contains((lower, compact): &(String, Option<String>), token: &str) -> bool {
    lower.contains(token)
        || compact
            .as_deref()
            .is_some_and(|compact| compact.contains(token))
}

/// 条目是否命中全部 token：分区名与条目标题/说明任一命中即可；
/// 省略空格的混合输入（如「gpu渲染」）也匹配带空格文案。
pub fn card_matches(tokens: &[String], section_name: &str, card_terms: &[String]) -> bool {
    if tokens.is_empty() {
        return true;
    }
    let section = normalize_text(section_name);
    let terms: Vec<_> = card_terms.iter().map(|term| normalize_text(term)).collect();
    tokens.iter().all(|token| {
        normalized_contains(&section, token)
            || terms.iter().any(|term| normalized_contains(term, token))
    })
}

/// 搜索设置：按目录顺序返回 `(分区索引, 标题)`；空查询返回空表。
pub fn search_settings(query: &str) -> Vec<(u8, &'static str)> {
    let tokens = parse_query(query);
    if tokens.is_empty() {
        return Vec::new();
    }
    SETTINGS_CATALOG
        .iter()
        .copied()
        .filter(|(section, title)| {
            let section_name = SETTINGS_SECTIONS
                .get(*section as usize)
                .copied()
                .unwrap_or_default();
            let (_, description) = setting_meta(title);
            let mut terms = vec![(*title).to_string()];
            if let Some(description) = description {
                terms.push(description.to_string());
            }
            card_matches(&tokens, section_name, &terms)
        })
        .collect()
}

/// Argus `located_tint` 同口径：1.8 秒内从满强度缓出回卡片色。
pub const LOCATED_DURATION_SECS: f32 = 1.8;

/// 定位高亮强度（1 → 0 缓出）；越界返回 0。
pub fn located_tint(elapsed_secs: f32) -> f32 {
    if elapsed_secs <= 0. {
        return 1.;
    }
    if elapsed_secs >= LOCATED_DURATION_SECS {
        return 0.;
    }
    (1. - elapsed_secs / LOCATED_DURATION_SECS).powi(3)
}

thread_local! {
    // bounded: 单槽 Option，仅 `SettingsPage::render` 构建元素树期间由 `LocatedScope` 写入，Drop 即恢复。
    static LOCATED: RefCell<Option<(String, f32)>> = const { RefCell::new(None) };
}

/// 渲染作用域：把「当前定位中的设置项」传给 `label_cell`，让目标行绘制
/// 12% 强调色底 + 左缘 3px 强调色条（Argus `located_row` 同口径）。
///
/// 设置页有 55 处 `label_cell` 调用点，逐处传参会制造大量机械 diff；作用域
/// 只在元素树构建期存在（不是跨帧全局状态），离开 render 立即恢复。
pub struct LocatedScope {
    previous: Option<(String, f32)>,
}

impl LocatedScope {
    pub fn enter(target: Option<(&str, f32)>) -> Self {
        let next = target.map(|(title, tint)| (title.to_owned(), tint));
        let previous = LOCATED.with(|slot| std::mem::replace(&mut *slot.borrow_mut(), next));
        Self { previous }
    }
}

impl Drop for LocatedScope {
    fn drop(&mut self) {
        let previous = self.previous.take();
        LOCATED.with(|slot| {
            *slot.borrow_mut() = previous;
        });
    }
}

fn located_tint_for_title(title: &str) -> Option<f32> {
    LOCATED.with(|slot| {
        let slot = slot.borrow();
        let (target, tint) = slot.as_ref()?;
        (target == title && *tint > 0.001).then_some(*tint)
    })
}

/// 侧导航选中项底色（Arke `selection()`：主文字 10% 叠在纸面上）。
pub fn nav_selection(p: &Palette) -> Hsla {
    if p.dark {
        crate::theme::mix(p.layer, p.ink, 0.10)
    } else {
        crate::theme::mix(p.card(), p.ink, 0.10)
    }
}

/// Arke 分组标题（卡片外）：13px 半粗 muted + 可选 12px faint 说明。
///
/// 与 Argus `rows.rs` 的 `group_with` 同口径：`pt 16 / pb 8 / px 4`，
/// 卡片本体由调用方接在后面；说明为空时不占行。
pub fn group_header(
    p: &Palette,
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
) -> Div {
    let title: SharedString = title.into();
    let description: SharedString = description.into();
    let mut block = div()
        .flex()
        .flex_col()
        .gap(px(SPACE_XXS))
        .pt(px(SPACE_XL))
        .pb(px(SPACE_MD))
        .px(px(SPACE_XS))
        .child(
            div()
                .text_size(crate::theme::font(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.muted)
                .child(title),
        );
    if !description.is_empty() {
        block = block.child(
            div()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.faint)
                .child(description),
        );
    }
    block
}

/// 分组块 = 卡外分组标题 + 卡片本体（Arke `group_with` 同口径）。
pub fn group_box(
    p: &Palette,
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    body: impl IntoElement,
) -> Div {
    div()
        .flex()
        .flex_col()
        .w_full()
        .child(group_header(p, title, description))
        .child(body)
}

/// 设置分区卡：页内说明行 + 卡片本体。
///
/// 分区名由页面标题行（H1 24px）给出，卡内不再重复 18px 标题；说明降为
/// H1 下方 13px muted 一行（Arke 页面无描述字段，说明只留在分组注释位）。
pub fn section_card(
    p: &Palette,
    description: impl Into<SharedString>,
    body: impl IntoElement,
) -> Div {
    let description: SharedString = description.into();
    let mut root = div().flex().flex_col().w_full();
    if !description.is_empty() {
        root = root.child(
            div()
                .px(px(SPACE_XS))
                .pb(px(SPACE_MD))
                .text_size(crate::theme::font(13.))
                .text_color(p.muted)
                .child(description),
        );
    }
    root.child(body)
}

/// 卡脚注：分隔线 + 11px faint 说明。
pub fn card_footer(p: &Palette, text: impl Into<SharedString>) -> Div {
    div()
        .border_t_1()
        .border_color(p.stroke)
        .px(px(SPACE_XL))
        .py(px(SPACE_LG))
        .text_size(crate::theme::font(FONT_TINY))
        .text_color(p.faint)
        .child(text.into())
}

/// 行容器（Arke `row_with` 口径：min-h ≥ 68、px 16、py 12，末行不画分隔线）。
///
/// 用 `min_h` 而非定高：说明换行或自带输入框的行可以自然撑高，不再被裁切。
pub fn row_frame(p: &Palette, last: bool) -> Div {
    let mut row = div()
        .flex()
        .items_center()
        .gap(px(SPACE_XL))
        .min_h(px(crate::theme::settings_row_height()))
        .px(px(SPACE_XL))
        .py(px(SPACE_LG));
    if !last {
        row = row.border_b_1().border_color(p.stroke);
    }
    row
}

/// 行标题列（占满剩余宽度，图标 + 标题 + 可选说明）。
///
/// Argus 设置卡：20px 图标列 + 标题/说明两行；控件靠右。标题到图标/说明的
/// 映射集中在本文件 `setting_meta`，调用点只传标题——新增设置项忘了登记时
/// 退回通用齿轮图标（不阻断编译，也不留空列）。
pub fn label_cell(p: &Palette, title: impl Into<SharedString>) -> Div {
    let title = title.into();
    let (icon, description) = setting_meta(title.as_ref());
    let mut column = div().flex_1().min_w_0().flex().flex_col().child(
        div()
            .truncate()
            .text_size(crate::theme::font(FONT_SM))
            .text_color(p.ink)
            .child(title.clone()),
    );
    if let Some(description) = description {
        column = column.child(
            div()
                .truncate()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.muted)
                .child(description),
        );
    }
    let mut cell = div()
        .relative()
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .items_center()
        .gap(px(SPACE_XL));
    // 深链定位高亮：整行底色延伸到行首（左移 16px 覆盖行内边距）并向右延伸，
    // 由卡片 `overflow_hidden` 裁到卡缘；同级尾部控件在其后绘制，保持可点。
    if let Some(tint) = located_tint_for_title(title.as_ref()) {
        let base = p.card();
        let fill = crate::theme::mix(base, crate::theme::mix(base, p.accent, 0.12), tint);
        cell = cell
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(-SPACE_XL))
                    .right(px(-2000.))
                    .bg(fill),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(-SPACE_XL))
                    .w(px(3.))
                    .bg(p.accent.opacity(tint)),
            );
    }
    cell.child(
        div()
            .w(px(20.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            // Arke `row_icon`：20px 图标列内放 16px muted 图标，不抢正文墨色。
            .child(widgets::icon(icon, ICON_MD, p.muted)),
    )
    .child(column)
}

/// 设置项标题 →（图标, 说明）。说明为 None 的表单/只读行只显示图标+标题。
pub fn setting_meta(title: &str) -> (&'static str, Option<&'static str>) {
    match title {
        // 外观
        "主题模式" => ("icons/palette.svg", Some("跟随系统或固定浅色/深色")),
        "字体家族" => ("icons/type.svg", Some("界面文字使用的字体")),
        "字号" => ("icons/type.svg", Some("全局界面文字大小")),
        "字重" => ("icons/type.svg", Some("全局界面文字粗细")),
        "界面密度" => ("icons/layout.svg", Some("紧凑/标准/宽松三档布局间距")),
        "减弱动态效果" => ("icons/sparkles.svg", Some("减少入场与过渡动画")),
        // 数据
        "数据目录" => ("icons/database.svg", Some("数据库、附件与备份的存放位置")),
        "数据库" => ("icons/database.svg", Some("本机任务、项目与标签计数")),
        "回收站" => ("icons/archive.svg", Some("墓碑行自动清理节奏")),
        "开机自启" => ("icons/settings.svg", Some("登录后静默驻留，可从托盘唤起")),
        "平台能力" => ("icons/info.svg", Some("当前系统支持的能力探测")),
        "附件缓存" => ("icons/hard-drive.svg", Some("本地附件内容寻址缓存占用")),
        "明文导出" => ("icons/file-text.svg", Some("导出不含加密库的可读 JSON")),
        "明文风险" => (
            "icons/shield-check.svg",
            Some("明文文件可被其他程序直接读取"),
        ),
        "日历导出" => ("icons/calendar.svg", Some("导出 ICS 到本地日历")),
        "CSV 导入" => ("icons/file-text.svg", Some("从 CSV 批量导入任务")),
        "数据库维护" => ("icons/database.svg", Some("WAL、附件与日志的常规维护")),
        "云端孤儿附件" => ("icons/cloud-upload.svg", Some("远端无任务引用的附件内容")),
        // 待办
        "默认视图" => ("icons/list-todo.svg", Some("启动后打开的待办视图")),
        "排序方式" => ("icons/list-todo.svg", Some("任务列表默认排序")),
        "已完成" => ("icons/list-todo.svg", Some("已完成任务的显示方式")),
        "回收站保留" => ("icons/archive.svg", Some("墓碑行保留天数")),
        "描述预览" => ("icons/list-todo.svg", Some("列表行内显示任务描述摘要")),
        "预览延迟" => ("icons/clock.svg", Some("鼠标停留多久后展开描述")),
        "持续提醒" => ("icons/bell.svg", Some("默认重复提醒间隔")),
        "每日摘要" => ("icons/bell.svg", Some("每天固定时刻推送待办摘要")),
        "摘要时刻" => ("icons/clock.svg", Some("每日摘要的发送时间")),
        "今日摘要预览" => ("icons/bell.svg", Some("立即生成一条摘要预览")),
        // 安全与同步密钥
        "主密码" => ("icons/key-round.svg", Some("加密本地数据库的主密码")),
        "修改" => ("icons/key-round.svg", Some("更换主密码（会重加密数据库）")),
        "清除主密码" => ("icons/key-round.svg", Some("解除加密并重启进程")),
        "启用加密" => ("icons/shield-check.svg", Some("开启 SQLCipher 本地加密")),
        "同步密码" => ("icons/key-round.svg", Some("云端数据端到端加密密码")),
        "修改同步密码" => ("icons/key-round.svg", Some("轮换云端加密密钥")),
        "确认密码" => ("icons/key-round.svg", Some("再次输入以确认")),
        "密钥方案" => ("icons/key-round.svg", Some("同步密钥的派生方案")),
        "密钥包" => ("icons/key-round.svg", Some("导出/导入跨设备恢复密钥")),
        "云端重加密" => ("icons/cloud-upload.svg", Some("按当前密钥重写云端对象")),
        // 同步
        "协议" => ("icons/cloud-upload.svg", Some("WebDAV 或 S3 兼容协议")),
        "服务器" => ("icons/cloud-upload.svg", Some("服务器地址（含协议与端口）")),
        "存储桶" => ("icons/database.svg", Some("S3/OSS 的 Bucket 名称")),
        "区域" => ("icons/database.svg", Some("对象存储区域")),
        "用户名" => ("icons/settings.svg", Some("登录用户名")),
        "密码" => ("icons/key-round.svg", Some("登录密码（留空沿用）")),
        "根路径" => ("icons/database.svg", Some("远端同步目录")),
        "间隔(分钟)" => ("icons/clock.svg", Some("自动同步周期")),
        "超时(秒)" => ("icons/clock.svg", Some("单次请求超时")),
        "跳过 TLS 校验" => ("icons/shield-check.svg", Some("仅自签证书时临时使用")),
        "会话令牌" => ("icons/key-round.svg", Some("WebDAV 会话令牌（可选）")),
        "自动同步" => ("icons/refresh-cw.svg", Some("按固定间隔后台同步")),
        "随改同步" => ("icons/refresh-cw.svg", Some("本地写入后立即推送")),
        "退出时同步" => ("icons/refresh-cw.svg", Some("退出前等待一次同步完成")),
        "上次同步" => ("icons/refresh-cw.svg", Some("最近一次成功同步时间")),
        "同步账本" => ("icons/refresh-cw.svg", Some("桶指纹与水位线（排障用）")),
        "推送水位线" => ("icons/cloud-upload.svg", Some("已推送的远端游标")),
        "拉取水位线" => ("icons/cloud-download.svg", Some("已拉取的远端游标")),
        "操作" => ("icons/settings.svg", Some("同步与维护操作")),
        // 备份
        "自动备份" => ("icons/archive.svg", Some("按计划生成本地全量备份")),
        "备份时刻" => ("icons/clock.svg", Some("触发备份的时间")),
        "每小时分钟" => ("icons/clock.svg", Some("每小时的第几分钟")),
        "星期几" => ("icons/calendar.svg", Some("每周备份的星期")),
        "每月日期" => ("icons/calendar.svg", Some("每月备份的日期")),
        "月份" => ("icons/calendar.svg", Some("每年备份的月份")),
        "保留策略" => ("icons/archive.svg", Some("自动清理旧备份的节奏")),
        "副本" => ("icons/archive.svg", Some("保留的备份份数")),
        "下次备份" => ("icons/calendar.svg", Some("下一次计划备份时间")),
        "设备" => ("icons/info.svg", Some("备份来源设备")),
        "立即备份" => ("icons/archive.svg", Some("现在生成一份全量备份")),
        "备份文件" => ("icons/file-text.svg", Some("本地备份文件列表")),
        "云端文件" => ("icons/cloud-upload.svg", Some("云端备份文件列表")),
        // 诊断与只读信息
        "检查更新" => ("icons/refresh-cw.svg", Some("手动检查应用更新")),
        "更新时机" => ("icons/clock.svg", Some("启动时或手动检查")),
        "数据库体积" => ("icons/database.svg", Some("SQLite 文件占用")),
        "墓碑行数" => ("icons/archive.svg", Some("软删等待同步的行数")),
        "应用版本" => ("icons/info.svg", Some("当前构建版本")),
        "设备 ID" => ("icons/info.svg", Some("本机同步设备标识")),
        "本机设备" => ("icons/info.svg", Some("本机设备标识")),
        "系统" => ("icons/info.svg", Some("操作系统与架构")),
        "平台" => ("icons/info.svg", Some("Windows 平台版本")),
        "Windows 版本" => ("icons/info.svg", Some("系统内部版本号")),
        "Mica 支持" => ("icons/info.svg", Some("当前窗口材质能力")),
        "系统透明效果" => ("icons/info.svg", Some("Mica/亚克力可用性")),
        "请求材质" => ("icons/info.svg", Some("窗口请求的背景材质")),
        "采集结果" => ("icons/activity.svg", Some("诊断快照采集状态")),
        "记录数" => ("icons/info.svg", Some("当前列表条数")),
        "上次更新" => ("icons/clock.svg", Some("上次检查/更新时间")),
        "上次尝试" => ("icons/clock.svg", Some("上次同步尝试时间")),
        "连续失败" => ("icons/activity.svg", Some("连续同步失败次数")),
        "远端清单" => ("icons/cloud-upload.svg", Some("远端对象清单")),
        "设置文件" => ("icons/file-text.svg", Some("settings.json 路径")),
        "筛选" => ("icons/settings.svg", Some("筛选当前列表")),
        "类型" => ("icons/settings.svg", Some("条目类型")),
        "确认" => ("icons/settings.svg", Some("确认当前操作")),
        "确认断开" => ("icons/settings.svg", Some("断开前的二次确认")),
        // 模板 / 冲突 / 通知 / 关于（搜索目录补充项）
        "模板" | "新建模板" => ("icons/copy.svg", Some("把常用任务骨架保存为模板")),
        "冲突记录" => ("icons/git-compare.svg", Some("云同步冲突的恢复与忽略")),
        "清空记录" => ("icons/trash.svg", Some("删除本地冲突留档")),
        "通知历史" => ("icons/bell.svg", Some("提醒到期 / 贪睡 / 完成轨迹")),
        "提醒" => ("icons/bell.svg", Some("到期提醒与持续提醒")),
        "命令面板" => ("icons/keyboard.svg", Some("Ctrl+P 打开命令面板")),
        "新建任务" => ("icons/keyboard.svg", Some("Ctrl+N 新建任务")),
        "全局搜索" => ("icons/keyboard.svg", Some("Ctrl+K 搜索任务 / 项目 / 评论")),
        "撤销删除" => ("icons/keyboard.svg", Some("Ctrl+Z 撤销最近删除")),
        "帮助面板" => ("icons/keyboard.svg", Some("? 打开快捷键速查")),
        "列表导航" => ("icons/keyboard.svg", Some("j / k / Enter / x 列表键盘操作")),
        "任务详情" => ("icons/keyboard.svg", Some("Ctrl+Enter 提交评论、Esc 关闭")),
        "版本" => ("icons/info.svg", Some("当前构建版本")),
        "运行时" => ("icons/info.svg", Some("GPUI + GPUI Kit + orbit-core")),
        "更新日志" => ("icons/file-text.svg", Some("应用内版本变更记录")),
        "开源许可" => ("icons/file-text.svg", Some("开源组件与许可证清单")),
        "开源组件" => ("icons/layers.svg", Some("Rust 直接依赖与归属")),
        "来源" => ("icons/file-text.svg", Some("Rust 直接依赖（桌面壳）")),
        "本地未使用附件" => ("icons/paperclip.svg", Some("本地缓存中无任务引用的附件")),
        "孤儿数据桶" => ("icons/database.svg", Some("远端未引用的同步数据桶")),
        "单向同步" => ("icons/refresh-cw.svg", Some("仅推送本机数据到云端")),
        "日志目录" => ("icons/folder.svg", Some("日志文件所在目录")),
        "最新日志" => ("icons/file-text.svg", Some("最近写入的日志文件")),
        "日志清单" => ("icons/file-text.svg", Some("读取日志目录内容")),
        "日志可读性" => ("icons/file-text.svg", Some("日志目录是否可读")),
        // 日历与表单字段（无说明，只给图标）
        "内置节假日" => ("icons/calendar.svg", Some("法定节假日数据源")),
        "按年补写" => ("icons/calendar.svg", Some("按年份批量写入节假日")),
        "补写范围" => ("icons/calendar.svg", Some("批量写入的年份区间")),
        "名称" => ("icons/file-text.svg", None),
        "标题" => ("icons/file-text.svg", None),
        "备注" => ("icons/file-text.svg", None),
        "优先级" => ("icons/list-todo.svg", None),
        "截止偏移" => ("icons/clock.svg", None),
        "子任务" => ("icons/list-todo.svg", None),
        "新密码" => ("icons/key-round.svg", None),
        "当前密码" => ("icons/key-round.svg", None),
        "确认新密码" => ("icons/key-round.svg", None),
        _ if title.ends_with("年缓存") => ("icons/calendar.svg", Some("内置节假日缓存年份")),
        _ => ("icons/settings.svg", None),
    }
}

/// 只读信息行：左标题 + 右值（值过长省略）。
pub fn info_row(p: &Palette, title: &'static str, value: SharedString, last: bool) -> Div {
    row_frame(p, last).child(label_cell(p, title)).child(
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .justify_end()
            .text_size(crate::theme::font(FONT_XS))
            .text_color(p.muted)
            .truncate()
            .child(value),
    )
}

/// 分区内的行内提示（成功/失败/进度文案）。
pub fn message_line(p: &Palette, message: &str) -> Div {
    div()
        .px(px(SPACE_LG))
        .pb(px(SPACE_MD))
        .text_size(crate::theme::font(FONT_XS))
        .text_color(p.muted)
        .child(message.to_string())
}

/// 危险色提示行（明文 HTTP 等安全警告；与 Tauri toast.warning 同语义，
/// 常驻到配置被重新保存/断开）。
pub fn warning_line(p: &Palette, message: &str) -> Div {
    div()
        .px(px(SPACE_LG))
        .pb(px(SPACE_MD))
        .flex()
        .items_start()
        .gap(px(SPACE_SM))
        .text_size(crate::theme::font(FONT_XS))
        .text_color(p.danger)
        .child(widgets::icon("icons/triangle-alert.svg", 13., p.danger))
        .child(div().flex_1().min_w_0().child(message.to_string()))
}

/// 分区内小节标题（如「同步历史」「远端数据桶」）。
pub fn section_subtitle(p: &Palette, text: &'static str) -> Div {
    div()
        .px(px(SPACE_XL))
        .pt(px(SPACE_MD))
        .pb(px(SPACE_SM))
        .text_size(crate::theme::font(FONT_XS))
        .text_color(p.faint)
        .child(text)
}

/// 空态行：居中说明文案。
pub fn empty_row(p: &Palette, text: &str) -> Div {
    div()
        .px(px(SPACE_XL))
        .py(px(SPACE_XL * 2.))
        .flex()
        .justify_center()
        .text_size(crate::theme::font(FONT_XS))
        .text_color(p.muted)
        .child(text.to_string())
}

/// 空态加载行：与 `empty_row` 同高同字阶，载入态用 HyperOS 环 + 点替代纯文案。
pub fn loading_empty_row(p: &Palette, text: &str) -> Div {
    div()
        .px(px(SPACE_XL))
        .py(px(SPACE_XL * 2.))
        .flex()
        .justify_center()
        .text_size(crate::theme::font(FONT_XS))
        .text_color(p.muted)
        .child(crate::ui::spinner::spinner_text(p, text.to_string()))
}
