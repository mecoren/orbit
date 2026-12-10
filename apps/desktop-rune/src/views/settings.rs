//! 设置页（11 分区）：外观 / 待办 / 日历 / 通知 / 同步 / 备份 / 模板 /
//! 快捷键 / 诊断 / 安全 / 关于。
//!
//! 外壳几何照 GPUI `views/settings.rs`：左导航 184、内容最大宽 720、行 44、
//! 卡头 20/14、卡脚 11。所有开关/表单都落真实数据源（`orbit-core` 或
//! `rune_settings.json`），不摆空壳。

use rune::{Color, El, col, el, icon, row, text};
use rune_kit::TextInput;

use crate::logic;
use crate::state::{self, State, ThemeMode};
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets::{self, NONE};

pub fn render(s: &State, p: &Palette, dark: bool) -> El {
    let section = s.settings_section.min(10);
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
                        .child(if let Some((ok, message)) = &s.settings_message {
                            message_banner(p, *ok, message)
                        } else {
                            el()
                        })
                        .child(match section {
                            1 => todo_card(s, p),
                            2 => calendar_card(s, p),
                            3 => notification_card(s, p),
                            4 => sync_card(s, p, dark),
                            5 => backup_card(s, p, dark),
                            6 => template_card(s, p, dark),
                            7 => shortcut_card(p),
                            8 => diagnostics_card(s, p),
                            9 => security_card(s, p, dark),
                            10 => about_card(p),
                            _ => appearance_card(s, p),
                        }),
                ),
        )
}

fn nav(s: &State, p: &Palette, active: u8) -> El {
    let item = |key: &'static str, name: &'static str, ic: &'static rune::Icon, idx: u8| {
        let on = active == idx;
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
            .on_press(move |s: &mut State| s.open_settings(idx))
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
        .child(item("set-appearance", "外观", &icons::SUN, 0))
        .child(item("set-todo", "待办", &icons::LIST_TODO, 1))
        .child(item("set-calendar", "日历", &icons::CALENDAR, 2))
        .child(item("set-notify", "通知", &icons::BELL, 3))
        .child(item("set-sync", "同步", &icons::CLOUD, 4))
        .child(item("set-backup", "备份", &icons::HARD_DRIVE, 5))
        .child(item("set-template", "模板", &icons::COPY, 6))
        .child(item("set-keys", "快捷键", &icons::KEYBOARD, 7))
        .child(item("set-diagnostics", "诊断", &icons::BAR_CHART_3, 8))
        .child(item("set-security", "安全", &icons::SHIELD, 9))
        .child(item("set-about", "关于", &icons::INFO, 10))
        .child(el().grow(1.0))
        .child(
            text("改动自动保存 · 本地优先")
                .font(theme::TEXT_CAPTION)
                .color(p.faint)
                .px(SPACE_LG)
                .py(SPACE_MD),
        )
}

fn message_banner(p: &Palette, ok: bool, message: &str) -> El {
    let color = if ok { p.ok } else { p.danger };
    row()
        .key("settings-message")
        .w_full()
        .px(SPACE_XL)
        .py(SPACE_MD)
        .gap(SPACE_SM)
        .center_y()
        .radius(RADIUS_CARD)
        .fill(Color { a: 0.10, ..color })
        .child(
            icon(
                if ok {
                    &icons::CHECK
                } else {
                    &icons::TRIANGLE_ALERT
                },
                ICON_SM,
            )
            .color(color),
        )
        .child(
            text(message.to_string())
                .font(theme::TEXT_SMALL)
                .color(color)
                .grow(1.0)
                .wrap(),
        )
}

// ── 外观 ────────────────────────────────────────────────────────────────────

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
        "主题与界面密度",
        vec![
            setting_row(p, "主题", Some(segment)),
            setting_row(
                p,
                "侧栏折叠",
                Some(toggle(
                    p,
                    "pref-sidebar",
                    s.sidebar_collapsed,
                    "折叠侧栏",
                    |s| {
                        s.sidebar_collapsed = !s.sidebar_collapsed;
                        state::save_prefs(s);
                    },
                )),
            ),
            action_row(
                p,
                "数据目录",
                s.data_dir.display().to_string(),
                "打开目录",
                |s: &mut State| s.open_data_dir(),
            ),
            setting_row(
                p,
                "本地优先",
                Some(
                    text("无账号 · 无遥测 · 端到端加密")
                        .font(theme::TEXT_SMALL)
                        .color(p.faint),
                ),
            ),
        ],
    )
}

// ── 待办 ────────────────────────────────────────────────────────────────────

fn todo_card(s: &State, p: &Palette) -> El {
    let retention = s
        .settings_data
        .as_ref()
        .map(|d| d.trash_retention_days)
        .unwrap_or(30);
    let mut segment = row()
        .key("retention-segment")
        .h(CONTROL_MEDIUM + 4.0)
        .padding(2.0)
        .gap(2.0)
        .radius(RADIUS_MENU)
        .border(1.0, p.stroke)
        .fill(p.layer);
    for days in [0i64, 7, 30, 90] {
        let active = retention == days;
        segment = segment.child(
            el().key(format!("retention-{days}"))
                .role("button")
                .label(if days == 0 {
                    "永久".to_string()
                } else {
                    format!("{days} 天")
                })
                .h(CONTROL_MEDIUM)
                .px(SPACE_MD)
                .center()
                .radius(RADIUS)
                .fill(if active { p.control_checked } else { NONE })
                .border(
                    if active { 1.0 } else { 0.0 },
                    if active { p.stroke } else { NONE },
                )
                .hover(p.hover)
                .press(p.press)
                .on_press(move |s: &mut State| s.set_trash_retention(days))
                .child(
                    text(if days == 0 {
                        "永久".to_string()
                    } else {
                        format!("{days} 天")
                    })
                    .font(theme::TEXT_SMALL)
                    .color(if active { p.ink } else { p.muted }),
                ),
        );
    }
    settings_card(
        p,
        "待办",
        "列表与删除行为",
        vec![
            setting_row(
                p,
                "隐藏已完成",
                Some(toggle(
                    p,
                    "hide-completed",
                    s.hide_completed,
                    "隐藏已完成",
                    |s| {
                        s.hide_completed = !s.hide_completed;
                        s.rebuild_rows();
                        state::save_prefs(s);
                    },
                )),
            ),
            setting_row(p, "回收站保留", Some(segment)),
            setting_row(
                p,
                "完成规则",
                Some(
                    text("重复任务完成后的下一次实例由 Rust 核心生成")
                        .font(theme::TEXT_SMALL)
                        .color(p.faint),
                ),
            ),
        ],
    )
}

// ── 日历 ────────────────────────────────────────────────────────────────────

fn calendar_card(s: &State, p: &Palette) -> El {
    let mut week = row()
        .key("week-start-segment")
        .h(CONTROL_MEDIUM + 4.0)
        .padding(2.0)
        .gap(2.0)
        .radius(RADIUS_MENU)
        .border(1.0, p.stroke)
        .fill(p.layer);
    for (idx, label) in [(0u8, "周一"), (1, "周日")] {
        let active = s.calendar_week_start == idx;
        week = week.child(
            el().key(format!("week-start-{idx}"))
                .role("button")
                .label(label)
                .h(CONTROL_MEDIUM)
                .px(SPACE_MD)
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
                    s.calendar_week_start = idx;
                    s.set_calendar_prefs();
                })
                .child(text(label).font(theme::TEXT_SMALL).color(if active {
                    p.ink
                } else {
                    p.muted
                })),
        );
    }
    let holiday_auto = s
        .settings_data
        .as_ref()
        .map(|d| d.holiday_auto)
        .unwrap_or(true);
    let last_update = s
        .settings_data
        .as_ref()
        .map(|d| logic::format_local_datetime(d.holiday_last_update_ms))
        .unwrap_or_else(|| "从未".to_string());
    settings_card(
        p,
        "日历",
        "周起始、周数与节假日",
        vec![
            setting_row(p, "每周起始", Some(week)),
            setting_row(
                p,
                "显示周数",
                Some(toggle(
                    p,
                    "show-weeks",
                    s.calendar_show_weeks,
                    "显示周数",
                    |s| {
                        s.calendar_show_weeks = !s.calendar_show_weeks;
                        s.set_calendar_prefs();
                    },
                )),
            ),
            setting_row(
                p,
                "农历与节假日",
                Some(toggle(
                    p,
                    "show-lunar",
                    s.calendar_lunar,
                    "显示农历",
                    |s| {
                        s.calendar_lunar = !s.calendar_lunar;
                        s.set_calendar_prefs();
                    },
                )),
            ),
            setting_row(
                p,
                "节假日自动更新",
                Some(toggle(
                    p,
                    "holiday-auto",
                    holiday_auto,
                    "自动更新",
                    move |s| {
                        s.set_holiday_auto(!holiday_auto);
                    },
                )),
            ),
            action_row(
                p,
                "上次更新",
                last_update,
                "立即刷新",
                |s: &mut State| s.refresh_holidays(),
            ),
        ],
    )
}

// ── 通知 ────────────────────────────────────────────────────────────────────

fn notification_card(s: &State, p: &Palette) -> El {
    let data = s.settings_data.as_ref();
    let enabled = data.map(|d| d.digest_enabled).unwrap_or(false);
    let hour = data.map(|d| d.digest_hour).unwrap_or(9);
    let mut hours = row()
        .key("digest-hour-segment")
        .h(CONTROL_MEDIUM + 4.0)
        .padding(2.0)
        .gap(2.0)
        .radius(RADIUS_MENU)
        .border(1.0, p.stroke)
        .fill(p.layer);
    for h in [8i64, 9, 10, 18, 20] {
        let active = hour == h;
        hours = hours.child(
            el().key(format!("digest-hour-{h}"))
                .role("button")
                .label(format!("{h}:00"))
                .h(CONTROL_MEDIUM)
                .px(SPACE_MD)
                .center()
                .radius(RADIUS)
                .fill(if active { p.control_checked } else { NONE })
                .border(
                    if active { 1.0 } else { 0.0 },
                    if active { p.stroke } else { NONE },
                )
                .hover(p.hover)
                .press(p.press)
                .on_press(move |s: &mut State| s.set_digest_prefs(enabled, h))
                .child(
                    text(format!("{h}:00"))
                        .font(theme::TEXT_SMALL)
                        .color(if active { p.ink } else { p.muted }),
                ),
        );
    }
    settings_card(
        p,
        "通知",
        "每日摘要与提醒",
        vec![
            setting_row(
                p,
                "每日摘要",
                Some(toggle(
                    p,
                    "digest-enabled",
                    enabled,
                    "每日摘要",
                    move |s| {
                        s.set_digest_prefs(!enabled, hour);
                    },
                )),
            ),
            setting_row(p, "摘要时间", Some(hours)),
            setting_row(
                p,
                "提醒",
                Some(
                    text("提醒时间由任务详情维护；到期项在应用内提示")
                        .font(theme::TEXT_SMALL)
                        .color(p.faint),
                ),
            ),
        ],
    )
}

// ── 同步 ────────────────────────────────────────────────────────────────────

fn sync_card(s: &State, p: &Palette, dark: bool) -> El {
    let kit = s.kit(dark);
    let data = s.settings_data.as_ref();
    let config = data.and_then(|d| d.sync_config.as_ref());
    let mut proto = row()
        .key("sync-proto-segment")
        .h(CONTROL_MEDIUM + 4.0)
        .padding(2.0)
        .gap(2.0)
        .radius(RADIUS_MENU)
        .border(1.0, p.stroke)
        .fill(p.layer);
    for (idx, label) in [(0u8, "WebDAV"), (1, "S3 / OSS")] {
        let active = s.sync_protocol == idx;
        proto = proto.child(
            el().key(format!("sync-proto-{idx}"))
                .role("button")
                .label(label)
                .h(CONTROL_MEDIUM)
                .px(SPACE_MD)
                .center()
                .radius(RADIUS)
                .fill(if active { p.control_checked } else { NONE })
                .border(
                    if active { 1.0 } else { 0.0 },
                    if active { p.stroke } else { NONE },
                )
                .hover(p.hover)
                .press(p.press)
                .on_press(move |s: &mut State| s.sync_protocol = idx)
                .child(text(label).font(theme::TEXT_SMALL).color(if active {
                    p.ink
                } else {
                    p.muted
                })),
        );
    }
    let status = config
        .map(|c| {
            format!(
                "{} · {} · 上次同步 {}",
                c.protocol,
                c.endpoint,
                c.last_synced_at
                    .map(logic::format_local_datetime)
                    .unwrap_or_else(|| "从未".to_string())
            )
        })
        .unwrap_or_else(|| "尚未配置云同步".to_string());
    let history = data.map(|d| d.sync_history.as_slice()).unwrap_or(&[]);
    let mut history_rows = col().key("sync-history").w_full();
    for row_ in history.iter().take(10) {
        history_rows = history_rows.child(
            row()
                .key(format!("sync-history-{}", row_.id))
                .w_full()
                .h(30.0)
                .px(SPACE_XL)
                .gap(SPACE_MD)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
                .child(
                    text(row_.sync_type.clone())
                        .font(theme::TEXT_SMALL)
                        .color(p.muted)
                        .w(80.0),
                )
                .child(
                    text(logic::format_local_datetime(row_.started_at))
                        .font(theme::TEXT_CAPTION)
                        .color(p.faint)
                        .w(130.0),
                )
                .child(
                    text(format!(
                        "{} 推 / {} 拉",
                        row_.pushed_count, row_.pulled_count
                    ))
                    .font(theme::TEXT_CAPTION)
                    .color(p.faint)
                    .grow(1.0),
                )
                .child(text(row_.status.clone()).font(theme::TEXT_CAPTION).color(
                    if row_.status == "success" {
                        p.ok
                    } else {
                        p.danger
                    },
                )),
        );
    }
    if history.is_empty() {
        history_rows = history_rows.child(
            text("暂无同步历史")
                .font(theme::TEXT_XS)
                .color(p.faint)
                .px(SPACE_XL)
                .py(SPACE_MD),
        );
    }

    let (has_sync, unlocked) = crate::service::sync_crypto_status(&s.data_dir);
    let fields = vec![
        setting_row(p, "同步方式", Some(proto)),
        setting_row(
            p,
            "同步密钥",
            Some(info_text(
                p,
                if unlocked {
                    "已解锁".to_string()
                } else if has_sync {
                    "已设置，未解锁".to_string()
                } else {
                    "未设置".to_string()
                },
            )),
        ),
        text_field_row(
            p,
            "同步密码",
            TextInput::new(&s.sync_crypto_password)
                .placeholder(if has_sync {
                    "输入同步密码解锁"
                } else {
                    "首次设置同步密码"
                })
                .secure()
                .width(None)
                .height(28.0)
                .on_edit(|s: &mut State| &mut s.sync_crypto_password)
                .on_submit(|s: &mut State, _| s.submit_sync_crypto_password())
                .build(kit),
        ),
        action_row(
            p,
            "同步密钥操作",
            if has_sync {
                "解锁本机 Data Key"
            } else {
                "生成并保存 Data Key"
            },
            if has_sync { "解锁" } else { "设置" },
            |s: &mut State| s.submit_sync_crypto_password(),
        ),
        text_field_row(
            p,
            "服务器地址",
            TextInput::new(&s.sync_endpoint)
                .placeholder("https://dav.example.com/dav")
                .plain()
                .width(None)
                .height(28.0)
                .on_edit(|s: &mut State| &mut s.sync_endpoint)
                .build(kit),
        ),
        text_field_row(
            p,
            "用户名 / Access Key",
            TextInput::new(&s.sync_user)
                .placeholder("用户名或 Access Key")
                .plain()
                .width(None)
                .height(28.0)
                .on_edit(|s: &mut State| &mut s.sync_user)
                .build(kit),
        ),
        text_field_row(
            p,
            "密码 / Secret",
            TextInput::new(&s.sync_password)
                .placeholder("留空沿用已保存凭据")
                .secure()
                .width(None)
                .height(28.0)
                .on_edit(|s: &mut State| &mut s.sync_password)
                .build(kit),
        ),
        text_field_row(
            p,
            "Bucket",
            TextInput::new(&s.sync_bucket)
                .placeholder("S3 桶名（WebDAV 可留空）")
                .plain()
                .width(None)
                .height(28.0)
                .on_edit(|s: &mut State| &mut s.sync_bucket)
                .build(kit),
        ),
        text_field_row(
            p,
            "Region / 路径",
            TextInput::new(&s.sync_region)
                .placeholder("区域（如 auto / us-east-1）")
                .plain()
                .width(None)
                .height(28.0)
                .on_edit(|s: &mut State| &mut s.sync_region)
                .build(kit),
        ),
        text_field_row(
            p,
            "远端目录",
            TextInput::new(&s.sync_path)
                .placeholder("base_path，可留空")
                .plain()
                .width(None)
                .height(28.0)
                .on_edit(|s: &mut State| &mut s.sync_path)
                .build(kit),
        ),
        setting_row(
            p,
            "跳过 TLS 校验",
            Some(toggle(
                p,
                "sync-skip-tls",
                s.sync_skip_tls,
                "跳过 TLS 校验",
                |s| {
                    s.sync_skip_tls = !s.sync_skip_tls;
                },
            )),
        ),
        setting_row(
            p,
            "自动同步",
            Some(toggle(
                p,
                "sync-auto",
                s.sync_auto_sync,
                "自动同步",
                |s| {
                    s.sync_auto_sync = !s.sync_auto_sync;
                },
            )),
        ),
    ];
    let mut card = settings_card(p, "同步", "WebDAV / S3 / OSS", fields);
    card = card.child(
        col()
            .key("sync-status")
            .w_full()
            .px(SPACE_XL)
            .py(SPACE_LG)
            .gap(SPACE_SM)
            .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
            .child(
                text(status)
                    .font(theme::TEXT_SMALL)
                    .color(if config.is_some() { p.ink } else { p.faint })
                    .wrap(),
            )
            .child(
                row()
                    .gap(SPACE_MD)
                    .child(action_button(
                        p,
                        "sync-save",
                        "保存配置",
                        true,
                        |s: &mut State| s.save_sync_form(),
                    ))
                    .child(action_button(
                        p,
                        "sync-test",
                        "测试连接",
                        false,
                        |s: &mut State| s.test_sync_connection(),
                    ))
                    .child(action_button(
                        p,
                        "sync-run",
                        "立即同步",
                        false,
                        |s: &mut State| s.run_sync_now(),
                    ))
                    .child(action_button(
                        p,
                        "sync-disconnect",
                        "断开同步",
                        false,
                        |s: &mut State| s.disconnect_sync(),
                    )),
            ),
    );
    card.child(
        col()
            .key("sync-history-card")
            .w_full()
            .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
            .child(
                text("同步历史")
                    .font(theme::TEXT_SMALL_MEDIUM)
                    .color(p.muted)
                    .px(SPACE_XL)
                    .py(SPACE_MD),
            )
            .child(history_rows),
    )
}

// ── 备份 ────────────────────────────────────────────────────────────────────

fn backup_card(s: &State, p: &Palette, dark: bool) -> El {
    let kit = s.kit(dark);
    let data = s.settings_data.as_ref();
    let prefs = data.map(|d| d.backup_prefs.clone()).unwrap_or_default();
    let backups = data.map(|d| d.backups.as_slice()).unwrap_or(&[]);
    let mut list = col().key("backup-list").w_full();
    for item in backups.iter().take(20) {
        let path = item.file_path.display().to_string();
        list = list.child(
            row()
                .key(format!("backup-{}", item.filename))
                .w_full()
                .h(34.0)
                .px(SPACE_XL)
                .gap(SPACE_MD)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
                .child(icon(&icons::HARD_DRIVE, ICON_XS).color(p.muted))
                .child(
                    text(item.filename.clone())
                        .font(theme::TEXT_SMALL)
                        .color(p.ink)
                        .grow(1.0)
                        .truncate(),
                )
                .child(
                    text(format_size(item.file_size as i64))
                        .font(theme::TEXT_CAPTION)
                        .color(p.faint),
                )
                .child(
                    text(logic::format_local_datetime(item.modified_at * 1000))
                        .font(theme::TEXT_CAPTION)
                        .color(p.faint),
                )
                .child(widgets::icon_button_small(
                    p,
                    format!("backup-del-{}", item.filename),
                    &icons::X,
                    "删除备份",
                    false,
                    move |s: &mut State| s.delete_backup(path.clone()),
                )),
        );
    }
    if backups.is_empty() {
        list = list.child(
            text("暂无本地备份")
                .font(theme::TEXT_XS)
                .color(p.faint)
                .px(SPACE_XL)
                .py(SPACE_MD),
        );
    }
    let mut card = settings_card(
        p,
        "备份",
        "全量备份、明文导出与恢复",
        vec![
            setting_row(
                p,
                "同步前自动备份",
                Some(toggle(
                    p,
                    "backup-auto",
                    prefs.local_backup_enabled,
                    "自动备份",
                    move |s| s.set_backup_auto(!prefs.local_backup_enabled),
                )),
            ),
            setting_row(
                p,
                "仅保留最新",
                Some(toggle(
                    p,
                    "backup-keep",
                    prefs.keep_latest,
                    "仅保留最新",
                    move |s| s.set_backup_keep_latest(!prefs.keep_latest),
                )),
            ),
            action_row(
                p,
                "导出本地备份",
                "生成 .orfullsync 到数据目录 backups/",
                "立即导出",
                |s: &mut State| s.export_backup(false),
            ),
            action_row(
                p,
                "明文导出 JSON",
                "导出全部可同步表（不含墓碑）",
                "导出",
                |s: &mut State| s.export_plaintext(false),
            ),
            action_row(
                p,
                "明文导出 CSV",
                "导出任务表 CSV",
                "导出",
                |s: &mut State| s.export_plaintext(true),
            ),
            action_row(
                p,
                "导出 ICS",
                "RFC 5545 VTODO",
                "导出",
                |s: &mut State| s.export_ics(),
            ),
            text_field_row(
                p,
                "恢复备份",
                TextInput::new(&s.backup_path)
                    .placeholder("备份文件绝对路径 .orfullsync")
                    .plain()
                    .width(None)
                    .height(28.0)
                    .on_edit(|s: &mut State| &mut s.backup_path)
                    .on_submit(|s: &mut State, _| s.import_backup())
                    .build(kit),
            ),
        ],
    );
    card = card.child(
        col()
            .key("backup-actions")
            .w_full()
            .px(SPACE_XL)
            .py(SPACE_LG)
            .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
            .child(row().gap(SPACE_MD).child(action_button(
                p,
                "backup-import",
                "从路径恢复",
                false,
                |s: &mut State| s.import_backup(),
            ))),
    );
    card.child(
        col()
            .key("backup-list-card")
            .w_full()
            .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
            .child(
                text("本地备份")
                    .font(theme::TEXT_SMALL_MEDIUM)
                    .color(p.muted)
                    .px(SPACE_XL)
                    .py(SPACE_MD),
            )
            .child(list),
    )
}

// ── 模板 ────────────────────────────────────────────────────────────────────

fn template_card(s: &State, p: &Palette, dark: bool) -> El {
    let kit = s.kit(dark);
    let templates = s
        .snapshot
        .as_ref()
        .map(|snap| snap.templates.as_slice())
        .unwrap_or(&[]);
    let mut list = col().key("template-list").w_full();
    for template in templates {
        let id = template.id;
        let name = template.name.clone();
        list = list.child(
            row()
                .key(format!("template-{id}"))
                .w_full()
                .h(40.0)
                .px(SPACE_XL)
                .gap(SPACE_MD)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
                .child(icon(&icons::COPY, ICON_SM).color(p.muted))
                .child(
                    text(name)
                        .font(theme::TEXT_SMALL)
                        .color(p.ink)
                        .grow(1.0)
                        .truncate(),
                )
                .child(action_button(
                    p,
                    "template-apply",
                    "新建任务",
                    false,
                    move |s| s.apply_template(id),
                ))
                .child(widgets::icon_button_small(
                    p,
                    format!("template-del-{id}"),
                    &icons::X,
                    "删除模板",
                    false,
                    move |s: &mut State| s.delete_template(id),
                )),
        );
    }
    if templates.is_empty() {
        list = list.child(
            text("暂无模板")
                .font(theme::TEXT_XS)
                .color(p.faint)
                .px(SPACE_XL)
                .py(SPACE_MD),
        );
    }
    settings_card(
        p,
        "模板",
        "模板内容为 JSON：title / notes / priority / due_offset_days / subtasks",
        vec![
            list,
            text_field_row(
                p,
                "模板名称",
                TextInput::new(&s.template_name)
                    .placeholder("如：周报")
                    .plain()
                    .width(None)
                    .height(28.0)
                    .on_edit(|s: &mut State| &mut s.template_name)
                    .build(kit),
            ),
            text_field_row(
                p,
                "模板内容 JSON",
                TextInput::new(&s.template_payload)
                    .placeholder("{\"title\":\"写周报\",\"priority\":2,\"due_offset_days\":1}")
                    .plain()
                    .width(None)
                    .height(28.0)
                    .on_edit(|s: &mut State| &mut s.template_payload)
                    .on_submit(|s: &mut State, _| s.create_template())
                    .build(kit),
            ),
            action_row(
                p,
                "新建模板",
                "留空内容时按名称生成标题",
                "创建",
                |s: &mut State| s.create_template(),
            ),
        ],
    )
}

// ── 快捷键 ──────────────────────────────────────────────────────────────────

fn shortcut_card(p: &Palette) -> El {
    let rows = [
        ("命令面板", "Ctrl+K"),
        ("新建任务", "Ctrl+N"),
        ("全局搜索", "Ctrl+F"),
        ("刷新", "Ctrl+R"),
        ("快捷视图", "Ctrl+1 … Ctrl+8"),
        ("关闭浮层 / 详情", "Esc"),
        ("列表导航", "↑ / ↓"),
        ("确认输入 / 提交", "Enter"),
    ];
    let children: Vec<El> = rows
        .iter()
        .map(|(name, keys)| setting_row(p, name, Some(widgets::kbd(p, keys))))
        .collect();
    settings_card(p, "快捷键", "键盘操作一览", children)
}

// ── 诊断 ────────────────────────────────────────────────────────────────────

fn diagnostics_card(s: &State, p: &Palette) -> El {
    let diagnostics = s
        .settings_data
        .as_ref()
        .and_then(|d| d.diagnostics.as_ref());
    let mut rows = vec![
        setting_row(
            p,
            "数据库体积",
            Some(info_text(
                p,
                diagnostics
                    .map(|d| format_size(d.db_size_bytes))
                    .unwrap_or_else(|| "—".to_string()),
            )),
        ),
        setting_row(
            p,
            "附件缓存",
            Some(info_text(
                p,
                diagnostics
                    .map(|d| {
                        format!(
                            "{}（{} 个文件）",
                            format_size(d.attachment_cache_bytes),
                            d.attachment_cache_files
                        )
                    })
                    .unwrap_or_else(|| "—".to_string()),
            )),
        ),
        setting_row(
            p,
            "墓碑行",
            Some(info_text(
                p,
                diagnostics
                    .map(|d| d.tombstone_rows.to_string())
                    .unwrap_or_else(|| "—".to_string()),
            )),
        ),
    ];
    if let Some(diagnostics) = diagnostics {
        let mut tables = diagnostics.table_rows.clone();
        tables.sort_by_key(|row| std::cmp::Reverse(row.rows));
        for table in tables.into_iter().take(8) {
            rows.push(setting_row(
                p,
                &table.table,
                Some(info_text(p, table.rows.to_string())),
            ));
        }
    }
    rows.push(action_row(
        p,
        "数据库维护",
        "附件 GC / 日志 TTL / ANALYZE / VACUUM",
        "立即维护",
        |s: &mut State| s.run_maintenance(),
    ));
    rows.push(action_row(
        p,
        "数据目录",
        s.data_dir.display().to_string(),
        "打开",
        |s: &mut State| s.open_data_dir(),
    ));
    settings_card(p, "诊断", "本地库读数与维护（只读聚合）", rows)
}

// ── 安全 ────────────────────────────────────────────────────────────────────

fn security_card(s: &State, p: &Palette, dark: bool) -> El {
    let kit = s.kit(dark);
    let encrypted = s.encrypted;
    let mut rows = vec![setting_row(
        p,
        "数据库加密",
        Some(info_text(
            p,
            if encrypted {
                "已启用 SQLCipher（主密码）".to_string()
            } else {
                "未加密（明文库）".to_string()
            },
        )),
    )];
    if encrypted {
        rows.push(text_field_row(
            p,
            "当前密码",
            TextInput::new(&s.master_old)
                .placeholder("主密码")
                .secure()
                .width(None)
                .height(28.0)
                .on_edit(|s: &mut State| &mut s.master_old)
                .build(kit),
        ));
        rows.push(text_field_row(
            p,
            "新密码",
            TextInput::new(&s.master_new)
                .placeholder("至少 8 位")
                .secure()
                .width(None)
                .height(28.0)
                .on_edit(|s: &mut State| &mut s.master_new)
                .build(kit),
        ));
        rows.push(text_field_row(
            p,
            "确认新密码",
            TextInput::new(&s.master_confirm)
                .placeholder("再输入一次")
                .secure()
                .width(None)
                .height(28.0)
                .on_edit(|s: &mut State| &mut s.master_confirm)
                .build(kit),
        ));
        rows.push(action_row(
            p,
            "修改主密码",
            "数据库密钥不变，仅重新包装",
            "修改",
            |s: &mut State| s.change_master_password(),
        ));
        rows.push(action_row(
            p,
            "清除主密码",
            "数据库迁移为明文，需重启应用",
            "清除",
            |s: &mut State| s.clear_master_password(),
        ));
    } else {
        rows.push(text_field_row(
            p,
            "主密码",
            TextInput::new(&s.master_new)
                .placeholder("至少 8 位")
                .secure()
                .width(None)
                .height(28.0)
                .on_edit(|s: &mut State| &mut s.master_new)
                .build(kit),
        ));
        rows.push(text_field_row(
            p,
            "确认主密码",
            TextInput::new(&s.master_confirm)
                .placeholder("再输入一次")
                .secure()
                .width(None)
                .height(28.0)
                .on_edit(|s: &mut State| &mut s.master_confirm)
                .build(kit),
        ));
        rows.push(action_row(
            p,
            "启用加密",
            "迁移为 SQLCipher 加密库，完成后需重启",
            "设置主密码",
            |s: &mut State| s.set_master_password(),
        ));
    }
    settings_card(p, "安全", "主密码与数据库加密", rows)
}

// ── 关于 ────────────────────────────────────────────────────────────────────

fn about_card(p: &Palette) -> El {
    let versions = orbit_core::models::changelog::all();
    let mut rows = vec![
        setting_row(
            p,
            "版本",
            Some(info_text(p, env!("CARGO_PKG_VERSION").to_string())),
        ),
        setting_row(
            p,
            "本地优先",
            Some(info_text(p, "无账号 · 无遥测 · 端到端加密".to_string())),
        ),
        setting_row(
            p,
            "数据目录",
            Some(info_text(p, "与 Tauri / GPUI 壳共用".to_string())),
        ),
    ];
    for version in versions.iter().take(6) {
        rows.push(setting_row(
            p,
            &format!("{} · {}", version.version, version.date),
            Some(
                text(version.summary.clone())
                    .font(theme::TEXT_CAPTION)
                    .color(p.faint)
                    .max_w(420.0)
                    .truncate(),
            ),
        ));
    }
    settings_card(p, "关于", "循迹 Orbit", rows)
}

// ── 原语 ────────────────────────────────────────────────────────────────────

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
                .w(180.0),
        )
        .child(el().grow(1.0));
    if let Some(control) = control {
        r = r.child(control);
    }
    r
}

fn text_field_row(p: &Palette, label: &str, input: El) -> El {
    row()
        .key(format!("field-{label}"))
        .w_full()
        .h(52.0)
        .px(SPACE_XL)
        .gap(SPACE_XL)
        .center_y()
        .child(
            text(label.to_string())
                .font(theme::TEXT_SMALL)
                .color(p.ink)
                .w(180.0),
        )
        .child(
            el().grow(1.0)
                .min_w(0.0)
                .h(32.0)
                .px(SPACE_SM)
                .center_y()
                .radius(RADIUS)
                .border(1.0, p.stroke)
                .fill(p.control)
                .child(input),
        )
}

fn action_row(
    p: &Palette,
    label: &str,
    desc: impl Into<String>,
    action: &'static str,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    row()
        .key(format!("action-{label}"))
        .w_full()
        .min_h(44.0)
        .px(SPACE_XL)
        .gap(SPACE_LG)
        .center_y()
        .child(
            text(label.to_string())
                .font(theme::TEXT_SMALL)
                .color(p.ink)
                .w(180.0),
        )
        .child(
            text(desc.into())
                .font(theme::TEXT_CAPTION)
                .color(p.faint)
                .grow(1.0)
                .truncate(),
        )
        .child(action_button(p, "row-action", action, false, on_press))
}

fn action_button(
    p: &Palette,
    key: &'static str,
    label: &'static str,
    primary: bool,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .help(label)
        .focusable(true)
        .h(28.0)
        .px(SPACE_LG)
        .center()
        .radius(RADIUS)
        .fill(if primary { p.accent } else { p.control })
        .border(if primary { 0.0 } else { 1.0 }, p.stroke)
        .hover(if primary {
            Color {
                a: 0.88,
                ..p.accent
            }
        } else {
            p.control_hover
        })
        .press(p.press)
        .on_press(on_press)
        .child(
            text(label)
                .font(theme::TEXT_SMALL_MEDIUM)
                .color(if primary { p.on_accent } else { p.muted }),
        )
}

fn info_text(p: &Palette, value: String) -> El {
    text(value).font(theme::TEXT_SMALL).color(p.muted)
}

fn toggle(
    p: &Palette,
    key: &'static str,
    on: bool,
    label: &'static str,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    el().key(key)
        .role("switch")
        .label(label)
        .checked(on)
        .focusable(true)
        .w(38.0)
        .h(22.0)
        .radius(11.0)
        .fill(if on { p.accent } else { p.control })
        .motion(rune::Spring::new(0.2, 0.0))
        .on_press(on_press)
        .child(
            el().absolute(if on { 18.0 } else { 2.0 }, 2.0)
                .size(18.0, 18.0)
                .radius(9.0)
                .fill(p.control_checked)
                .shadow(1.0, 3.0, p.stroke),
        )
}

fn format_size(bytes: i64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}
