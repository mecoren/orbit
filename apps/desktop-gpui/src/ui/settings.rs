//! 设置页共享原语（A4）：分区卡标题/脚注、68px 设置行、标题列、只读信息行、
//! 分节小标题与空态行。
//!
//! 设置页各分区不再各自拼装行结构；间距/字号/分隔线口径集中在这里，
//! 后续新增设置项直接复用（与 Argus `pages/settings/cards.rs` 同语言）。

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::Palette;

use super::tokens::{
    FONT_SM, FONT_TINY, FONT_XS, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XL, SPACE_XS,
};
use super::widgets;

/// 分区卡标题字号（任务规格 18；tokens 无 18 档）。
pub(crate) const SECTION_TITLE_SIZE: f32 = 18.0;
/// 设置行高（Argus 设置卡片 68；2026-12-13 由 44 对齐）。
pub(crate) const ROW_HEIGHT: f32 = 68.0;
/// 行标题列宽。
pub(crate) const LABEL_WIDTH: f32 = 132.0;

/// 分区卡标题块：18px 标题 + 12px 说明。
pub fn card_header(p: &Palette, title: &'static str, description: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .px(px(SPACE_XL))
        .pt(px(SPACE_XL))
        .pb(px(SPACE_LG))
        .gap(px(SPACE_XS))
        .child(
            div()
                .text_size(crate::theme::font(SECTION_TITLE_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.ink)
                .child(title),
        )
        .child(
            div()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.muted)
                .child(description),
        )
}

/// 分区卡标题块（带「未接入」状态胶囊）。
pub fn card_header_with_badge(p: &Palette, title: &'static str, description: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .px(px(SPACE_XL))
        .pt(px(SPACE_XL))
        .pb(px(SPACE_LG))
        .gap(px(SPACE_XS))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(SPACE_MD))
                .child(
                    div()
                        .text_size(crate::theme::font(SECTION_TITLE_SIZE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.ink)
                        .child(title),
                )
                .child(widgets::pill("未接入", p.warn.opacity(0.16), p.warn)),
        )
        .child(
            div()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.muted)
                .child(description),
        )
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

/// 68px 行容器（最后一行不画分隔线）。
pub fn row_frame(p: &Palette, last: bool) -> Div {
    let mut row = div()
        .flex()
        .items_center()
        .gap(px(SPACE_XL))
        .h(px(ROW_HEIGHT))
        .px(px(SPACE_XL));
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
            .child(title),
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
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(SPACE_MD))
        .child(
            div()
                .w(px(20.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .child(widgets::icon(icon, 20., p.ink)),
        )
        .child(column)
}

/// 设置项标题 →（图标, 说明）。说明为 None 的表单/只读行只显示图标+标题。
fn setting_meta(title: &str) -> (&'static str, Option<&'static str>) {
    match title {
        // 外观
        "主题模式" => ("icons/palette.svg", Some("跟随系统或固定浅色/深色")),
        "字号" => ("icons/type.svg", Some("全局界面文字大小")),
        "字重" => ("icons/type.svg", Some("全局界面文字粗细")),
        "强调色" => ("icons/palette.svg", Some("按钮、选中态与图表的主色")),
        "主题名称" => ("icons/palette.svg", Some("用于区分多套自定义主题")),
        "基底" => ("icons/palette.svg", Some("自定义主题的亮暗基底")),
        "HEX" => ("icons/palette.svg", Some("自定义强调色的十六进制值")),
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
        "服务器" => ("icons/cloud-upload.svg", Some("服务地址（含协议与端口）")),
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
