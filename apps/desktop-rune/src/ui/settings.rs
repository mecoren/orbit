//! 设置页共享原语（Argus `pages/settings/cards.rs` / GPUI `ui/settings.rs` 同语言）：
//! 68px 设置行、20px 图标列 + 标题/说明两列、右置控件、卡片头/脚注、只读信息行，
//! 以及设置搜索的元数据与纯匹配逻辑（可无头测试）。
//!
//! 标题 →（图标, 说明）的映射集中在 [`setting_meta`]：调用点只传标题，
//! 新增设置项忘了登记时退回通用齿轮图标（不阻断编译，也不留空列）。

use rune::{El, Icon, col, el, icon, row, text};

use super::icons;
use super::tokens::*;
use crate::theme::{self, Palette};

/// 分区卡标题字号（与 GPUI `ui/settings.rs::SECTION_TITLE_SIZE` 同值）。
pub const SECTION_TITLE_SIZE: f32 = 18.0;
/// 设置行高（Argus 设置卡片 68）。
pub const ROW_HEIGHT: f32 = 68.0;
/// 行标题列宽（只读信息行等保留口径）。
pub const LABEL_WIDTH: f32 = 132.0;
/// 卡片正文缩进（越过 20px 图标列与 16px 间距）。
pub const BODY_INDENT: f32 = 36.0;

/// 14 个设置分区名（索引与 `State::settings_section` 一致；GPUI `SettingsSection::ALL` 同序）。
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

/// 设置搜索目录：`(分区索引, 标题)`。覆盖全部经行原语渲染的固定设置项；
/// 动态行（OSS 组件名、日志文件名、版本号）由分区名/其他关键词命中。
pub const SETTINGS_CATALOG: &[(u8, &str)] = &[
    // 外观（GPUI `appearance_card` 同项：主题模式 / 字体族 / 字号 / 字重 / 界面密度 / 减弱动态效果）
    (0, "主题模式"),
    (0, "字号"),
    (0, "字重"),
    (0, "字体族"),
    (0, "界面密度"),
    (0, "减弱动态效果"),
    // 数据
    (1, "数据目录"),
    (1, "开机自启"),
    (1, "自动备份"),
    (1, "备份时刻"),
    (1, "保存时刻"),
    (1, "仅保留最新一份"),
    (1, "本地副本"),
    (1, "云端副本"),
    (1, "下次备份"),
    (1, "上次备份"),
    (1, "立即导出本地备份"),
    (1, "导出并上传云端"),
    (1, "从路径恢复"),
    // 待办
    (2, "隐藏已完成"),
    (2, "回收站保留"),
    (2, "持续提醒间隔"),
    (2, "描述预览"),
    (2, "预览延迟"),
    (2, "完成规则"),
    // 日历
    (3, "每周起始"),
    (3, "显示周数"),
    (3, "农历与节假日"),
    (3, "节假日自动更新"),
    (3, "上次更新"),
    (3, "预取节假日"),
    // 安全
    (4, "数据库加密"),
    (4, "主密码"),
    (4, "启用加密"),
    (4, "当前密码"),
    (4, "新密码"),
    (4, "确认新密码"),
    (4, "修改主密码"),
    (4, "清除主密码"),
    // 同步
    (5, "同步方式"),
    (5, "同步密钥"),
    (5, "密钥方案"),
    (5, "同步密码"),
    (5, "同步密钥操作"),
    (5, "服务器地址"),
    (5, "用户名 / Access Key"),
    (5, "密码 / Secret"),
    (5, "会话令牌 / Session Token"),
    (5, "Bucket"),
    (5, "Region / 路径"),
    (5, "远端目录"),
    (5, "跳过 TLS 校验"),
    (5, "定时同步"),
    (5, "同步间隔"),
    (5, "修改后立即同步"),
    (5, "请求超时（秒）"),
    (5, "当前同步密码"),
    (5, "新同步密码"),
    (5, "修改同步密码"),
    (5, "导出同步密钥包"),
    (5, "导入同步密钥包"),
    (5, "升级到 v2"),
    (5, "以本机为准重加密"),
    (5, "锁定同步加密"),
    (5, "忘记本机同步密码"),
    (5, "同步账本"),
    (5, "上次同步"),
    (5, "推送水位线"),
    (5, "拉取水位线"),
    (5, "远端清单"),
    (5, "本机设备"),
    (5, "读取中"),
    (5, "读取失败"),
    (5, "刷新账本"),
    // 备份
    (6, "同步前自动备份"),
    (6, "仅保留最新"),
    (6, "导出不含已删除行"),
    (6, "导出本地备份"),
    (6, "明文导出 JSON"),
    (6, "明文导出 CSV"),
    (6, "导出 ICS"),
    (6, "导入 CSV / ICS"),
    (6, "恢复备份"),
    // 快捷键
    (7, "命令面板"),
    (7, "新建任务"),
    (7, "全局搜索"),
    (7, "撤销删除"),
    (7, "打开设置"),
    (7, "刷新"),
    (7, "全局快速添加"),
    (7, "快捷视图"),
    (7, "关闭浮层 / 详情"),
    (7, "列表导航"),
    (7, "确认输入 / 提交"),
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
    (9, "筛选"),
    (9, "冲突记录"),
    // 通知
    (10, "每日摘要"),
    (10, "摘要时间"),
    (10, "今日摘要预览"),
    (10, "提醒"),
    // 诊断
    (11, "运行环境"),
    (11, "设备标识"),
    (11, "数据库体积"),
    (11, "附件缓存"),
    (11, "墓碑行"),
    (11, "日志清单"),
    (11, "日志可读性"),
    (11, "日志目录"),
    (11, "最新日志"),
    (11, "数据库维护"),
    (11, "本地未使用附件"),
    (11, "云端存储"),
    (11, "云端仅推送"),
    (11, "云端先拉后推"),
    (11, "云端孤儿附件"),
    (11, "云端孤儿分桶"),
    (11, "数据目录"),
    (11, "诊断日志"),
    // 测试数据
    (12, "测试数据"),
    (12, "生成规模"),
    (12, "生成示例数据"),
    (12, "清除示例数据"),
    // 关于
    (13, "分区"),
    (13, "版本"),
    (13, "本地优先"),
    (13, "技术栈"),
    (13, "发现新版本"),
    (13, "复制下载链接"),
    (13, "检查更新"),
    (13, "发布页"),
    (13, "版本详情"),
    (13, "摘要"),
    (13, "变更"),
    (13, "来源"),
    (13, "筛选组件"),
    (13, "来源筛选"),
    (13, "排序"),
    (13, "匹配组件"),
];

/// GPUI `group_header`：卡外分组标题（13px 半粗 muted + 可选 12px faint 说明，
/// pt16 / pb8 / px4），卡片本体由调用方接在后面。
pub fn group_header(p: &Palette, title: &'static str, description: &'static str) -> El {
    let mut block = col()
        .w_full()
        .gap(SPACE_XXS)
        .pt(SPACE_XL)
        .pb(SPACE_MD)
        .px(SPACE_XS)
        .child(
            text(title)
                .font(theme::style(theme::TEXT_GROUP_HEADER))
                .color(p.muted),
        );
    if !description.is_empty() {
        block = block.child(
            text(description)
                .font(theme::style(theme::TEXT_XS))
                .color(p.faint)
                .wrap(),
        );
    }
    block
}

/// GPUI `section_card`：分区说明行（13px muted，px4 / pb8）+ 卡片本体；分区名由
/// 页面 H1（24/600）给出，卡内不再重复标题。
pub fn section_card(p: &Palette, description: &'static str, body: El) -> El {
    let mut root = col().key("settings-section").w_full().min_w(0.0);
    if !description.is_empty() {
        root = root.child(
            col()
                .key("settings-section-desc")
                .w_full()
                .min_w(0.0)
                .px(SPACE_XS)
                .pb(SPACE_MD)
                .child(
                    text(description)
                        .font(theme::style(theme::TEXT_BODY_13))
                        .color(p.muted)
                        .wrap(),
                ),
        );
    }
    root.child(body)
}

/// GPUI `group_box`：卡外分组标题 + 卡片本体（二级设置块用）。
pub fn group_box(p: &Palette, title: &'static str, description: &'static str, body: El) -> El {
    col()
        .w_full()
        .child(group_header(p, title, description))
        .child(body)
}

/// 卡脚注：分隔线 + 11px faint 说明。
pub fn card_footer(p: &Palette, content: impl Into<String>) -> El {
    col()
        .w_full()
        .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
        .px(SPACE_XL)
        .py(SPACE_LG)
        .child(
            text(content.into())
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.faint)
                .wrap(),
        )
}

/// 设置行容器（默认最小高随密度档 60/68/76；不画分隔线，分隔线由卡片组装统一处理）。
pub fn row_frame(_p: &Palette, _last: bool) -> El {
    row()
        .w_full()
        .min_h(crate::theme::settings_row_height())
        .px(SPACE_XL)
        .gap(SPACE_XL)
        .center_y()
}

/// 行标题列（占满剩余宽度，20px 图标 + 标题 + 可选说明）。
pub fn label_cell(p: &Palette, title: impl Into<String>) -> El {
    label_cell_ex(p, title, None)
}

/// 行标题列（可带字段级错误：说明下方 12px 危险色文案，Argus `card_error` 同语义）。
pub fn label_cell_ex(p: &Palette, title: impl Into<String>, error: Option<&str>) -> El {
    let title = title.into();
    let (ic, description) = setting_meta(&title);
    let mut column = col().grow(1.0).shrink().min_w(0.0).child(
        text(title)
            .font(theme::style(theme::TEXT_UI))
            .color(p.ink)
            .truncate(),
    );
    if let Some(description) = description {
        column = column.child(
            text(description.to_string())
                .font(theme::style(theme::TEXT_SMALL))
                .color(p.muted)
                .truncate(),
        );
    }
    if let Some(error) = error {
        column = column.child(
            text(error.to_string())
                .font(theme::style(theme::TEXT_SMALL))
                .color(p.danger),
        );
    }
    row()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(SPACE_MD)
        .center_y()
        // 极窄内容区 + 大字号时分段/长控件会把标题列压到图标以下：裁切收口，
        // 与 GPUI 纸面裁切口径一致。
        .clip_x()
        .child(
            el().w(ICON_XL)
                .center()
                .child(icon(ic, ICON_XL).color(p.ink)),
        )
        .child(column)
}

/// 只读信息行：左标题 + 右值（值过长省略）。
pub fn info_row(
    p: &Palette,
    title: impl Into<String>,
    value: impl Into<String>,
    _last: bool,
) -> El {
    row_frame(p, true).child(label_cell(p, title)).child(
        text(value.into())
            .font(theme::style(theme::TEXT_SMALL))
            .color(p.muted)
            .truncate(),
    )
}

/// 分区内的行内提示（成功/失败/进度文案）。
pub fn message_line(p: &Palette, message: &str) -> El {
    text(message.to_string())
        .font(theme::style(theme::TEXT_SMALL))
        .color(p.muted)
        .px(SPACE_LG)
        .pb(SPACE_MD)
}

/// 危险色提示行（明文 HTTP 等安全警告）。
pub fn warning_line(p: &Palette, message: &str) -> El {
    row()
        .px(SPACE_LG)
        .pb(SPACE_MD)
        .gap(SPACE_SM)
        .child(icon(&icons::TRIANGLE_ALERT, ICON_SM).color(p.danger))
        .child(
            text(message.to_string())
                .font(theme::style(theme::TEXT_SMALL))
                .color(p.danger)
                .grow(1.0)
                .wrap(),
        )
}

/// 分区内小节标题（如「同步历史」「远端数据桶」）。
pub fn section_subtitle(p: &Palette, title: &'static str) -> El {
    text(title)
        .font(theme::style(theme::TEXT_SMALL))
        .color(p.faint)
        .px(SPACE_XL)
        .pt(SPACE_MD)
        .pb(SPACE_SM)
}

/// 空态行：居中说明文案。
pub fn empty_row(p: &Palette, message: &str) -> El {
    text(message.to_string())
        .font(theme::style(theme::TEXT_SMALL))
        .color(p.muted)
        .w_full()
        .center()
        .px(SPACE_XL)
        .py(SPACE_XXXL)
}

/// 设置项标题 →（图标, 说明）；未登记项退回通用齿轮图标（与 GPUI 同口径）。
pub fn setting_meta(title: &str) -> (&'static Icon, Option<&'static str>) {
    match title {
        // 外观（GPUI `appearance_card` 同标签）
        "主题模式" | "主题" | "主题预设" | "主题名称" | "基底" | "强调色" | "HEX"
        | "自定义主题" => (
            &icons::PALETTE,
            Some(match title {
                "主题模式" | "主题" => "跟随系统或固定浅色/深色",
                "主题预设" => "默认墨色 + 5 套预设，切换即时生效",
                "主题名称" => "用于区分多套自定义主题",
                "基底" => "自定义主题的亮暗基底",
                "强调色" => "按钮、选中态与图表的主色",
                "HEX" => "自定义强调色的十六进制值",
                _ => "在预设亮/暗之上叠加自定义强调色",
            }),
        ),
        "字号" => (&icons::TYPE, Some("全局界面文字大小")),
        "字重" => (&icons::TYPE, Some("全局界面文字粗细")),
        "界面密度" => (
            &icons::LAYOUT_GRID,
            Some("列表、表格与设置行的纵向密度：紧凑/标准/宽松"),
        ),
        "减少动效" | "减弱动态效果" => (
            &icons::REFRESH_CW,
            Some("覆盖系统减少动效偏好：跟随系统/开启/关闭"),
        ),
        "字体族" => (
            &icons::TYPE,
            Some("自定义界面字体族；留空使用系统默认，逗号分隔多个候选字体"),
        ),
        "侧栏折叠" => (&icons::PANEL_LEFT, Some("折叠为窄图标栏，留出更多内容宽度")),
        "数据目录" => (&icons::FOLDER, Some("数据库、附件与备份的存放位置")),
        "开机自启" => (&icons::SETTINGS, Some("登录后静默驻留，可从托盘唤起")),
        "本地优先" => (
            &icons::SHIELD,
            Some("无账号、无遥测，数据只在本机与自建云端"),
        ),
        // 数据
        "自动备份" => (&icons::ARCHIVE, Some("按计划生成本地全量备份")),
        "备份时刻" => (&icons::CLOCK, Some("触发备份的时间（HH:mm）")),
        "保存时刻" => (&icons::CLOCK, Some("保存自动备份时刻")),
        "仅保留最新一份" => (&icons::ARCHIVE, Some("备份只保留最新一份，旧档自动清理")),
        "本地副本" => (&icons::HARD_DRIVE, Some("导出到数据目录 backups/")),
        "云端副本" => (&icons::CLOUD_UPLOAD, Some("同时上传到云端备份目录")),
        "下次备份" => (&icons::CALENDAR, Some("下一次计划备份时间")),
        "上次备份" => (&icons::CALENDAR, Some("最近一次成功备份时间")),
        "立即导出本地备份" | "导出本地备份" => {
            (&icons::ARCHIVE, Some("现在生成一份全量备份到 backups/"))
        }
        "导出并上传云端" => (&icons::CLOUD_UPLOAD, Some("生成备份并上传云端")),
        "从路径恢复" => (&icons::FILE_TEXT, Some("按绝对路径选择备份文件并预览")),
        // 待办
        "隐藏已完成" => (&icons::LIST_TODO, Some("已完成任务不出现在默认列表")),
        "回收站保留" => (&icons::ARCHIVE, Some("墓碑行保留天数，到期由管家自动清理")),
        "持续提醒间隔" => (&icons::BELL, Some("新建持续提醒时的默认重复间隔")),
        "描述预览" => (&icons::LIST_TODO, Some("列表行内悬浮时预览任务描述")),
        "预览延迟" => (&icons::CLOCK, Some("鼠标停留多久后展开描述")),
        "完成规则" => (&icons::CIRCLE_CHECK, Some("重复任务完成后的下一期生成规则")),
        // 日历
        "每周起始" => (&icons::CALENDAR, Some("周视图与月视图以周一或周日开头")),
        "显示周数" => (&icons::CALENDAR, Some("月视图左侧显示 ISO 周数")),
        "农历与节假日" => (
            &icons::CALENDAR,
            Some("在日期格下方显示农历、节气与休班标记"),
        ),
        "节假日自动更新" => (&icons::CALENDAR, Some("每月首次启动时拉取当年节假日")),
        "上次更新" => (&icons::CLOCK, Some("最近一次数据更新时间")),
        "预取节假日" => (&icons::CALENDAR, Some("按年份范围批量补写节假日")),
        // 安全
        "数据库加密" => (&icons::SHIELD, Some("本地数据库是否已启用 SQLCipher 加密")),
        "主密码" => (&icons::KEY_ROUND, Some("加密本地数据库的主密码")),
        "启用加密" => (&icons::SHIELD, Some("设置主密码并启用本地加密")),
        "当前密码" => (&icons::KEY_ROUND, Some("当前主密码（修改或清除时填写）")),
        "新密码" => (&icons::KEY_ROUND, Some("新主密码，至少 8 位")),
        "确认新密码" => (&icons::KEY_ROUND, Some("再次输入新主密码")),
        "修改主密码" => (&icons::KEY_ROUND, Some("更换主密码并重加密数据库")),
        "清除主密码" => (&icons::KEY_ROUND, Some("解除加密并重启进程")),
        "确认主密码" => (&icons::KEY_ROUND, Some("再次输入主密码以确认")),
        "密码" => (&icons::KEY_ROUND, Some("登录密码（留空沿用）")),
        // 同步
        "同步方式" => (&icons::CLOUD, Some("WebDAV、S3 兼容或阿里云 OSS")),
        "同步密钥" => (&icons::KEY_ROUND, Some("云端数据端到端加密密钥状态")),
        "密钥方案" => (&icons::KEY_ROUND, Some("同步密钥的派生方案（v1 / v2）")),
        "同步密码" => (&icons::KEY_ROUND, Some("输入或首次设置同步密码")),
        "同步密钥操作" => (&icons::KEY_ROUND, Some("解锁或生成并保存本机 Data Key")),
        "服务器地址" => (&icons::CLOUD, Some("服务地址（含协议与端口）")),
        "用户名 / Access Key" => (&icons::SETTINGS, Some("登录用户名或 Access Key")),
        "密码 / Secret" => (&icons::KEY_ROUND, Some("登录密码或 Secret（留空沿用）")),
        "会话令牌 / Session Token" => {
            (&icons::KEY_ROUND, Some("S3 STS 临时凭据（可选，留空沿用）"))
        }
        "Bucket" => (&icons::DATABASE, Some("S3/OSS 的存储桶名称")),
        "Region / 路径" => (&icons::DATABASE, Some("对象存储区域或远端路径")),
        "远端目录" => (&icons::FOLDER, Some("远端同步根目录（base_path）")),
        "跳过 TLS 校验" => (&icons::SHIELD, Some("仅自签证书时临时使用")),
        "定时同步" => (&icons::REFRESH_CW, Some("按固定间隔后台同步")),
        "修改后立即同步" => (&icons::REFRESH_CW, Some("本地写入后自动推送一次")),
        "同步间隔" => (&icons::CLOCK, Some("自动同步周期")),
        "请求超时（秒）" => (&icons::CLOCK, Some("单次请求超时秒数（5–300）")),
        "当前同步密码" => (&icons::KEY_ROUND, Some("修改同步密码时填写原密码")),
        "新同步密码" => (&icons::KEY_ROUND, Some("新同步密码，至少 6 位")),
        "修改同步密码" => (&icons::KEY_ROUND, Some("轮换云端加密密钥")),
        "导出同步密钥包" => (&icons::FILE_TEXT, Some("换机或忘记云端密码时导出 Data Key")),
        "导入同步密钥包" => (&icons::FILE_TEXT, Some("从 JSON 密钥包恢复 Data Key")),
        "升级到 v2" => (
            &icons::KEY_ROUND,
            Some("改用密码确定性派生并全量重加密云端"),
        ),
        "以本机为准重加密" => (
            &icons::CLOUD_UPLOAD,
            Some("丢弃云端独有数据，用本机密钥全量覆盖"),
        ),
        "锁定同步加密" => (&icons::LOCK, Some("清除内存 Data Key，保留本机钥匙串缓存")),
        "忘记本机同步密码" => (&icons::LOCK, Some("删除钥匙串缓存，下次同步需重新输入")),
        "同步账本" => (
            &icons::REFRESH_CW,
            Some("桶指纹与推送/拉取水位线（排障用）"),
        ),
        "刷新账本" => (&icons::REFRESH_CW, Some("重新读取同步账本")),
        "上次同步" => (&icons::REFRESH_CW, Some("最近一次成功同步时间")),
        "推送水位线" => (&icons::CLOUD_UPLOAD, Some("已推送的远端游标")),
        "拉取水位线" => (&icons::CLOUD_DOWNLOAD, Some("已拉取的远端游标")),
        "远端清单" => (&icons::CLOUD, Some("远端对象清单")),
        "本机设备" => (&icons::INFO, Some("本机设备标识")),
        "读取中" => (&icons::INFO, Some("同步账本读取中")),
        "读取失败" => (&icons::TRIANGLE_ALERT, Some("同步账本读取失败")),
        // 备份
        "同步前自动备份" => (&icons::ARCHIVE, Some("同步前自动生成一份本地备份")),
        "仅保留最新" => (&icons::ARCHIVE, Some("只保留最新一份备份")),
        "导出不含已删除行" => (&icons::FILE_TEXT, Some("明文导出时不包含墓碑行")),
        "明文导出 JSON" => (&icons::FILE_TEXT, Some("导出可读 JSON（全部可同步表）")),
        "明文导出 CSV" => (&icons::FILE_TEXT, Some("导出任务表 CSV")),
        "导出 ICS" => (&icons::CALENDAR, Some("导出 RFC 5545 VTODO 到系统日历")),
        "导入 CSV / ICS" => (&icons::FILE_TEXT, Some("从 CSV 或 ICS 批量导入任务")),
        "恢复备份" => (&icons::FILE_TEXT, Some("预览备份内容后确认覆盖")),
        // 快捷键（说明即键位，右置键帽承载；此处只给图标）
        "命令面板"
        | "新建任务"
        | "全局搜索"
        | "撤销删除"
        | "打开设置"
        | "刷新"
        | "全局快速添加"
        | "快捷视图"
        | "关闭浮层 / 详情"
        | "列表导航"
        | "确认输入 / 提交" => (&icons::KEYBOARD, None),
        // 模板
        "模板" | "新建模板" => (
            &icons::COPY,
            Some("把常用任务骨架保存为模板（自包含 JSON）"),
        ),
        "名称" | "标题" | "备注" => (&icons::FILE_TEXT, None),
        "优先级" | "子任务" => (&icons::LIST_TODO, None),
        "截止偏移" => (&icons::CLOCK, None),
        // 冲突记录
        "筛选" => (&icons::FILTER, Some("筛选当前冲突列表")),
        "冲突记录" => (&icons::TRIANGLE_ALERT, Some("云同步冲突的恢复与忽略")),
        // 通知
        "每日摘要" => (&icons::BELL, Some("每天固定时刻推送待办摘要")),
        "摘要时间" => (&icons::CLOCK, Some("每日摘要的发送时间")),
        "今日摘要预览" => (&icons::BELL, Some("立即生成一条摘要预览")),
        "提醒" => (&icons::BELL, Some("到期提醒与持续提醒")),
        // 诊断
        "运行环境" => (&icons::INFO, Some("操作系统、架构与当前壳层版本")),
        "设备标识" => (
            &icons::INFO,
            Some("本机设备唯一标识（云同步清单与备份命名使用）"),
        ),
        "数据库体积" => (&icons::DATABASE, Some("SQLite 文件占用")),
        "附件缓存" => (&icons::HARD_DRIVE, Some("本地附件内容寻址缓存占用")),
        "墓碑行" => (&icons::ARCHIVE, Some("软删等待同步的行数")),
        "日志清单" => (&icons::FILE_TEXT, Some("读取日志目录内容")),
        "日志可读性" => (&icons::FILE_TEXT, Some("日志目录是否可读")),
        "日志目录" => (&icons::FOLDER, Some("logs/ 目录位置")),
        "最新日志" => (&icons::FILE_TEXT, Some("按修改时间最新的日志文件")),
        "数据库维护" => (
            &icons::DATABASE,
            Some("附件 GC / 日志 TTL / ANALYZE / VACUUM"),
        ),
        "本地未使用附件" => (&icons::PAPERCLIP, Some("附件账本中无任务引用的本地文件")),
        "云端存储" => (&icons::CLOUD, Some("云端诊断与单向同步（排障用）")),
        "云端仅推送" => (&icons::CLOUD_UPLOAD, Some("跳过拉取，只上传本机变更")),
        "云端先拉后推" => (&icons::CLOUD_DOWNLOAD, Some("先合并云端变更再上传本机")),
        "云端孤儿附件" => (&icons::CLOUD_UPLOAD, Some("云端清单未引用的附件对象")),
        "云端孤儿分桶" => (&icons::DATABASE, Some("回收 tables/ 下未引用的数据桶")),
        "诊断日志" => (
            &icons::FILE_TEXT,
            Some("logs/orbit.log（env_logger 文件目标）"),
        ),
        // 测试数据
        "测试数据" | "测试数据（仅开发构建）" => {
            (&icons::FLASK, Some("开发构建专用的示例数据播种与清除入口"))
        }
        "生成规模" => (&icons::FLASK, Some("示例任务条数：300 / 1,200 / 5,000")),
        "生成示例数据" => (
            &icons::FLASK,
            Some("写入示例项目、任务、子任务、提醒与关联（需两步确认）"),
        ),
        "清除示例数据" => (
            &icons::FLASK,
            Some("删除 dev-seed- 前缀的示例数据（需两步确认）"),
        ),
        // 关于 · 开源组件筛选/排序
        "筛选组件" => (&icons::FILTER, Some("按组件名、许可证或来源筛选开源组件")),
        "来源筛选" => (
            &icons::FILTER,
            Some("按来源归类筛选：全部 / Rune / 第三方 / Orbit"),
        ),
        "排序" => (
            &icons::ARROW_UP_DOWN,
            Some("按名称、许可证或来源排序，可切换升/降序"),
        ),
        "匹配组件" => (&icons::LAYERS, Some("当前筛选与排序下的开源组件数量")),
        // 关于
        "分区" => (
            &icons::LAYERS,
            Some("切换关于页页签：应用信息 / 更新日志 / 开源许可 / 开源组件"),
        ),
        "版本" => (&icons::INFO, Some("当前构建版本")),
        "应用版本" => (&icons::INFO, Some("当前构建版本")),
        "技术栈" => (
            &icons::LAYERS,
            Some("Rune + Rune Kit · orbit-core 业务核心"),
        ),
        "发现新版本" => (&icons::CLOUD_DOWNLOAD, Some("发现可安装的新版本")),
        "复制下载链接" => (&icons::COPY, Some("复制当前平台更新包地址（手动下载）")),
        "检查更新" => (&icons::REFRESH_CW, Some("手动检查应用更新")),
        "发布页" => (
            &icons::EXTERNAL_LINK,
            Some("GitHub Releases（手动下载 / 查看全部版本）"),
        ),
        "版本详情" => (&icons::FILE_TEXT, Some("查看该版本的逐条变更")),
        "摘要" => (&icons::FILE_TEXT, Some("本版本更新摘要")),
        "变更" => (&icons::FILE_TEXT, Some("本版本逐条变更记录")),
        "来源" => (&icons::INFO, Some("Rust 直接依赖（桌面壳）")),
        _ => (&icons::SETTINGS, None),
    }
}

// ── 设置搜索（Argus `argus-view-logic::section_search` 同口径）────────────────

/// 搜索折叠：小写，土耳其 `İ`/`ı` 统一折成 `i`（与 Argus `search_fold::fold` 一致）。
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

/// 卡片是否命中全部 token：分区名与卡片标题/说明任一命中即可；
/// 省略空格的混合输入（如「AI访问」）也匹配带空格文案。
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
            let section_name = SETTINGS_SECTIONS[*section as usize];
            let (_, description) = setting_meta(title);
            let mut terms = vec![(*title).to_string()];
            if let Some(description) = description {
                terms.push(description.to_string());
            }
            card_matches(&tokens, section_name, &terms)
        })
        .collect()
}

/// 动态设置条目：来自运行时数据（数据表/日志文件/备份/模板/OSS 组件/更新日志），
/// 与静态目录一起参与设置搜索；`title` 必须与界面行标签一致，定位高亮才能命中。
pub struct DynamicSetting {
    pub section: u8,
    pub title: String,
    pub description: String,
    pub icon: &'static Icon,
}

/// 设置搜索命中项：静态目录与动态条目统一形态，供结果页按分区渲染。
#[derive(Clone)]
pub struct SettingHit {
    pub section: u8,
    pub title: String,
    pub description: Option<String>,
    pub icon: &'static Icon,
}

/// 搜索设置（含动态条目）：先按目录顺序返回静态命中，再追加动态命中；
/// 同 `(分区, 标题)` 只保留先出现的一条（静态目录优先）。
pub fn search_settings_with_dynamic(query: &str, dynamic: &[DynamicSetting]) -> Vec<SettingHit> {
    let tokens = parse_query(query);
    if tokens.is_empty() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for &(section, title) in SETTINGS_CATALOG {
        let section_name = SETTINGS_SECTIONS[section as usize];
        let (icon, description) = setting_meta(title);
        let mut terms = vec![title.to_string()];
        if let Some(description) = description {
            terms.push(description.to_string());
        }
        if card_matches(&tokens, section_name, &terms) && seen.insert((section, title.to_string()))
        {
            hits.push(SettingHit {
                section,
                title: title.to_string(),
                description: description.map(str::to_string),
                icon,
            });
        }
    }
    for entry in dynamic {
        if entry.section as usize >= SETTINGS_SECTIONS.len() || entry.title.trim().is_empty() {
            continue;
        }
        let terms = vec![entry.title.clone(), entry.description.clone()];
        if card_matches(&tokens, SETTINGS_SECTIONS[entry.section as usize], &terms)
            && seen.insert((entry.section, entry.title.clone()))
        {
            hits.push(SettingHit {
                section: entry.section,
                title: entry.title.clone(),
                description: Some(entry.description.clone()),
                icon: entry.icon,
            });
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::{
        DynamicSetting, SETTINGS_CATALOG, SETTINGS_SECTIONS, card_matches, icons, parse_query,
        search_settings, search_settings_with_dynamic, setting_meta,
    };

    fn terms(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn catalog_is_in_range_and_unique() {
        for (section, title) in SETTINGS_CATALOG {
            assert!(
                (*section as usize) < SETTINGS_SECTIONS.len(),
                "分区越界：{section} {title}"
            );
            assert!(!title.trim().is_empty());
        }
        let mut seen = SETTINGS_CATALOG.to_vec();
        seen.sort_unstable();
        let before = seen.len();
        seen.dedup();
        assert_eq!(before, seen.len(), "目录存在重复 (分区, 标题)");
        assert!(SETTINGS_CATALOG.len() >= 110, "目录覆盖不足");
    }

    #[test]
    fn every_catalog_title_has_description_or_known_form_field() {
        // 快捷键行的右侧键帽即「值」，标题列只给图标与标题；
        // 模板表单字段同理（标题 + 右置输入框）。
        let form_fields = ["名称", "标题", "备注", "优先级", "子任务", "截止偏移"];
        for (section, title) in SETTINGS_CATALOG {
            if *section == 7 || form_fields.contains(title) {
                continue;
            }
            let (_, description) = setting_meta(title);
            assert!(
                description.is_some(),
                "设置项「{title}」（分区 {section}）缺说明"
            );
        }
    }

    #[test]
    fn unknown_title_falls_back_to_gear() {
        let (icon, description) = setting_meta("从未登记的设置项");
        assert_eq!(icon.name, "settings");
        assert!(description.is_none());
    }

    #[test]
    fn empty_and_whitespace_queries_match_everything() {
        assert!(parse_query("").is_empty());
        assert!(parse_query("   \t\n  ").is_empty());
        assert!(card_matches(
            &parse_query("   "),
            "语言与外观",
            &terms(&["主题"])
        ));
        assert!(search_settings("   ").is_empty());
    }

    #[test]
    fn matches_title_description_and_case_insensitively() {
        let card = terms(&["硬件加速", "使用 GPU 渲染界面，关闭后改为软件渲染。"]);
        assert!(card_matches(&parse_query("gpu"), "动画", &card));
        assert!(card_matches(&parse_query("GPU"), "动画", &card));
        assert!(card_matches(&parse_query("软件渲染"), "动画", &card));
        assert!(!card_matches(&parse_query("快捷键"), "动画", &card));
    }

    #[test]
    fn multi_token_query_can_span_section_and_card() {
        let desktop_opacity = terms(&["不透明度"]);
        let taskbar_opacity = terms(&["不透明度", "调整任务栏监控的背景透明度。"]);
        let tokens = parse_query("桌面 透明");
        assert!(card_matches(&tokens, "桌面监控", &desktop_opacity));
        assert!(!card_matches(&tokens, "任务栏监控", &taskbar_opacity));
        let both = parse_query("透明");
        assert!(card_matches(&both, "桌面监控", &desktop_opacity));
        assert!(card_matches(&both, "任务栏监控", &taskbar_opacity));
    }

    #[test]
    fn matches_spaced_mixed_script_labels_without_spaces() {
        assert!(card_matches(
            &parse_query("AI访问"),
            "AI 访问",
            &terms(&["允许 AI 客户端访问"])
        ));
        assert!(card_matches(
            &parse_query("cpu温度"),
            "阈值",
            &terms(&["CPU 温度", "GPU 温度"])
        ));
    }

    #[test]
    fn section_title_alone_matches_all_cards_in_section() {
        let hits = search_settings("同步");
        assert!(hits.contains(&(5, "同步密码")));
        assert!(hits.contains(&(5, "服务器地址")));
        assert!(hits.contains(&(6, "同步前自动备份")));
        assert!(!hits.contains(&(4, "主密码")));

        let hits = search_settings("服务器地址");
        assert_eq!(hits, vec![(5, "服务器地址")]);
    }

    #[test]
    fn search_matches_description_and_multi_token() {
        let hits = search_settings("安全 加密");
        assert!(hits.contains(&(4, "数据库加密")));
        let hits = search_settings("密码 同步");
        assert!(hits.contains(&(5, "同步密码")));
        assert!(hits.contains(&(5, "新同步密码")));
        assert!(!hits.contains(&(5, "服务器地址")));
        let hits = search_settings("access key");
        assert!(hits.contains(&(5, "用户名 / Access Key")));
    }

    #[test]
    fn dynamic_entries_join_search_and_dedupe() {
        let dynamic = vec![
            DynamicSetting {
                section: 11,
                title: "orbit-rune-2026-12-19.log".to_string(),
                description: "日志文件 · 12.0 KB".to_string(),
                icon: &icons::FILE_TEXT,
            },
            DynamicSetting {
                section: 8,
                title: "周报模板".to_string(),
                description: "任务模板 · 标题：周报".to_string(),
                icon: &icons::COPY,
            },
            DynamicSetting {
                section: 5,
                title: "服务器地址".to_string(),
                description: "重复静态项不应覆盖".to_string(),
                icon: &icons::CLOUD,
            },
        ];
        let hits = search_settings_with_dynamic("orbit-rune", &dynamic);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].section, 11);
        assert_eq!(hits[0].title, "orbit-rune-2026-12-19.log");
        assert!(
            hits[0]
                .description
                .as_deref()
                .is_some_and(|text| text.contains("日志文件"))
        );

        // 动态条目同样支持「分区名 + 标题/说明」多 token 跨段匹配。
        let hits = search_settings_with_dynamic("模板 周报", &dynamic);
        assert!(
            hits.iter()
                .any(|hit| hit.section == 8 && hit.title == "周报模板")
        );

        // 静态目录与动态条目同 (分区, 标题)：只保留静态命中一条。
        let hits = search_settings_with_dynamic("服务器地址", &dynamic);
        assert_eq!(
            hits.iter()
                .filter(|hit| hit.section == 5 && hit.title == "服务器地址")
                .count(),
            1
        );
        assert!(
            !hits
                .iter()
                .any(|hit| hit.description.as_deref() == Some("重复静态项不应覆盖"))
        );
        assert!(search_settings_with_dynamic("   ", &dynamic).is_empty());
    }

    #[test]
    fn turkish_dotted_capital_i_matches_a_plain_i() {
        let card = terms(&["Ayrıcalıklı hizmet", "İşlem önceliklerini değiştirir."]);
        assert!(card_matches(&parse_query("izin"), "İzinler", &card));
        assert!(card_matches(&parse_query("işlem"), "İzinler", &card));
        assert!(card_matches(&parse_query("AYRICALIKLI"), "İzinler", &card));
    }
}
