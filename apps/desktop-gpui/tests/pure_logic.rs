//! 纯逻辑集成测试入口。
//!
//! 只覆盖不依赖 GPUI 渲染的类型（日期/排序/分组/解析/统计分档），
//! 因此不会触发 `app.rs` 渲染树的泛型代码生成。
//!
//! 运行：`cargo test --test pure_logic`

use orbit_gpui::date_utils;
use orbit_gpui::kanban_group;
use orbit_gpui::logic;
use orbit_gpui::project_tree;
use orbit_gpui::quick_add;
use orbit_gpui::settings as gpui_settings;
use orbit_gpui::single_instance;
use orbit_gpui::state;
use orbit_gpui::stats_data;
use orbit_gpui::theme;
use orbit_gpui::ui::tokens;
use std::collections::BTreeMap;
use std::collections::HashSet;

// 以下四例原在 logic.rs 的 #[cfg(test)]。CI 不再编译 lib test（gpui 宏展开
// 在 lib test 上会超栈/病态慢），统一放集成测试随 pure_logic 跑。

#[test]
fn shortcut_groups_are_well_formed() {
    assert!(!logic::SHORTCUT_GROUPS.is_empty());
    for (group, items) in logic::SHORTCUT_GROUPS {
        assert!(!group.is_empty(), "快捷键分组名不能为空");
        assert!(!items.is_empty(), "分组 {group} 至少一条");
        for (keys, description) in *items {
            assert!(!keys.is_empty(), "分组 {group} 的键位不能为空");
            assert!(!description.is_empty(), "分组 {group} 的说明不能为空");
        }
    }
}

#[test]
fn cursor_step_clamps_and_initializes_edges() {
    assert_eq!(logic::next_cursor_index(None, 0, 1), None);
    assert_eq!(logic::next_cursor_index(None, 3, 1), Some(0));
    assert_eq!(logic::next_cursor_index(None, 3, -1), Some(2));
    assert_eq!(logic::next_cursor_index(Some(0), 3, -1), Some(0));
    assert_eq!(logic::next_cursor_index(Some(2), 3, 1), Some(2));
    assert_eq!(logic::next_cursor_index(Some(1), 5, 10), Some(4));
    assert_eq!(logic::next_cursor_index(Some(4), 5, -10), Some(0));
}

#[test]
fn undo_stack_is_lifo_and_bounded() {
    let mut stack = logic::UndoStack::new(3);
    assert_eq!(stack.pop(), None);
    for value in 1..=4 {
        stack.push(value);
    }
    assert_eq!(stack.len(), 3);
    assert_eq!(stack.pop(), Some(4));
    assert_eq!(stack.pop(), Some(3));
    assert_eq!(stack.pop(), Some(2));
    assert_eq!(stack.pop(), None);
}

#[test]
fn undo_stack_supports_lookup_remove_and_retain() {
    let mut stack = logic::UndoStack::new(10);
    stack.push(1);
    stack.push(2);
    stack.push(3); // 栈顶 3 → 2 → 1
    assert_eq!(stack.position(|value| *value == 2), Some(1));
    assert_eq!(stack.remove(1), Some(2));
    stack.retain(|value| *value != 1);
    assert_eq!(stack.len(), 1);
    assert_eq!(stack.pop(), Some(3));
}

/// N2：乐观字段写只有命中排序键/搜索维度才允许整表重投影，其余走行级 patch。
#[test]
fn optimistic_patch_classifies_order_sensitive_fields() {
    let mut content = orbit_gpui::service::empty_task_update();
    content.description = Some(Some("补充".into()));
    content.percent_done = Some(40.);
    content.duration_minutes = Some(Some(45));
    content.repeat_mode = Some(1);
    // 开始日期只在按开始时间排序时影响顺序；默认手动档下是纯展示字段。
    content.start_date = Some(Some(1_700_000_000_000));
    assert!(!logic::optimistic_patch_touches_order(
        &content,
        "",
        state::SortKey::Manual
    ));
    assert!(logic::optimistic_patch_touches_order(
        &content,
        "",
        state::SortKey::Start
    ));

    for structural in [
        "done",
        "due_date",
        "project_id",
        "is_favorite",
        "my_day_date",
        "position",
        "priority",
        "status",
    ] {
        let mut input = orbit_gpui::service::empty_task_update();
        match structural {
            "done" => input.done = Some(1),
            "due_date" => input.due_date = Some(Some(1_700_000_000_000)),
            "project_id" => input.project_id = Some(Some(7)),
            "is_favorite" => input.is_favorite = Some(1),
            "my_day_date" => input.my_day_date = Some(Some(1_700_000_000_000)),
            "position" => input.position = Some(2.),
            "priority" => input.priority = Some(3),
            "status" => input.status = Some("doing".into()),
            _ => unreachable!(),
        }
        assert!(
            logic::optimistic_patch_touches_order(&input, "", state::SortKey::Manual),
            "{structural} 必须触发重投影"
        );
    }

    let mut title = orbit_gpui::service::empty_task_update();
    title.title = Some("新标题".into());
    assert!(!logic::optimistic_patch_touches_order(
        &title,
        "",
        state::SortKey::Manual
    ));
    assert!(logic::optimistic_patch_touches_order(
        &title,
        "",
        state::SortKey::Title
    ));
    assert!(logic::optimistic_patch_touches_order(
        &title,
        "关键词",
        state::SortKey::Manual
    ));
}

#[test]
fn date_utils_day_buckets_are_monotonic() {
    // 跨年边界必须单调（365/366 天拼接曾致错位）。
    let base = 1_700_000_000_000;
    let day = 86_400_000;
    let a = date_utils::start_of_day(base);
    let b = date_utils::start_of_day(base + day);
    assert!(b > a, "相邻两日的日界必须单调递增");
    assert_eq!(b - a, day, "同一天长度的相邻日界差应为一整天");
}

#[test]
fn date_utils_day_key_is_stable() {
    let base = 1_700_000_000_000;
    let key = date_utils::day_key(base);
    assert_eq!(key, date_utils::day_key(date_utils::start_of_day(base)));
    assert_eq!(key.len(), 10, "YYYY-MM-DD");
}

#[test]
fn date_utils_weekday_cn_matches_local_day() {
    use chrono::TimeZone as _;
    // 2026-12-17 为星期四；周日为每周最后一位（日历右栏日头/议程日头共用）。
    let dt = chrono::Local
        .with_ymd_and_hms(2026, 12, 17, 12, 0, 0)
        .single()
        .unwrap();
    assert_eq!(date_utils::weekday_cn(dt.timestamp_millis()), "星期四");
    assert_eq!(
        date_utils::weekday_cn(dt.timestamp_millis() + 3 * 86_400_000),
        "星期日"
    );
}

#[test]
fn priority_labels_match_react_constants() {
    assert_eq!(
        state::PRIORITY_LABELS,
        ["无", "低", "中", "高", "紧急", "立即处理"]
    );
    assert_eq!(state::PRIORITY_COLOR.len(), 6);
    assert_eq!(state::STATUS_COLOR.len(), 3);
    // 主题强调色取 Miuix UI 蓝 #3482FF（可点控件与数据的统一主蓝）。
    assert_eq!(state::TODO_ACCENT, 0x3482FF);
}

#[test]
fn kanban_group_by_cycles_and_labels() {
    let all = kanban_group::GroupBy::ALL;
    assert_eq!(all.len(), 5);
    let mut current = kanban_group::GroupBy::Status;
    for _ in 0..5 {
        current = current.next();
    }
    assert_eq!(
        current,
        kanban_group::GroupBy::Status,
        "五档循环一周应回到起点"
    );
    for group in all {
        assert!(!group.label().is_empty());
    }
}

/// 固定「现在」= 2024-01-15 10:00 本地时间，避免测试随真实时钟漂移。
fn fixed_now_ms() -> i64 {
    use chrono::{Local, TimeZone};
    Local
        .with_ymd_and_hms(2024, 1, 15, 10, 0, 0)
        .single()
        .expect("fixed local time")
        .timestamp_millis()
}

#[test]
fn quick_add_parses_priority() {
    let projects: Vec<quick_add::ProjectRef> = Vec::new();
    let labels: Vec<quick_add::LabelRef> = Vec::new();
    let ctx = quick_add::QuickInputContext {
        projects: &projects,
        labels: &labels,
        now_ms: fixed_now_ms(),
    };
    let parsed = quick_add::parse_quick_input("!3 写周报", &ctx);
    assert_eq!(parsed.priority, 3, "`!3` 应解析为优先级 3");
    assert!(parsed.title.contains("写周报"), "标题应保留正文");
}

#[test]
fn quick_add_parses_relative_day() {
    let projects: Vec<quick_add::ProjectRef> = Vec::new();
    let labels: Vec<quick_add::LabelRef> = Vec::new();
    let ctx = quick_add::QuickInputContext {
        projects: &projects,
        labels: &labels,
        now_ms: fixed_now_ms(),
    };
    let parsed = quick_add::parse_quick_input("明天 交报告", &ctx);
    assert!(parsed.title.contains("交报告"), "标题应保留正文");
    assert!(parsed.due_date.is_some(), "「明天」应解析出截止日期");
    assert!(!parsed.due_has_time, "「明天」不带显式时刻");
}

// === 统计分档与热力图布局 ===

#[test]
fn heat_level_spans_four_bands() {
    // 0 → 0 档；最大值的 1/4、2/4、3/4、4/4 应落在递增档位。
    assert_eq!(stats_data::heat_level(0, 10), 0);
    let a = stats_data::heat_level(3, 10);
    let b = stats_data::heat_level(6, 10);
    let c = stats_data::heat_level(10, 10);
    assert!(a <= b && b <= c, "档位必须随完成数单调不减");
    assert_eq!(c, 4, "满值应落在最高档");
}

#[test]
fn heat_level_handles_zero_max() {
    // 全年零完成时不能除零，也不能把 0 判成有颜色。
    assert_eq!(stats_data::heat_level(0, 0), 0);
}

#[test]
fn done_percent_handles_zero_total() {
    assert_eq!(stats_data::done_percent(0, 0), 0.0);
    assert_eq!(stats_data::done_percent(1, 0), 0.0);
    assert_eq!(stats_data::done_percent(3, 4), 75.0);
}

#[test]
fn heatmap_date_range_covers_a_year() {
    use chrono::NaiveDate;
    let today = NaiveDate::from_ymd_opt(2024, 6, 15).unwrap();
    let (start, end) = stats_data::heatmap_date_range(2024, today);
    assert_eq!(end, today, "当前年的末日 = 今天");
    let span = (end - start).num_days();
    assert!(
        (363..=365).contains(&span),
        "窗口应约为一整年，实际 {span} 天"
    );

    let (h_start, h_end) = stats_data::heatmap_date_range(2023, today);
    assert_eq!(h_start, NaiveDate::from_ymd_opt(2023, 1, 1).unwrap());
    assert_eq!(h_end, NaiveDate::from_ymd_opt(2023, 12, 31).unwrap());
}

#[test]
fn format_day_key_pads_month_and_day() {
    use chrono::NaiveDate;
    let date = NaiveDate::from_ymd_opt(2024, 3, 7).unwrap();
    assert_eq!(stats_data::format_day_key(date), "2024-03-07");
}

// === 项目树（父子/防环/后代聚合）===

#[test]
fn normalize_parent_uuid_treats_blank_as_none() {
    assert_eq!(project_tree::normalize_parent_uuid(None), None);
    assert_eq!(project_tree::normalize_parent_uuid(Some("")), None);
    assert_eq!(project_tree::normalize_parent_uuid(Some("   ")), None);
    assert_eq!(
        project_tree::normalize_parent_uuid(Some(" abc ")),
        Some("abc".to_string())
    );
}

// === 日期分桶 ===

#[test]
fn day_start_is_idempotent() {
    let base = 1_700_000_000_000;
    let once = logic::day_start(base);
    let twice = logic::day_start(once);
    assert_eq!(once, twice, "日界再取一次不应漂移");
    assert!(once <= base, "日界不晚于原时间点");
    assert!(base - once < 86_400_000, "日界与原时间点在同一天内");
}

#[test]
fn today_helpers_are_ordered() {
    let today_zero = logic::today_zero();
    let today_end = logic::today_end();
    let week_end = logic::week_end();
    assert!(today_zero < today_end, "今日零点应早于今日末");
    assert!(today_end <= week_end, "今日末不应晚于本周末");
    assert_eq!(today_end - today_zero, 86_400_000, "今日跨度应为一整天");
}

// ── 看板五档分组（kanban_group.rs） ──────────────────────────────────────
#[test]
fn kanban_group_by_key_roundtrips() {
    for mode in orbit_gpui::kanban_group::GroupBy::ALL {
        assert_eq!(
            orbit_gpui::kanban_group::GroupBy::from_key(mode.key()),
            mode
        );
    }
    assert_eq!(
        orbit_gpui::kanban_group::GroupBy::from_key("nonsense"),
        orbit_gpui::kanban_group::GroupBy::Project
    );
}

// ── 窗口存档钳制（window_state.rs） ──────────────────────────────────────
#[test]
fn window_state_clamp_shrinks_to_smaller_display() {
    use orbit_gpui::window_state::WindowState;
    let state = WindowState {
        x: 24.,
        y: 17.,
        width: 1186.,
        height: 1243.,
        maximized: false,
    };
    let clamped = state.clamp_to((0., 0., 1254., 705.));
    assert_eq!(clamped.height, 705.);
    assert_eq!(clamped.y, 0.);
}

#[test]
fn window_state_clamp_pulls_offscreen_origin_back() {
    use orbit_gpui::window_state::WindowState;
    let state = WindowState {
        x: 2000.,
        y: 900.,
        width: 1280.,
        height: 832.,
        maximized: false,
    };
    let clamped = state.clamp_to((0., 0., 1254., 705.));
    assert!(clamped.x >= 0. && clamped.x + clamped.width <= 1254.);
    assert!(clamped.y >= 0. && clamped.y + clamped.height <= 705.);
}

// ── 日历拖拽改期（logic::reschedule_due） ─────────────────────────────────
fn local_ms(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> i64 {
    use chrono::{Local, TimeZone};
    Local
        .with_ymd_and_hms(year, month, day, hour, minute, 0)
        .single()
        .expect("valid local time")
        .timestamp_millis()
}

#[test]
fn reschedule_due_keeps_time_of_day() {
    let original = local_ms(2026, 12, 4, 9, 30);
    let target = local_ms(2026, 12, 8, 0, 0);
    let next = logic::reschedule_due(Some(original), target).expect("date should change");
    assert_eq!(next, local_ms(2026, 12, 8, 9, 30));
}

#[test]
fn reschedule_due_same_day_is_noop() {
    let original = local_ms(2026, 12, 4, 18, 0);
    let target = local_ms(2026, 12, 4, 0, 0);
    assert_eq!(logic::reschedule_due(Some(original), target), None);
}

#[test]
fn reschedule_due_midnight_and_empty_fall_back_to_eighteen() {
    let target = local_ms(2026, 12, 8, 0, 0);
    assert_eq!(
        logic::reschedule_due(Some(local_ms(2026, 12, 4, 0, 0)), target),
        Some(local_ms(2026, 12, 8, 18, 0))
    );
    assert_eq!(
        logic::reschedule_due(None, target),
        Some(local_ms(2026, 12, 8, 18, 0))
    );
}

#[test]
fn batch_due_plan_keeps_times_and_skips_idempotent_rows() {
    let target = local_ms(2026, 12, 8, 0, 0);
    let items = vec![
        (1, Some(local_ms(2026, 12, 8, 10, 30))), // 同日 → 跳过
        (2, Some(local_ms(2026, 12, 4, 9, 30))),  // 保留时分
        (3, Some(local_ms(2026, 12, 4, 0, 0))),   // 本地零点 → 18:00
        (4, None),                                // 无截止 → 18:00
    ];
    assert_eq!(
        logic::plan_batch_due(&items, Some(target)),
        vec![
            (2, Some(local_ms(2026, 12, 8, 9, 30))),
            (3, Some(local_ms(2026, 12, 8, 18, 0))),
            (4, Some(local_ms(2026, 12, 8, 18, 0))),
        ]
    );
    // 清除档：已无截止的跳过，其余写 None。
    assert_eq!(
        logic::plan_batch_due(&items, None),
        vec![(1, None), (2, None), (3, None)]
    );
}

// ── 自启 / 更新版本判据 ──────────────────────────────────────────────────
#[test]
fn autostart_hidden_flag_is_exact_match() {
    let args = |raw: &[&str]| raw.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(orbit_gpui::autostart::launched_hidden(&args(&[
        "orbit-gpui.exe",
        "--hidden"
    ])));
    assert!(!orbit_gpui::autostart::launched_hidden(&args(&[
        "orbit-gpui.exe"
    ])));
    assert!(!orbit_gpui::autostart::launched_hidden(&args(&[
        "orbit-gpui.exe",
        "--hidden=1"
    ])));
}

#[test]
fn updater_pubkey_parses() {
    use base64::Engine as _;
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(orbit_gpui::updater::UPDATE_PUBKEY)
        .expect("pubkey base64");
    let text = String::from_utf8(decoded).expect("pubkey utf8");
    assert!(
        minisign_verify::PublicKey::decode(&text).is_ok(),
        "embedded minisign pubkey must decode"
    );
}

#[test]
fn updater_version_comparison() {
    assert!(orbit_gpui::updater::is_newer("0.1.5", "0.1.4"));
    assert!(!orbit_gpui::updater::is_newer("0.1.4", "0.1.4"));
    assert!(!orbit_gpui::updater::is_newer("0.1.3", "0.1.4"));
    assert!(orbit_gpui::updater::versions_equivalent("v1.2.3", "1.2.3"));
}

#[test]
fn attachment_mime_and_size_formatting() {
    use orbit_gpui::logic::{format_size, mime_from_name};
    assert_eq!(mime_from_name("截图.PNG"), "image/png");
    assert_eq!(mime_from_name("report.final.pdf"), "application/pdf");
    assert_eq!(mime_from_name("noext"), "application/octet-stream");
    assert_eq!(format_size(512), "512 B");
    assert_eq!(format_size(1536), "1.5 KB");
    assert_eq!(format_size(3 * 1024 * 1024), "3.0 MB");
}

#[test]
fn select_collapse_starts_from_current_entrance_height() {
    use orbit_gpui::ui::select::collapse_progress;
    assert!((collapse_progress(1., 0., true) - 1.).abs() < 1e-6);
    assert!((collapse_progress(1., 41.5, true) - 0.5).abs() < 1e-6);
    assert!((collapse_progress(1., 83., true) - 0.).abs() < 1e-6);
    assert!((collapse_progress(0.5, 0., true) - 0.5).abs() < 1e-6);
    assert!((collapse_progress(0.5, 41.5, true) - 0.25).abs() < 1e-6);
    assert_eq!(collapse_progress(1., 200., true), 0.);
    assert_eq!(collapse_progress(0.7, 10., false), 0.);
}

#[test]
fn cloud_unused_selection_helpers_match_tauri() {
    use orbit_gpui::logic::{
        cloud_attachment_label, cloud_item_bytes, cloud_kind_label, cloud_last_modified_label,
        cloud_selection_summary, cloud_toggle_all,
    };
    assert_eq!(cloud_item_bytes(2048, 4096), 2048);
    assert_eq!(cloud_item_bytes(0, 4096), 4096);
    assert_eq!(cloud_item_bytes(0, -5), 0);
    assert_eq!(cloud_attachment_label(" 报告.pdf ", "abcdef"), "报告.pdf");
    assert_eq!(
        cloud_attachment_label("  ", "0123456789abcdef"),
        "0123456789ab…"
    );
    assert_eq!(cloud_kind_label("chunked"), "分片");
    assert_eq!(cloud_kind_label("both"), "整包+分片");
    assert_eq!(cloud_kind_label("whole"), "整包");
    assert_eq!(cloud_last_modified_label(0), "时间未知");
    let stamp = cloud_last_modified_label(1_767_225_600);
    assert_eq!(stamp.len(), 10);
    assert!(stamp.contains('-'));
    let items = vec![("a".to_string(), 100u64), ("b".to_string(), 200u64)];
    assert_eq!(
        cloud_selection_summary(&items, &HashSet::new()),
        (0, 0, false)
    );
    let mut selected = HashSet::from(["a".to_string()]);
    assert_eq!(cloud_selection_summary(&items, &selected), (1, 100, false));
    selected.extend(items.iter().map(|(hash, _)| hash.clone()));
    assert_eq!(cloud_selection_summary(&items, &selected), (2, 300, true));
    assert!(cloud_toggle_all(&items, &selected).is_empty());
    assert_eq!(cloud_toggle_all(&items, &HashSet::new()).len(), 2);
}

#[test]
fn template_payload_parsing() {
    use orbit_gpui::logic::{parse_template_payload, template_due_date};
    let payload = r#"{"title":"周报","notes":"本周进展","priority":3,"due_offset_days":2,"subtasks":["收集数据","写总结"],"unknown":1}"#;
    let parsed = parse_template_payload(payload).expect("合法 payload");
    assert_eq!(parsed.title.as_deref(), Some("周报"));
    assert_eq!(parsed.notes.as_deref(), Some("本周进展"));
    assert_eq!(parsed.priority, Some(3));
    assert_eq!(parsed.due_offset_days, Some(2));
    assert_eq!(parsed.subtasks.len(), 2);
    assert!(parse_template_payload("not-json").is_none());
    assert!(parse_template_payload("[1,2]").is_none());
    // 截止偏移按本地日界（当天零点 + N 天）；断言与 today_zero 的相对差，
    // 不假设 epoch 毫秒能被一天整除（东八区本地零点带 +8h 偏移）。
    let due = template_due_date(2);
    assert_eq!(due, orbit_gpui::logic::today_zero() + 2 * 86_400_000);
}

#[test]
fn saved_filter_conditions_match() {
    use orbit_core::models::business::TodoTaskListItem;
    use orbit_gpui::logic::{
        SavedFilterConditions, matches_saved_filter, parse_saved_filter_conditions,
    };
    let task = TodoTaskListItem {
        id: 7,
        title: "写周报".into(),
        description: None,
        project_id: Some(3),
        priority: 4,
        status: "doing".into(),
        done: 0,
        done_at: None,
        due_date: Some(1_000),
        start_date: None,
        repeat_mode: 0,
        percent_done: 0.0,
        position: 1.0,
        is_favorite: 1,
        my_day_date: None,
        duration_minutes: None,
        is_deleted: 0,
        created_at: 500,
        updated_at: 500,
    };
    let conditions = parse_saved_filter_conditions(
        r#"{"status":"doing","priority_min":3,"project_ids":[3],"label_ids":[9],"due_within_days":1,"favorite_only":true}"#,
    )
    .expect("合法条件");
    assert!(matches_saved_filter(
        &task,
        &conditions,
        0,
        &[9, 12],
        false,
        true,
        false
    ));
    // 标签不含 9 → 不命中；逾期条件在未完成且 due < 今天零点时命中。
    assert!(!matches_saved_filter(
        &task,
        &conditions,
        0,
        &[12],
        false,
        true,
        false
    ));
    let overdue = parse_saved_filter_conditions(r#"{"due_overdue":true}"#).unwrap();
    assert!(matches_saved_filter(
        &task,
        &overdue,
        2_000,
        &[],
        false,
        false,
        false
    ));
    let bad = SavedFilterConditions::default();
    assert!(matches_saved_filter(
        &task,
        &bad,
        0,
        &[],
        false,
        false,
        false
    ));
}

#[test]
fn logbook_groups_done_by_day_desc() {
    use orbit_core::models::business::TodoTaskListItem;
    use orbit_gpui::logic::{DAY_MS, ListRow, build_list_projection, today_zero};
    use orbit_gpui::state::{Prefs, QuickView, Selection};

    let done_task = |id: i64, done_at: i64| TodoTaskListItem {
        id,
        title: format!("任务 {id}"),
        description: None,
        project_id: None,
        priority: 0,
        status: "done".into(),
        done: 1,
        done_at: Some(done_at),
        due_date: None,
        start_date: None,
        repeat_mode: 0,
        percent_done: 100.0,
        position: id as f64,
        is_favorite: 0,
        my_day_date: None,
        duration_minutes: None,
        is_deleted: 0,
        created_at: 1_000 + id,
        updated_at: 1_000 + id,
    };
    let today = today_zero();
    let tasks = [
        // 昨天完成（组 2），今早完成（组 1 内较早），上午完成（组 1 内较晚）。
        done_task(1, today - DAY_MS + 3_600_000),
        done_task(2, today + 3_600_000),
        done_task(3, today + 7_200_000),
    ];
    let projection = build_list_projection(
        &tasks,
        Selection::QuickView(QuickView::Done),
        &Prefs::default(),
        "",
        &Default::default(),
        None,
    );
    let rows = &projection.rows;

    assert!(
        matches!(&rows[0], ListRow::DoneDay(day) if day.label == "今天" && day.count == 2),
        "最新完成日应排在最前，且今天组含两条"
    );
    assert!(matches!(&rows[1], ListRow::Task(task) if tasks[*task].id == 3));
    assert!(matches!(&rows[2], ListRow::Task(task) if tasks[*task].id == 2));
    assert!(
        matches!(&rows[3], ListRow::DoneDay(day) if day.label != "今天" && day.count == 1),
        "昨天组应带具体日期与条数"
    );
    assert!(matches!(&rows[4], ListRow::Task(task) if tasks[*task].id == 1));
}

#[test]
fn weekly_review_collects_overdue_undated_stalled() {
    use orbit_gpui::logic::collect_weekly_review;

    let day = 86_400_000i64;
    let now = 1_700_000_000_000i64;
    let make = |id: i64, done: i32, due: Option<i64>, updated_at: i64| {
        orbit_core::models::business::TodoTaskListItem {
            id,
            title: format!("任务 {id}"),
            description: None,
            project_id: None,
            priority: 0,
            status: "pending".into(),
            done,
            done_at: None,
            due_date: due,
            start_date: None,
            repeat_mode: 0,
            percent_done: 0.0,
            position: id as f64,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 1,
            updated_at,
        }
    };
    let buckets = collect_weekly_review(
        &[
            make(1, 0, Some(now - day), now),
            make(2, 0, None, now),
            make(3, 0, Some(now + day), now - 8 * day),
            make(4, 1, Some(now - day), now - 8 * day),
        ],
        now,
    );
    assert_eq!(
        buckets
            .overdue
            .iter()
            .map(|task| task.id)
            .collect::<Vec<_>>(),
        vec![1]
    );
    assert_eq!(
        buckets
            .undated
            .iter()
            .map(|task| task.id)
            .collect::<Vec<_>>(),
        vec![2]
    );
    assert_eq!(
        buckets
            .stalled
            .iter()
            .map(|task| task.id)
            .collect::<Vec<_>>(),
        vec![3]
    );
    assert!(
        buckets.stalled.iter().all(|task| task.done == 0),
        "已完成任务不进回顾"
    );
}

/// N6：处置后在桶内就地摘除（不重建整桶），剩余任务保持原序。
#[test]
fn weekly_review_removes_handled_ids_in_place() {
    use orbit_gpui::logic::{collect_weekly_review, remove_review_task_ids};

    let day = 86_400_000i64;
    let now = 1_700_000_000_000i64;
    let make = |id: i64, due: Option<i64>, updated_at: i64| {
        orbit_core::models::business::TodoTaskListItem {
            id,
            title: format!("任务 {id}"),
            description: None,
            project_id: None,
            priority: 0,
            status: "pending".into(),
            done: 0,
            done_at: None,
            due_date: due,
            start_date: None,
            repeat_mode: 0,
            percent_done: 0.0,
            position: id as f64,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 1,
            updated_at,
        }
    };
    let mut buckets = collect_weekly_review(
        &[
            make(1, Some(now - day), now),
            make(2, Some(now - day), now),
            make(3, None, now - 8 * day),
        ],
        now,
    );
    let mut overdue = std::mem::take(&mut buckets.overdue);
    remove_review_task_ids(&mut overdue, &[1]);
    assert_eq!(
        overdue.iter().map(|task| task.id).collect::<Vec<_>>(),
        vec![2]
    );

    let mut stalled = std::mem::take(&mut buckets.stalled);
    remove_review_task_ids(&mut stalled, &[]);
    assert_eq!(
        stalled.iter().map(|task| task.id).collect::<Vec<_>>(),
        vec![3]
    );
    remove_review_task_ids(&mut stalled, &[3]);
    assert!(stalled.is_empty());
}

#[test]
fn about_lists_cover_gpui_dependencies() {
    use orbit_gpui::about_data::{COMPONENTS, LICENSES};
    assert!(LICENSES.len() >= 10, "开源许可清单不应为空");
    assert!(COMPONENTS.len() >= 15, "开源组件清单不应为空");
    for row in LICENSES {
        assert!(!row.name.is_empty() && !row.license.is_empty());
        assert!(row.homepage.starts_with("https://"));
    }
    assert!(
        COMPONENTS.iter().any(|row| row.name == "gpui-kit"),
        "清单必须包含实际渲染组件库"
    );
    assert!(
        COMPONENTS.iter().any(|row| row.name == "orbit-core"),
        "清单必须包含业务核心"
    );
    let core = COMPONENTS
        .iter()
        .find(|row| row.name == "orbit-core")
        .expect("清单必须包含业务核心");
    assert_eq!(
        core.version,
        env!("CARGO_PKG_VERSION"),
        "关于页 orbit-core 版本必须与壳版本单一来源一致"
    );
}

#[test]
fn midpoint_positions() {
    use orbit_gpui::logic::midpoint;
    assert_eq!(midpoint(None, None), 50_000.0);
    assert_eq!(midpoint(Some(0.0), Some(100.0)), 50.0);
    assert_eq!(midpoint(Some(10.0), None), 50_005.0);
    assert_eq!(midpoint(None, Some(10.0)), 5.0);
}

#[test]
fn crypto_bundle_json_parses_for_import() {
    // 恢复页导入密钥包只依赖 SyncCryptoMeta 的 serde 形状；损坏 JSON 必须被拒。
    let json = r#"{"salt":"AAAA","encrypted_data_key":"AAAA","data_key_nonce":"AAAA","iterations":600000,"key_derivation":"v2"}"#;
    let meta: orbit_core::sync_crypto::SyncCryptoMeta =
        serde_json::from_str(json).expect("合法密钥包必须可解析");
    assert_eq!(meta.iterations, 600_000);
    assert_eq!(meta.key_derivation.as_deref(), Some("v2"));
    assert!(serde_json::from_str::<orbit_core::sync_crypto::SyncCryptoMeta>("{}").is_err());
}

#[test]
fn template_payload_builder_matches_tauri_shape() {
    use orbit_gpui::views::settings::build_template_payload_json;
    let json = build_template_payload_json("  标题  ", "备注", 3, "2", "a\n\n b ")
        .expect("合法草稿必须生成 payload");
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["title"], "标题");
    assert_eq!(value["notes"], "备注");
    assert_eq!(value["priority"], 3);
    assert_eq!(value["due_offset_days"], 2);
    assert_eq!(value["subtasks"], serde_json::json!(["a", "b"]));

    assert_eq!(
        build_template_payload_json("", "", 0, "", "").unwrap(),
        "{}"
    );
    assert!(build_template_payload_json("", "", 0, "abc", "").is_err());
}

#[test]
fn master_password_setup_unlock_and_clear_roundtrip() {
    // 验证「启用加密 → 重启进解锁页 → 解锁 → 清除密码 → 回到明文库」全链路。
    // 用独立临时目录，避免污染开发库；PBKDF2 600k 两轮约 1~2s。
    use orbit_gpui::service::{self, BootOutcome};
    let dir =
        std::env::temp_dir().join(format!("orbit-gpui-master-pw-test-{}", std::process::id()));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let outcome = service::boot_dir(dir.clone()).await.expect("首次建库");
        let BootOutcome::Ready { pool, .. } = outcome else {
            panic!("全新目录不应要求解锁");
        };
        service::setup_master_password(&pool, &dir, "password123")
            .await
            .expect("启用加密");
        let outcome = service::boot_dir(dir.clone()).await.expect("重启建库");
        assert!(matches!(outcome, BootOutcome::UnlockRequired));

        let (pool, _) = service::unlock_dir(dir.clone(), "password123".into())
            .await
            .expect("解锁加密库");
        service::clear_master_password(&pool, &dir, "password123")
            .await
            .expect("清除主密码");
        let outcome = service::boot_dir(dir.clone()).await.expect("再次建库");
        assert!(matches!(outcome, BootOutcome::Ready { .. }));
    });
    let _ = std::fs::remove_dir_all(&dir);
}

// ===== 时间轴时间块（logic.rs 的对标纯函数）=====
use chrono::TimeZone;
use orbit_core::models::business::TodoTaskListItem;

fn timeline_task(
    id: i64,
    start: Option<i64>,
    due: Option<i64>,
    duration: Option<i64>,
) -> TodoTaskListItem {
    TodoTaskListItem {
        id,
        title: format!("任务{id}"),
        description: None,
        project_id: None,
        priority: 0,
        status: "todo".into(),
        done: 0,
        done_at: None,
        due_date: due,
        start_date: start,
        repeat_mode: 0,
        percent_done: 0.0,
        position: 0.0,
        is_favorite: 0,
        my_day_date: None,
        duration_minutes: duration,
        is_deleted: 0,
        created_at: 0,
        updated_at: 0,
    }
}

#[test]
fn sort_title_is_case_insensitive_and_ties_created_desc() {
    use orbit_gpui::state::{SortDir, SortKey};
    let mut lower = timeline_task(1, None, None, None);
    lower.title = "beta".into();
    lower.created_at = 10;
    let mut upper = timeline_task(2, None, None, None);
    upper.title = "Alpha".into();
    upper.created_at = 20;
    let mut tie = timeline_task(3, None, None, None);
    tie.title = "Beta".into();
    tie.created_at = 30;
    let mut tasks = vec![lower, upper, tie];

    // P8：小写标题只算一次；大小写不敏感，同值决胜 = 创建时间倒序。
    logic::sort_tasks(&mut tasks, SortKey::Title, SortDir::Asc);
    assert_eq!(
        tasks.iter().map(|task| task.id).collect::<Vec<_>>(),
        vec![2, 3, 1]
    );

    logic::sort_tasks(&mut tasks, SortKey::Title, SortDir::Desc);
    assert_eq!(
        tasks.iter().map(|task| task.id).collect::<Vec<_>>(),
        vec![3, 1, 2]
    );
}

#[test]
fn daily_activity_buckets_created_and_done_by_local_day() {
    let today = orbit_gpui::date_utils::start_of_day(local_ms(2026, 12, 9, 12, 0));
    let mut today_task = timeline_task(1, None, None, None);
    today_task.created_at = local_ms(2026, 12, 9, 9, 0);
    let mut oldest = timeline_task(2, None, None, None);
    oldest.created_at = local_ms(2026, 12, 3, 23, 50);
    let mut outside = timeline_task(3, None, None, None);
    outside.created_at = local_ms(2026, 11, 1, 10, 0);
    outside.done = 1;
    outside.done_at = Some(local_ms(2026, 12, 8, 18, 0));

    let (created, done) = logic::daily_activity(&[today_task, oldest, outside], today);
    // 下标 0 = 6 天前，6 = 今天；窗口外任务不计。
    assert_eq!(created, [1, 0, 0, 0, 0, 0, 1]);
    assert_eq!(done, [0, 0, 0, 0, 0, 1, 0]);
}

#[test]
fn timeline_has_time_part_uses_local_wall_clock() {
    assert!(!logic::has_time_part(None));
    assert!(!logic::has_time_part(Some(local_ms(2026, 1, 5, 0, 0))));
    assert!(logic::has_time_part(Some(local_ms(2026, 1, 5, 9, 30))));
}

#[test]
fn timeline_block_prefers_explicit_start_then_due_minus_duration() {
    let explicit = timeline_task(1, Some(local_ms(2026, 1, 5, 9, 0)), None, Some(45));
    let block = logic::task_time_block(&explicit).expect("显式 start 应成块");
    assert_eq!(block.duration_min, 45);
    assert_eq!(block.start_ms, local_ms(2026, 1, 5, 9, 0));

    let derived = timeline_task(2, None, Some(local_ms(2026, 1, 5, 10, 30)), None);
    let block = logic::task_time_block(&derived).expect("带时刻 due 应倒推成块");
    assert_eq!(block.duration_min, logic::DEFAULT_BLOCK_MINUTES);
    assert_eq!(block.start_ms, local_ms(2026, 1, 5, 10, 30) - 30 * 60_000);

    let date_only = timeline_task(
        3,
        Some(local_ms(2026, 1, 5, 0, 0)),
        Some(local_ms(2026, 1, 6, 0, 0)),
        None,
    );
    assert!(
        logic::task_time_block(&date_only).is_none(),
        "纯日期任务不进时间轴"
    );
}

#[test]
fn timeline_layout_clamps_to_day_and_assigns_lanes() {
    let day = logic::day_start(local_ms(2026, 1, 5, 12, 0));
    let block = logic::TaskTimeBlock {
        task_id: 1,
        title: "跨夜".into(),
        start_ms: day - 30 * 60_000,
        duration_min: 60,
        done: false,
        day_start_ms: day,
    };
    let (top, height) = logic::layout_time_block(&block, day);
    assert_eq!(top, 0.0, "起点早于当日零点贴顶");
    assert!((height - 0.5 / 24.0).abs() < 1e-9, "视觉截断到前 30 分钟");

    let lanes = logic::assign_lanes(&[(0.0, 0.4), (0.2, 0.6), (0.5, 0.9)]);
    assert_eq!(lanes, vec![0, 1, 0], "重叠块贪心复用最早空闲车道");
    let lanes = logic::assign_lanes(&[]);
    assert!(lanes.is_empty());
}

#[test]
fn timeline_snap_and_move_respect_grid() {
    assert_eq!(logic::snap_minutes_delta(0.0, 48.0), 0);
    assert_eq!(logic::snap_minutes_delta(48.0, 48.0), 60, "一小时对应 48px");
    assert_eq!(
        logic::snap_minutes_delta(5.0, 48.0),
        0,
        "不足 7.5 分钟吸附回原处"
    );
    assert_eq!(
        logic::snap_minutes_delta(8.0, 48.0),
        15,
        "8px 吸附到 15 分钟"
    );
    assert_eq!(logic::snap_day_delta(100.0, 100.0, 7, 3), 1);
    assert_eq!(
        logic::snap_day_delta(-1000.0, 100.0, 7, 1),
        -1,
        "越界夹回边界列"
    );

    let task = timeline_task(1, Some(local_ms(2026, 1, 5, 10, 0)), None, Some(60));
    let block = logic::task_time_block(&task).unwrap();
    let (start, column) = logic::resolve_timeslot_move(&block, 0, 7, 100.0, 48.0, 48.0, 100.0);
    assert_eq!(column, 1, "右移一列");
    assert_eq!(start, local_ms(2026, 1, 6, 11, 0), "次日同时刻 +1 小时");

    let (start, column) = logic::resolve_timeslot_move(&block, 0, 7, 0.0, -100_000.0, 48.0, 100.0);
    assert_eq!(column, 0);
    assert_eq!(start, local_ms(2026, 1, 5, 0, 0), "上越界夹到当日零点");
}

#[test]
fn timeline_resize_clamps_to_quarter_hour_and_day() {
    assert_eq!(logic::resolve_timeslot_resize(30, 48.0, 48.0), 90);
    assert_eq!(
        logic::resolve_timeslot_resize(30, -100_000.0, 48.0),
        logic::MIN_SLOT_MINUTES
    );
    assert_eq!(
        logic::resolve_timeslot_resize(1440, 100_000.0, 48.0),
        logic::MAX_SLOT_MINUTES
    );
}

#[test]
fn timeline_patch_matches_react_semantics() {
    let explicit = timeline_task(1, Some(local_ms(2026, 1, 5, 10, 0)), None, Some(60));
    let patch = logic::timeslot_patch(&explicit, local_ms(2026, 1, 5, 11, 0), 60)
        .expect("移动显式排程应写 start_date");
    assert_eq!(patch.start_date, Some(local_ms(2026, 1, 5, 11, 0)));
    assert_eq!(patch.due_date, None);
    assert_eq!(patch.duration_minutes, None);
    assert!(logic::timeslot_patch(&explicit, local_ms(2026, 1, 5, 10, 0), 60).is_none());

    let derived = timeline_task(2, None, Some(local_ms(2026, 1, 5, 11, 0)), Some(60));
    let patch =
        logic::timeslot_patch(&derived, local_ms(2026, 1, 5, 9, 0), 60).expect("倒推块应只写 due");
    assert_eq!(patch.start_date, None, "不得种 start");
    assert_eq!(patch.due_date, Some(local_ms(2026, 1, 5, 10, 0)));

    let patch = logic::timeslot_patch(&derived, local_ms(2026, 1, 5, 10, 0), 90)
        .expect("改时长必须平移 due");
    assert_eq!(patch.due_date, Some(local_ms(2026, 1, 5, 11, 30)));
    assert_eq!(patch.duration_minutes, Some(90));
}

#[test]
fn details_width_clamps_to_argus_range() {
    assert_eq!(
        theme::clamp_details_width(f32::NAN, 2000.),
        theme::DETAILS_WIDTH
    );
    assert_eq!(
        theme::clamp_details_width(100., 2000.),
        theme::DETAILS_MIN_WIDTH
    );
    assert_eq!(
        theme::clamp_details_width(9999., 2000.),
        theme::DETAILS_MAX_WIDTH
    );
    assert_eq!(theme::clamp_details_width(400.4, 2000.), 400.);
    // 视口 45% 上限：1000 宽时最多 450。
    assert_eq!(theme::clamp_details_width(9999., 1000.), 450.);
    assert_eq!(theme::DETAILS_MIN_WIDTH, 280.);
    assert_eq!(theme::DETAILS_MAX_WIDTH, 640.);
}

#[test]
fn details_default_width_uses_arke_22_percent_with_clamp() {
    assert_eq!(theme::default_details_width(f32::NAN), theme::DETAILS_WIDTH);
    assert_eq!(theme::default_details_width(0.), theme::DETAILS_WIDTH);
    // 1280 窗：内容 1028 → 22% = 226 → 夹到最小 280。
    assert_eq!(theme::default_details_width(1028.), 280.);
    // 1600 窗：内容 1348 → 296.56 → 297。
    assert_eq!(theme::default_details_width(1348.), 297.);
    // 2000 窗：22% 超过 380 上限。
    assert_eq!(theme::default_details_width(1748.), 380.);
    // 未持久化（0）走默认值；已持久化的超大值走 280–640 与 45% 上限。
    assert_eq!(theme::resolve_details_width(0., 1280., 248.), 280.);
    assert_eq!(theme::resolve_details_width(0., 900., 52.), 280.);
    assert_eq!(theme::resolve_details_width(9999., 1000., 248.), 450.);
    assert_eq!(theme::resolve_details_width(420., 1600., 248.), 420.);
    assert_eq!(theme::resolve_details_width(f32::NAN, 1600., 248.), 297.);
}

#[test]
fn view_options_focus_step_wraps_across_all_ten_slots() {
    assert_eq!(logic::VIEW_OPTIONS_FOCUS_COUNT, 10);
    assert_eq!(logic::view_options_focus_step(0, -1), 9);
    assert_eq!(logic::view_options_focus_step(9, 1), 0);
    assert_eq!(logic::view_options_focus_step(4, 1), 5);
    assert_eq!(logic::view_options_focus_step(7, 2), 9);
    assert_eq!(logic::view_options_focus_step(2, 10), 2);
    assert_eq!(logic::view_options_focus_step(99, 0), 9);
}

#[test]
fn list_row_stays_pointer_compact_for_task_rows() {
    // 任务行占绝大多数：段头载荷必须装箱，避免 Task(usize) 被 String 撑到 48+ 字节。
    let size = std::mem::size_of::<logic::ListRow>();
    assert!(size <= 16, "ListRow 尺寸 {size} 字节（应 ≤16）");
    assert!(std::mem::size_of::<logic::ListHeader>() > 16);
}

#[test]
fn view_switcher_collapses_to_compact_below_1000px() {
    assert!(theme::view_switcher_compact(900.));
    assert!(theme::view_switcher_compact(999.));
    assert!(!theme::view_switcher_compact(1000.));
    assert!(!theme::view_switcher_compact(1280.));
    assert!(!theme::view_switcher_compact(f32::NAN));
}

#[test]
fn nav_width_clamps_to_argus_range() {
    assert_eq!(theme::clamp_nav_width(f32::INFINITY), theme::NAV_WIDTH);
    assert_eq!(theme::clamp_nav_width(100.), theme::NAV_MIN_WIDTH);
    assert_eq!(theme::clamp_nav_width(9999.), theme::NAV_MAX_WIDTH);
}

#[test]
fn high_contrast_palette_meets_wcag_aaa_for_text() {
    // 高对比度档：正文/次级/弱化文字对背景都过 WCAG AAA（≥7:1），
    // 描边也必须强于普通档（半透明白/黑 ≥3:1 的可见边界）。
    for dark in [false, true] {
        let p = theme::Palette::high_contrast_palette(dark);
        for (name, color) in [("ink", p.ink), ("muted", p.muted), ("faint", p.faint)] {
            let ratio = theme::contrast_ratio(color, p.background);
            assert!(ratio >= 7.0, "dark={dark} {name} ratio={ratio:.2}");
        }
        assert!(theme::contrast_ratio(p.ink, p.flyout) >= 7.0);
        assert!(theme::contrast_ratio(p.stroke, p.background) >= 2.5);
        assert!(theme::contrast_ratio(p.stroke_strong, p.background) >= 4.5);
    }
    // 基准校准：暗档正文/背景就是纯白/纯黑，应为 21:1。
    let dark = theme::Palette::high_contrast_palette(true);
    assert!((theme::contrast_ratio(dark.ink, dark.background) - 21.0).abs() < 0.01);
}

#[test]
fn argus_source_geometry_constants() {
    // Arke 口径：侧栏 248 / 纸面外距 4 / 工具行 44（底部状态栏已撤）。
    assert_eq!(tokens::ROW_HEIGHT, 32.);
    assert_eq!(tokens::TABLE_HEADER_HEIGHT, 30.);
    assert_eq!(tokens::GROUP_HEADER_HEIGHT, 30.);
    assert_eq!(theme::TAB_BAR_HEIGHT, 44.);
    assert_eq!(theme::NAV_WIDTH, 248.);
    assert_eq!(theme::NAV_RAIL, 52.);
    assert_eq!(theme::DETAILS_WIDTH, 348.);
    assert_eq!(f32::from(theme::paper_gap()), 4.);
}

#[test]
fn caption_buttons_follow_arke_rounded_square_spec() {
    // Arke caption：32×32 圆角按钮、2px 间距、贴右 8px，垂直居中于 48 标题栏（上下各 8）。
    assert_eq!(theme::CAPTION_BUTTON_WIDTH, 32.);
    assert_eq!(theme::CAPTION_BUTTON_HEIGHT, 32.);
    assert_eq!(theme::CAPTION_BUTTON_GAP, 2.);
    assert_eq!(theme::CAPTION_EDGE_PADDING, 8.);
    assert_eq!(theme::TOOLBAR_HEIGHT, 48.);
}

#[test]
fn caption_window_icons_are_embedded() {
    use gpui_kit::AssetSource as _;
    use orbit_gpui::assets::OrbitAssets;

    // 窗控四图标（Arke 同款 16 视窗细描边）：走 currentColor，供按钮 rest/hover 换色。
    for path in [
        "orbit/win-min.svg",
        "orbit/win-max.svg",
        "orbit/win-restore.svg",
        "orbit/win-close.svg",
    ] {
        let bytes = OrbitAssets.load(path).unwrap().unwrap_or_else(|| {
            panic!("{path} should be embedded");
        });
        let text = std::str::from_utf8(&bytes).expect("svg utf-8");
        assert!(text.starts_with("<svg"), "{path}");
        assert!(text.contains("currentColor"), "{path}");
    }
}

#[test]
fn toast_classify_maps_error_success_and_info() {
    use orbit_gpui::ui::toast::{ToastKind, classify};
    assert_eq!(classify("云同步失败：网络不可达"), ToastKind::Error);
    assert_eq!(classify("已复制任务"), ToastKind::Success);
    assert_eq!(classify("已过撤销窗口"), ToastKind::Success);
    assert_eq!(classify("本地优先 · 无遥测"), ToastKind::Info);
}

#[test]
fn toast_advance_dwell_then_leave_then_gone() {
    use orbit_gpui::ui::toast::{ToastEntry, ToastKind, advance};
    let mut entries = vec![ToastEntry::new(1, "已保存", ToastKind::Success)];
    // 停留 5s 后进入退场，但本帧仍保留（播放 167ms 淡出）。
    advance(&mut entries, 5000);
    assert_eq!(entries.len(), 1);
    assert!(entries[0].leaving);
    // 退场结束移除。
    advance(&mut entries, 250);
    assert!(entries.is_empty());
}

#[test]
fn toast_hover_pauses_countdown_and_resumes() {
    use orbit_gpui::ui::toast::{ToastEntry, ToastKind, advance};
    let mut entries = vec![ToastEntry::new(1, "已保存", ToastKind::Success)];
    entries[0].hovered = true;
    advance(&mut entries, 5000);
    assert_eq!(entries.len(), 1);
    assert!(!entries[0].leaving, "悬停期间不得退场");
    assert_eq!(entries[0].remaining_ms, 5000, "悬停不消耗停留时长");
    entries[0].hovered = false;
    advance(&mut entries, 5000);
    assert!(entries[0].leaving);
}

#[test]
fn toast_advance_reports_only_visible_transitions() {
    use orbit_gpui::ui::toast::{ToastEntry, ToastKind, advance_reporting};
    // 普通倒计时不报告变化：ToastHost 因此不会每 250ms 重绘（P14）。
    let mut entries = vec![ToastEntry::new(1, "已保存", ToastKind::Success)];
    assert!(!advance_reporting(&mut entries, 250));
    assert!(!advance_reporting(&mut entries, 250));
    // 进入退场 / 移除各报告一次。
    assert!(advance_reporting(&mut entries, 5000));
    assert!(advance_reporting(&mut entries, 250));
    assert!(entries.is_empty());
}

#[test]
fn rollover_due_preserves_time_of_day() {
    let zero = date_utils::start_of_day(1_700_000_000_000);
    let due = zero + 9 * 3_600_000 + 30 * 60_000;
    assert_eq!(logic::rollover_due(due, zero), due);
}

#[test]
fn rollover_due_midnight_becomes_eighteen() {
    let zero = date_utils::start_of_day(1_700_000_000_000);
    assert_eq!(logic::rollover_due(zero, zero), zero + 18 * 3_600_000);
}

#[test]
fn rollover_due_to_next_day_keeps_offset() {
    let zero = date_utils::start_of_day(1_700_000_000_000);
    let tomorrow = date_utils::add_days(zero, 1);
    let due = zero + 20 * 3_600_000;
    assert_eq!(
        logic::rollover_due(due, tomorrow),
        tomorrow + 20 * 3_600_000
    );
}

// ── R1 项目拖拽落点（18l）──────────────────────────────────────────────

#[derive(Clone)]
struct DropProject {
    id: i64,
    uuid: &'static str,
    parent: Option<&'static str>,
}

impl project_tree::ProjectRef for DropProject {
    fn project_id(&self) -> i64 {
        self.id
    }
    fn project_uuid(&self) -> &str {
        self.uuid
    }
    fn parent_uuid(&self) -> Option<&str> {
        self.parent
    }
}

fn drop_project(id: i64, uuid: &'static str, parent: Option<&'static str>) -> DropProject {
    DropProject { id, uuid, parent }
}

#[test]
fn plan_project_drop_reorders_down_and_up() {
    let projects = vec![
        drop_project(1, "a", None),
        drop_project(2, "b", None),
        drop_project(3, "c", None),
        drop_project(4, "d", None),
    ];
    let down = project_tree::plan_project_drop(&projects, 1, 3, 0.).unwrap();
    assert_eq!(down.kind, project_tree::ProjectDropKind::Reorder);
    assert_eq!(down.order, vec![2, 3, 1, 4]);

    let up = project_tree::plan_project_drop(&projects, 4, 2, 0.).unwrap();
    assert_eq!(up.kind, project_tree::ProjectDropKind::Reorder);
    assert_eq!(up.order, vec![1, 4, 2, 3]);
    assert_eq!(up.parent_uuid, None);
}

#[test]
fn plan_project_drop_nests_and_rejects_subtree_target() {
    let projects = vec![
        drop_project(1, "a", None),
        drop_project(2, "b", None),
        drop_project(3, "c", None),
    ];
    let nest =
        project_tree::plan_project_drop(&projects, 3, 1, project_tree::DRAG_REPARENT_PX).unwrap();
    assert_eq!(nest.kind, project_tree::ProjectDropKind::Nest);
    assert_eq!(nest.parent_uuid.as_deref(), Some("a"));
    assert_eq!(nest.order, vec![1, 3, 2]);

    let parent_child = vec![drop_project(1, "a", None), drop_project(2, "b", Some("a"))];
    let rejected =
        project_tree::plan_project_drop(&parent_child, 1, 2, project_tree::DRAG_REPARENT_PX)
            .unwrap();
    assert_eq!(rejected.kind, project_tree::ProjectDropKind::Reorder);
    assert_eq!(rejected.order, vec![1, 2]);
}

#[test]
fn plan_project_drop_outdents_to_grandparent() {
    let projects = vec![
        drop_project(1, "a", None),
        drop_project(2, "b", Some("a")),
        drop_project(3, "c", Some("b")),
        drop_project(4, "d", None),
    ];
    let plan =
        project_tree::plan_project_drop(&projects, 3, 4, -project_tree::DRAG_REPARENT_PX).unwrap();
    assert_eq!(plan.kind, project_tree::ProjectDropKind::Outdent);
    assert_eq!(plan.parent_uuid.as_deref(), Some("a"));
    assert_eq!(plan.order, vec![1, 2, 3, 4]);

    let top_level =
        project_tree::plan_project_drop(&projects, 2, 4, -project_tree::DRAG_REPARENT_PX).unwrap();
    assert_eq!(top_level.kind, project_tree::ProjectDropKind::Outdent);
    assert_eq!(top_level.parent_uuid, None);
    assert_eq!(top_level.order, vec![1, 2, 3, 4]);
}

#[test]
fn plan_project_drop_rejects_empty_uuid_parent_and_self() {
    let projects = vec![drop_project(1, "a", None), drop_project(2, "  ", None)];
    let plan =
        project_tree::plan_project_drop(&projects, 1, 2, project_tree::DRAG_REPARENT_PX).unwrap();
    assert_eq!(plan.kind, project_tree::ProjectDropKind::Reorder);
    assert_eq!(plan.order, vec![2, 1]);
    assert!(project_tree::plan_project_drop(&projects, 1, 1, 0.).is_none());
    assert!(project_tree::plan_project_drop(&projects, 1, 99, 0.).is_none());
}

// ── R6 重复规则摘要（18l）──────────────────────────────────────────────

fn repeat_label(input: logic::RepeatLabelInput) -> String {
    logic::repeat_label(input)
}

#[test]
fn repeat_label_covers_all_modes_and_extensions() {
    assert_eq!(repeat_label(logic::RepeatLabelInput::default()), "不重复");
    assert_eq!(
        repeat_label(logic::RepeatLabelInput {
            mode: 1,
            after: 1,
            ..Default::default()
        }),
        "每天"
    );
    assert_eq!(
        repeat_label(logic::RepeatLabelInput {
            mode: 1,
            after: 3,
            ..Default::default()
        }),
        "每 3 天"
    );
    assert_eq!(
        repeat_label(logic::RepeatLabelInput {
            mode: 2,
            after: 1,
            weekdays: 0b000101,
            ..Default::default()
        }),
        "每周一三"
    );
    assert_eq!(
        repeat_label(logic::RepeatLabelInput {
            mode: 3,
            after: 1,
            weekdays: 1,
            month_mode: 1,
            nth_week: 2,
            ..Default::default()
        }),
        "每月第 2 个周一"
    );
    assert_eq!(
        repeat_label(logic::RepeatLabelInput {
            mode: 4,
            after: 2,
            ..Default::default()
        }),
        "每 2 年"
    );
}

#[test]
fn repeat_label_appends_end_and_from_done_suffix() {
    assert_eq!(
        repeat_label(logic::RepeatLabelInput {
            mode: 1,
            after: 1,
            end_type: 2,
            end_param: 5,
            from_done: 1,
            ..Default::default()
        }),
        "每天（按完成日，剩 5 次）"
    );
}

// ── R60 重复规则「下次」预览（Tauri nextRepeatLabel 同口径）────────────

fn local_local_ms(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> i64 {
    use chrono::TimeZone as _;
    chrono::Local
        .with_ymd_and_hms(year, month, day, hour, minute, 0)
        .single()
        .expect("valid local datetime")
        .timestamp_millis()
}

fn repeat_preview(
    mode: i32,
    after: i64,
    anchor: Option<i64>,
    now: i64,
    from_done: i32,
    weekdays: i32,
    month_mode: i32,
    nth_week: i32,
) -> Option<String> {
    logic::next_repeat_preview(
        logic::RepeatLabelInput {
            mode,
            after,
            weekdays,
            from_done,
            month_mode,
            nth_week,
            ..Default::default()
        },
        anchor,
        now,
    )
}

#[test]
fn next_repeat_preview_covers_modes_and_from_done() {
    let anchor = local_local_ms(2026, 12, 24, 10, 0);
    let now = local_local_ms(2026, 12, 24, 12, 0);
    // 无规则 / 无锚点不渲染。
    assert_eq!(repeat_preview(0, 1, Some(anchor), now, 0, 0, 0, 0), None);
    assert_eq!(repeat_preview(1, 1, None, now, 0, 0, 0, 0), None);
    // 每天：按原锚点快进到 now 之后 → 12/25。
    assert_eq!(
        repeat_preview(1, 1, Some(anchor), now, 0, 0, 0, 0).as_deref(),
        Some("12月25日（周五）")
    );
    // 每 3 天：锚点 12/24 + 3 天 → 12/27（周日）。
    assert_eq!(
        repeat_preview(1, 3, Some(anchor), now, 0, 0, 0, 0).as_deref(),
        Some("12月27日（周日）")
    );
    // 按完成日：锚点抬到 now，再推进一个完整周期 → 12/25 12:00。
    assert_eq!(
        repeat_preview(1, 1, Some(anchor), now, 1, 0, 0, 0).as_deref(),
        Some("12月25日（周五）")
    );
    // 月第 N 个星期：锚点 12/24 是第 4 个周四，取最后一个周四 → 明年 1/28。
    assert_eq!(
        repeat_preview(3, 1, Some(anchor), now, 0, 8, 1, 6).as_deref(),
        Some("1月28日（周四）")
    );
    // 每年：下一年同月日 → 2027/12/24（周五）。
    assert_eq!(
        repeat_preview(4, 1, Some(anchor), now, 0, 0, 0, 0).as_deref(),
        Some("12月24日（周五）")
    );
    assert_eq!(
        logic::format_cn_date(local_local_ms(2026, 12, 24, 10, 0)),
        "12月24日（周四）"
    );
}

#[test]
fn next_repeat_preview_weekly_mask_hits_next_matching_weekday() {
    let anchor = local_local_ms(2026, 12, 24, 10, 0); // 周四
    let now = local_local_ms(2026, 12, 24, 12, 0);
    // 仅周一（bit0）→ 下一个周一 12/28。
    assert_eq!(
        repeat_preview(2, 1, Some(anchor), now, 0, 1, 0, 0).as_deref(),
        Some("12月28日（周一）")
    );
    // 含周五（bit4）→ 次日 12/25。
    assert_eq!(
        repeat_preview(2, 1, Some(anchor), now, 0, 1 | 16, 0, 0).as_deref(),
        Some("12月25日（周五）")
    );
}

#[test]
fn picker_year_pages_clamp_and_end_of_day_is_local_2359() {
    assert_eq!(date_utils::picker_year_page_start(2026), 2021);
    assert_eq!(date_utils::picker_year_page_start(1900), 1900);
    assert_eq!(date_utils::picker_year_page_start(2100), 2089);
    let day = local_local_ms(2026, 12, 24, 12, 0);
    let end = date_utils::end_of_day(day);
    let dt = chrono::Local
        .timestamp_millis_opt(end)
        .single()
        .expect("valid local end of day");
    assert_eq!(
        dt.format("%Y-%m-%d %H:%M:%S").to_string(),
        "2026-12-24 23:59:59"
    );
    assert_eq!(date_utils::start_of_day(end), date_utils::start_of_day(day));
}

#[test]
fn markdown_parse_cache_reuses_same_text_and_skips_huge() {
    use orbit_gpui::views::markdown;
    let text = "# 标题\n\n- [x] 完成\n\n**粗体**与 `code`";
    let first = markdown::parse_markdown_cached(text);
    let second = markdown::parse_markdown_cached(text);
    assert!(std::rc::Rc::ptr_eq(&first, &second));
    assert_eq!(*first, markdown::parse_markdown(text));
    let other = markdown::parse_markdown_cached("# 另一段");
    assert!(!std::rc::Rc::ptr_eq(&first, &other));
    assert_eq!(other.len(), 1);
    // 超 32 KiB 不缓存（仍返回解析结果）。
    let huge = "# 标题\n".repeat(5000);
    assert!(huge.len() > 32 * 1024);
    let first_huge = markdown::parse_markdown_cached(&huge);
    let second_huge = markdown::parse_markdown_cached(&huge);
    assert!(!std::rc::Rc::ptr_eq(&first_huge, &second_huge));
    assert_eq!(first_huge.len(), 5000);
}

// ── R7 视图新建默认值（18l）──────────────────────────────────────────

#[test]
fn quick_view_create_defaults_match_tauri() {
    let now = date_utils::start_of_day(1_700_000_000_000) + 10 * 3_600_000;
    let midnight = date_utils::start_of_day(now);
    assert_eq!(
        state::quick_view_create_defaults(state::QuickView::MyDay, now),
        (None, Some(midnight), false)
    );
    assert_eq!(
        state::quick_view_create_defaults(state::QuickView::Today, now),
        (Some(midnight + 18 * 3_600_000), None, false)
    );
    assert_eq!(
        state::quick_view_create_defaults(state::QuickView::Planned, now),
        (Some(midnight + 18 * 3_600_000), None, false)
    );
    assert_eq!(
        state::quick_view_create_defaults(state::QuickView::Favorite, now),
        (None, None, true)
    );
    assert_eq!(
        state::quick_view_create_defaults(state::QuickView::All, now),
        (None, None, false)
    );
    // 周视图：周一~周五锚当周周五，周末锚周日，时刻统一 18:00。
    let monday = date_utils::start_of_week(now);
    let (week_due, _, _) = state::quick_view_create_defaults(state::QuickView::Week, now);
    let week_due = week_due.unwrap();
    assert!(week_due >= monday + 4 * 86_400_000);
    assert_eq!(
        chrono::Local
            .timestamp_millis_opt(week_due)
            .single()
            .unwrap()
            .format("%H:%M")
            .to_string(),
        "18:00"
    );
}

// ── R9 字号缩放（18l）────────────────────────────────────────────────

#[test]
fn font_scale_multiplies_text_sizes_and_resets() {
    theme::set_font_scale(1.5);
    assert_eq!(f32::from(theme::font(10.)), 15.);
    theme::set_font_scale(1.0);
    assert_eq!(f32::from(theme::font(13.)), 13.);
    assert_eq!(theme::font_scale(), 1.);
}

// ── R11 命令面板最近任务 / 详情 Markdown / 外观强调色（18l）──────────

#[test]
fn recent_tasks_filter_by_title_and_cap_at_five() {
    use orbit_gpui::views::command_palette::{RecentTask, filter_recent_tasks};
    let tasks: Vec<RecentTask> = (0..7)
        .map(|index| RecentTask {
            id: index,
            title: format!("任务 {index}"),
        })
        .collect();
    assert_eq!(filter_recent_tasks("", &tasks).len(), 5);
    let hits = filter_recent_tasks("任务 3", &tasks);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, 3);
    assert!(filter_recent_tasks("不存在", &tasks).is_empty());
}

#[test]
fn markdown_parser_covers_core_blocks() {
    use orbit_gpui::views::markdown::{Block, parse_markdown};
    let blocks = parse_markdown("# 标题\n\n- [x] 完成\n1. 第一\n> 引用\n\n```\ncode\n```\n\n---");
    assert!(matches!(&blocks[0], Block::Heading(1, spans) if spans[0].text == "标题"));
    assert!(matches!(
        &blocks[1],
        Block::ListItem {
            checked: Some(true),
            ..
        }
    ));
    assert!(matches!(
        &blocks[2],
        Block::ListItem {
            ordered: true,
            marker,
            ..
        } if marker == "1."
    ));
    assert!(matches!(&blocks[3], Block::Quote(_)));
    assert_eq!(blocks[4], Block::Code("code".into()));
    assert_eq!(blocks[5], Block::Hr);
}

#[test]
fn markdown_inline_styles_are_span_level() {
    use orbit_gpui::views::markdown::parse_inline;
    let spans = parse_inline("**粗** 和 *斜* 与 `码` ~~删~~ [链](https://x.y)");
    assert!(spans.iter().any(|span| span.bold && span.text == "粗"));
    assert!(spans.iter().any(|span| span.italic && span.text == "斜"));
    assert!(spans.iter().any(|span| span.code && span.text == "码"));
    assert!(spans.iter().any(|span| span.strike && span.text == "删"));
    assert!(
        spans
            .iter()
            .any(|span| span.link.as_deref() == Some("https://x.y"))
    );
}

#[test]
fn legacy_appearance_overrides_are_ignored_by_palette() {
    let light = theme::Palette::of(false);
    let dark = theme::Palette::of(true);
    theme::set_palette_preset("obsidian");
    theme::set_accent_override(Some(0x7C4DFF));
    theme::set_follow_system_accent(true);
    let light_overridden = theme::Palette::of(false);
    let dark_overridden = theme::Palette::of(true);
    assert_eq!(
        format!("{:?}", light_overridden.accent),
        format!("{:?}", light.accent)
    );
    assert_eq!(
        format!("{:?}", dark_overridden.accent),
        format!("{:?}", dark.accent)
    );
    assert_eq!(
        format!("{:?}", light_overridden.background),
        format!("{:?}", light.background)
    );
    theme::set_palette_preset("system");
    theme::set_accent_override(None);
    theme::set_follow_system_accent(false);
}

#[test]
fn icon_motion_maps_names_and_spans_exact_endpoints() {
    use orbit_gpui::ui::icon_motion::{Motion, Pose};
    assert_eq!(Motion::of("settings"), Motion::Spin(-60.));
    assert_eq!(Motion::of("refresh-cw"), Motion::Spin(-360.));
    assert_eq!(Motion::of("chevron-down"), Motion::Nudge(0., 2.));
    assert_eq!(Motion::of("eye"), Motion::Blink);
    assert_eq!(Motion::of("no-such-icon"), Motion::Pop);
    assert_eq!(Motion::Spin(-360.).duration().as_millis(), 620);
    assert_eq!(Motion::Pop.duration().as_millis(), 320);

    // 两端必须精确落在起点/静止：曲线本身会差一丝。
    assert_eq!(Motion::Swing(-18.).pose(0.0).turn, 0.0);
    assert_eq!(Motion::Swing(-18.).pose(1.0), Pose::REST);
    assert_eq!(Motion::Nudge(0., 2.).pose(0.0).shift, (0.0, 0.0));
    assert_eq!(Motion::Nudge(0., 2.).pose(1.0), Pose::REST);
    assert_eq!(Motion::Pop.pose(1.0), Pose::REST);
    assert_eq!(Motion::Blink.pose(1.0), Pose::REST);
    assert_eq!(Motion::Enter.pose(1.0), Pose::REST);
    // 中段偏离：箭头轻推在 1/5 进度处离开静止位、末尾回到静止。
    assert!(Motion::Nudge(0., 2.).pose(0.2).shift.1 > 0.2);
    assert!(Motion::Nudge(0., 2.).pose(0.99).shift.1.abs() < 0.1);
    // 眼睛眨是纵向压扁。
    assert!(Motion::Blink.pose(0.5).scale.1 < 0.3);
}

#[test]
fn flips_glide_from_offset_and_compose_interruptions() {
    use orbit_gpui::ui::flip::{Flips, GLIDE};
    let flips = Flips::default();
    let t0 = std::time::Instant::now();
    assert_eq!(flips.offset("a", t0), 0.0);
    // 向下移动 10px：`moved` 入参是「新位置 − 旧位置」，offset 取反为正。
    flips.moved("a", -10.0, t0);
    assert_eq!(flips.offset("a", t0), 10.0);
    let mid = flips.offset("a", t0 + GLIDE / 2);
    assert!(mid > 0.0 && mid < 10.0, "mid glide offset={mid}");
    assert_eq!(flips.offset("a", t0 + GLIDE), 0.0);
    assert!(flips.active(t0));
    assert!(!flips.active(t0 + GLIDE));

    // 中断续播：半程再次向下移动 4px，从当前视觉位置继续（相对新布局再减 4），
    // 而不是跳回起点。
    let t1 = t0 + GLIDE / 2;
    let before = flips.offset("a", t1);
    flips.moved("a", 4.0, t1);
    assert!((flips.offset("a", t1) - (before - 4.0)).abs() < 0.01);
    assert_eq!(flips.offset("a", t1 + GLIDE), 0.0);
    flips.forget("a");
    assert_eq!(flips.offset("a", t1), 0.0);
}

#[test]
fn flips_place_detects_layout_moves_and_quiet_settles() {
    use orbit_gpui::ui::flip::{Flips, GLIDE};
    let flips = Flips::default();
    let t0 = std::time::Instant::now();
    // 首次 place 只记账，不滑行。
    flips.place("a", 100.0, t0);
    assert_eq!(flips.offset("a", t0), 0.0);
    // 100 → 140：新位置更靠后 40px，绘制从旧位置（上移 40）滑回。
    flips.place("a", 140.0, t0);
    assert_eq!(flips.offset("a", t0), -40.0);
    let mid = flips.offset("a", t0 + GLIDE / 2);
    assert!(mid > -40.0 && mid < 0.0, "mid glide offset={mid}");
    assert_eq!(flips.offset("a", t0 + GLIDE), 0.0);
    // quiet 直接落位并清掉滑行。
    flips.place("a", 200.0, t0 + GLIDE);
    assert_eq!(flips.offset("a", t0 + GLIDE), -60.0);
    flips.quiet("a", 260.0);
    assert_eq!(flips.offset("a", t0 + GLIDE), 0.0);
    // quiet 后的位置作为新基线：260 → 300 只滑 -40。
    flips.place("a", 300.0, t0 + GLIDE);
    assert_eq!(flips.offset("a", t0 + GLIDE), -40.0);
    // clear 同时清空 places 与 glides：下一次 place 重新记账。
    flips.clear();
    flips.place("a", 999.0, t0 + GLIDE);
    assert_eq!(flips.offset("a", t0 + GLIDE), 0.0);
}

#[test]
fn reminder_presets_cover_end_day9_and_offsets() {
    use chrono::TimeZone as _;
    let at = |hour: u32, minute: u32| {
        chrono::Local
            .with_ymd_and_hms(2026, 12, 10, hour, minute, 0)
            .single()
            .expect("local datetime")
            .timestamp_millis()
    };
    let due = at(18, 0);
    let start = at(16, 0);
    let list = orbit_gpui::logic::reminder_presets(Some(due), Some(start), Some(30));
    // 结束时 = start + 30m，置组首。
    assert_eq!(list[0].0, "结束时");
    assert_eq!(list[0].2, start + 30 * 60_000);
    assert!(
        list.iter()
            .any(|(label, _, value)| label == "截止当天 09:00" && *value == at(9, 0))
    );
    assert!(
        list.iter()
            .any(|(label, _, value)| label == "截止前 1 小时" && *value == due - 3_600_000)
    );
    assert!(
        list.iter()
            .any(|(label, _, value)| label == "截止前 30 分钟" && *value == due - 1_800_000)
    );
    // 同刻去重。
    let dedup = orbit_gpui::logic::reminder_presets(Some(due), None, None);
    assert_eq!(
        dedup
            .iter()
            .filter(|(_, _, value)| *value == due - 1_800_000)
            .count(),
        1
    );
    // 无截止且无带时刻的起点 → 空。
    assert!(orbit_gpui::logic::reminder_presets(None, None, None).is_empty());
}

#[test]
fn capacity_hint_matches_tauri_wording() {
    use orbit_gpui::logic::{
        CapacityLevel, capacity_hint, capacity_status, capacity_tooltip, format_minutes_short,
    };
    assert_eq!(format_minutes_short(480), "8h");
    assert_eq!(format_minutes_short(510), "8h30m");
    assert_eq!(format_minutes_short(45), "45m");
    assert_eq!(format_minutes_short(-3), "0m");
    assert_eq!(capacity_status(100, None).0, CapacityLevel::Unknown);
    assert_eq!(capacity_status(100, Some(200)).0, CapacityLevel::Ok);
    assert_eq!(capacity_status(159, Some(200)).0, CapacityLevel::Ok);
    assert_eq!(capacity_status(160, Some(200)).0, CapacityLevel::Tight);
    assert_eq!(capacity_status(180, Some(200)).0, CapacityLevel::Tight);
    assert_eq!(capacity_status(200, Some(200)), (CapacityLevel::Over, 0));
    assert_eq!(capacity_status(230, Some(200)), (CapacityLevel::Over, 30));
    assert_eq!(capacity_hint(90, None), "今日已排 1h30m");
    assert_eq!(capacity_hint(230, Some(200)), "今日已排 3h50m · 超出 30m");
    assert_eq!(capacity_hint(200, Some(200)), "今日已排 3h20m · 已排满");
    assert_eq!(capacity_hint(90, Some(480)), "今日已排 1h30m / 预算 8h");
    assert_eq!(
        capacity_tooltip(230, Some(200)),
        "已超出每日容量，考虑顺延部分任务或延长预算"
    );
    assert_eq!(
        capacity_tooltip(200, Some(200)),
        "已超出每日容量，考虑顺延部分任务或延长预算"
    );
    assert_eq!(capacity_tooltip(170, Some(200)), "接近每日容量上限");
    assert_eq!(
        capacity_tooltip(90, Some(480)),
        "今日排程量按未完成任务的预计时长合计（未设时长不计）"
    );
    assert_eq!(
        capacity_tooltip(90, None),
        "今日排程量按未完成任务的预计时长合计（未设时长不计）"
    );
}

#[test]
fn calendar_day_dots_plan_degrades_dots_so_overflow_label_fits() {
    use orbit_gpui::logic::calendar_day_dots_plan;

    assert_eq!(calendar_day_dots_plan(0), (0, None));
    assert_eq!(calendar_day_dots_plan(1), (1, None));
    assert_eq!(calendar_day_dots_plan(4), (4, None));
    assert_eq!(calendar_day_dots_plan(5), (2, Some("+3".to_string())));
    assert_eq!(calendar_day_dots_plan(99), (2, Some("+97".to_string())));
    assert_eq!(calendar_day_dots_plan(100), (1, Some("+99".to_string())));
    assert_eq!(calendar_day_dots_plan(999), (1, Some("+998".to_string())));
    assert_eq!(calendar_day_dots_plan(1000), (0, Some("+1000".to_string())));
    assert_eq!(calendar_day_dots_plan(2000), (0, Some("+2000".to_string())));
    assert_eq!(
        calendar_day_dots_plan(12345),
        (0, Some("+12345".to_string()))
    );
    // 不变量：圆点数 ≤ 4 且不超过总数；溢出文案 == 未显示条数（不虚报、不截断）。
    for total in [0usize, 1, 4, 5, 42, 99, 100, 500, 999, 1000, 9999, 100_000] {
        let (dots, label) = calendar_day_dots_plan(total);
        assert!(dots <= total.min(4));
        match label {
            Some(text) => {
                assert!(text.starts_with('+'));
                let shown: usize = text[1..].parse().expect("溢出计数必须是纯数字");
                assert_eq!(dots + shown, total);
            }
            None => assert_eq!(dots, total),
        }
    }
}

#[test]
fn details_overlay_mode_switches_to_drawer_below_min_content_width() {
    use orbit_gpui::theme::{NAV_RAIL, NAV_WIDTH, details_overlay_mode};

    // 宽窗内联：1280 - 248 - 4 - 10 - 348 = 670 ≥ 620。
    assert!(!details_overlay_mode(1280., NAV_WIDTH, 348.));
    // 临界：1230 - 248 - 4 - 10 - 348 = 620 → 内联；再窄 1px 即覆盖。
    assert!(!details_overlay_mode(1230., NAV_WIDTH, 348.));
    assert!(details_overlay_mode(1229., NAV_WIDTH, 348.));
    // 900 最小窗：侧栏手动展开（248）与自动折叠（rail 52）都改覆盖抽屉。
    assert!(details_overlay_mode(900., NAV_WIDTH, 348.));
    assert!(details_overlay_mode(900., NAV_RAIL, 348.));
    // 详情关闭（宽度 0）不触发覆盖判定。
    assert!(!details_overlay_mode(900., NAV_WIDTH, 0.));
}

#[test]
fn trash_retention_label_and_streak_today_hint_match_tauri() {
    use orbit_gpui::date_utils::format_ymd;
    use orbit_gpui::logic::{DAY_MS, streak_today_hint, trash_expires_label};

    assert_eq!(trash_expires_label(None, 30, 0), "—");
    let deleted = 1_800_000_000_000i64;
    let date = format_ymd(deleted);
    assert_eq!(
        trash_expires_label(Some(deleted), 0, deleted),
        format!("删除于 {date}")
    );
    assert_eq!(
        trash_expires_label(Some(deleted), 30, deleted),
        "30 天后自动清除"
    );
    // 剩余不足一天按一天计（TS Math.ceil 同口径）。
    assert_eq!(
        trash_expires_label(Some(deleted), 30, deleted + 30 * DAY_MS - 1),
        "1 天后自动清除"
    );
    // 到达保留期边界（含已过期）进入「即将自动清除」。
    assert_eq!(
        trash_expires_label(Some(deleted), 30, deleted + 30 * DAY_MS),
        "即将自动清除"
    );
    assert_eq!(streak_today_hint(true), "今天已完成 ✅");
    assert_eq!(streak_today_hint(false), "今天还没完成任何任务");
}

#[test]
fn input_length_caps_match_tauri() {
    use orbit_gpui::logic::{PROJECT_TITLE_MAX_CHARS, TASK_TITLE_MAX_CHARS, clamp_chars};
    assert_eq!(TASK_TITLE_MAX_CHARS, 200);
    assert_eq!(PROJECT_TITLE_MAX_CHARS, 50);
    let long = "任".repeat(250);
    let clamped = clamp_chars(&long, TASK_TITLE_MAX_CHARS);
    assert_eq!(clamped.chars().count(), 200);
    assert_eq!(clamp_chars("短标题", TASK_TITLE_MAX_CHARS), "短标题");
    assert_eq!(
        clamp_chars(&"项".repeat(60), PROJECT_TITLE_MAX_CHARS),
        "项".repeat(50)
    );
}

#[test]
fn command_palette_matches_english_aliases() {
    use orbit_gpui::views::command_palette::{Command, filter_commands};
    assert!(filter_commands("CTRL", &[]).is_empty());
    assert_eq!(
        filter_commands("new task", &[])[0].command,
        Command::NewTask
    );
    assert_eq!(
        filter_commands("theme", &[])[0].command,
        Command::ToggleTheme
    );
    assert!(
        filter_commands("kanban", &[])
            .iter()
            .any(|item| item.command == Command::ViewKanban)
    );
    assert!(
        filter_commands("dark", &[])
            .iter()
            .any(|item| item.command == Command::ToggleTheme)
    );
    assert!(!filter_commands("新建", &[]).is_empty());
}

#[test]
fn subtask_tree_flattens_dfs_with_depth_and_cycle_fallback() {
    use orbit_core::models::business::TodoSubtask;
    use orbit_gpui::logic::flatten_subtask_tree;

    let make = |id: i64, uuid: &str, parent: Option<&str>| TodoSubtask {
        id,
        uuid: uuid.to_string(),
        task_id: 1,
        title: uuid.to_string(),
        done: 0,
        done_at: None,
        position: id as f64,
        parent_uuid: parent.map(str::to_string),
        is_deleted: 0,
        created_at: 0,
        updated_at: 0,
        deleted_at: None,
        version: 1,
    };
    let subtasks = vec![
        make(1, "a", None),
        make(2, "b", Some("a")),
        make(3, "c", Some("b")),
        make(4, "orphan", Some("missing")),
        make(5, "self", Some("self")),
        make(6, "f", Some("g")),
        make(7, "g", Some("f")),
        make(8, "h", Some("f")),
        make(9, "blank", Some("  ")),
    ];
    let rows = flatten_subtask_tree(&subtasks);
    let order: Vec<(&str, usize)> = rows
        .iter()
        .map(|row| (subtasks[row.index].uuid.as_str(), row.depth))
        .collect();
    assert_eq!(
        order,
        vec![
            ("a", 0),
            ("b", 1),
            ("c", 2),
            ("orphan", 0),
            ("self", 0),
            ("f", 0),
            ("h", 1),
            ("g", 0),
            ("blank", 0),
        ]
    );
    assert!(flatten_subtask_tree(&[]).is_empty());
}

#[test]
fn mica_build_threshold_matches_windows_11_21h2() {
    assert!(!orbit_gpui::mica::mica_supported_for_build(21999));
    assert!(orbit_gpui::mica::mica_supported_for_build(22000));
    assert!(orbit_gpui::mica::mica_supported_for_build(26100));
}

#[test]
fn settings_custom_theme_and_table_layout_roundtrip() {
    use orbit_gpui::settings::{CustomTheme, Settings};
    let mut settings = Settings::default();
    settings.custom_themes.push(CustomTheme {
        id: "custom-1".into(),
        name: "海盐蓝".into(),
        accent: "#0EA5E9".into(),
        mode: "dark".into(),
    });
    settings.current_custom_theme_id = Some("custom-1".into());
    settings.sidebar_width = Some(240.);
    settings.table_column_widths = Some(vec![120., 90., 70., 80., 60.]);
    settings.table_column_order = Some(vec![
        "duration".into(),
        "project".into(),
        "labels".into(),
        "start".into(),
        "due".into(),
    ]);
    settings.table_hidden_columns = Some(vec!["labels".into()]);
    settings.always_on_top = true;
    let json = serde_json::to_string(&settings).unwrap();
    let back: Settings = serde_json::from_str(&json).unwrap();
    assert_eq!(back.custom_themes, settings.custom_themes);
    assert_eq!(back.current_custom_theme_id.as_deref(), Some("custom-1"));
    assert_eq!(back.sidebar_width, Some(240.));
    assert_eq!(back.table_column_widths, settings.table_column_widths);
    assert_eq!(back.table_column_order, settings.table_column_order);
    assert_eq!(back.table_hidden_columns, settings.table_hidden_columns);
    assert!(back.always_on_top, "窗口置顶需随 settings.json 往返");
}

#[test]
fn column_drag_swaps_visible_neighbor_and_skips_hidden() {
    let mut order = [0usize, 1, 2, 3];
    let hidden: HashSet<usize> = HashSet::new();
    assert_eq!(
        orbit_gpui::logic::swap_with_visible_neighbor(&mut order, &1, &hidden, 1),
        Some(2)
    );
    assert_eq!(order, [0, 2, 1, 3]);

    // 隐藏项保持原槽位：向右拖 0 直接与 2 交换。
    let mut order = [0usize, 1, 2, 3];
    let hidden: HashSet<usize> = [1].into_iter().collect();
    assert_eq!(
        orbit_gpui::logic::swap_with_visible_neighbor(&mut order, &0, &hidden, 1),
        Some(2)
    );
    assert_eq!(order, [2, 1, 0, 3]);
}

#[test]
fn column_drag_without_visible_neighbor_is_noop() {
    let mut order = [0usize, 1, 2];
    let hidden: HashSet<usize> = HashSet::new();
    assert_eq!(
        orbit_gpui::logic::swap_with_visible_neighbor(&mut order, &2, &hidden, 1),
        None
    );
    assert_eq!(order, [0, 1, 2]);
    assert_eq!(
        orbit_gpui::logic::swap_with_visible_neighbor(&mut order, &0, &hidden, -1),
        None
    );
    assert_eq!(order, [0, 1, 2]);
}

#[test]
fn table_cell_truncation_estimate_is_conservative() {
    assert!(!logic::text_likely_truncated("abc", 100., 13.));
    assert!(logic::text_likely_truncated("一二三四五六七八", 60., 13.));
    assert!(logic::text_likely_truncated(
        "a_very_long_project_name",
        96.,
        13.
    ));
}

#[test]
fn font_weight_levels_map_to_absolute_weights_and_clamp() {
    for (level, weight) in [(0, 300.), (1, 400.), (2, 500.), (3, 600.), (4, 700.)] {
        theme::set_font_weight_level(level);
        assert_eq!(theme::body_weight().0, weight);
    }
    theme::set_font_weight_level(9);
    assert_eq!(theme::font_weight_level(), 4);
    assert_eq!(theme::body_weight().0, 700.);
    theme::set_font_weight_level(1);
    assert_eq!(theme::body_weight().0, 400.);
}

/// A4：manual（拖拽顺序）档不抽逾期段——逾期行留在 position 序原位，
/// 顶部只保留不可折叠的只读总览条。
#[test]
fn manual_sort_keeps_overdue_in_position_order_with_readonly_bar() {
    use orbit_core::models::business::TodoTaskListItem;
    use orbit_gpui::logic::{DAY_MS, ListRow, build_list_projection, today_zero};
    use orbit_gpui::state::{Prefs, QuickView, Selection};

    let task = |id: i64, position: f64, due: Option<i64>| TodoTaskListItem {
        id,
        title: format!("任务 {id}"),
        description: None,
        project_id: None,
        priority: 0,
        status: "pending".into(),
        done: 0,
        done_at: None,
        due_date: due,
        start_date: None,
        repeat_mode: 0,
        percent_done: 0.0,
        position,
        is_favorite: 0,
        my_day_date: None,
        duration_minutes: None,
        is_deleted: 0,
        created_at: 1_000 + id,
        updated_at: 1_000 + id,
    };
    let today = today_zero();
    // 输入顺序故意把逾期行放前面：输出必须按 position（1 在 2 前）。
    let tasks = [task(2, 2.0, Some(today - DAY_MS)), task(1, 1.0, None)];
    let projection = build_list_projection(
        &tasks,
        Selection::QuickView(QuickView::All),
        &Prefs::default(),
        "",
        &Default::default(),
        None,
    );
    let rows = &projection.rows;
    assert!(matches!(
        &rows[0],
        ListRow::Header(header) if header.overdue && !header.collapsible && header.count == 1
    ));
    assert!(matches!(&rows[1], ListRow::Task(t) if tasks[*t].id == 1));
    assert!(matches!(&rows[2], ListRow::Task(t) if tasks[*t].id == 2));
}

/// A16：时间轴首屏滚动——含今天时贴当前时刻前 1.5h（下限 0），否则第 7 小时。
#[test]
fn timeline_initial_offset_prefers_now_when_today_visible() {
    assert!((logic::timeline_initial_offset_hours(15.0, true) - 13.5).abs() < 1e-6);
    assert!(logic::timeline_initial_offset_hours(1.0, true).abs() < 1e-6);
    assert_eq!(logic::timeline_initial_offset_hours(15.0, false), 7.0);
}

/// P3：可视窗在视口上下各留一小时缓冲，并在网格边界钳制。
#[test]
fn timeline_visible_window_buffers_and_clamps_to_grid() {
    let grid = 24.0 * logic::HOUR_PX;
    assert_eq!(
        logic::timeline_visible_window(0., 600., grid, logic::HOUR_PX),
        (0., 648.)
    );
    let (start, end) = logic::timeline_visible_window(700., 300., grid, logic::HOUR_PX);
    assert_eq!(start, 652.);
    assert_eq!(end, 1048.);
    // 网格尾部：越过底部时 offset 与 end 一起钳到网格高。
    let (start, end) = logic::timeline_visible_window(grid + 100., 900., grid, logic::HOUR_PX);
    assert_eq!(end, grid);
    assert_eq!(start, grid - 48.);
    // 非法尺寸回退空窗，不 panic。
    assert_eq!(logic::timeline_visible_window(0., 600., 0., 48.), (0., 0.));
}

/// P3：覆盖判定按网格钳制视口末端——滚到底不会恒不覆盖（否则每帧重渲染）。
#[test]
fn timeline_window_covers_clamps_viewport_to_grid() {
    let grid = 24.0 * logic::HOUR_PX;
    let window = logic::timeline_visible_window(700., 300., grid, logic::HOUR_PX);
    assert!(logic::timeline_window_covers(window, 700., 300., grid));
    // 恰好用满下向缓冲仍覆盖，越过 1px 即失效。
    assert!(logic::timeline_window_covers(window, 748., 300., grid));
    assert!(!logic::timeline_window_covers(window, 749., 300., grid));
    let bottom = logic::timeline_visible_window(grid - 100., 900., grid, logic::HOUR_PX);
    assert!(logic::timeline_window_covers(
        bottom,
        grid - 100.,
        900.,
        grid
    ));
}

/// P3：块体按 [top, top+height) 与窗口相交；窗口外一律裁掉。
#[test]
fn timeline_block_intersection_excludes_offscreen_blocks() {
    let window = (600., 1200.);
    assert!(logic::time_block_intersects(700., 24., window));
    assert!(logic::time_block_intersects(576., 48., window));
    assert!(!logic::time_block_intersects(1200., 24., window));
    assert!(!logic::time_block_intersects(100., 24., window));
    // 零高块按 1px 参与，恰好落在窗口内仍可见。
    assert!(logic::time_block_intersects(700., 0., window));
}

/// P15：逾期强制重算边界 = 未完成任务中 > now 的最小截止。
#[test]
fn next_overdue_boundary_is_nearest_future_due() {
    use orbit_core::models::business::TodoTaskListItem;
    let task = |id: i64, done: i32, due: Option<i64>| TodoTaskListItem {
        id,
        title: format!("任务 {id}"),
        description: None,
        project_id: None,
        priority: 0,
        status: "pending".into(),
        done,
        done_at: None,
        due_date: due,
        start_date: None,
        repeat_mode: 0,
        percent_done: 0.0,
        position: id as f64,
        is_favorite: 0,
        my_day_date: None,
        duration_minutes: None,
        is_deleted: 0,
        created_at: 1_000 + id,
        updated_at: 1_000 + id,
    };
    let tasks = [
        task(1, 0, Some(100)),
        task(2, 0, Some(300)),
        task(3, 1, Some(50)),
        task(4, 0, None),
    ];
    assert_eq!(logic::next_overdue_boundary(&tasks, 100), Some(300));
    assert_eq!(logic::next_overdue_boundary(&tasks, 999), None);
}

/// B16：菜单行宽 = 图标位 + 标签 + hint/detail 第二列 + 子菜单箭头。
/// 几何取自 Argus `menus.rs`（行 30、gap 10、图标 16、chevron 12）。
#[test]
fn menu_row_width_accounts_for_detail_column() {
    use orbit_gpui::ui::menu::menu_row_width;
    assert_eq!(menu_row_width(100., None, None, false), 140.);
    assert_eq!(menu_row_width(100., Some(40.), None, false), 188.);
    assert_eq!(menu_row_width(100., None, Some(20.), false), 168.);
    assert_eq!(menu_row_width(100., Some(40.), Some(20.), true), 240.);
}

/// B7：菜单翻转按 Argus `opening_size(0.96)` 落位：宽度未被视口钳制时两边同缩，
/// 钳制过的宽度不缩（否则贴边多缩 4%），高度恒缩；减少动效 scale=1 原样。
#[test]
fn menu_opening_size_scales_unless_width_is_clamped() {
    use orbit_gpui::ui::menu::opening_size;
    let close = |a: f32, b: f32| (a - b).abs() < 0.01;
    let (w, h) = opening_size(220., 300., false, 0.96);
    assert!(close(w, 211.2) && close(h, 288.), "未钳制：{w}x{h}");
    let (w, h) = opening_size(180., 200., true, 0.96);
    assert!(close(w, 180.) && close(h, 192.), "已钳制：{w}x{h}");
    let (w, h) = opening_size(220., 300., false, 1.);
    assert!(close(w, 220.) && close(h, 300.), "减少动效：{w}x{h}");
}

/// Argus `tidy`：首/尾/连续分隔线去掉，菜单不留空白分隔行。
#[test]
fn menu_items_tidy_drops_edge_and_duplicate_separators() {
    use orbit_gpui::ui::menu::{MenuItem, tidy_menu_items};
    let items = vec![
        MenuItem::separator(),
        MenuItem::new("a"),
        MenuItem::separator(),
        MenuItem::separator(),
        MenuItem::new("b"),
        MenuItem::separator(),
    ];
    let tidy = tidy_menu_items(items);
    let labels: Vec<&str> = tidy
        .iter()
        .filter(|item| !item.is_separator())
        .map(|item| item.label())
        .collect();
    assert_eq!(labels, vec!["a", "b"]);
    assert_eq!(tidy.len(), 3, "a / 单分隔 / b");
}

/// 关于页引擎版本与 Cargo.toml 锁版一致（升级依赖漏改文案时翻红）。
#[test]
fn engine_label_matches_manifest() {
    let manifest = include_str!("../Cargo.toml");
    let version = |line: &&str| {
        line.split('"')
            .nth(1)
            .unwrap_or_default()
            .trim_start_matches('=')
            .to_string()
    };
    let kit = version(
        &manifest
            .lines()
            .find(|line| line.starts_with("gpui-kit"))
            .unwrap_or_default(),
    );
    let gpui = version(
        &manifest
            .lines()
            .find(|line| line.trim_start().starts_with("gpui =") && line.contains("version"))
            .unwrap_or_default(),
    );
    let label = orbit_gpui::about_data::ENGINE_LABEL;
    assert!(
        !kit.is_empty() && label.contains(&kit),
        "gpui-kit {kit} 未进 {label}"
    );
    assert!(
        !gpui.is_empty() && label.contains(&gpui),
        "gpui {gpui} 未进 {label}"
    );
}

/// R1：状态筛选多选——逐档翻转可并存、再点取消；归零回到「不限」。
#[test]
fn status_filter_multi_select_toggles_each_bit() {
    let toggle = logic::toggle_status_filter;
    let mask = toggle(0, 0); // 待处理
    assert_eq!(mask, 0b001);
    let mask = toggle(mask, 1); // + 进行中
    assert_eq!(mask, 0b011);
    let mask = toggle(mask, 2); // + 已完成
    assert_eq!(mask, 0b111);
    let mask = toggle(mask, 0); // 取消待处理，其余保留
    assert_eq!(mask, 0b110);
    let mask = toggle(mask, 1);
    let mask = toggle(mask, 2);
    assert_eq!(mask, 0, "全取消 = 不限");
}

/// 退出前排程：Unix ms → WinRT DateTime（1601 元年 100ns）+ XML 转义。
#[test]
fn scheduled_toast_datetime_and_xml() {
    use orbit_gpui::scheduled_toast::{scheduled_toast_xml, winrt_datetime, xml_escape};
    // 1970-01-01T00:00:00Z = 11644473600000 ms 偏移 × 10_000。
    assert_eq!(winrt_datetime(0), 116_444_736_000_000_000);
    assert_eq!(
        xml_escape(r#"a&b<c>d"e'f"#),
        "a&amp;b&lt;c&gt;d&quot;e&apos;f"
    );
    let xml = scheduled_toast_xml("买 <牛奶>", "待办提醒 · 12-10 18:00");
    assert!(xml.contains("买 &lt;牛奶&gt;"));
    assert!(xml.contains("scenario=\"reminder\""));
}

/// 时分输入（Tauri `TimeHMSelect` 同口径）：清洗/钳制/补零。
#[test]
fn time_unit_parse_and_format() {
    assert_eq!(logic::sanitize_time_digits("1a2b3"), "12");
    assert_eq!(logic::sanitize_time_digits(" 07 "), "07");
    assert_eq!(logic::sanitize_time_digits(""), "");
    assert_eq!(logic::parse_time_unit("", 23, 18), 18);
    assert_eq!(logic::parse_time_unit("9", 23, 0), 9);
    assert_eq!(logic::parse_time_unit("99", 23, 0), 23);
    assert_eq!(logic::parse_time_unit("60", 59, 0), 59);
    assert_eq!(logic::parse_time_unit("abc", 23, 5), 5);
    assert_eq!(logic::format_time_unit(7), "07");
    assert_eq!(logic::format_time_unit(23), "23");
}

/// 四象限归属：已完成任务不入桶（Tauri groupEisenhower 同口径）。
#[test]
fn matrix_quadrant_skips_done_and_maps_priority_due() {
    use orbit_core::models::business::TodoTaskListItem;
    let task = |done: i32, priority: i32, due: Option<i64>| TodoTaskListItem {
        id: 1,
        title: "t".into(),
        description: None,
        project_id: None,
        priority,
        status: "todo".into(),
        done,
        done_at: None,
        due_date: due,
        start_date: None,
        repeat_mode: 0,
        percent_done: 0.,
        position: 0.,
        is_favorite: 0,
        my_day_date: None,
        duration_minutes: None,
        is_deleted: 0,
        created_at: 0,
        updated_at: 0,
    };
    let end = 1_000;
    assert_eq!(logic::matrix_quadrant(&task(1, 5, Some(999)), end), None);
    assert_eq!(logic::matrix_quadrant(&task(0, 5, Some(999)), end), Some(0));
    assert_eq!(logic::matrix_quadrant(&task(0, 3, None), end), Some(1));
    assert_eq!(logic::matrix_quadrant(&task(0, 2, Some(999)), end), Some(2));
    assert_eq!(logic::matrix_quadrant(&task(0, 0, None), end), Some(3));
    // 截止恰在今日结束（>= end）不算紧急。
    assert_eq!(logic::matrix_quadrant(&task(0, 5, Some(end)), end), Some(1));
}

/// 快捷键帮助唯一口径（`?` 面板与设置卡共用；Tauri shortcut-help.ts 同表）。
#[test]
fn shortcut_groups_match_tauri_table() {
    let groups = logic::SHORTCUT_GROUPS;
    assert_eq!(groups.len(), 3, "全局/任务列表/任务详情三组");
    assert_eq!(groups[0].0, "全局");
    assert_eq!(groups[0].1.len(), 4);
    let list = groups[1].1;
    assert!(
        list.iter()
            .any(|(keys, action)| *keys == "x" && action.contains("选中"))
    );
    assert!(list.iter().any(|(keys, _)| *keys == "Esc（多选中）"));
    assert!(list.iter().any(|(keys, _)| *keys == "Shift+点击勾选框"));
    let detail = groups[2].1;
    assert!(detail.iter().any(|(keys, _)| *keys == "Ctrl+Enter"));
    assert!(!detail.iter().any(|(keys, _)| *keys == "Enter"));
}

/// 分诊优先级循环与 Tauri `TRIAGE_PRIORITY_CYCLE` 同源（无→高→紧急→无）。
#[test]
fn triage_priority_cycle_matches_tauri() {
    assert_eq!(logic::next_triage_priority(0), 3);
    assert_eq!(logic::next_triage_priority(3), 4);
    assert_eq!(logic::next_triage_priority(4), 0);
    // 低/中/立即不在三档循环内，按「非 0/3」回落无。
    assert_eq!(logic::next_triage_priority(1), 0);
    assert_eq!(logic::next_triage_priority(2), 0);
    assert_eq!(logic::next_triage_priority(5), 0);
}

/// 分诊队列排序：position↑ → created_at↓ → id↑（Tauri collectTriageQueue 同口径）。
#[test]
fn triage_queue_sorts_by_manual_position_then_recency() {
    use orbit_core::models::business::TodoTaskListItem;
    let task = |id: i64, position: f64, created_at: i64| TodoTaskListItem {
        id,
        title: format!("任务 {id}"),
        description: None,
        project_id: None,
        priority: 0,
        status: "pending".into(),
        done: 0,
        done_at: None,
        due_date: None,
        start_date: None,
        repeat_mode: 0,
        percent_done: 0.0,
        position,
        is_favorite: 0,
        my_day_date: None,
        duration_minutes: None,
        is_deleted: 0,
        created_at,
        updated_at: created_at,
    };
    let mut tasks = vec![
        task(3, 2.0, 100),
        task(1, 1.0, 100),
        task(2, 1.0, 200),
        task(4, 1.0, 200),
    ];
    tasks.sort_by(logic::triage_queue_cmp);
    let ids: Vec<i64> = tasks.iter().map(|task| task.id).collect();
    // position 1 组内 created_at 降序（2/4 同刻再按 id 升序），position 2 最后。
    assert_eq!(ids, vec![2, 4, 1, 3]);
}

#[test]
fn conflict_payload_requires_objects_on_both_sides() {
    // 正常载荷：两侧都是 JSON 对象（同步元数据不影响判定）。
    assert!(!logic::conflict_payload_broken(
        r#"{"title":"本地","version":3}"#,
        r#"{"title":"云端","version":4}"#
    ));
    // 任一侧不是对象/无法解析即视为损坏：恢复按钮必须禁用。
    assert!(logic::conflict_payload_broken(
        "{broken",
        r#"{"title":"云端"}"#
    ));
    assert!(logic::conflict_payload_broken(
        r#"{"title":"本地"}"#,
        "[1,2]"
    ));
    assert!(logic::conflict_payload_broken("null", "null"));
}

#[test]
fn salvage_device_id_reads_only_valid_hex_identity() {
    let id = "0123456789abcdef0123456789abcdef";
    let broken = format!("{{\n  \"device_id\": \"{id}\",\n  \"view_mode\": [broken\n");
    assert_eq!(
        orbit_gpui::settings::salvage_device_id(&broken).as_deref(),
        Some(id)
    );
    // 截断在 device_id 之前的坏档救不回来；格式不符也不接受。
    assert_eq!(
        orbit_gpui::settings::salvage_device_id("{\"view_mode\": 1"),
        None
    );
    assert_eq!(
        orbit_gpui::settings::salvage_device_id(r#"{"device_id": "not-a-hex"}"#),
        None
    );
}

#[test]
fn ungrouped_insert_index_falls_back_to_front() {
    let ids = [10, 20, 30];
    assert_eq!(logic::ungrouped_insert_index(&ids, None), 0);
    assert_eq!(logic::ungrouped_insert_index(&ids, Some(10)), 1);
    assert_eq!(logic::ungrouped_insert_index(&ids, Some(30)), 3);
    // 前驱被删除/折叠不可见 → 回退最前（Tauri visibleIds 同口径）。
    assert_eq!(logic::ungrouped_insert_index(&ids, Some(99)), 0);
    assert_eq!(logic::ungrouped_insert_index(&[], Some(10)), 0);
}

#[test]
fn ungrouped_predecessor_respects_above_below() {
    let ids = [10, 20, 30];
    assert_eq!(logic::ungrouped_predecessor(&ids, 20, true), Some(Some(10)));
    assert_eq!(
        logic::ungrouped_predecessor(&ids, 20, false),
        Some(Some(20))
    );
    assert_eq!(logic::ungrouped_predecessor(&ids, 10, true), Some(None));
    assert_eq!(
        logic::ungrouped_predecessor(&ids, 30, false),
        Some(Some(30))
    );
    assert_eq!(logic::ungrouped_predecessor(&ids, 99, true), None);
}

#[test]
fn next_sync_at_honors_auto_and_interval() {
    assert_eq!(
        logic::next_sync_at(Some(1_000), 30, true),
        Some(1_000 + 30 * 60_000)
    );
    assert_eq!(logic::next_sync_at(None, 30, true), None);
    assert_eq!(logic::next_sync_at(Some(1_000), 0, true), None);
    assert_eq!(logic::next_sync_at(Some(1_000), 30, false), None);
    assert_eq!(logic::next_sync_at(Some(0), 30, true), None);
}

#[test]
fn heartbeat_staleness_respects_threshold_and_clock_skew() {
    // 阈值内（含等于）视为新鲜；超过阈值判卡死。
    assert!(!single_instance::heartbeat_stale(10_000, 5_000, 5_000));
    assert!(single_instance::heartbeat_stale(10_001, 5_000, 5_000));
    // 时钟回拨/未来时间戳不误报。
    assert!(!single_instance::heartbeat_stale(5_000, 10_000, 5_000));
    assert!(!single_instance::heartbeat_stale(0, 0, 5_000));
}

#[test]
fn shared_preferences_roundtrip_keeps_ui_fields() {
    let source = gpui_settings::Settings {
        theme_mode: "dark".into(),
        font_family: Some("Microsoft YaHei".into()),
        font_size_level: 3,
        font_weight_level: 4,
        view_mode: "table".into(),
        sort_key: "due".into(),
        sort_dir: Some("desc".into()),
        hide_done: false,
        calendar_date_field: "start".into(),
        capacity_minutes: Some(90),
        constant_interval_ms: 600_000,
        ungrouped_after: Some(42),
        desc_preview_enabled: false,
        desc_preview_delay_ms: 1_500,
        collapsed_sections: vec!["overdue".into()],
        accent_color: Some("#123456".into()),
        follow_system_accent: false,
        custom_themes: vec![gpui_settings::CustomTheme {
            id: "t1".into(),
            name: "海".into(),
            accent: "#123456".into(),
            mode: "dark".into(),
        }],
        current_custom_theme_id: Some("t1".into()),
        ..Default::default()
    };
    let updates = gpui_settings::shared_values(&source);
    let values: BTreeMap<String, String> = updates
        .into_iter()
        .filter_map(|(key, value)| value.map(|value| (key, value)))
        .collect();
    let mut target = gpui_settings::Settings::default();
    gpui_settings::apply_shared_values(&mut target, &values);
    assert_eq!(target.theme_mode, "dark");
    assert_eq!(target.font_family.as_deref(), Some("Microsoft YaHei"));
    assert_eq!(target.font_size_level, 3);
    assert_eq!(target.font_weight_level, 4);
    assert_eq!(target.view_mode, "table");
    assert_eq!(target.sort_key, "due");
    assert_eq!(target.sort_dir.as_deref(), Some("desc"));
    assert!(!target.hide_done);
    assert_eq!(target.calendar_date_field, "start");
    assert_eq!(target.capacity_minutes, Some(90));
    assert_eq!(target.constant_interval_ms, 600_000);
    assert_eq!(target.ungrouped_after, Some(42));
    assert!(!target.desc_preview_enabled);
    assert_eq!(target.desc_preview_delay_ms, 1_500);
    assert_eq!(target.collapsed_sections, vec!["overdue".to_string()]);
    assert_eq!(target.accent_color.as_deref(), Some("#123456"));
    assert!(!target.follow_system_accent);
    assert_eq!(target.custom_themes.len(), 1);
    assert_eq!(target.current_custom_theme_id.as_deref(), Some("t1"));
}

#[test]
fn shared_preferences_omit_empty_themes_and_ignore_invalid_view() {
    let updates = gpui_settings::shared_values(&gpui_settings::Settings::default());
    assert!(!updates.contains_key("color_theme_custom_themes"));
    assert!(!updates.contains_key("color_theme_current_custom_id"));
    let mut target = gpui_settings::Settings::default();
    let mut values = BTreeMap::new();
    values.insert("todo_view_mode".to_string(), "bogus".to_string());
    values.insert("font_size_level".to_string(), "99".to_string());
    gpui_settings::apply_shared_values(&mut target, &values);
    assert_eq!(target.view_mode, "list", "非法视图保留本地默认");
    assert_eq!(target.font_size_level, 4, "档位夹到 0..=4");
}

#[test]
fn shared_preferences_export_active_custom_theme_as_custom_palette() {
    let settings = gpui_settings::Settings {
        accent_color: None,
        follow_system_accent: true,
        current_custom_theme_id: Some("t1".into()),
        custom_themes: vec![gpui_settings::CustomTheme {
            id: "t1".into(),
            name: "海".into(),
            accent: "#abcdef".into(),
            mode: "dark".into(),
        }],
        ..Default::default()
    };
    let updates = gpui_settings::shared_values(&settings);
    assert_eq!(
        updates.get("color_palette"),
        Some(&Some("custom".to_string())),
        "激活自定义主题时 Tauri 必须走 custom 色板"
    );
    assert_eq!(
        updates.get("custom_palette_accent"),
        Some(&Some("#abcdef".to_string()))
    );
}

#[test]
fn shared_collapsed_keys_use_tauri_comma_format_and_parse_both() {
    let mut settings = gpui_settings::Settings {
        collapsed_sections: vec!["overdue".into(), "planned-1".into()],
        ..Default::default()
    };
    let updates = gpui_settings::shared_values(&settings);
    assert_eq!(
        updates.get("todo_section_collapsed"),
        Some(&Some("overdue".to_string()))
    );
    assert_eq!(
        updates.get("todo_planned_collapsed"),
        Some(&Some("today".to_string()))
    );

    let mut values = BTreeMap::new();
    values.insert("todo_section_collapsed".to_string(), "overdue".to_string());
    values.insert("todo_planned_collapsed".to_string(), "tomorrow".to_string());
    let mut target = gpui_settings::Settings::default();
    gpui_settings::apply_shared_values(&mut target, &values);
    assert_eq!(
        target.collapsed_sections,
        vec!["overdue".to_string(), "planned-2".to_string()]
    );

    // 旧版 GPUI JSON 数组与 Rune 并存时仍可解析。
    values.insert(
        "todo_planned_collapsed".to_string(),
        r#"["planned-0","planned-3"]"#.to_string(),
    );
    gpui_settings::apply_shared_values(&mut target, &values);
    assert_eq!(
        target.collapsed_sections,
        vec![
            "overdue".to_string(),
            "planned-0".to_string(),
            "planned-3".to_string()
        ]
    );
    settings.collapsed_sections.clear();
}

// ---------------------------------------------------------------------------
// 日历滚轮步进（Tauri shared/wheel-nav.ts 同口径）
// ---------------------------------------------------------------------------

#[test]
fn wheel_threshold_accumulates_and_reverses() {
    use orbit_gpui::ui::wheel::{STEP_THRESHOLD_PX, consume};
    assert_eq!(consume(0., 10., STEP_THRESHOLD_PX), (false, 0, 10.));
    assert_eq!(consume(10., 14., STEP_THRESHOLD_PX), (true, 1, 0.));
    assert_eq!(consume(0., -30., STEP_THRESHOLD_PX), (true, -1, -6.));
    // +10 后反向 8：新的反向手势，不是 +2。
    assert_eq!(consume(10., -8., STEP_THRESHOLD_PX), (false, 0, -8.));
    assert_eq!(consume(-8., -20., STEP_THRESHOLD_PX), (true, -1, -4.));
    // 单次超大位移只吐一步，余量留给后续事件。
    let (fire, dir, rest) = consume(0., 100., STEP_THRESHOLD_PX);
    assert!(fire);
    assert_eq!(dir, 1);
    assert_eq!(rest, 76.);
}

#[test]
fn wheel_units_follow_tauri() {
    use orbit_gpui::ui::wheel::{DeltaUnit, delta_px};
    assert_eq!(delta_px(DeltaUnit::Pixels, 0., 30.), 30.);
    assert_eq!(delta_px(DeltaUnit::Lines, 0., -1.), -16.);
    assert_eq!(delta_px(DeltaUnit::Pages, 0., 1.), 320.);
    assert_eq!(delta_px(DeltaUnit::Pixels, 40., 0.), 40., "纵轴为 0 取横轴");
}

#[test]
fn wheel_leading_and_trailing_throttle() {
    use orbit_gpui::ui::wheel::{Outcome, WheelPager};
    use std::time::{Duration, Instant};
    let t0 = Instant::now();
    let at = |ms| t0 + Duration::from_millis(ms);
    let mut pager = WheelPager::default();
    assert_eq!(pager.input(30., t0), Outcome::Step(1), "冷却期外立即翻档");
    assert_eq!(
        pager.input(30., at(50)),
        Outcome::Deferred(Duration::from_millis(100))
    );
    assert_eq!(
        pager.input(30., at(80)),
        Outcome::Deferred(Duration::from_millis(70))
    );
    assert_eq!(pager.flush(at(150)), 2, "冷却期内累积的步数一次结算");
    assert_eq!(
        pager.input(30., at(301)),
        Outcome::Step(1),
        "尾随结算后的下一次冷却期满才立即翻档"
    );
    let mut idle = WheelPager::default();
    assert_eq!(idle.input(10., t0), Outcome::Step(0));
    assert_eq!(idle.input(10., at(1)), Outcome::Step(0));
    assert_eq!(idle.flush(at(500)), 0);
}

#[test]
fn holiday_md_label_matches_tauri() {
    assert_eq!(logic::holiday_md_label("2026-02-17"), "2月17日");
    assert_eq!(logic::holiday_md_label("2026-10-01"), "10月1日");
    // 脏串原样返回（不 panic、不猜）。
    assert_eq!(logic::holiday_md_label("bad"), "bad");
    assert_eq!(logic::holiday_md_label("2026-13-01"), "2026-13-01");
}

#[test]
fn holiday_progress_labels_match_tauri() {
    use orbit_core::api::holiday_api::HolidayProgress;
    let starting = HolidayProgress::Starting { total: 3 };
    assert_eq!(
        logic::holiday_progress_label(&starting),
        "准备更新 3 个年份…"
    );
    assert_eq!(logic::holiday_progress_percent(&starting), Some(0.));
    let year = HolidayProgress::Year {
        year: 2026,
        done: 2,
        total: 3,
        ok: true,
        empty: false,
    };
    assert_eq!(
        logic::holiday_progress_label(&year),
        "已处理 2/3 年（2026 年 完成）"
    );
    assert_eq!(logic::holiday_progress_percent(&year), Some(2. / 3.));
    let empty = HolidayProgress::Year {
        year: 2027,
        done: 3,
        total: 3,
        ok: false,
        empty: false,
    };
    assert_eq!(
        logic::holiday_progress_label(&empty),
        "已处理 3/3 年（2027 年 失败）"
    );
    let done = HolidayProgress::Done {
        ok: 2,
        failed: 1,
        cancelled: false,
    };
    assert_eq!(
        logic::holiday_progress_label(&done),
        "更新完成：成功 2 · 失败 1"
    );
    assert_eq!(logic::holiday_progress_percent(&done), None);
    let cancelled = HolidayProgress::Done {
        ok: 1,
        failed: 0,
        cancelled: true,
    };
    assert_eq!(
        logic::holiday_progress_label(&cancelled),
        "已取消（已完成的年份保留）"
    );
}

/// A29-15：遮罩固定暗度在最后一个面板移除前保持不变（减少动效档）。
#[test]
fn scrim_fixed_dim_lasts_until_the_last_panel_is_removed() {
    use orbit_gpui::ui::scrim::ScrimState;
    use std::time::{Duration, Instant};

    let state = ScrimState::default();
    let shown = Instant::now();
    let end = shown + Duration::from_secs(1);
    assert_eq!(state.sample(shown, false), (0., false));
    assert!(state.show(shown));
    assert_eq!(state.sample(shown, false), (1., false));
    state.start_exit(end);
    for ms in [0, 50, 99] {
        assert_eq!(
            state.sample(end + Duration::from_millis(ms), false),
            (1., false)
        );
    }
    state.remove_panel(end + Duration::from_millis(100), false);
    assert_eq!(
        state.sample(end + Duration::from_millis(100), false),
        (0., false)
    );
}

/// A29-15：167ms 线性淡变；面板移除后遮罩尾巴继续画完。
#[test]
fn scrim_fade_finishes_after_the_panel_is_gone() {
    use orbit_gpui::ui::scrim::ScrimState;
    use std::time::{Duration, Instant};

    let state = ScrimState::default();
    let shown = Instant::now();
    assert!(state.show(shown));
    let halfway = Duration::from_micros(83_500);
    let (level, moving) = state.sample(shown + halfway, true);
    assert!((level - 0.5).abs() < 1e-6 && moving);
    let closing = shown + Duration::from_secs(1);
    assert_eq!(state.sample(closing, true), (1., false));
    state.start_exit(closing);
    let (level, moving) = state.sample(closing + halfway, true);
    assert!((level - 0.5).abs() < 1e-6 && moving);
    state.remove_panel(closing + Duration::from_millis(100), false);
    let (tail, moving) = state.sample(closing + Duration::from_millis(100), true);
    assert!(moving && tail > 0. && tail < 0.5);
    assert_eq!(
        state.sample(closing + Duration::from_millis(167), true),
        (0., false)
    );
}

/// A29-15：反向续播从当前可见不透明度起步（入场中关闭/退场中重开）。
#[test]
fn scrim_reversal_resumes_from_the_visible_level() {
    use orbit_gpui::ui::scrim::ScrimState;
    use std::time::{Duration, Instant};

    let state = ScrimState::default();
    let start = Instant::now();
    let quarter = Duration::from_micros(41_750);
    state.show(start);
    let closing = start + quarter * 2;
    assert_eq!(state.sample(closing, true), (0.5, true));
    state.start_exit(closing);
    assert_eq!(state.sample(closing, true), (0.5, true));
    let reopening = closing + quarter;
    state.remove_panel(reopening, false);
    assert!(state.show(reopening));
    let (level, moving) = state.sample(reopening, true);
    assert!((level - 0.25).abs() < 1e-6 && moving);
    assert!(!state.show(reopening + quarter));
    assert_eq!(state.sample(reopening + quarter, true), (0.5, true));
    assert_eq!(state.sample(reopening + quarter * 3, true), (1., false));
}

/// A29-15：立即移除（关闭/销毁路径）直接归零，不留尾巴。
#[test]
fn scrim_immediate_removal_clears_the_ramp() {
    use orbit_gpui::ui::scrim::ScrimState;
    use std::time::Instant;

    let state = ScrimState::default();
    let now = Instant::now();
    state.show(now);
    assert!(state.ramp().is_some());
    state.remove_panel(now, true);
    assert!(state.ramp().is_none());
    assert_eq!(state.sample(now, true), (0., false));
    assert_eq!(state.sample(now, false), (0., false));
}

/// A29-10：子菜单落位随父菜单滚动偏移移动（同一行顶 + 当前滚动）。
#[test]
fn submenu_placement_follows_the_parent_scroll_offset() {
    use orbit_gpui::ui::menu::submenu_placement;

    let base = submenu_placement(100., 50., 220., 100., 100., 120., 160., 1280., 800.);
    assert_eq!(base, (318., 145.));
    let scrolled = submenu_placement(100., 50., 220., 60., 100., 120., 160., 1280., 800.);
    assert_eq!(scrolled, (318., 105.));
}

/// A29-10：右侧无位翻到左侧；行顶超出视口时钳到边距。
#[test]
fn submenu_placement_flips_and_clamps_to_the_viewport() {
    use orbit_gpui::ui::menu::submenu_placement;

    // 右侧放不下：贴父卡左缘重叠 2px。
    assert_eq!(
        submenu_placement(1150., 50., 220., 100., 100., 120., 160., 1280., 800.),
        (1052., 145.)
    );
    // 行被滚到底：底边 − 边距。
    assert_eq!(
        submenu_placement(100., 50., 220., 800., 100., 120., 160., 1280., 800.),
        (318., 632.)
    );
    // 行被滚出顶端：上边距。
    assert_eq!(
        submenu_placement(100., 50., 220., -100., 100., 120., 160., 1280., 800.),
        (318., 8.)
    );
}

/// A34-4：子菜单落位侧判定与 ←/→ 镜像（Argus `submenu_key` 同口径）。
#[test]
fn submenu_keys_and_side_follow_the_placement() {
    use orbit_gpui::ui::menu::{submenu_key, submenu_on_left};

    // 贴右边缘（1550+220 右侧放不下 160）→ 左侧展开。
    assert!(submenu_on_left(1100., 220., 160., 1280.));
    // 常规左置菜单 → 右侧展开。
    assert!(!submenu_on_left(100., 220., 160., 1280.));
    // 左侧子菜单：可见「→」= 进入、「←」= 返回。
    assert_eq!(submenu_key("left", true), "right");
    assert_eq!(submenu_key("right", true), "left");
    assert_eq!(submenu_key("left", false), "left");
    assert_eq!(submenu_key("right", false), "right");
    assert_eq!(submenu_key("down", true), "down");
}

/// Y32-1：行内提醒取「最近未来 / 全部过期取最早」，fired 叠加完成态。
#[test]
fn display_reminder_picks_nearest_future_then_earliest_past() {
    use chrono::{Local, TimeZone};
    use orbit_core::api::todo_api::ProjectedReminder;
    use orbit_gpui::logic::{DisplayReminder, display_reminder};

    let at = |hour: u32, minute: u32| {
        Local
            .with_ymd_and_hms(2026, 12, 15, hour, minute, 0)
            .single()
            .unwrap()
            .timestamp_millis()
    };
    let now = at(10, 0);
    let rows = vec![
        ProjectedReminder {
            id: 1,
            remind_at: at(9, 0),
        },
        ProjectedReminder {
            id: 2,
            remind_at: at(11, 30),
        },
        ProjectedReminder {
            id: 3,
            remind_at: at(18, 0),
        },
    ];
    assert_eq!(
        display_reminder(&rows, now, false),
        Some(DisplayReminder {
            clock: "11:30".into(),
            fired: false,
        })
    );
    assert_eq!(
        display_reminder(&rows, now, true),
        Some(DisplayReminder {
            clock: "11:30".into(),
            fired: false,
        }),
        "已完成任务也不影响未来提醒的选择"
    );

    let past = vec![
        ProjectedReminder {
            id: 1,
            remind_at: at(9, 0),
        },
        ProjectedReminder {
            id: 2,
            remind_at: at(8, 0),
        },
    ];
    assert_eq!(
        display_reminder(&past, now, false),
        Some(DisplayReminder {
            clock: "08:00".into(),
            fired: true,
        }),
        "全部过期取系列最早一条，红色警示"
    );
    assert_eq!(
        display_reminder(&past, now, true),
        Some(DisplayReminder {
            clock: "08:00".into(),
            fired: false,
        }),
        "已完成任务的过期提醒不再警示"
    );
    assert_eq!(display_reminder(&[], now, false), None);
}

/// Y32-2：日期级快捷档落本地零点 + 下周一；时间级档用 22:00/09:00。
#[test]
fn quick_date_options_split_date_and_datetime_semantics() {
    use chrono::{Local, TimeZone};
    use orbit_gpui::logic::{quick_date_options, quick_datetime_options};

    let now = Local
        .with_ymd_and_hms(2026, 12, 15, 10, 0, 0)
        .single()
        .unwrap();
    let now_ms = now.timestamp_millis();
    let midnight = |day: u32| {
        Local
            .with_ymd_and_hms(2026, 12, day, 0, 0, 0)
            .single()
            .unwrap()
            .timestamp_millis()
    };
    let date_options = quick_date_options(now_ms);
    assert_eq!(date_options.len(), 3);
    assert_eq!(
        date_options
            .iter()
            .map(|o| o.label.as_str())
            .collect::<Vec<_>>(),
        vec!["今天", "明天", "下周"]
    );
    assert_eq!(date_options[0].hint, "周二");
    assert_eq!(date_options[1].hint, "周三");
    assert_eq!(date_options[2].hint, "周一");
    assert_eq!(date_options[0].value, midnight(15));
    assert_eq!(date_options[1].value, midnight(16));
    assert_eq!(
        date_options[2].value,
        midnight(21),
        "下周一零点，不是 +7 天"
    );

    let time_options = quick_datetime_options(now_ms);
    assert_eq!(
        time_options
            .iter()
            .map(|o| o.label.as_str())
            .collect::<Vec<_>>(),
        vec!["一小时后", "今天晚些时候", "明天", "下周"]
    );
    assert_eq!(time_options[0].hint, "11:00");
    assert_eq!(time_options[1].hint, "22:00");
    assert_eq!(time_options[1].value, {
        Local
            .with_ymd_and_hms(2026, 12, 15, 22, 0, 0)
            .single()
            .unwrap()
            .timestamp_millis()
    });
    assert_eq!(time_options[2].hint, "周三, 09:00");
    assert_eq!(time_options[3].hint, "周一, 09:00");

    // 已过 22:00：「今天晚些时候」不再出现，避免选中过去时刻。
    let late = Local
        .with_ymd_and_hms(2026, 12, 15, 23, 0, 0)
        .single()
        .unwrap()
        .timestamp_millis();
    assert!(
        quick_datetime_options(late)
            .iter()
            .all(|o| o.label != "今天晚些时候")
    );
}

/// Y32-8：新建项目默认色按现有数量在 10 色预设中轮换。
#[test]
fn default_project_color_rotates_through_presets() {
    use orbit_gpui::logic::{PROJECT_PRESET_COLORS, default_project_color};

    assert_eq!(PROJECT_PRESET_COLORS.len(), 10);
    assert_eq!(default_project_color(0), "#EF4444");
    assert_eq!(default_project_color(3), "#3B82F6");
    assert_eq!(default_project_color(9), "#6B7280");
    assert_eq!(default_project_color(10), "#EF4444");
    assert_eq!(default_project_color(23), "#3B82F6");
}

// A33-1：对话框出入场姿态（Argus `dialogs/presence.rs` 1:1）。
// 入场未播完即关闭时必须从当前姿态继续收，不能跳回满不透明重新收场。

#[test]
fn dialog_presence_entrance_grows_in_and_settles() {
    use orbit_gpui::ui::presence::{ENTER_FADE_MS, ENTER_SCALE_MS, SMALL, pose};

    let first = pose(0., None);
    assert!((first.scale - SMALL).abs() < 1e-6 && first.opacity == 0.);
    let faded_in = pose(ENTER_FADE_MS as f32, None);
    assert_eq!(faded_in.opacity, 1.);
    assert!(faded_in.scale > 0.98 && faded_in.scale < 1. && !faded_in.settled);
    let rest = pose(ENTER_SCALE_MS as f32, None);
    assert!(rest.settled && (rest.scale - 1.).abs() < 1e-6 && rest.opacity == 1.);
}

#[test]
fn dialog_presence_exit_recedes_and_fades_out() {
    use orbit_gpui::ui::presence::{EXIT_FADE_MS, EXIT_SCALE_MS, SMALL, pose};

    let start = pose(1000., Some(0.));
    assert!((start.scale - 1.).abs() < 1e-6 && start.opacity == 1. && !start.gone);
    let half = pose(1050., Some(50.));
    assert!((half.opacity - 0.5).abs() < 1e-6);
    assert!(half.scale < 0.98 && half.scale > SMALL);
    let end = pose(1100., Some(EXIT_FADE_MS as f32));
    assert!(end.gone && end.opacity == 0.);
    let settled = pose(1100., Some(EXIT_SCALE_MS as f32));
    assert!((settled.scale - SMALL).abs() < 1e-6);
}

#[test]
fn dialog_presence_closing_during_entrance_continues_from_current_pose() {
    use orbit_gpui::ui::presence::pose;

    for close in [8., 40., 120.] {
        let mut previous = pose(close, None);
        let resumed = pose(close, Some(0.));
        assert!((resumed.scale - previous.scale).abs() < 1e-6);
        assert!((resumed.opacity - previous.opacity).abs() < 1e-6);
        for left in 1..=100 {
            let next = pose(close + left as f32, Some(left as f32));
            assert!(next.opacity <= previous.opacity && next.scale <= previous.scale + 1e-6);
            previous = next;
        }
    }
}

#[test]
fn dialog_presence_never_grows_past_its_size() {
    use orbit_gpui::ui::presence::{SMALL, pose};

    for entered in (0..400).step_by(7) {
        for left in [None, Some(0.), Some(40.), Some(90.), Some(200.)] {
            let value = pose(entered as f32, left);
            assert!(value.scale <= 1. && value.scale >= SMALL - 1e-6);
            assert!((0. ..=1.).contains(&value.opacity));
        }
    }
}

// A35-1：官方 GPUI 0.3.0 无滚轮滑行；应用层按 Argus/Chromium 同口径复刻。

#[test]
fn smooth_scroll_segment_follows_argus_distance_ramp() {
    use orbit_gpui::ui::smooth_scroll::segment;

    assert!((segment(100.) - 0.2).abs() < 1e-6);
    assert!((segment(-120.) - 0.2).abs() < 1e-6);
    assert!((segment(300.) - 0.15).abs() < 1e-6);
    assert!((segment(900.) - 0.1).abs() < 1e-6);
    assert!((segment(0.) - 0.2).abs() < 1e-6);
    assert!((segment(480.) - 0.1).abs() < 1e-6);
}

#[test]
fn smooth_scroll_ease_matches_cubic_bezier_endpoints_and_monotonicity() {
    use orbit_gpui::ui::smooth_scroll::{ease, slope_for};

    let (mid, slope) = ease(0., 0.5);
    assert!((mid - 0.5).abs() < 1e-4 && slope > 1.5);
    assert!(ease(0., 0.).1.abs() < 1e-4);
    assert!((ease(2., 0.).1 - 2.).abs() < 1e-3);
    assert!((ease(0., 1.).0 - 1.).abs() < 1e-5);
    let mut previous = 0f32;
    for step in 0..=100 {
        let (y, derivative) = ease(1.2, step as f32 / 100.);
        assert!(y + 1e-5 >= previous && y <= 1. + 1e-5);
        assert!(derivative >= -1e-4);
        previous = y;
    }
    // 续速斜率夹在 [0, 1/0.42]；反向不继承速度。
    assert!((slope_for(50., 0.2, 100.) - 0.1).abs() < 1e-5);
    assert!((slope_for(1000., 0.2, 100.) - 2.0).abs() < 1e-5);
    assert!((slope_for(2000., 0.2, 100.) - (1. / 0.42)).abs() < 1e-5);
    assert_eq!(slope_for(-10., 0.2, 100.), 0.);
    assert_eq!(slope_for(10., 0.2, -100.), 0.);
}

#[test]
fn smooth_scroll_step_base_continues_same_direction_and_reverses_from_current() {
    use orbit_gpui::ui::smooth_scroll::{clamp_pair, step_base};

    let running = Some(((0., 0.), (-100., 0.)));
    // 同向继续：从旧目标继续累加（current 在旧滑行路径上）。
    assert_eq!(step_base((-60., 0.), running, (-20., 0.)), (-100., 0.));
    // 反向：从当前绘制偏移重新起步。
    assert_eq!(step_base((-60., 0.), running, (20., 0.)), (-60., 0.));
    // 无滑行：直接从当前偏移加。
    assert_eq!(step_base((-60., 0.), None, (-20., 0.)), (-60., 0.));
    // 夹取范围 [-max, 0]。
    assert_eq!(clamp_pair((-300., 40.), (200., 100.)), (-200., 0.));
    assert_eq!(clamp_pair((12., -7.), (200., 100.)), (0., -7.));
}

#[test]
fn smooth_scroll_page_wheel_is_detected_and_scaled_to_viewport() {
    use orbit_gpui::ui::smooth_scroll::{is_page_scroll, page_delta};

    // Windows WHEEL_PAGESCROLL 哨兵：gpui_platform_windows 把 u32::MAX 乘进行数。
    let page: gpui::Point<f32> = gpui::point(0., -4_294_967_295.);
    assert!(is_page_scroll(page));
    let visible: gpui::Point<f32> = gpui::point(800., 600.);
    let (dx, dy) = page_delta(page, visible).expect("整页滚轮必须识别");
    assert_eq!(dx, 0.);
    assert!(
        (dy - -525.).abs() < 0.01,
        "600px 可视区一页 = 87.5% = 525px，实际 {dy}"
    );
    // 横向整页（Shift+滚轮）与多格连滚。
    let horizontal: gpui::Point<f32> = gpui::point(-8_589_934_590., 0.);
    let (dx, dy) = page_delta(horizontal, visible).unwrap();
    assert!(
        (dx - -1400.).abs() < 0.01 && dy == 0.,
        "两格横向整页 = 2 * 87.5% * 800"
    );
    // 普通滚轮（1–3 行）不得误判。
    let ordinary: gpui::Point<f32> = gpui::point(0., -3.);
    assert!(!is_page_scroll(ordinary));
    assert!(page_delta(ordinary, visible).is_none());
}

/// Argus 滚动条几何同口径：普通轨道、RTL 镜像与宽列表 `frame_edge` 贴框。
#[test]
fn scrollbar_track_matches_argus_geometry_and_frame_edge() {
    use orbit_gpui::ui::scrollbar::{SIZE, scrollbar_track};

    let viewport = gpui::Bounds::new(
        gpui::point(gpui::px(40.), gpui::px(50.)),
        gpui::size(gpui::px(200.), gpui::px(100.)),
    );
    let vertical = scrollbar_track(
        false,
        viewport,
        gpui::Bounds::default(),
        gpui::px(1.),
        (gpui::px(3.), gpui::px(3.)),
        false,
        false,
    );
    assert_eq!(
        vertical,
        gpui::Bounds::new(
            gpui::point(gpui::px(229.), gpui::px(54.)),
            gpui::size(gpui::px(SIZE), gpui::px(92.)),
        )
    );
    let horizontal_rtl = scrollbar_track(
        true,
        viewport,
        gpui::Bounds::default(),
        gpui::px(1.),
        (gpui::px(3.), gpui::px(3.)),
        false,
        true,
    );
    assert_eq!(
        horizontal_rtl,
        gpui::Bounds::new(
            gpui::point(gpui::px(44.), gpui::px(139.)),
            gpui::size(gpui::px(192.), gpui::px(SIZE)),
        )
    );
    // 纵向条在 RTL 下贴容器左缘（Argus `track(list, frame, true)` 同值）。
    let vertical_rtl = scrollbar_track(
        false,
        viewport,
        gpui::Bounds::default(),
        gpui::px(0.),
        (gpui::px(0.), gpui::px(0.)),
        false,
        true,
    );
    assert_eq!(vertical_rtl.left(), viewport.left());

    // 宽列表：滚动器比容器宽（横向偏移）时纵向条仍贴外层容器右缘。
    let frame = gpui::Bounds::new(
        gpui::point(gpui::px(20.), gpui::px(40.)),
        gpui::size(gpui::px(600.), gpui::px(320.)),
    );
    for x in [20., -100., -290.] {
        let list = gpui::Bounds::new(
            gpui::point(gpui::px(x), gpui::px(70.)),
            gpui::size(gpui::px(900.), gpui::px(280.)),
        );
        let track = scrollbar_track(
            false,
            list,
            frame,
            gpui::px(0.),
            (gpui::px(0.), gpui::px(0.)),
            true,
            false,
        );
        assert_eq!(track.top(), list.top());
        assert_eq!(track.bottom(), frame.bottom() - gpui::px(SIZE));
        assert_eq!(track.right(), frame.right());
    }
}

#[test]
fn scrollbar_thumb_mirrors_in_right_to_left_horizontal_track() {
    use orbit_gpui::ui::scrollbar::scrollbar_thumb;

    let track = gpui::Bounds::new(
        gpui::point(gpui::px(44.), gpui::px(139.)),
        gpui::size(gpui::px(192.), gpui::px(10.)),
    );
    let ltr = scrollbar_thumb(true, track, gpui::px(40.), 10., false);
    assert_eq!(ltr.left(), track.left() + gpui::px(10.));
    let rtl = scrollbar_thumb(true, track, gpui::px(40.), 10., true);
    assert_eq!(rtl.left(), track.right() - gpui::px(10.) - gpui::px(40.));
    assert_eq!(rtl.top(), track.top());
    let vertical = scrollbar_thumb(false, track, gpui::px(40.), 10., true);
    assert_eq!(vertical.left(), track.left());
    assert_eq!(vertical.top(), track.top() + gpui::px(10.));
}

/// Argus `section_search` 同口径：设置目录与折叠/多 token/紧凑匹配纯函数。
#[test]
fn settings_search_catalog_is_well_formed() {
    use orbit_gpui::ui::settings::{SETTINGS_CATALOG, SETTINGS_SECTIONS};

    assert_eq!(SETTINGS_SECTIONS.len(), 13);
    assert!(
        SETTINGS_CATALOG.len() >= 100,
        "设置搜索目录覆盖不足：{}",
        SETTINGS_CATALOG.len()
    );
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
    assert_eq!(before, seen.len(), "设置目录存在重复 (分区, 标题)");
    assert!(
        !orbit_gpui::ui::settings::SETTINGS_CATALOG
            .iter()
            .any(|(_, title)| title.contains("皮肤")
                || title.contains("强调色")
                || title.contains("自定义主题")),
        "皮肤/外观覆盖项不得出现在设置搜索目录"
    );
    assert!(
        !orbit_gpui::ui::settings::SETTINGS_CATALOG
            .iter()
            .any(|(_, title)| *title == "框架" || *title == "Framework"),
        "Framework 须完全去除"
    );
}

#[test]
fn settings_search_matches_title_description_and_compact_queries() {
    use orbit_gpui::ui::settings::{card_matches, parse_query, search_settings};

    let terms =
        |items: &[&str]| -> Vec<String> { items.iter().map(|item| (*item).to_owned()).collect() };
    assert!(parse_query("").is_empty());
    assert!(parse_query("   \t\n  ").is_empty());
    assert!(search_settings("   ").is_empty());
    assert!(card_matches(
        &parse_query("   "),
        "同步",
        &terms(&["服务器"])
    ));

    // 标题与说明都参与命中，且大小写不敏感。
    let card = terms(&["服务器", "服务器地址（含协议与端口）"]);
    assert!(card_matches(&parse_query("服务器"), "同步", &card));
    assert!(card_matches(
        &parse_query("tls"),
        "同步",
        &terms(&["跳过 TLS 校验"])
    ));
    assert!(!card_matches(&parse_query("备份"), "同步", &card));

    // 多个 token 可分别落在分区名与条目上。
    let hits = search_settings("密码 同步");
    assert!(hits.contains(&(5, "同步密码")));
    assert!(hits.contains(&(5, "修改同步密码")));
    assert!(!hits.contains(&(5, "服务器")));

    // 分区名本身可命中该分区全部条目。
    let hits = search_settings("备份");
    assert!(hits.contains(&(6, "自动备份")));
    assert!(hits.contains(&(6, "备份文件")));
    // 具体条目精确命中（服务器地址来自说明）。
    let hits = search_settings("服务器地址");
    assert_eq!(hits, vec![(5, "服务器")]);

    // 省略空格的混合输入（中英混排）也匹配带空格文案。
    assert!(card_matches(
        &parse_query("Mica支持"),
        "诊断",
        &terms(&["Mica 支持", "当前窗口材质能力"])
    ));
}

#[test]
fn settings_search_folds_turkish_dotted_i() {
    use orbit_gpui::ui::settings::{card_matches, parse_query};

    let terms =
        |items: &[&str]| -> Vec<String> { items.iter().map(|item| (*item).to_owned()).collect() };
    let card = terms(&["Ayrıcalıklı hizmet", "İşlem önceliklerini değiştirir."]);
    assert!(card_matches(&parse_query("izin"), "İzinler", &card));
    assert!(card_matches(&parse_query("işlem"), "İzinler", &card));
    assert!(card_matches(&parse_query("AYRICALIKLI"), "İzinler", &card));
}

#[test]
fn settings_located_tint_fades_out_over_1_8_seconds() {
    use orbit_gpui::ui::settings::{LOCATED_DURATION_SECS, located_tint};

    assert_eq!(LOCATED_DURATION_SECS, 1.8);
    assert_eq!(located_tint(0.), 1.);
    assert_eq!(located_tint(-1.), 1.);
    assert!((located_tint(0.9) - 0.125).abs() < 1e-6, "中点 = 0.5^3");
    assert!(located_tint(0.3) > located_tint(0.9));
    assert_eq!(located_tint(1.8), 0.);
    assert_eq!(located_tint(2.5), 0.);
}

#[test]
fn snooze_anchors_at_max_of_original_and_now() {
    // 原提醒未过期：锚定原时刻（连续推迟不雪球）。
    assert_eq!(logic::snooze_remind_at(1_000, 10, 500), 601_000);
    // 原提醒已过期：锚定 now，避免新时间仍在过去立即再响。
    assert_eq!(logic::snooze_remind_at(1_000, 10, 2_000), 602_000);
    // 恰好到点：仍按原时刻 = now。
    assert_eq!(logic::snooze_remind_at(10_000, 30, 10_000), 1_810_000);
}

#[test]
fn week_view_boundary_is_seven_local_days() {
    use orbit_core::models::business::TodoTaskListItem;
    use orbit_gpui::logic::{DAY_MS, matches_quick_view, today_zero, week_end};
    use orbit_gpui::state::QuickView;

    let today = today_zero();
    let end = week_end();
    assert_eq!(
        end,
        date_utils::start_of_day(today + 7 * DAY_MS),
        "近 7 天结束应等于今天+7 个本地日零点（今天+6 天全天包含在内）"
    );
    let make = |due: i64| TodoTaskListItem {
        id: 1,
        title: "边界".into(),
        description: None,
        project_id: None,
        priority: 0,
        status: "pending".into(),
        done: 0,
        done_at: None,
        due_date: Some(due),
        start_date: None,
        repeat_mode: 0,
        percent_done: 0.0,
        position: 1.0,
        is_favorite: 0,
        my_day_date: None,
        duration_minutes: None,
        is_deleted: 0,
        created_at: 1,
        updated_at: 1,
    };
    assert!(matches_quick_view(&make(end - 1), QuickView::Week, today));
    assert!(
        !matches_quick_view(&make(end), QuickView::Week, today),
        "恰在 +7 天零点的任务不属于近 7 天（Tauri weekEnd 开区间）"
    );
}

#[test]
fn planned_buckets_sort_by_due_then_position_then_created_desc() {
    use orbit_core::models::business::TodoTaskListItem;
    use orbit_gpui::logic::{ListRow, build_list_projection, today_zero};
    use orbit_gpui::state::{Prefs, QuickView, Selection};

    let today = today_zero();
    let make = |id: i64, due: i64, position: f64, created_at: i64| TodoTaskListItem {
        id,
        title: format!("任务 {id}"),
        description: None,
        project_id: None,
        priority: 0,
        status: "pending".into(),
        done: 0,
        done_at: None,
        due_date: Some(due),
        start_date: None,
        repeat_mode: 0,
        percent_done: 0.0,
        position,
        is_favorite: 0,
        my_day_date: None,
        duration_minutes: None,
        is_deleted: 0,
        created_at,
        updated_at: created_at,
    };
    let tasks = vec![
        make(1, today + 20 * 3_600_000, 1.0, 10),
        make(2, today + 20 * 3_600_000, 2.0, 30),
        make(3, today + 20 * 3_600_000, 2.0, 50),
        make(4, today + 3 * 3_600_000, 99.0, 1),
    ];
    let projection = build_list_projection(
        &tasks,
        Selection::QuickView(QuickView::Planned),
        &Prefs::default(),
        "",
        &Default::default(),
        None,
    );
    let ids: Vec<i64> = projection
        .rows
        .iter()
        .filter_map(|row| match row {
            ListRow::Task(index) => Some(tasks[*index].id),
            _ => None,
        })
        .collect();
    assert_eq!(ids, vec![4, 1, 3, 2], "桶内按截止、位置、创建时间倒序");
}

#[test]
fn non_manual_sort_pins_done_rows_to_tail_including_status_done() {
    use orbit_core::models::business::TodoTaskListItem;
    use orbit_gpui::logic::{ListRow, build_list_projection};
    use orbit_gpui::state::{Prefs, QuickView, Selection, SortKey};

    let make = |id: i64, due: i64, done: i32, status: &str| TodoTaskListItem {
        id,
        title: format!("任务 {id}"),
        description: None,
        project_id: None,
        priority: 0,
        status: status.into(),
        done,
        done_at: (done != 0).then_some(1),
        due_date: Some(due),
        start_date: None,
        repeat_mode: 0,
        percent_done: 0.0,
        position: id as f64,
        is_favorite: 0,
        my_day_date: None,
        duration_minutes: None,
        is_deleted: 0,
        created_at: id,
        updated_at: id,
    };
    let tasks = vec![
        make(1, 10, 1, "pending"), // 完成行但截止最早
        make(2, 20, 0, "pending"),
        make(3, 30, 0, "done"), // status=done 也视作完成
        make(4, 40, 0, "pending"),
    ];
    let prefs = Prefs {
        sort_key: SortKey::Due,
        hide_done: false,
        ..Prefs::default()
    };
    let projection = build_list_projection(
        &tasks,
        Selection::QuickView(QuickView::All),
        &prefs,
        "",
        &Default::default(),
        None,
    );
    let ids: Vec<i64> = projection
        .rows
        .iter()
        .filter_map(|row| match row {
            ListRow::Task(index) => Some(tasks[*index].id),
            _ => None,
        })
        .collect();
    assert_eq!(ids, vec![2, 4, 1, 3], "未完成按截止在前，完成行整段沉尾");
}

#[test]
fn status_filter_matches_done_flag_and_done_status() {
    use orbit_core::models::business::TodoTaskListItem;

    let make = |status: &str, done: i32| TodoTaskListItem {
        id: 1,
        title: "t".into(),
        description: None,
        project_id: None,
        priority: 0,
        status: status.into(),
        done,
        done_at: None,
        due_date: None,
        start_date: None,
        repeat_mode: 0,
        percent_done: 0.0,
        position: 0.0,
        is_favorite: 0,
        my_day_date: None,
        duration_minutes: None,
        is_deleted: 0,
        created_at: 0,
        updated_at: 0,
    };
    let done_bit = 1u8 << 2;
    let doing_bit = 1u8 << 1;
    let pending_bit = 1u8 << 0;
    assert!(logic::status_filter_matches(&make("pending", 1), done_bit));
    assert!(logic::status_filter_matches(&make("done", 0), done_bit));
    assert!(logic::status_filter_matches(&make("doing", 0), doing_bit));
    assert!(logic::status_filter_matches(
        &make("pending", 0),
        pending_bit
    ));
    assert!(!logic::status_filter_matches(
        &make("pending", 0),
        doing_bit
    ));
    assert!(logic::status_filter_matches(&make("pending", 0), 0));
}

#[test]
fn reschedule_start_date_preserves_time_and_defaults_to_midnight() {
    use chrono::{Datelike, Local, TimeZone, Timelike};
    use orbit_gpui::logic::reschedule_start_date;

    let target_day = Local
        .with_ymd_and_hms(2026, 9, 10, 0, 0, 0)
        .single()
        .unwrap()
        .timestamp_millis();
    let target_midnight = target_day;
    // 无原值 → 目标日零点（不升级成 18:00）。
    assert_eq!(
        reschedule_start_date(None, target_day),
        Some(target_midnight)
    );

    let original = Local
        .with_ymd_and_hms(2026, 9, 8, 9, 30, 0)
        .single()
        .unwrap()
        .timestamp_millis();
    let next = reschedule_start_date(Some(original), target_day).expect("跨日应改期");
    let next_dt = Local.timestamp_millis_opt(next).single().unwrap();
    assert_eq!((next_dt.month(), next_dt.day()), (9, 10));
    assert_eq!((next_dt.hour(), next_dt.minute()), (9, 30));

    // 零点开始日期仍保持零点（不套截止口径的 18:00）。
    let zero_start = Local
        .with_ymd_and_hms(2026, 9, 8, 0, 0, 0)
        .single()
        .unwrap()
        .timestamp_millis();
    let next = reschedule_start_date(Some(zero_start), target_day).expect("跨日应改期");
    let next_dt = Local.timestamp_millis_opt(next).single().unwrap();
    assert_eq!((next_dt.hour(), next_dt.minute()), (0, 0));

    // 同日 → None。
    let same_day = Local
        .with_ymd_and_hms(2026, 9, 10, 14, 0, 0)
        .single()
        .unwrap()
        .timestamp_millis();
    assert_eq!(reschedule_start_date(Some(same_day), target_day), None);
}

#[test]
fn theme_presets_are_kept_for_legacy_data_but_do_not_override_palette() {
    let ids: Vec<&str> = theme::PALETTE_PRESETS.iter().map(|p| p.id).collect();
    assert_eq!(
        ids,
        vec![
            "obsidian",
            "deep-sea",
            "twilight",
            "emerald-night",
            "daylight"
        ]
    );
    let base_light = theme::Palette::of(false);
    let base_dark = theme::Palette::of(true);
    for preset in &theme::PALETTE_PRESETS {
        theme::set_palette_preset(preset.id);
        let light = theme::Palette::of(false);
        let dark = theme::Palette::of(true);
        assert_eq!(
            light.background, base_light.background,
            "{} 不得覆盖浅色",
            preset.id
        );
        assert_eq!(
            dark.background, base_dark.background,
            "{} 不得覆盖深色",
            preset.id
        );
    }
    theme::set_palette_preset("system");
}

#[test]
fn settings_preserve_theme_preset_across_shared_sync() {
    let mut settings = gpui_settings::Settings::default();
    settings.theme_mode = "dark".into();
    settings.color_palette = "deep-sea".into();
    assert_eq!(settings.dark_mode(), Some(true));
    let values = gpui_settings::shared_values(&settings);
    assert_eq!(
        values.get("color_palette").and_then(|v| v.as_deref()),
        Some("deep-sea")
    );

    let mut incoming = gpui_settings::Settings::default();
    let mut shared = BTreeMap::new();
    shared.insert("color_palette".into(), "twilight".into());
    shared.insert("theme_mode".into(), "system".into());
    gpui_settings::apply_shared_values(&mut incoming, &shared);
    assert_eq!(incoming.color_palette, "twilight");
    assert_eq!(incoming.theme_mode, "dark");
    assert_eq!(incoming.dark_mode(), Some(true));
    assert!(!incoming.follow_system_accent);
    assert_eq!(incoming.accent_color, None);

    let mut custom = gpui_settings::Settings::default();
    custom.color_palette = "custom".into();
    custom.accent_color = Some("#112233".into());
    let values = gpui_settings::shared_values(&custom);
    assert_eq!(
        values.get("color_palette").and_then(|v| v.as_deref()),
        Some("custom")
    );
    assert_eq!(
        values
            .get("custom_palette_accent")
            .and_then(|v| v.as_deref()),
        Some("#112233")
    );
}

/// 字体家族下拉选项：系统默认置顶、已安装去重排序、未安装的当前值保留并选中。
#[test]
fn font_family_choices_default_installed_and_uninstalled_current() {
    let installed = vec![
        "Segoe UI".to_string(),
        "Arial".to_string(),
        "Arial".to_string(),
        "Microsoft YaHei UI".to_string(),
        "  ".to_string(),
    ];

    let default = logic::font_family_choices(None, &installed);
    assert_eq!(
        default.choices,
        vec![
            None,
            Some("Arial".to_string()),
            Some("Microsoft YaHei UI".to_string()),
            Some("Segoe UI".to_string()),
        ]
    );
    assert_eq!(default.selected, 0);

    let installed_pick = logic::font_family_choices(Some("  segoe ui "), &installed);
    assert_eq!(installed_pick.selected, 3);
    assert_eq!(
        installed_pick.choices[installed_pick.selected].as_deref(),
        Some("Segoe UI")
    );

    let custom = logic::font_family_choices(Some("DengXian"), &installed);
    assert_eq!(custom.choices[1].as_deref(), Some("DengXian"));
    assert_eq!(custom.selected, 1);
    assert_eq!(
        custom
            .choices
            .iter()
            .filter(|choice| choice.as_deref() == Some("DengXian"))
            .count(),
        1
    );
}

/// 字体家族设置：共享偏好往返 + 主题字体槽生效/清除（U4 字体三轴之家族轴）。
#[test]
fn font_family_setting_roundtrips_shared_and_drives_theme_font() {
    let mut settings = gpui_settings::Settings::default();
    settings.font_family = Some("Microsoft YaHei UI".into());
    let values = gpui_settings::shared_values(&settings);
    assert_eq!(
        values.get("font_family").and_then(|v| v.as_deref()),
        Some("Microsoft YaHei UI")
    );

    let mut incoming = gpui_settings::Settings::default();
    let mut shared = BTreeMap::new();
    shared.insert("font_family".into(), "DengXian".into());
    gpui_settings::apply_shared_values(&mut incoming, &shared);
    assert_eq!(incoming.font_family.as_deref(), Some("DengXian"));

    theme::set_font_family(Some("DengXian"));
    assert_eq!(theme::font_family().as_deref(), Some("DengXian"));
    assert_eq!(theme::fonts::ui_font().family.to_string(), "DengXian");
    assert_eq!(theme::fonts::active_sans().to_string(), "DengXian");
    theme::set_font_family(Some("   "));
    assert!(theme::font_family().is_none());
    assert_eq!(
        theme::fonts::ui_font().family.to_string(),
        theme::fonts::SANS
    );
}

/// 字号档纯函数（U4 字号轴）：0..=4 单调递增，默认档 1 恒为 1.0。
#[test]
fn font_scale_levels_are_monotonic_and_default_is_one() {
    let scales: Vec<f32> = (0..=4)
        .map(gpui_settings::Settings::font_scale_for_level)
        .collect();
    assert_eq!(scales[1], 1.0);
    for pair in scales.windows(2) {
        assert!(pair[1] > pair[0], "字号档缩放必须单调递增：{scales:?}");
    }
    assert!((scales[4] - 16. / 13.).abs() < 1e-6);
}

/// 高 DPI × 亮暗 × 字号几何矩阵：窗口逻辑尺寸 × 5 档 DPI 倍率 ×
/// 2 套内部色板（飞书浅色/Linear 深色）× 5 档字号 × 侧栏/详情宽度边界，
/// 所有派生尺寸有限且不出现负内容宽/溢出逃逸；两套色板对比度可读。
#[test]
fn dpi_theme_font_layout_matrix_has_no_escape() {
    let viewports = [
        (theme::WINDOW_WIDTH, theme::WINDOW_HEIGHT),
        (theme::WINDOW_MIN_WIDTH, theme::WINDOW_MIN_HEIGHT),
    ];
    let dpi_scales = [1.0_f32, 1.25, 1.5, 1.75, 2.0];
    let details_inputs = [f32::NAN, 0., 120., 280., 348., 640., 9999.];
    let nav_inputs = [f32::NAN, 0., 100., 180., 248., 420., 9999.];

    theme::set_high_contrast(false);
    let mut scenarios = 0usize;

    for dark in [false, true] {
        let palette = theme::Palette::of(dark);
        assert_eq!(palette.dark, dark, "{dark} 亮暗基底");
        assert!(
            theme::contrast_ratio(palette.ink, palette.background) >= 7.0,
            "{dark} 正文对比度不足"
        );
        assert!(
            theme::contrast_ratio(palette.accent, palette.background) >= 3.0,
            "{dark} 强调色对比度不足"
        );
        assert!(
            theme::contrast_ratio(palette.on_accent, palette.accent) >= 3.0,
            "{dark} 强调色前景对比度不足"
        );
        for (width, height) in viewports {
            for scale in dpi_scales {
                let device_w = (width * scale).round();
                let device_h = (height * scale).round();
                assert!(device_w.is_finite() && device_h.is_finite());
                assert!(device_w >= theme::WINDOW_MIN_WIDTH);
                assert!(device_h >= theme::WINDOW_MIN_HEIGHT);
                for level in 0..=4u32 {
                    for nav_input in nav_inputs {
                        let nav = if width < 1024. {
                            theme::NAV_RAIL
                        } else {
                            theme::clamp_nav_width(nav_input)
                        };
                        assert!(
                            (theme::NAV_RAIL..=theme::NAV_MAX_WIDTH).contains(&nav),
                            "导航宽度逃逸：{nav}"
                        );
                        for details_input in details_inputs {
                            let details = theme::clamp_details_width(details_input, width);
                            assert!(details.is_finite());
                            assert!(details <= theme::DETAILS_MAX_WIDTH + 0.001);
                            assert!(details <= width * theme::DETAILS_WINDOW_SHARE + 0.001);
                            assert!(
                                details
                                    >= theme::DETAILS_MIN_WIDTH
                                        .min(width * theme::DETAILS_WINDOW_SHARE)
                                        - 0.001
                            );
                            let content = width - nav - details;
                            assert!(
                                content >= 150.,
                                "窗口 {width}×{height}、{dark}、DPI {scale}、字号 {level}、                                 nav {nav}、details {details} 内容区被挤到 {content}"
                            );
                            assert!(height - theme::TOOLBAR_HEIGHT - theme::TAB_BAR_HEIGHT > 450.);
                            scenarios += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(scenarios >= 2 * 2 * 5 * 5 * 7 * 7);
    theme::set_font_scale(1.0);
    theme::set_high_contrast(false);
}

/// Ctrl+1..9 页签快捷档：`0`/空串/多字符不得触发（历史上 Ctrl+0 的 u8 下溢会 panic）。
#[test]
fn page_shortcut_only_accepts_1_to_9() {
    use orbit_gpui::logic::page_shortcut_index;
    assert_eq!(page_shortcut_index("1"), Some(0));
    assert_eq!(page_shortcut_index("5"), Some(4));
    assert_eq!(page_shortcut_index("9"), Some(8));
    assert_eq!(page_shortcut_index("0"), None);
    assert_eq!(page_shortcut_index(""), None);
    assert_eq!(page_shortcut_index("10"), None);
    assert_eq!(page_shortcut_index("a"), None);
}

/// 保存筛选器的截止窗口档与倒置区间判定（对齐 Tauri 6 档 + 左闭右开语义）。
#[test]
fn saved_filter_due_window_and_range_validation() {
    use orbit_gpui::logic::{DUE_WINDOW_CHOICES, due_range_is_inverted, due_window_label};
    assert_eq!(DUE_WINDOW_CHOICES.len(), 6);
    assert_eq!(due_window_label(1), Some("1 天内到期"));
    assert_eq!(due_window_label(90), Some("90 天内到期"));
    assert_eq!(due_window_label(5), None);
    assert!(due_range_is_inverted(Some(10), Some(10)));
    assert!(due_range_is_inverted(Some(20), Some(10)));
    assert!(!due_range_is_inverted(Some(10), Some(20)));
    assert!(!due_range_is_inverted(Some(10), None));
    assert!(!due_range_is_inverted(None, Some(20)));
}

/// 任务描述 5000 字符上限（按字符而非字节截断，CJK 不被切坏）。
#[test]
fn description_clamps_at_5000_chars() {
    use orbit_gpui::logic::{DESCRIPTION_MAX_CHARS, clamp_description};
    assert_eq!(DESCRIPTION_MAX_CHARS, 5000);
    let short = "描述";
    assert_eq!(clamp_description(short), short);
    let long = "字".repeat(5001);
    let clamped = clamp_description(&long);
    assert_eq!(clamped.chars().count(), 5000);
    assert!(clamped.chars().all(|ch| ch == '字'));
    let exact = "a".repeat(5000);
    assert_eq!(clamp_description(&exact).chars().count(), 5000);
}

/// 快捷视图预计算边界必须与旧逐任务公式等价（Today/Week 跨界不受影响）。
#[test]
fn quick_view_bounds_precompute_matches_formula() {
    use orbit_gpui::date_utils;
    use orbit_gpui::logic::QuickViewBounds;
    for raw in [1_700_000_000_000_i64, 1_735_689_600_000_i64] {
        let today_zero = date_utils::start_of_day(raw);
        let bounds = QuickViewBounds::new(today_zero);
        assert_eq!(bounds.today_zero, today_zero);
        assert_eq!(
            bounds.today_end,
            date_utils::start_of_day(today_zero + 36 * 3_600_000)
        );
        assert_eq!(
            bounds.week_end,
            date_utils::start_of_day(today_zero + 7 * 86_400_000)
        );
    }
}

/// R59 F1：DEV 测试数据两步确认文案（Tauri `test-data-confirm.ts` 同口径）。
#[test]
fn dev_seed_confirm_copy_is_two_step_and_formats_counts() {
    use orbit_gpui::logic::{DevSeedAction, dev_seed_confirm_copy, format_count};
    assert_eq!(format_count(0), "0");
    assert_eq!(format_count(300), "300");
    assert_eq!(format_count(1_200), "1,200");
    assert_eq!(format_count(5_000), "5,000");
    assert_eq!(format_count(1_234_567), "1,234,567");
    assert_eq!(format_count(-1_234), "-1,234");

    for action in [DevSeedAction::Seed, DevSeedAction::Clear] {
        let step1 = dev_seed_confirm_copy(action, 1, 300);
        let step2 = dev_seed_confirm_copy(action, 2, 300);
        assert!(step1.title.contains("第 1 步"));
        assert_eq!(step1.confirm_label, "继续");
        assert!(step2.title.contains("再次确认"));
        assert!(step2.title.contains("第 2 步"));
        assert_ne!(step1.confirm_label, step2.confirm_label);
    }
    let seed = dev_seed_confirm_copy(DevSeedAction::Seed, 1, 1_200);
    assert!(seed.description.contains("1,200"));
    assert!(seed.description.contains("清掉上一批"));
    assert!(
        dev_seed_confirm_copy(DevSeedAction::Seed, 2, 1_200)
            .description
            .contains("1,200")
    );
    let clear = dev_seed_confirm_copy(DevSeedAction::Clear, 2, 1_200);
    assert!(clear.description.contains("不可撤销"));
    assert_eq!(clear.confirm_label, "确认清除");
}

/// R59 F2：持续提醒默认间隔归一（非正→5 分钟、钳到 1 分钟..24 小时）。
#[test]
fn constant_interval_default_normalizes_like_tauri() {
    use orbit_gpui::logic::{
        DEFAULT_CONSTANT_INTERVAL_MS, MAX_CONSTANT_INTERVAL_MS, MIN_CONSTANT_INTERVAL_MS,
        default_constant_interval_min, normalize_constant_interval_ms,
    };
    assert_eq!(DEFAULT_CONSTANT_INTERVAL_MS, 300_000);
    assert_eq!(normalize_constant_interval_ms(0), 300_000);
    assert_eq!(normalize_constant_interval_ms(-5), 300_000);
    assert_eq!(
        normalize_constant_interval_ms(30_000),
        MIN_CONSTANT_INTERVAL_MS
    );
    assert_eq!(
        normalize_constant_interval_ms(MAX_CONSTANT_INTERVAL_MS * 2),
        MAX_CONSTANT_INTERVAL_MS
    );
    assert_eq!(default_constant_interval_min(600_000), 10);
    assert_eq!(default_constant_interval_min(900_000), 15);
    assert_eq!(default_constant_interval_min(3_600_000), 60);
    assert_eq!(default_constant_interval_min(0), 5);
}

/// R59 P3：搜索大小写快速路径与 `to_lowercase().contains` 逐项等价。
#[test]
fn contains_ci_matches_lowercase_semantics() {
    use orbit_gpui::logic::contains_ci;
    let haystacks = [
        "Hello World",
        "中文任务 Alpha",
        "Σίσυφος",
        "İstanbul",
        "Straße",
        "ＡＢＣ",
        "ABC",
        "ß",
        "emoji 🚀 Task",
        "",
    ];
    let needles = [
        "hello",
        "alpha",
        "σίσυφος",
        "i",
        "straße",
        "ａ",
        "abc",
        "ß",
        "🚀",
        "task",
        "zzz",
        "",
    ];
    for haystack in haystacks {
        for needle in needles {
            let lower = needle.to_lowercase();
            assert_eq!(
                contains_ci(haystack, &lower),
                haystack.to_lowercase().contains(&lower),
                "haystack={haystack:?} needle={needle:?}"
            );
        }
    }
}

/// R59 P1：快捷视图单遍统计与逐任务判定一致；lazy `matches_quick_view` 与 prepared 等价。
#[test]
fn quick_view_special_counts_match_per_task_predicates() {
    use orbit_gpui::logic::{
        QuickViewBounds, matches_quick_view, matches_quick_view_prepared, special_quick_view_counts,
    };
    use orbit_gpui::state::QuickView;
    let today = logic::today_zero();
    let mut my_day = timeline_task(1, None, None, None);
    my_day.my_day_date = Some(today);
    let mut done_due = timeline_task(2, None, Some(today + 1_000), None);
    done_due.done = 1;
    let mut planned_overdue = timeline_task(3, None, Some(today - 1_000), None);
    planned_overdue.my_day_date = Some(today);
    let mut no_due = timeline_task(4, None, None, None);
    no_due.my_day_date = Some(today - logic::DAY_MS);
    let tasks = [my_day, done_due, planned_overdue, no_due];

    let (my_day_count, planned_count) = special_quick_view_counts(&tasks, today);
    let expected_my = tasks
        .iter()
        .filter(|task| matches_quick_view(task, QuickView::MyDay, today))
        .count() as i64;
    let expected_planned = tasks
        .iter()
        .filter(|task| matches_quick_view(task, QuickView::Planned, today))
        .count() as i64;
    assert_eq!(my_day_count, expected_my);
    assert_eq!(planned_count, expected_planned);
    assert_eq!(my_day_count, 2);
    assert_eq!(planned_count, 1);

    let bounds = QuickViewBounds::new(today);
    for task in &tasks {
        for view in [QuickView::Today, QuickView::Week] {
            assert_eq!(
                matches_quick_view(task, view, today),
                matches_quick_view_prepared(task, view, bounds)
            );
        }
    }
}

/// R59 P2：`DailyActivityCounter` 与旧逐任务 `start_of_day` 参考实现逐桶等价。
#[test]
fn daily_activity_counter_matches_reference_buckets() {
    use orbit_gpui::date_utils;
    let today = logic::today_zero();
    let day = logic::DAY_MS;
    let make = |id: i64, created_at: i64, done: i32, done_at: Option<i64>| {
        let mut task = timeline_task(id, None, None, None);
        task.created_at = created_at;
        task.done = done;
        task.done_at = done_at;
        task
    };
    let tasks = [
        make(1, today - 30 * day, 1, Some(today - 20 * day)),
        make(2, today - 6 * day, 1, Some(today - 6 * day + 5_000)),
        make(3, today + 1_000, 1, Some(today + 2_000)),
        make(4, today - 3 * day + 3_600_000, 0, None),
        make(5, today - 2 * day - 2 * day - 1, 1, Some(today + 2 * day)),
        make(6, today + 2 * day, 1, Some(today + day + 1_000)),
        make(7, today - 5 * day, 1, Some(today - 8 * day)),
    ];
    let actual = logic::daily_activity(&tasks, today);

    // 旧实现参考（R58 及之前逐任务 start_of_day 版本）。
    let window_start = today - 6 * day;
    let mut created = [0i64; 7];
    let mut done = [0i64; 7];
    for task in &tasks {
        let created_day = date_utils::start_of_day(task.created_at);
        if created_day >= window_start && created_day <= today {
            let index = ((created_day - window_start) / day) as usize;
            if index < 7 {
                created[index] += 1;
            }
        }
        if task.done != 0
            && let Some(at) = task.done_at
        {
            let done_day = date_utils::start_of_day(at);
            if done_day >= window_start && done_day <= today {
                let index = ((done_day - window_start) / day) as usize;
                if index < 7 {
                    done[index] += 1;
                }
            }
        }
    }
    assert_eq!(actual, (created, done));
    assert_eq!(actual.0.iter().sum::<i64>(), created.iter().sum::<i64>());
}

/// R59 F4：活动历史文案（Tauri `describeActivity` 同口径全集）。
#[test]
fn describe_activity_matches_tauri_cases() {
    use orbit_gpui::logic::describe_activity;
    let detail = r#"{"fields":["priority","due_date"],"changes":[{"field":"priority","from":0,"to":4},{"field":"due_date","from":null,"to":"2026-09-25"}]}"#;
    assert_eq!(
        describe_activity("update", detail),
        "更新（优先级：无 → 紧急、截止日期：无 → 2026-09-25）"
    );
    assert_eq!(
        describe_activity("update", r#"{"fields":["priority","project_id"]}"#),
        "更新（优先级、所属项目）"
    );
    let enum_detail = r#"{"changes":[{"field":"status","from":"pending","to":"doing"},{"field":"is_favorite","from":0,"to":1},{"field":"percent_done","from":0,"to":60},{"field":"position","from":1.23,"to":4.56}]}"#;
    assert_eq!(
        describe_activity("update", enum_detail),
        "更新（状态：待办 → 进行中、收藏：否 → 是、进度：0% → 60%、顺序：已调整 → 已调整）"
    );
    let long = "这是一段非常长的任务标题用于验证前端截断逻辑是否生效应该正好超过三十个字符";
    let long_detail = serde_json::json!({
        "changes": [{"field": "title", "from": "短", "to": long}]
    })
    .to_string();
    let out = describe_activity("update", &long_detail);
    assert!(out.contains(&format!("{}…", long.chars().take(30).collect::<String>())));
    assert!(!out.contains(long));

    assert_eq!(
        describe_activity("label_add", r#"{"label":"工作"}"#),
        "添加标签「工作」"
    );
    assert_eq!(
        describe_activity("label_remove", r#"{"label":"工作"}"#),
        "移除标签「工作」"
    );
    assert_eq!(
        describe_activity("subtask_add", r#"{"target":"写初稿"}"#),
        "添加子任务「写初稿」"
    );
    assert_eq!(
        describe_activity("link_remove", r#"{"target":"对方任务"}"#),
        "移除关联任务「对方任务」"
    );
    assert_eq!(
        describe_activity("reminder_add", r#"{"target":"2026-09-21 09:00"}"#),
        "添加提醒「2026-09-21 09:00」"
    );
    assert_eq!(describe_activity("comment_delete", "{}"), "删除评论");
    assert_eq!(
        describe_activity("attachment_add", r#"{"target":"报告.pdf"}"#),
        "添加附件「报告.pdf」"
    );
    assert_eq!(
        describe_activity("subtask_rename", r#"{"target":"旧名 → 新名"}"#),
        "子任务改名「旧名 → 新名」"
    );
    assert_eq!(
        describe_activity("repeat_rollover", r#"{"target":"2026-09-26 10:00"}"#),
        "已滚动下一周期「2026-09-26 10:00」"
    );
    assert_eq!(describe_activity("complete", "{}"), "标记为完成");
    assert_eq!(describe_activity("create", "not-json"), "创建了任务");
    assert_eq!(describe_activity("future_action", "{}"), "future_action");

    let snap = |mode: i32, after: i64, weekdays: i32| {
        serde_json::json!({
            "mode": mode,
            "after": after,
            "weekdays": weekdays,
            "end_type": 0,
            "end_param": 0,
            "from_done": 0,
            "month_mode": 0,
            "nth_week": 0
        })
    };
    let repeat_detail = serde_json::json!({
        "changes": [{"field": "repeat_rule", "from": snap(0, 0, 0), "to": snap(2, 1, 2)}]
    })
    .to_string();
    assert_eq!(
        describe_activity("update", &repeat_detail),
        "更新（重复规则：不重复 → 每周二）"
    );
    let month_detail = serde_json::json!({
        "changes": [{
            "field": "repeat_rule",
            "from": {"mode":3,"after":1,"weekdays":0,"end_type":0,"end_param":0,"from_done":0,"month_mode":0,"nth_week":0},
            "to": {"mode":3,"after":1,"weekdays":2,"end_type":0,"end_param":0,"from_done":0,"month_mode":1,"nth_week":2}
        }]
    })
    .to_string();
    assert_eq!(
        describe_activity("update", &month_detail),
        "更新（重复规则：每月 → 每月第 2 个周二）"
    );
}

/// 详情属性卡列数自适应：窄面板单列，达到阈值后切双列。
#[test]
fn detail_properties_wide_switches_at_panel_threshold() {
    assert!(!logic::detail_properties_wide(0.));
    assert!(!logic::detail_properties_wide(348.));
    assert!(!logic::detail_properties_wide(
        logic::DETAIL_PROPERTIES_WIDE_MIN - 0.5
    ));
    assert!(logic::detail_properties_wide(
        logic::DETAIL_PROPERTIES_WIDE_MIN
    ));
    assert!(logic::detail_properties_wide(640.));
}

/// 详情描述悬浮预览：门控三条件 + 左侧翻转/下缘上移/窄窗收缩布局。
#[test]
fn desc_preview_gating_and_layout_flip_left() {
    assert!(logic::desc_preview_allowed(true, false, true));
    assert!(!logic::desc_preview_allowed(false, false, true));
    assert!(!logic::desc_preview_allowed(true, true, true));
    assert!(!logic::desc_preview_allowed(true, false, false));

    // 1280 宽：描述区 left≈932 → 浮层贴其左侧 8px，宽 420 封顶。
    let (left, top, width, max_h) = logic::desc_preview_layout(932., 100., 1280., 832.);
    assert_eq!(width, 420.);
    assert_eq!(left, 932. - 8. - 420.);
    assert_eq!(top, 100.);
    assert!((max_h - 832. * 0.6).abs() < 0.01);

    // 下缘越界：上移到可容纳 60vh 且留 12px 边距（832 - 12 - 499.2 = 320.8）。
    let (_, top, _, max_h) = logic::desc_preview_layout(932., 800., 1280., 832.);
    assert!((top - (832. - 12. - max_h)).abs() < 0.01);
    assert!((top - 320.8).abs() < 0.01);

    // 窄窗：宽度收缩到描述左侧可用空间，左缘恒 >= 12。
    let (left, _, width, _) = logic::desc_preview_layout(300., 200., 900., 600.);
    assert_eq!(left, 12.);
    assert_eq!(width, 280.);
    let (left, _, width, _) = logic::desc_preview_layout(80., 200., 900., 600.);
    assert_eq!(left, 12.);
    assert!(width >= 160.);
}

/// contains_ci 快路径：中文/中英混合/ASCII 与原全量小写实现逐例等价。
#[test]
fn contains_ci_fast_paths_match_lowercase_semantics() {
    let cases = [
        ("【示例】检查备份任务 #3451", "检查", true),
        ("【示例】检查备份任务 #3451", "备份", true),
        ("【示例】检查备份任务 #3451", "缺失", false),
        ("【示例】QP17310 说明", "qp17310", true),
        ("【示例】QP17310 说明", "qp9999", false),
        ("Mixed Case Title", "case", true),
        ("Mixed Case Title", "title", true),
        ("Mixed Case Title", "xyz", false),
        ("Über Größe", "größe", true),
        ("Über Größe", "über", true),
        ("Über Größe", "uber", false),
        ("İstanbul", "i\u{307}stanbul", true),
        ("中文\u{212A}elvin", "kelvin", true),
        ("abc", "", true),
        ("", "a", false),
        ("短", "短文本更长", false),
    ];
    for (haystack, needle, expected) in cases {
        assert_eq!(
            logic::contains_ci(haystack, needle),
            expected,
            "contains_ci({haystack:?}, {needle:?})"
        );
        assert_eq!(
            logic::contains_ci(haystack, needle),
            haystack.to_lowercase().contains(needle),
            "与全量小写语义不一致：{haystack:?} / {needle:?}"
        );
    }
}

/// `is_uncased_stable` 区间内每个字符的 `to_lowercase()` 必须保持不变
/// （快路径正确性的前提，逐字符校验 Rust 实际 Unicode 表）。
#[test]
fn contains_ci_uncased_ranges_are_stable() {
    let ranges = [
        ('\u{00A0}', '\u{00BF}'),
        ('\u{1100}', '\u{11FF}'),
        ('\u{2000}', '\u{206F}'),
        ('\u{3000}', '\u{303F}'),
        ('\u{3040}', '\u{30FF}'),
        ('\u{3400}', '\u{4DBF}'),
        ('\u{4E00}', '\u{9FFF}'),
        ('\u{AC00}', '\u{D7AF}'),
        ('\u{F900}', '\u{FAFF}'),
        ('\u{FF01}', '\u{FF20}'),
        ('\u{FF3B}', '\u{FF40}'),
        ('\u{FF5B}', '\u{FFEF}'),
    ];
    for (start, end) in ranges {
        for code in (start as u32)..=(end as u32) {
            let Some(ch) = char::from_u32(code) else {
                continue;
            };
            let mut lower = ch.to_lowercase();
            assert!(
                lower.next() == Some(ch) && lower.next().is_none(),
                "区间字符 U+{code:04X} 存在大小写映射"
            );
        }
    }
}

/// `next_day_start` 返回下一个本地零点（与 `start_of_day` 同口径，夏令时安全）。
#[test]
fn next_day_start_is_next_local_midnight() {
    let base = 1_700_000_000_000_i64;
    let zero = date_utils::start_of_day(base);
    let next = date_utils::next_day_start(zero);
    assert!(next > zero);
    assert_eq!(date_utils::start_of_day(next), next);
    assert_eq!(date_utils::start_of_day(next - 1), zero);
    assert_eq!(date_utils::start_of_day(next + 1), next);
}

/// `day_bounds_ending` 输出连续 7 个本地日的 8 个边界（含今天零点与明天零点）。
#[test]
fn day_bounds_ending_covers_seven_local_days() {
    use orbit_gpui::date_utils;
    let today = date_utils::start_of_day(1_798_095_000_000_i64);
    let bounds = date_utils::day_bounds_ending(today);
    assert_eq!(bounds[6], today);
    assert_eq!(bounds[7], date_utils::next_day_start(today));
    for pair in bounds.windows(2) {
        assert!(pair[1] > pair[0], "日界必须严格递增");
        let span = pair[1] - pair[0];
        assert!(
            (20..=28).contains(&(span / 3_600_000)),
            "本地日跨度异常：{span}ms（夏令时边界处理）"
        );
    }
    // 与旧参考：窗口起点 = 6 个日历日前的零点（非简单减 6×24h 的夏令时安全值）。
    assert_eq!(bounds[0], date_utils::start_of_day(bounds[0]));
}

/// 日期展示口径对齐 Tauri 规格（docs/04 §3.2/§3.4/详情·新建）：
/// 完整时间 `yyyy-MM-dd HH:mm`、纯日期 `yyyy-MM-dd`、评论相对时间 <7 天、
/// 截止 ±15 天相对文案、超窗回落 `MM-DD`。
#[test]
fn date_display_formats_match_tauri_spec() {
    use chrono::{Local, TimeZone};
    let at = |y: i32, m: u32, d: u32, h: u32, mi: u32| {
        Local
            .with_ymd_and_hms(y, m, d, h, mi, 0)
            .single()
            .unwrap()
            .timestamp_millis()
    };
    let ms = at(2026, 1, 5, 18, 7);
    assert_eq!(date_utils::format_ymd(ms), "2026-01-05");
    assert_eq!(date_utils::format_date_time(ms), "2026-01-05 18:07");

    let now = at(2026, 1, 10, 12, 0);
    assert_eq!(date_utils::format_relative_time(now - 30_000, now), "刚刚");
    assert_eq!(
        date_utils::format_relative_time(now - 5 * 60_000, now),
        "5分钟前"
    );
    assert_eq!(
        date_utils::format_relative_time(now - 2 * 3_600_000, now),
        "2小时前"
    );
    assert_eq!(
        date_utils::format_relative_time(now - 3 * 86_400_000, now),
        "3天前"
    );
    assert_eq!(
        date_utils::format_relative_time(now - 8 * 86_400_000, now),
        "2026-01-02"
    );
    assert_eq!(
        date_utils::format_due_label(now + 2 * 3_600_000, now),
        "大约 2 小时内"
    );
    assert_eq!(
        date_utils::format_due_label(at(2026, 3, 5, 12, 0), now),
        "03-05"
    );
}

/// 全局搜索关键词高亮：大小写不敏感、非重叠、按原始字节边界切分。
#[test]
fn highlight_ranges_match_case_insensitively() {
    let text = "Todo TODO todo";
    let ranges = logic::highlight_ranges(text, "todo");
    let hits: Vec<&str> = ranges.iter().map(|range| &text[range.clone()]).collect();
    assert_eq!(hits, vec!["Todo", "TODO", "todo"]);
    for range in &ranges {
        assert!(text.is_char_boundary(range.start));
        assert!(text.is_char_boundary(range.end));
    }
    let mixed = "周报 Task 周报";
    let ranges = logic::highlight_ranges(mixed, "周报");
    assert_eq!(ranges.len(), 2);
    assert_eq!(&mixed[ranges[0].clone()], "周报");
    assert_eq!(&mixed[ranges[1].clone()], "周报");
    assert!(logic::highlight_ranges(text, "").is_empty());
    assert!(logic::highlight_ranges(text, "xyz").is_empty());
    assert!(logic::highlight_ranges("", "todo").is_empty());
    // 无重叠：同一次命中不被重复切分
    assert_eq!(logic::highlight_ranges("aaaa", "aa").len(), 2);
}

/// 高亮快路径（ASCII 字节扫描 + 非 ASCII 无逐字符 Vec 分配）与旧实现逐项等价。
#[test]
fn highlight_ranges_fast_paths_match_legacy_unicode_semantics() {
    fn legacy(text: &str, query: &str) -> Vec<std::ops::Range<usize>> {
        let needle: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
        if needle.is_empty() || text.is_empty() {
            return Vec::new();
        }
        let mut chars: Vec<(usize, usize, Vec<char>)> = Vec::new();
        let mut iter = text.char_indices().peekable();
        while let Some((start, ch)) = iter.next() {
            let end = iter.peek().map(|(next, _)| *next).unwrap_or(text.len());
            chars.push((start, end, ch.to_lowercase().collect()));
        }
        let mut ranges = Vec::new();
        let mut index = 0;
        while index < chars.len() {
            let mut cursor = index;
            let mut matched = 0;
            while cursor < chars.len() && matched < needle.len() {
                let lower = &chars[cursor].2;
                if needle[matched..].starts_with(lower.as_slice()) {
                    matched += lower.len();
                    cursor += 1;
                } else {
                    break;
                }
            }
            if matched == needle.len() && cursor > index {
                ranges.push(chars[index].0..chars[cursor - 1].1);
                index = cursor;
            } else {
                index += 1;
            }
        }
        ranges
    }
    let cases = [
        ("Todo TODO todo", "todo"),
        ("Sprint planning report item 001 review", "REPORT"),
        ("周报 Task 周报", "周报"),
        ("周报 Task 周报", "task"),
        ("中文AbC中文", "abc"),
        ("İstanbul istanbul", "istanbul"),
        ("İİ test", "i\u{307}"),
        ("Äpfel äpfel", "äpfel"),
        ("aaaa", "aa"),
        ("abc", ""),
        ("", "x"),
    ];
    for (text, query) in cases {
        assert_eq!(
            logic::highlight_ranges(text, query),
            legacy(text, query),
            "高亮快路径与旧实现不一致：text={text:?} query={query:?}"
        );
    }
}

#[test]
fn motion_reveal_stagger_is_bounded_and_terminal() {
    use orbit_gpui::ui::motion::{
        STAGGER_MAX_MS, reveal_offset, reveal_opacity, reveal_progress, reveal_progress_or,
        stagger_delay_ms,
    };
    assert_eq!(stagger_delay_ms(0), 0);
    assert_eq!(stagger_delay_ms(11), 198.min(STAGGER_MAX_MS));
    assert_eq!(stagger_delay_ms(10_000), STAGGER_MAX_MS);
    assert_eq!(reveal_progress(0.0, 0), 0.0);
    assert_eq!(reveal_progress(1.0, 11), 1.0);
    assert_eq!(reveal_progress_or(0.0, 11, true), 1.0);
    assert_eq!(reveal_offset(1.0), 0.0);
    assert!(reveal_offset(0.0) > 0.0);
    assert_eq!(reveal_opacity(1.4), 1.0);
}

#[test]
fn drawer_slide_in_offset_respects_reduced_motion() {
    use orbit_gpui::ui::motion::drawer_slide_x;
    assert_eq!(f32::from(drawer_slide_x(0., false)), 12.);
    assert_eq!(f32::from(drawer_slide_x(0.5, false)), 6.);
    assert_eq!(f32::from(drawer_slide_x(1., false)), 0.);
    assert_eq!(
        f32::from(drawer_slide_x(-1., false)),
        12.,
        "越界下钳到起始位移"
    );
    assert_eq!(f32::from(drawer_slide_x(2., false)), 0., "越界上钳到终态");
    assert_eq!(f32::from(drawer_slide_x(0., true)), 0., "减弱动效直接落位");
}

#[test]
fn motion_arke_scale_constants_match_design() {
    use orbit_gpui::ui::motion::{BASE, EXIT, FAST, MENU, SLOW};
    assert_eq!(FAST.as_millis(), 120, "Arke FAST 120ms（悬停/按下）");
    assert_eq!(
        BASE.as_millis(),
        180,
        "Arke BASE 180ms（面板/浮层/页面进入）"
    );
    assert_eq!(SLOW.as_millis(), 180, "Arke SLOW 180ms（页面/面板展开）");
    assert_eq!(EXIT.as_millis(), 120, "Arke EXIT 120ms（浮层退出）");
    assert_eq!(MENU.as_millis(), 80, "Arke MENU 80ms（菜单淡入）");
}

#[test]
fn motion_count_and_skeleton_math() {
    use orbit_gpui::ui::motion::{count_display, count_text, count_value, skeleton_opacity};
    assert_eq!(count_value(0.0, 42.0), 0.0);
    assert_eq!(count_value(1.0, 42.0), 42.0);
    assert_eq!(count_display(42.0, 0.0, true), 42.0);
    assert_eq!(count_text("42", 1.0, false), "42");
    assert_eq!(count_text("45%", 1.0, false), "45%");
    assert_eq!(count_text("7 天", 0.0, false), "0 天");
    assert_eq!(count_text("7 天", 1.0, false), "7 天");
    assert_eq!(count_text("—", 0.5, false), "—");
    assert_eq!(count_text("abc", 0.5, false), "abc");
    assert_eq!(count_text("9", 0.0, true), "9");
    let dim = skeleton_opacity(0.5);
    let bright = skeleton_opacity(0.0);
    assert!((dim - 0.55).abs() < 1e-4);
    assert!((bright - 1.0).abs() < 1e-4);
}

#[test]
fn reduce_motion_resolution_prefers_explicit_setting() {
    use orbit_gpui::theme::resolve_reduced_motion;
    assert!(resolve_reduced_motion(Some(true), false));
    assert!(!resolve_reduced_motion(Some(false), true));
    assert!(resolve_reduced_motion(None, true));
    assert!(!resolve_reduced_motion(None, false));
}

#[test]
fn reduce_motion_setting_roundtrips_in_settings_json() {
    let mut settings = orbit_gpui::settings::Settings::default();
    assert_eq!(settings.reduce_motion, None);
    settings.reduce_motion = Some(true);
    let raw = serde_json::to_string(&settings).expect("serialize settings");
    let parsed: orbit_gpui::settings::Settings =
        serde_json::from_str(&raw).expect("deserialize settings");
    assert_eq!(parsed.reduce_motion, Some(true));
    let missing: orbit_gpui::settings::Settings =
        serde_json::from_str("{}").expect("deserialize empty settings");
    assert_eq!(missing.reduce_motion, None);
}

#[test]
fn logbook_filters_project_range_and_summarizes() {
    use orbit_gpui::logic::{
        LogbookProject, LogbookRange, filter_logbook, logbook_latest_label, matches_logbook,
        summarize_logbook,
    };
    let today = logic::today_zero();
    let day_ms = 86_400_000i64;
    let mut today_done = timeline_task(1, None, None, None);
    today_done.done = 1;
    today_done.done_at = Some(today + 3_600_000);
    today_done.project_id = Some(10);
    let mut ten_days = timeline_task(2, None, None, None);
    ten_days.done = 1;
    ten_days.done_at = Some(today - 10 * day_ms + 3_600_000);
    ten_days.project_id = Some(10);
    let mut forty_days = timeline_task(3, None, None, None);
    forty_days.done = 1;
    forty_days.done_at = Some(today - 40 * day_ms + 3_600_000);
    let pending = timeline_task(4, None, None, None);
    let mut dirty = timeline_task(5, None, None, None);
    dirty.done = 1;
    dirty.done_at = None;
    let tasks = [today_done, ten_days, forty_days, pending, dirty];

    assert_eq!(
        filter_logbook(&tasks, today, LogbookRange::Days7, LogbookProject::All),
        vec![0]
    );
    assert_eq!(
        filter_logbook(&tasks, today, LogbookRange::Days30, LogbookProject::All),
        vec![0, 1]
    );
    assert_eq!(
        filter_logbook(&tasks, today, LogbookRange::Days90, LogbookProject::All),
        vec![0, 1, 2]
    );
    assert_eq!(
        filter_logbook(
            &tasks,
            today,
            LogbookRange::All,
            LogbookProject::Project(10)
        ),
        vec![0, 1]
    );
    assert_eq!(
        filter_logbook(&tasks, today, LogbookRange::All, LogbookProject::Ungrouped),
        vec![2, 4]
    );
    assert_eq!(
        filter_logbook(&tasks, today, LogbookRange::All, LogbookProject::All),
        vec![0, 1, 2, 4]
    );
    assert!(!matches_logbook(
        &tasks[3],
        LogbookRange::All,
        LogbookProject::All,
        today
    ));

    let summary = summarize_logbook(&tasks, &[0, 1, 2, 4]);
    assert_eq!(summary.total, 4);
    assert_eq!(summary.active_days, 3);
    assert!(summary.latest_day.is_some());
    assert_eq!(
        logbook_latest_label(summary.latest_day.unwrap(), today),
        "今天"
    );
    assert_ne!(
        logbook_latest_label(summary.latest_day.unwrap() - 40, today),
        "今天"
    );

    // 预过滤接入 Done 投影：只剩 30 天内的完成行（今天 + 10 天前）。
    let mut prefs = orbit_gpui::state::Prefs::default();
    prefs.sort_key = orbit_gpui::state::SortKey::Due;
    let projection = logic::build_list_projection(
        &tasks,
        orbit_gpui::state::Selection::QuickView(orbit_gpui::state::QuickView::Done),
        &prefs,
        "",
        &Default::default(),
        Some(&|task: &TodoTaskListItem| {
            matches_logbook(task, LogbookRange::Days30, LogbookProject::All, today)
        }),
    );
    let task_ids: Vec<i64> = projection
        .rows
        .iter()
        .filter_map(|row| match row {
            logic::ListRow::Task(index) => Some(tasks[*index].id),
            _ => None,
        })
        .collect();
    assert_eq!(task_ids, vec![1, 2]);
}

fn local_item(
    id: i64,
    done: i32,
    due: Option<i64>,
) -> orbit_core::models::business::TodoTaskListItem {
    orbit_core::models::business::TodoTaskListItem {
        id,
        title: format!("local-{id}"),
        description: None,
        project_id: None,
        priority: 0,
        status: "pending".to_string(),
        done,
        done_at: None,
        due_date: due,
        start_date: None,
        repeat_mode: 0,
        percent_done: 0.0,
        position: id as f64,
        is_favorite: 0,
        my_day_date: None,
        duration_minutes: None,
        is_deleted: 0,
        created_at: id,
        updated_at: id,
    }
}

/// 本地补丁：swap_remove 后下标仍有效，截止索引在插入/替换/删除/时间推进下
/// 与全表扫描口径一致。
#[test]
fn local_patch_due_index_and_swap_remove_stay_exact() {
    let mut snapshot = orbit_gpui::service::Snapshot::default();
    snapshot.insert_task_local(local_item(1, 0, Some(1000)), &[], None, 0);
    snapshot.insert_task_local(local_item(2, 0, Some(500)), &[], None, 0);
    snapshot.insert_task_local(local_item(3, 0, Some(800)), &[], None, 0);
    snapshot.insert_task_local(local_item(4, 1, Some(200)), &[], None, 0);
    assert_eq!(snapshot.next_overdue_ms, Some(500));
    assert_eq!((snapshot.all, snapshot.undone, snapshot.done), (4, 3, 1));

    snapshot
        .remove_task_local(2, 0)
        .expect("remove boundary task");
    assert_eq!(snapshot.next_overdue_ms, Some(800));
    for (index, task) in snapshot.tasks.iter().enumerate() {
        assert_eq!(snapshot.task_by_id.get(&task.id).copied(), Some(index));
    }
    assert_eq!((snapshot.all, snapshot.undone, snapshot.done), (3, 2, 1));

    snapshot.replace_task_local(local_item(3, 0, Some(2000)), 0);
    assert_eq!(snapshot.next_overdue_ms, Some(1000));
    snapshot.replace_task_local(local_item(4, 0, Some(300)), 0);
    assert_eq!(snapshot.next_overdue_ms, Some(300));
    snapshot.replace_task_local(local_item(4, 1, Some(300)), 0);
    assert_eq!(snapshot.next_overdue_ms, Some(1000));

    snapshot
        .remove_task_local(1, 0)
        .expect("remove current boundary");
    assert_eq!(snapshot.next_overdue_ms, Some(2000));

    snapshot.insert_task_local(local_item(5, 0, Some(2500)), &[], None, 3000);
    assert_eq!(
        snapshot.next_overdue_ms, None,
        "插入时已过期或等于 now 的截止不进未来边界"
    );
    snapshot.advance_overdue_boundary(2000);
    assert_eq!(snapshot.next_overdue_ms, Some(2500));
    snapshot.advance_overdue_boundary(2500);
    assert_eq!(snapshot.next_overdue_ms, None);
}

#[test]
fn snapshot_quick_view_special_counts_match_full_scan_across_local_writes() {
    let today_zero = logic::today_zero();
    let mut snapshot = orbit_gpui::service::Snapshot::default();
    let make = |id: i64, done: i32, due: Option<i64>, my_day: Option<i64>| {
        let mut item = local_item(id, done, due);
        item.my_day_date = my_day;
        item
    };
    let mut first = make(1, 0, Some(today_zero + 3_600_000), Some(today_zero));
    let done_my_day = make(2, 1, None, Some(today_zero));
    let plain = make(3, 0, None, None);
    let overdue_my_day = make(4, 0, Some(today_zero - 86_400_000), Some(today_zero));
    for task in [first.clone(), done_my_day, plain.clone(), overdue_my_day] {
        snapshot.insert_task_local(task, &[], None, 0);
    }
    let assert_matches = |snapshot: &orbit_gpui::service::Snapshot| {
        let expected = logic::special_quick_view_counts(&snapshot.tasks, today_zero);
        assert_eq!(
            snapshot.quick_view_special_counts(today_zero),
            expected,
            "Snapshot 增量字段必须与全表扫描逐项一致"
        );
    };
    assert_matches(&snapshot);
    assert_eq!(snapshot.quick_view_special_counts(today_zero), (3, 2));

    // 替换：取消我的一天并完成（MyDay 含已完成，Planned 仅未完成）。
    first.my_day_date = None;
    first.done = 1;
    snapshot.replace_task_local(first.clone(), 0);
    assert_matches(&snapshot);

    // 替换：计划内任务清截止日。
    let mut cleared = plain.clone();
    cleared.due_date = None;
    snapshot.replace_task_local(cleared, 0);
    assert_matches(&snapshot);

    // 删除：摘除我的一天任务。
    snapshot.remove_task_local(4, 0);
    assert_matches(&snapshot);

    // 跨日：缓存哨兵不匹配时回落全表扫描，口径仍一致。
    let tomorrow = today_zero + logic::DAY_MS;
    assert_eq!(
        snapshot.quick_view_special_counts(tomorrow),
        logic::special_quick_view_counts(&snapshot.tasks, tomorrow)
    );
}

#[test]
fn summary_task_delta_matches_full_scan_aggregation() {
    let now = 1_767_000_000_000_i64;
    let today_zero = date_utils::start_of_day(now);
    let ctx = logic::SummaryDeltaContext::new(now);
    let make = |id: i64, done: i32, due: Option<i64>, my_day: Option<i64>| {
        orbit_core::models::business::TodoTaskListItem {
            id,
            title: format!("task-{id}"),
            description: None,
            project_id: None,
            priority: (id % 6) as i32,
            status: "pending".into(),
            done,
            done_at: (done != 0).then_some(today_zero + 3_600_000),
            due_date: due,
            start_date: None,
            repeat_mode: 0,
            percent_done: 0.0,
            position: id as f64,
            is_favorite: 0,
            my_day_date: my_day,
            duration_minutes: Some(30),
            is_deleted: 0,
            created_at: today_zero - (id % 9) * 86_400_000,
            updated_at: now,
        }
    };
    let tasks = vec![
        make(1, 0, Some(now - 1_000), Some(today_zero)),
        make(2, 0, Some(now + 3_600_000), Some(today_zero)),
        make(3, 1, Some(now + 86_400_000), None),
        make(4, 0, Some(now + 3 * 86_400_000), None),
        make(5, 1, None, Some(today_zero - 86_400_000)),
    ];

    let mut total = logic::SummaryTaskDelta::default();
    for task in &tasks {
        let delta = logic::summary_task_delta_for(task, &ctx);
        total.overdue += delta.overdue;
        total.today_done += delta.today_done;
        total.today_planned_minutes += delta.today_planned_minutes;
        for (slot, value) in total.priority_counts.iter_mut().zip(delta.priority_counts) {
            *slot += value;
        }
        for (slot, value) in total.created_buckets.iter_mut().zip(delta.created_buckets) {
            *slot += value;
        }
        for (slot, value) in total.done_buckets.iter_mut().zip(delta.done_buckets) {
            *slot += value;
        }
    }
    assert_eq!(total.overdue, 1);
    assert_eq!(total.today_done, 2);
    assert_eq!(total.today_planned_minutes, 60);
    assert_eq!(total.priority_counts, [0, 1, 1, 1, 1, 1]);
    let mut counter = logic::DailyActivityCounter::new(today_zero);
    for task in &tasks {
        counter.observe(task);
    }
    let (created, done) = counter.finish();
    assert_eq!(total.created_buckets, created);
    assert_eq!(total.done_buckets, done);

    let expected = logic::special_quick_view_counts(&tasks, today_zero);
    let mut quick = (0, 0);
    for task in &tasks {
        let delta = logic::quick_view_task_delta(task, today_zero);
        quick.0 += delta.0;
        quick.1 += delta.1;
    }
    assert_eq!(quick, expected);
}

#[test]
fn density_setting_roundtrips_and_scales_metrics() {
    let defaults = gpui_settings::Settings::default();
    assert_eq!(defaults.density, theme::Density::Standard);
    let missing: gpui_settings::Settings = serde_json::from_str("{}").expect("empty settings json");
    assert_eq!(missing.density, theme::Density::Standard);
    let mut settings = defaults.clone();
    settings.density = theme::Density::Spacious;
    let encoded = serde_json::to_string(&settings).expect("serialize settings");
    let decoded: gpui_settings::Settings =
        serde_json::from_str(&encoded).expect("deserialize settings");
    assert_eq!(decoded.density, theme::Density::Spacious);

    // 追加 list_row_height：普通列表双行留白行的行高（紧凑 44 / 标准 56 / 宽松 64），
    // 与表格 / Logbook 的 row_height（24 / 32 / 40）分离，几何探针基线 row=32 不受影响。
    let expected = [
        (
            theme::Density::Compact,
            24.,
            44.,
            24.,
            28.,
            60.,
            8.,
            2.,
            6.,
            12.,
        ),
        (
            theme::Density::Standard,
            32.,
            56.,
            30.,
            34.,
            68.,
            10.,
            4.,
            8.,
            16.,
        ),
        (
            theme::Density::Spacious,
            40.,
            64.,
            38.,
            40.,
            76.,
            14.,
            8.,
            12.,
            20.,
        ),
    ];
    for (density, row, list_row, header, logbook, settings_row, card_padding, gap, radius, inset) in
        expected
    {
        theme::set_density(density);
        assert_eq!(theme::density(), density);
        assert_eq!(theme::row_height(), row);
        assert_eq!(theme::list_row_height(), list_row);
        assert_eq!(theme::group_header_height(), header);
        assert_eq!(theme::logbook_day_height(), logbook);
        assert_eq!(theme::settings_row_height(), settings_row);
        assert_eq!(theme::kanban_card_padding(), card_padding);
        assert_eq!(f32::from(theme::paper_gap()), gap);
        assert_eq!(theme::paper_radius(), radius);
        assert_eq!(theme::list_inset(), inset);
    }
    assert_eq!(
        theme::Density::Standard.next(),
        theme::Density::Spacious,
        "命令面板密度循环顺序"
    );
    assert_eq!(theme::Density::Spacious.next(), theme::Density::Compact);
    theme::set_density(theme::Density::Standard);
}

#[test]
fn batch_label_toggle_switches_all_or_none() {
    assert_eq!(
        logic::batch_label_toggle(3, 0),
        logic::BatchLabelToggle::AttachAll
    );
    assert_eq!(
        logic::batch_label_toggle(3, 1),
        logic::BatchLabelToggle::AttachAll,
        "部分已挂时仍统一挂上"
    );
    assert_eq!(
        logic::batch_label_toggle(3, 3),
        logic::BatchLabelToggle::DetachAll
    );
    assert_eq!(logic::batch_label_indicator(3, 0), (false, false));
    assert_eq!(logic::batch_label_indicator(3, 1), (false, true));
    assert_eq!(logic::batch_label_indicator(3, 3), (true, false));
}

#[test]
fn visible_task_refs_match_indexed_clone_order() {
    let tasks = vec![
        local_item(10, 0, None),
        local_item(20, 1, None),
        local_item(30, 0, None),
    ];
    let indices = vec![2usize, 0, 2, 99];
    let refs: Vec<i64> = logic::visible_task_refs(&tasks, &indices)
        .map(|task| task.id)
        .collect();
    let cloned: Vec<i64> = indices
        .iter()
        .filter_map(|index| tasks.get(*index).cloned())
        .map(|task| task.id)
        .collect();
    assert_eq!(refs, cloned);
    assert_eq!(refs, vec![30, 10, 30]);
}

fn search_item(
    id: i64,
    title: &str,
    description: Option<&str>,
) -> orbit_core::models::business::TodoTaskListItem {
    orbit_core::models::business::TodoTaskListItem {
        id,
        title: title.to_string(),
        description: description.map(str::to_string),
        project_id: None,
        priority: 0,
        status: "pending".to_string(),
        done: 0,
        done_at: None,
        due_date: None,
        start_date: None,
        repeat_mode: 0,
        percent_done: 0.0,
        position: id as f64,
        is_favorite: 0,
        my_day_date: None,
        duration_minutes: None,
        is_deleted: 0,
        created_at: id,
        updated_at: id,
    }
}

fn search_full_scan(
    tasks: &[orbit_core::models::business::TodoTaskListItem],
    query: &str,
) -> Vec<usize> {
    let needle = query.to_lowercase();
    tasks
        .iter()
        .enumerate()
        .filter(|(_, task)| logic::keyword_matches(task, &needle))
        .map(|(index, _)| index)
        .collect()
}

fn assert_search_index_matches_scan(
    index: &orbit_gpui::search_index::TaskSearchIndex,
    tasks: &[orbit_core::models::business::TodoTaskListItem],
    queries: &[&str],
) {
    for query in queries {
        let expected = search_full_scan(tasks, query);
        match index.matching_indices(tasks, query) {
            Some(got) => {
                assert!(
                    got.windows(2).all(|pair| pair[0] < pair[1]),
                    "索引结果必须按快照下标升序、与全量扫描同序: {query}"
                );
                assert_eq!(got, expected, "索引结果必须与全量扫描一致: {query}");
            }
            None => assert!(
                query.trim().is_empty(),
                "非空查询必须走索引而不是回落全量扫描: {query}"
            ),
        }
    }
}

#[test]
fn search_index_matches_full_scan_and_incremental_updates() {
    let queries = [
        "整理",
        "报告",
        "REPORT",
        "qp000123",
        "QP",
        "春季",
        "Straße",
        "STRASSE",
        "i\u{307}",
        "不存在",
        "📌",
        "a",
        // R72：标题拼音全拼/首字母（ASCII 查询走拼音通道）。
        "zljdbg",
        "ZLJDBG",
        "zhengli",
        "jidubaogao",
        "fbjh",
        "chunji",
    ];
    let mut tasks = vec![
        search_item(1, "整理季度报告", None),
        search_item(2, "Weekly Report", Some("包含 QP000123 标记")),
        search_item(3, "春季大扫除", Some("清理 Straße 标签")),
        search_item(4, "i\u{307}stanbul", None),
        search_item(5, "发布计划 📌", None),
    ];
    let mut index = orbit_gpui::search_index::TaskSearchIndex::build(&tasks);
    assert_search_index_matches_scan(&index, &tasks, &queries);

    // 与生产 remove_task_local 同口径：swap_remove 把末行搬到被删下标，索引只改映射。
    let removed = tasks.swap_remove(0);
    index.remove_task(&removed, 0);
    assert_search_index_matches_scan(&index, &tasks, &queries);

    let inserted = search_item(6, "整理发布报告", Some("REPORT 第二版"));
    tasks.push(inserted.clone());
    index.insert_task(&inserted);
    assert_search_index_matches_scan(&index, &tasks, &queries);

    let old = tasks[0].clone();
    let mut updated = old.clone();
    updated.title = "季度复盘".to_string();
    updated.description = Some("整理 REPORT 结论".to_string());
    index.replace_task(&old, &updated, 0);
    tasks[0] = updated;
    assert_search_index_matches_scan(&index, &tasks, &queries);

    let mut same_text = tasks[0].clone();
    same_text.done = 1;
    let grams_before = index.gram_count();
    index.replace_task(&tasks[0], &same_text, 0);
    assert_eq!(index.gram_count(), grams_before, "仅字段变更不应重建索引");
    tasks[0] = same_text;
    assert_search_index_matches_scan(&index, &tasks, &queries);

    // R87：单字符查询也走一元组索引（旧实现回落全量扫描导致 ASCII 单字逐任务重算拼音）。
    let single = index
        .matching_indices(&tasks, "整")
        .expect("单字符查询走一元组索引");
    assert_eq!(
        single,
        search_full_scan(&tasks, "整"),
        "单字符索引结果必须与全量扫描一致"
    );
    assert!(index.unigram_count() > 0, "一元组索引必须建立");
    assert!(index.approx_bytes() > 0);
}

#[test]
fn search_index_slot_compaction_tracks_swap_remove_reuse_and_order() {
    use orbit_gpui::search_index::TaskSearchIndex;

    let queries = ["共同", "标记", "末尾", "复用槽", "改写", "幽灵"];
    let mut tasks: Vec<_> = (0..8)
        .map(|id| {
            search_item(
                id + 1,
                &format!("共同任务 {id} 标记"),
                Some(&format!("补充说明 {id}")),
            )
        })
        .collect();
    tasks[7] = search_item(8, "共同末尾 标记", Some("独一无二的尾行"));
    let mut index = TaskSearchIndex::build(&tasks);
    assert_search_index_matches_scan(&index, &tasks, &queries);

    // 删中间行（swap_remove 把原末行搬到下标 2）：双向映射必须指向搬移后的下标。
    let removed = tasks.swap_remove(2);
    index.remove_task(&removed, 2);
    assert_search_index_matches_scan(&index, &tasks, &queries);
    let tail_hits = index
        .matching_indices(&tasks, "末尾")
        .expect("≥2 字符查询走索引");
    assert_eq!(tail_hits, vec![2], "原末行搬到下标 2 后必须命中新下标");
    assert_eq!(index.matching_indices(&tasks, "幽灵"), Some(vec![]));
    assert!(
        index
            .matching_indices(&tasks, "补充说明 2")
            .is_some_and(|hits| hits.is_empty()),
        "被删行的旧文本必须彻底摘净"
    );

    // 删尾行（下标 == 末位）：不触发搬移；随后新增复用空闲槽。
    let last = tasks.pop().expect("末尾任务");
    index.remove_task(&last, tasks.len());
    assert_search_index_matches_scan(&index, &tasks, &queries);
    let reused = search_item(99, "复用槽 新任务", Some("改写后的说明"));
    tasks.push(reused.clone());
    index.insert_task(&reused);
    assert_search_index_matches_scan(&index, &tasks, &queries);
    assert_eq!(
        index.matching_indices(&tasks, "复用槽"),
        Some(vec![tasks.len() - 1])
    );

    // 原地替换（同下标换文本）：旧二元组摘净、新二元组命中。
    let replace_at = 1;
    let old = tasks[replace_at].clone();
    let mut replacement = old.clone();
    replacement.title = "改写后的标题".to_string();
    replacement.description = None;
    index.replace_task(&old, &replacement, replace_at);
    tasks[replace_at] = replacement;
    assert_search_index_matches_scan(&index, &tasks, &queries);
    assert_eq!(
        index.matching_indices(&tasks, "改写后的标题"),
        Some(vec![replace_at])
    );
    assert!(
        index
            .matching_indices(&tasks, "共同任务 1")
            .is_some_and(|hits| hits.is_empty()),
        "替换后旧标题不得残留命中"
    );

    // 连续多次 swap_remove/insert 后全量对拍，验证槽位复用与映射无漂移。
    for step in 0..5 {
        let at = step % tasks.len();
        let removed = tasks.swap_remove(at);
        index.remove_task(&removed, at);
        let fresh = search_item(200 + step as i64, &format!("复用槽 第{step}步"), None);
        tasks.push(fresh.clone());
        index.insert_task(&fresh);
        assert_search_index_matches_scan(&index, &tasks, &queries);
    }
    assert!(index.approx_bytes() > 0);
    assert!(index.gram_count() > 0);
}

#[test]
fn search_index_pinyin_full_and_initials_match_list_scan() {
    use orbit_gpui::search_index::TaskSearchIndex;
    let tasks = vec![
        search_item(1, "整理季度报告", None),
        search_item(2, "发布计划", None),
        search_item(3, "Weekly Report", Some("包含 QP000123 标记")),
    ];
    let index = TaskSearchIndex::build(&tasks);
    let expect_hit = |query: &str, ids: &[i64]| {
        let scanned: Vec<i64> = search_full_scan(&tasks, query)
            .into_iter()
            .map(|index| tasks[index].id)
            .collect();
        assert_eq!(scanned, ids, "全量扫描命中 {query}");
        let indexed: Vec<i64> = index
            .matching_indices(&tasks, query)
            .expect("非空查询走索引")
            .into_iter()
            .map(|index| tasks[index].id)
            .collect();
        assert_eq!(indexed, ids, "索引命中 {query}");
    };
    expect_hit("zljdbg", &[1]); // 首字母
    expect_hit("ZLJDBG", &[1]); // 大小写不敏感
    expect_hit("zhengli", &[1]); // 全拼
    expect_hit("jidubaogao", &[1]);
    expect_hit("fbjh", &[2]);
    expect_hit("weekly", &[3]); // 非汉字标题原文直命中
    expect_hit("report", &[3]);
    expect_hit("计划", &[2]); // 既有中文子串语义保持
    expect_hit("xyzq", &[]);
    // R87：单字符查询走一元组索引（CJK 原文单字 / ASCII 拼音单字）。
    expect_hit("整", &[1]);
    expect_hit("z", &[1]); // 拼音全拼/首字母单字
    expect_hit("w", &[3]); // 非汉字标题小写原文单字
    expect_hit("q", &[3]); // 描述单字（QP000123）
    expect_hit("龘", &[]);
    // 拼音校验只对纯 ASCII 字母查询生效；带数字/中文仍走原文子串。
    assert!(logic::title_pinyin_matches("整理季度报告", "zljdbg"));
    assert!(logic::title_pinyin_matches("整理季度报告", "zhengli"));
    assert!(!logic::title_pinyin_matches("整理季度报告", "zljdbg1"));
    assert!(!logic::title_pinyin_matches("整理季度报告", "qqq"));
    // 单字符查询走索引且与 keyword_matches 同口径。
    assert_eq!(
        index.matching_indices(&tasks, "z").map(|rows| rows.len()),
        Some(1)
    );
    assert!(logic::is_visible(
        &tasks[0],
        orbit_gpui::state::Selection::QuickView(orbit_gpui::state::QuickView::All),
        &orbit_gpui::state::Prefs::default(),
        "z",
        0
    ));
}

#[test]
fn search_index_single_char_unigrams_match_scan_across_local_writes() {
    use orbit_gpui::search_index::TaskSearchIndex;
    let queries = ["整", "z", "w", "q", "季", "龘", " "];
    let mut tasks = vec![
        search_item(1, "整理季度报告", None),
        search_item(2, "Weekly Report", Some("包含 QP000123 标记")),
        search_item(3, "春季大扫除", None),
    ];
    let mut index = TaskSearchIndex::build(&tasks);
    assert_search_index_matches_scan(&index, &tasks, &queries);
    assert!(index.unigram_count() > 0);

    // 尾插 / swap_remove 搬移 / 替换标题后，一元组 posting 与全量扫描逐次一致。
    let inserted = search_item(4, "整理发布计划", Some("季度复盘"));
    tasks.push(inserted.clone());
    index.insert_task(&inserted);
    assert_search_index_matches_scan(&index, &tasks, &queries);

    let removed = tasks.swap_remove(0);
    index.remove_task(&removed, 0);
    assert_search_index_matches_scan(&index, &tasks, &queries);

    let old = tasks[0].clone();
    let mut updated = old.clone();
    updated.title = "季度复盘".to_string();
    updated.description = None;
    index.replace_task(&old, &updated, 0);
    tasks[0] = updated;
    assert_search_index_matches_scan(&index, &tasks, &queries);
}

#[test]
fn switch_reveal_light_transition_primitive() {
    use orbit_gpui::ui::motion::{SWITCH_MS, switch_reveal};
    assert_eq!(SWITCH_MS, 160);
    assert_eq!(switch_reveal(0.), (0.60, 4.));
    let (opacity, offset) = switch_reveal(1.);
    assert!((opacity - 1.).abs() < f32::EPSILON);
    assert_eq!(offset, 0.);
    let (mid_opacity, mid_offset) = switch_reveal(0.5);
    assert!(mid_opacity > 0.60 && mid_opacity < 1.);
    assert!(mid_offset > 0. && mid_offset < 4.);
    // 越界进度夹紧到端点，避免过冲/负值造成抖动。
    assert_eq!(switch_reveal(-1.), (0.60, 4.));
    assert_eq!(switch_reveal(2.), (1., 0.));
}

#[test]
fn spring_direction_and_pop_motion_primitives() {
    use orbit_gpui::ui::motion::{
        MotionDirection, flash_opacity, pop_scale, spring_progress, spring_slide_offset,
    };
    assert_eq!(spring_progress(0.), 0.);
    assert_eq!(spring_progress(1.), 1.);
    assert_eq!(spring_progress(-1.), 0.);
    assert_eq!(spring_progress(2.), 1.);
    let peak = (0..=100)
        .map(|step| spring_progress(step as f32 / 100.))
        .fold(f32::MIN, f32::max);
    assert!(peak > 1.0, "弹簧应有过冲表现力");
    assert!(peak < 1.10, "过冲必须有界，避免版面抖动");
    assert!(
        spring_progress(0.6) > 0.95,
        "60% 进度应已基本收敛，避免拖尾"
    );
    assert!(spring_progress(0.2) > 0.0 && spring_progress(0.2) < spring_progress(0.6));

    assert_eq!(MotionDirection::from_ranks(0, 2), MotionDirection::Forward);
    assert_eq!(MotionDirection::from_ranks(2, 0), MotionDirection::Backward);
    assert_eq!(MotionDirection::Forward.sign(), 1.);
    assert_eq!(MotionDirection::Backward.sign(), -1.);
    let forward_start = spring_slide_offset(0., 12., MotionDirection::Forward);
    let backward_start = spring_slide_offset(0., 12., MotionDirection::Backward);
    assert_eq!(f32::from(forward_start), 12.);
    assert_eq!(f32::from(backward_start), -12.);
    assert_eq!(
        f32::from(spring_slide_offset(1., 12., MotionDirection::Forward)),
        0.
    );

    assert_eq!(pop_scale(0.), 1.);
    assert_eq!(pop_scale(1.), 1.);
    let pop_peak = (0..=100)
        .map(|step| pop_scale(step as f32 / 100.))
        .fold(f32::MIN, f32::max);
    assert!(pop_peak > 1.05 && pop_peak < 1.20);
    assert_eq!(flash_opacity(0.), 1.);
    assert_eq!(flash_opacity(1.), 0.);
    assert!(flash_opacity(0.5) < flash_opacity(0.2));
}

#[test]
fn calendar_and_view_switches_are_slide_only_without_page_flash() {
    use orbit_gpui::ui::motion::{VIEW_SLIDE_PX, slide_only_offset};
    // 无方向（滚轮翻页 / 切子模式 / 回到今天）= 即时，任何进度都不得产生横移
    for progress in [0., 0.25, 0.5, 0.75, 1.] {
        assert_eq!(slide_only_offset(0., progress, VIEW_SLIDE_PX), 0.);
    }
    // 有方向（上一页/下一页）只做轻横移：起点 ±12，终态精确 0
    assert_eq!(slide_only_offset(1., 0., VIEW_SLIDE_PX), VIEW_SLIDE_PX);
    assert_eq!(slide_only_offset(-1., 0., VIEW_SLIDE_PX), -VIEW_SLIDE_PX);
    assert_eq!(slide_only_offset(1., 1., VIEW_SLIDE_PX), 0.);
    assert_eq!(slide_only_offset(-1., 1., VIEW_SLIDE_PX), 0.);
    // 弹簧过冲（进度 > 1）也钳到终态 0，避免回弹抖动
    assert_eq!(slide_only_offset(1., 1.2, VIEW_SLIDE_PX), 0.);
    // 中途单调收敛
    let mid = slide_only_offset(1., 0.5, VIEW_SLIDE_PX);
    assert!(mid > 0. && mid < VIEW_SLIDE_PX);
    // 非单位方向只取符号，避免位移被放大
    assert_eq!(slide_only_offset(3., 0., VIEW_SLIDE_PX), VIEW_SLIDE_PX);
}

#[test]
fn list_top_offset_aligns_selected_row_with_viewport_top() {
    use orbit_gpui::logic::list_top_offset;
    // 行高序列：日头 36 + 任务行 44 + 月份节头 32 等混合。
    let heights = [36., 44., 44., 36., 44., 36., 44.];
    // 目标行顶部 = 前面所有行高之和（负偏移表示向下滚动）。
    assert_eq!(list_top_offset(&heights, 0, 200.), 0.);
    assert_eq!(list_top_offset(&heights, 1, 200.), -36.);
    assert_eq!(list_top_offset(&heights, 2, 200.), -80.);
    // 目标行顶部 124 超过最大可滚 84（内容总高 284、视口 200）：夹到 84，不滚出空白。
    assert_eq!(list_top_offset(&heights, 3, 200.), -84.);
    assert_eq!(list_top_offset(&heights, 4, 200.), -84.);
    assert_eq!(list_top_offset(&heights, 6, 200.), -84.);
    // 视口更小或为 0（首帧尚未布局）时尚未触底，按前缀和置顶。
    assert_eq!(list_top_offset(&heights, 3, 100.), -124.);
    assert_eq!(list_top_offset(&heights, 3, 0.), -124.);
    // 空列表/越界下标安全。
    assert_eq!(list_top_offset(&[], 3, 200.), 0.);
    assert_eq!(list_top_offset(&heights, 99, 200.), -84.);
}

/// R90：固定行高列表（关联候选弹层）键盘高亮滚动跟随：只滚到刚好露出该行并夹取不滚出空白。
#[test]
fn keep_index_visible_scrolls_minimally_and_clamps() {
    use orbit_gpui::logic::keep_index_visible;
    // 8 行 × 32px + 2px 间距，视口 224px（内容总高 270，最大滚动 46）。
    let scroll = |current: f32, index: usize| keep_index_visible(current, index, 8, 32., 2., 224.);
    assert_eq!(scroll(0., 0), 0.);
    assert_eq!(scroll(0., 5), 0., "视口内行保持不动");
    assert_eq!(scroll(0., 6), -12., "贴边行越界 12px 只滚 12px");
    assert_eq!(scroll(0., 7), -46., "末行越界滚到内容底，不滚出空白");
    assert_eq!(scroll(-46., 0), 0., "回退到首行滚回顶部");
    assert_eq!(scroll(-46., 1), -34., "视口上方行滚到刚好置顶");
    assert_eq!(scroll(-20., 3), -20., "已在视口内保持不动");
    // 视口大于内容、空列表、越界下标均安全。
    assert_eq!(keep_index_visible(-10., 1, 3, 32., 2., 400.), 0.);
    assert_eq!(keep_index_visible(0., 0, 0, 32., 2., 224.), 0.);
    assert_eq!(keep_index_visible(-46., 99, 8, 32., 2., 224.), -46.);
    assert_eq!(keep_index_visible(-12., 4, 8, 32., 2., 0.), -12.);
}

#[test]
fn command_palette_fuzzy_recents_and_persistence_roundtrip() {
    use orbit_gpui::views::command_palette::{
        Command, RecentTask, filter_commands, filter_recent_tasks_scored, fuzzy_match,
        sanitize_recent_commands,
    };
    assert_eq!(
        Command::ALL.len(),
        49,
        "命令面板 49 条（R89 新增 8 条快捷视图直达；R87 新增快捷键面板/任务模板设置/同步冲突记录；R82 新增打开回顾中心；R81 新增完成历史；R80 新增清除列表筛选；R79 新增切换减弱动态效果）"
    );
    let mut ids: Vec<&str> = Command::ALL.iter().map(|command| command.id()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), Command::ALL.len(), "命令 id 必须唯一");
    for command in Command::ALL {
        assert!(!command.label().is_empty());
        assert!(!command.keywords().is_empty());
        assert!(!command.group().is_empty());
        assert_eq!(Command::from_id(command.id()), Some(command));
    }

    let reduce_motion_hits = filter_commands("减弱动态", &[]);
    assert_eq!(
        reduce_motion_hits.first().map(|item| item.command),
        Some(Command::ToggleReduceMotion),
        "搜索「减弱动态」应命中切换减弱动态效果命令"
    );
    assert_eq!(
        filter_commands("reduce motion", &[])
            .first()
            .map(|item| item.command),
        Some(Command::ToggleReduceMotion),
        "英文关键词应命中切换减弱动态效果命令"
    );
    assert_eq!(
        filter_commands("清除筛选", &[])
            .first()
            .map(|item| item.command),
        Some(Command::ClearFilters),
        "搜索「清除筛选」应命中清除列表筛选命令"
    );
    assert_eq!(
        filter_commands("clear filters", &[])
            .first()
            .map(|item| item.command),
        Some(Command::ClearFilters),
        "英文关键词应命中清除列表筛选命令"
    );
    assert_eq!(
        filter_commands("完成历史", &[])
            .first()
            .map(|item| item.command),
        Some(Command::ViewLogbook),
        "搜索「完成历史」应命中完成历史命令"
    );
    assert_eq!(
        filter_commands("logbook", &[])
            .first()
            .map(|item| item.command),
        Some(Command::ViewLogbook),
        "英文关键词应命中完成历史命令"
    );
    assert_eq!(
        filter_commands("回顾中心", &[])
            .first()
            .map(|item| item.command),
        Some(Command::ReviewCenter),
        "搜索「回顾中心」应命中打开回顾中心命令"
    );
    assert_eq!(
        filter_commands("review center", &[])
            .first()
            .map(|item| item.command),
        Some(Command::ReviewCenter),
        "英文关键词应命中打开回顾中心命令"
    );
    assert_eq!(
        filter_commands("快捷键面板", &[])
            .first()
            .map(|item| item.command),
        Some(Command::ToggleHelp),
        "搜索「快捷键面板」应命中快捷键面板命令"
    );
    assert_eq!(
        filter_commands("help panel", &[])
            .first()
            .map(|item| item.command),
        Some(Command::ToggleHelp),
        "英文关键词应命中快捷键面板命令"
    );
    assert_eq!(
        filter_commands("my day", &[])
            .first()
            .map(|item| item.command),
        Some(Command::QuickViewMyDay),
        "R89：英文关键词应命中我的一天快捷视图命令"
    );
    assert_eq!(
        filter_commands("全部任务", &[])
            .first()
            .map(|item| item.command),
        Some(Command::QuickViewAll),
        "R89：搜索「全部任务」应命中全部任务快捷视图命令"
    );
    assert_eq!(
        filter_commands("favorite", &[])
            .first()
            .map(|item| item.command),
        Some(Command::QuickViewFavorite),
        "R89：英文关键词应命中收藏任务快捷视图命令"
    );
    assert_eq!(
        filter_commands("任务模板", &[])
            .first()
            .map(|item| item.command),
        Some(Command::SettingsTemplates),
        "搜索「任务模板」应命中任务模板设置命令"
    );
    assert_eq!(
        filter_commands("同步冲突", &[])
            .first()
            .map(|item| item.command),
        Some(Command::SettingsSyncConflicts),
        "搜索「同步冲突」应命中同步冲突记录命令"
    );
    let label_hit = fuzzy_match("切视", "切换到列表视图", "").expect("标签子序列命中");
    assert_eq!(label_hit.label_ranges.len(), 2);
    assert_eq!(&"切换到列表视图"[label_hit.label_ranges[0].clone()], "切");
    assert_eq!(&"切换到列表视图"[label_hit.label_ranges[1].clone()], "视");
    let keyword_hit =
        fuzzy_match("kbn", "切换到看板视图", "view kanban board").expect("英文关键词子序列命中");
    assert!(keyword_hit.label_ranges.is_empty());
    assert!(fuzzy_match("zzzz", "切换到看板视图", "view kanban board").is_none());
    let prefix = filter_commands("设置", &[]);
    assert!(!prefix.is_empty());
    assert_eq!(
        filter_commands("new task", &[])[0].command,
        Command::NewTask
    );
    assert_eq!(
        filter_commands("theme", &[])[0].command,
        Command::ToggleTheme
    );
    assert_eq!(
        filter_commands("", &["settings_sync"])[0].command,
        Command::SettingsSync
    );

    let raw = vec![
        "unknown".to_string(),
        "settings_sync".to_string(),
        "settings_sync".to_string(),
        "settings_backup".to_string(),
    ];
    assert_eq!(
        sanitize_recent_commands(&raw),
        vec!["settings_sync".to_string(), "settings_backup".to_string()]
    );
    let exhausted: Vec<String> = (0..8).map(|index| format!("bad-{index}")).collect();
    assert!(sanitize_recent_commands(&exhausted).is_empty());

    let defaults = gpui_settings::Settings::default();
    assert!(defaults.recent_commands.is_empty());
    let missing: gpui_settings::Settings =
        serde_json::from_str("{}").expect("old settings json without recent_commands");
    assert!(missing.recent_commands.is_empty());
    let mut settings = defaults;
    settings.recent_commands = vec!["settings_sync".into(), "settings_backup".into()];
    let encoded = serde_json::to_string(&settings).expect("serialize settings");
    let decoded: gpui_settings::Settings =
        serde_json::from_str(&encoded).expect("deserialize settings");
    assert_eq!(decoded.recent_commands, settings.recent_commands);

    let tasks = vec![
        RecentTask {
            id: 1,
            title: "季度报告".into(),
        },
        RecentTask {
            id: 2,
            title: "准备周会材料".into(),
        },
    ];
    let hits = filter_recent_tasks_scored("报告", &tasks);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].task.id, 1);
    assert!(!hits[0].label_ranges.is_empty());
    let fuzzy_hits = filter_recent_tasks_scored("周料", &tasks);
    assert_eq!(fuzzy_hits.len(), 1);
    assert_eq!(fuzzy_hits[0].task.id, 2);
}

#[test]
fn palette_light_is_feishu_dark_is_linear_with_fixed_arke_geometry() {
    use gpui_kit::rgb;

    let light = theme::Palette::of(false);
    assert!(!light.dark);
    assert_eq!(light.background, rgb(0xF5F6F7).into());
    assert_eq!(light.layer, rgb(0xFFFFFF).into());
    assert_eq!(light.stroke, rgb(0xDEE0E3).into());
    assert_eq!(light.ink, rgb(0x1F2329).into());
    assert_eq!(light.accent, rgb(0x3482FF).into());
    assert_eq!(light.danger, rgb(0xD93025).into());
    assert!(!light.has_aura());

    let dark = theme::Palette::of(true);
    assert!(dark.dark);
    assert_eq!(dark.background, rgb(0x0E0E10).into());
    assert_eq!(dark.layer, rgb(0x161618).into());
    assert_eq!(dark.layer_strong, rgb(0x1D1D20).into());
    assert_eq!(dark.ink, rgb(0xEDEDEF).into());
    assert_eq!(dark.muted, rgb(0xA0A0A8).into());
    assert_eq!(dark.faint, rgb(0x75757D).into());
    assert_eq!(dark.accent, rgb(0x277AF7).into());
    assert_eq!(dark.accent_ink, rgb(0x5DAAFF).into());
    assert_eq!(dark.danger, rgb(0xF2784B).into());
    assert_eq!(dark.warn, rgb(0xF0BF4C).into());
    assert_eq!(dark.ok, rgb(0x4CB782).into());
    assert!(!dark.has_aura());

    for p in [light, dark] {
        // Arke 固定几何：切换明暗不改变圆角/字阶。
        assert_eq!(p.shape.control, 8.);
        assert_eq!(p.shape.card, 8.);
        assert_eq!(p.shape.menu, 12.);
        assert_eq!(p.shape.menu_item, 8.);
        assert_eq!(p.shape.chip, 4.);
        assert_eq!(p.shape.segment_track, 8.);
        assert_eq!(p.shape.segment_pill, 6.);
        assert_eq!(p.typography.page_title, 24.);
        assert_eq!(p.typography.page_title_weight, 600.);
        assert_eq!(
            (p.typography.detail_title, p.typography.detail_title_weight),
            (15., 600.)
        );
        assert_eq!(p.typography.mono, 12.);
        assert_eq!(p.typography.line_height, 1.6);
        assert!(theme::contrast_ratio(p.ink, p.background) >= 7.0);
        assert!(theme::contrast_ratio(p.accent, p.background) >= 3.0);
        assert!(theme::contrast_ratio(p.on_accent, p.accent) >= 3.0);
    }
}

#[test]
fn settings_theme_mode_drives_darkness_without_skin() {
    let mut settings = gpui_settings::Settings::default();
    assert_eq!(settings.theme_mode, "system");
    let encoded = serde_json::to_string(&settings).expect("serialize settings");
    assert!(!encoded.contains("\"skin\""));
    let old: gpui_settings::Settings =
        serde_json::from_str(r#"{"skin":"framework","theme_mode":"light"}"#).unwrap();
    assert_eq!(old.theme_mode, "light");
    assert_eq!(old.dark_mode(), Some(false));
    settings.theme_mode = "dark".into();
    assert_eq!(settings.dark_mode(), Some(true));
    settings.theme_mode = "light".into();
    // 旧主题预设字段保留读写，但不再改变明暗判定。
    settings.color_palette = "obsidian".into();
    assert_eq!(settings.dark_mode(), Some(false));
    let values = gpui_settings::shared_values(&settings);
    assert!(!values.contains_key("skin"));
}

#[test]
fn titlebar_theme_toggle_flips_effective_appearance_in_one_click() {
    // 标题栏钮按当前生效亮暗直接取反：浅色下点一次就是深色、深色下点一次就是浅色，
    // 不能再停在三态循环的「system → light」这种与当前画面相同的中间档。
    assert_eq!(gpui_settings::toggled_theme_mode(false), "dark");
    assert_eq!(gpui_settings::toggled_theme_mode(true), "light");
}

#[test]
fn search_filter_indices_and_counts_follow_kind_order() {
    use orbit_gpui::views::search::{
        SearchFilter, SearchHit, SearchKind, filter_count, filter_indices,
    };
    let hit = |kind: SearchKind, id: i64| SearchHit {
        kind,
        id,
        title: format!("hit-{id}"),
        subtitle: None,
        color: None,
        task_done: false,
    };
    let results = vec![
        hit(SearchKind::Task, 1),
        hit(SearchKind::Task, 2),
        hit(SearchKind::Project, 3),
        hit(SearchKind::Comment, 4),
        hit(SearchKind::Label, 5),
        hit(SearchKind::Task, 6),
    ];
    assert_eq!(
        filter_indices(&results, SearchFilter::All),
        vec![0, 1, 2, 3, 4, 5]
    );
    assert_eq!(filter_indices(&results, SearchFilter::Task), vec![0, 1, 5]);
    assert_eq!(filter_indices(&results, SearchFilter::Project), vec![2]);
    assert_eq!(filter_indices(&results, SearchFilter::Comment), vec![3]);
    assert_eq!(filter_indices(&results, SearchFilter::Label), vec![4]);
    assert_eq!(filter_count(&results, SearchFilter::All), 6);
    assert_eq!(filter_count(&results, SearchFilter::Task), 3);
    assert_eq!(filter_count(&results, SearchFilter::Project), 1);
    assert_eq!(SearchFilter::ALL.len(), 5);
    let labels: Vec<&str> = SearchFilter::ALL.iter().map(|f| f.label()).collect();
    assert_eq!(labels, vec!["全部", "任务", "项目", "评论", "标签"]);
    // 过滤不改变原始顺序，且每类条数之和 = 总数。
    let total: usize = [
        SearchFilter::Task,
        SearchFilter::Project,
        SearchFilter::Comment,
        SearchFilter::Label,
    ]
    .into_iter()
    .map(|filter| filter_count(&results, filter))
    .sum();
    assert_eq!(total, results.len());
}

#[test]
fn recent_searches_sanitize_dedupe_cap_and_settings_roundtrip() {
    use orbit_gpui::views::search::{
        MAX_RECENT_SEARCHES, remember_search, sanitize_recent_searches,
    };
    let raw: Vec<String> = vec![
        "  报告 ".into(),
        "".into(),
        "   ".into(),
        "报告".into(),
        "需求".into(),
        "A".into(),
        "B".into(),
        "C".into(),
        "D".into(),
        "E".into(),
        "F".into(),
        "G".into(),
        "H".into(),
        "I".into(),
    ];
    let cleaned = sanitize_recent_searches(&raw);
    assert_eq!(cleaned[0], "报告");
    assert_eq!(cleaned[1], "需求");
    assert_eq!(cleaned.len(), MAX_RECENT_SEARCHES);
    assert!(!cleaned.iter().any(|term| term.trim().is_empty()));

    let next = remember_search(&cleaned, "  需求  ");
    assert_eq!(next[0], "需求");
    assert_eq!(next.len(), MAX_RECENT_SEARCHES);
    assert_eq!(next.iter().filter(|term| *term == "需求").count(), 1);
    assert_eq!(remember_search(&cleaned, "   "), cleaned);

    let mut settings = gpui_settings::Settings::default();
    assert!(settings.recent_searches.is_empty());
    settings.recent_searches = next.clone();
    let encoded = serde_json::to_string(&settings).expect("serialize settings");
    let decoded: gpui_settings::Settings = serde_json::from_str(&encoded).unwrap();
    assert_eq!(decoded.recent_searches, next);
    // 旧版 settings.json（无该字段）按 serde default 回落空表。
    let legacy: gpui_settings::Settings = serde_json::from_str(r#"{"theme_mode":"dark"}"#).unwrap();
    assert!(legacy.recent_searches.is_empty());
}

#[test]
fn search_filter_pill_rect_tracks_selection_and_widths() {
    use orbit_gpui::views::search::filter_pill_rect;
    assert_eq!(filter_pill_rect(&[], 0, 4.), (0., 0.));
    let widths = [42., 68., 54., 80., 38.];
    assert_eq!(filter_pill_rect(&widths, 0, 4.), (0., 42.));
    assert_eq!(filter_pill_rect(&widths, 2, 4.), (42. + 68. + 8., 54.));
    assert_eq!(
        filter_pill_rect(&widths, 4, 4.),
        (42. + 68. + 54. + 80. + 16., 38.)
    );
    // 越界下标夹紧到末项，宽度不出现负数。
    assert_eq!(
        filter_pill_rect(&widths, 99, 4.),
        filter_pill_rect(&widths, 4, 4.)
    );
    assert_eq!(filter_pill_rect(&[-10., 20.], 0, 4.), (0., 0.));
}

#[test]
fn label_candidates_projection_matches_full_scan() {
    use orbit_core::models::business::TodoTaskListItem;
    use orbit_gpui::logic::{self, ListRow};
    use orbit_gpui::state::{Prefs, QuickView, Selection};
    let task = |id: i64| TodoTaskListItem {
        id,
        title: format!("任务 {id}"),
        description: None,
        project_id: None,
        priority: 0,
        status: "pending".into(),
        done: 0,
        done_at: None,
        due_date: None,
        start_date: None,
        repeat_mode: 0,
        percent_done: 0.0,
        position: id as f64,
        is_favorite: 0,
        my_day_date: None,
        duration_minutes: None,
        is_deleted: 0,
        created_at: 1_000,
        updated_at: 1_000,
    };
    let tasks: Vec<TodoTaskListItem> = (1..=5).map(task).collect();
    let candidates = [0usize, 2, 4];
    let is_labeled =
        |item: &TodoTaskListItem| candidates.iter().any(|index| tasks[*index].id == item.id);
    let full = logic::build_list_projection(
        &tasks,
        Selection::QuickView(QuickView::All),
        &Prefs::default(),
        "",
        &Default::default(),
        Some(&is_labeled),
    );
    let indexed = logic::build_list_projection_indexed(
        &tasks,
        None,
        Some(&candidates),
        Selection::QuickView(QuickView::All),
        &Prefs::default(),
        "",
        &Default::default(),
        Some(&is_labeled),
    );
    assert_eq!(indexed.indices, full.indices);
    assert_eq!(indexed.indices, vec![0, 2, 4]);
    assert_eq!(indexed.rows.len(), full.rows.len());
    assert_eq!(
        indexed
            .rows
            .iter()
            .filter(|row| matches!(row, ListRow::Task(_)))
            .count(),
        3
    );

    let empty = logic::build_list_projection_indexed(
        &tasks,
        None,
        Some(&[]),
        Selection::QuickView(QuickView::All),
        &Prefs::default(),
        "",
        &Default::default(),
        Some(&is_labeled),
    );
    assert!(empty.indices.is_empty());
    assert!(empty.rows.is_empty());

    let mut keyword_tasks: Vec<TodoTaskListItem> = (1..=2).map(task).collect();
    keyword_tasks[0].title = "alpha".into();
    keyword_tasks[1].title = "beta".into();
    let with_keyword = logic::build_list_projection_indexed(
        &keyword_tasks,
        None,
        Some(&[0]),
        Selection::QuickView(QuickView::All),
        &Prefs::default(),
        "alpha",
        &Default::default(),
        None,
    );
    assert_eq!(with_keyword.indices, vec![0]);
}

#[test]
fn project_candidates_projection_matches_full_scan() {
    use orbit_core::models::business::TodoTaskListItem;
    use orbit_gpui::logic;
    use orbit_gpui::state::{Prefs, QuickView, Selection};
    use std::collections::HashSet;
    let task = |id: i64, project_id: Option<i64>, title: &str| TodoTaskListItem {
        id,
        title: title.into(),
        description: None,
        project_id,
        priority: 0,
        status: "pending".into(),
        done: 0,
        done_at: None,
        due_date: None,
        start_date: None,
        repeat_mode: 0,
        percent_done: 0.0,
        position: id as f64,
        is_favorite: 0,
        my_day_date: None,
        duration_minutes: None,
        is_deleted: 0,
        created_at: 1_000,
        updated_at: 1_000,
    };
    let tasks: Vec<TodoTaskListItem> = vec![
        task(1, Some(10), "项目十 A"),
        task(2, Some(20), "项目二十 A"),
        task(3, Some(10), "项目十 B"),
        task(4, None, "未分组 A"),
        task(5, None, "未分组 B"),
        task(6, Some(11), "子项目 A"),
    ];
    let prefs = Prefs::default();
    // 项目作用域含子项目 11：候选集 = [0, 2, 5]。
    let scope: HashSet<i64> = HashSet::from([10, 11]);
    let candidates = [0usize, 2, 5];
    let scope_filter =
        |item: &TodoTaskListItem| item.project_id.is_some_and(|id| scope.contains(&id));
    let full = logic::build_list_projection(
        &tasks,
        Selection::QuickView(QuickView::All),
        &prefs,
        "",
        &Default::default(),
        Some(&scope_filter),
    );
    let indexed = logic::build_list_projection_indexed(
        &tasks,
        None,
        Some(&candidates),
        Selection::QuickView(QuickView::All),
        &prefs,
        "",
        &Default::default(),
        Some(&scope_filter),
    );
    assert_eq!(indexed.indices, full.indices);
    assert_eq!(indexed.indices, vec![0, 2, 5]);
    assert_eq!(indexed.rows.len(), full.rows.len());

    // 未分组视图：候选集 = 未分组任务下标。
    let full_ungrouped = logic::build_list_projection(
        &tasks,
        Selection::Ungrouped,
        &prefs,
        "",
        &Default::default(),
        None,
    );
    let indexed_ungrouped = logic::build_list_projection_indexed(
        &tasks,
        None,
        Some(&[3, 4]),
        Selection::Ungrouped,
        &prefs,
        "",
        &Default::default(),
        None,
    );
    assert_eq!(indexed_ungrouped.indices, full_ungrouped.indices);
    assert_eq!(indexed_ungrouped.indices, vec![3, 4]);

    // 与关键词合流：投影仍按可见性二次校验，结果与全量扫描逐项一致。
    let mut keyword_tasks = tasks.clone();
    keyword_tasks[0].title = "alpha 报告".into();
    keyword_tasks[2].title = "alpha 清单".into();
    let full_kw = logic::build_list_projection(
        &keyword_tasks,
        Selection::QuickView(QuickView::All),
        &prefs,
        "alpha",
        &Default::default(),
        Some(&scope_filter),
    );
    let indexed_kw = logic::build_list_projection_indexed(
        &keyword_tasks,
        None,
        Some(&candidates),
        Selection::QuickView(QuickView::All),
        &prefs,
        "alpha",
        &Default::default(),
        Some(&scope_filter),
    );
    assert_eq!(indexed_kw.indices, full_kw.indices);
    assert_eq!(indexed_kw.indices, vec![0, 2]);

    let empty = logic::build_list_projection_indexed(
        &tasks,
        None,
        Some(&[]),
        Selection::QuickView(QuickView::All),
        &prefs,
        "",
        &Default::default(),
        Some(&scope_filter),
    );
    assert!(empty.indices.is_empty());
    assert!(empty.rows.is_empty());
}

#[test]
fn logbook_projection_order_ignores_prefs_sort_and_unsorted_input() {
    use orbit_core::models::business::TodoTaskListItem;
    use orbit_gpui::logic::{DAY_MS, ListRow, summarize_logbook, today_zero};
    use orbit_gpui::state::{Prefs, QuickView, Selection, SortDir, SortKey};

    let task = |id: i64, title: &str, done_at: Option<i64>, due: i64| TodoTaskListItem {
        id,
        title: title.into(),
        description: None,
        project_id: None,
        priority: (id % 5) as i32,
        status: "done".into(),
        done: 1,
        done_at,
        due_date: Some(due),
        start_date: None,
        repeat_mode: 0,
        percent_done: 100.0,
        position: id as f64,
        is_favorite: 0,
        my_day_date: None,
        duration_minutes: None,
        is_deleted: 0,
        created_at: 1_000 + id,
        updated_at: 1_000 + id,
    };
    let today = today_zero();
    // 输入顺序打乱，标题拼音/截止顺序均与完成序不同（任何 prefs 排序都会改变下标顺序）。
    let tasks = [
        task(
            20,
            "今天之前-昨天",
            Some(today - DAY_MS + 23 * 3_600_000),
            today - DAY_MS,
        ),
        task(
            10,
            "啊-同刻小id",
            Some(today + 10 * 3_600_000),
            today + 1_000,
        ),
        task(30, "啊-缺失完成时刻", None, today - 5 * DAY_MS),
        task(
            11,
            "啊-同刻大id",
            Some(today + 10 * 3_600_000),
            today + 2_000,
        ),
        task(
            12,
            "啊-今天较早",
            Some(today + 2 * 3_600_000),
            today + 3_000,
        ),
    ];
    let expected_ids = [11, 10, 12, 20, 30];

    for sort_key in [
        SortKey::Manual,
        SortKey::Due,
        SortKey::Priority,
        SortKey::Title,
        SortKey::Created,
    ] {
        for sort_dir in [Some(SortDir::Asc), Some(SortDir::Desc), None] {
            let prefs = Prefs {
                sort_key,
                sort_dir,
                ..Prefs::default()
            };
            let projection = logic::build_list_projection(
                &tasks,
                Selection::QuickView(QuickView::Done),
                &prefs,
                "",
                &Default::default(),
                None,
            );
            let rows_ids: Vec<i64> = projection
                .rows
                .iter()
                .filter_map(|row| match row {
                    ListRow::Task(index) => Some(tasks[*index].id),
                    _ => None,
                })
                .collect();
            let index_ids: Vec<i64> = projection
                .indices
                .iter()
                .map(|index| tasks[*index].id)
                .collect();
            assert_eq!(
                rows_ids, expected_ids,
                "行模型任务顺序必须是完成日倒序 -> done_at 倒序 -> id 倒序"
            );
            assert_eq!(
                index_ids, expected_ids,
                "indices 必须与行模型任务顺序一致（旧实现按 prefs.sort_key 排序）"
            );
            assert!(
                matches!(&projection.rows[0], ListRow::DoneDay(day) if day.label == "今天" && day.count == 3),
                "今天组应聚合同刻两条与较早一条"
            );
            assert!(
                matches!(&projection.rows[4], ListRow::DoneDay(day) if day.label != "今天" && day.label != "更早" && day.count == 1)
            );
            assert!(
                matches!(&projection.rows[6], ListRow::DoneDay(day) if day.label == "更早" && day.count == 1),
                "done_at=None 的脏行必须沉底到「更早」"
            );

            let summary = summarize_logbook(&tasks, &projection.indices);
            assert_eq!(summary.total, 5);
            assert_eq!(summary.active_days, 2);
            assert_eq!(
                logic::logbook_latest_label(summary.latest_day.unwrap(), today),
                "今天"
            );
        }
    }
}

#[test]
fn logbook_summary_skips_undone_and_out_of_range_indices() {
    use orbit_gpui::logic::{DAY_MS, LogbookSummary, summarize_logbook, today_zero};
    let today = today_zero();
    let mut done_today = timeline_task(1, None, None, None);
    done_today.done = 1;
    done_today.done_at = Some(today + 3_600_000);
    let mut done_yesterday = timeline_task(2, None, None, None);
    done_yesterday.done = 1;
    done_yesterday.done_at = Some(today - DAY_MS + 3_600_000);
    let mut dirty = timeline_task(3, None, None, None);
    dirty.done = 1;
    dirty.done_at = None;
    let undone = timeline_task(4, None, None, None);
    let tasks = [done_today, done_yesterday, dirty, undone];

    // 下标 2(dirty), 3(undone 跳过), 0(today), 1(yesterday), 2(dirty 重复计入 total), 99(越界跳过)。
    let summary = summarize_logbook(&tasks, &[2, 3, 0, 1, 2, 99]);
    assert_eq!(
        summary,
        LogbookSummary {
            total: 4,
            active_days: 2,
            latest_day: summary.latest_day,
        }
    );
    assert_eq!(
        logic::logbook_latest_label(summary.latest_day.unwrap(), today),
        "今天"
    );
    assert_eq!(
        summarize_logbook(&tasks, &[]),
        LogbookSummary::default(),
        "空输入应返回零值摘要"
    );
}

#[test]
fn logbook_shared_column_widths_and_trailing_slot_align_header_and_row() {
    use orbit_gpui::logic::{
        LOGBOOK_DONE_TIME_WIDTH, LOGBOOK_META_STRIP_WIDTH, LOGBOOK_TAG_WIDTH, ROW_CHECK_WIDTH,
        ROW_DUE_WIDTH, ROW_PRIORITY_WIDTH, ROW_PROJECT_WIDTH, ROW_TRAILING_WIDTH,
    };
    // 表头与行内共用同一组常量；行尾固定两枚 24px 按钮（恢复 + 更多），不再按状态多挂两枚导致 48px 错位。
    assert_eq!(ROW_TRAILING_WIDTH, 48.);
    assert_eq!(ROW_CHECK_WIDTH, 26.);
    assert_eq!(ROW_DUE_WIDTH, 120.);
    assert_eq!(ROW_PRIORITY_WIDTH, 92.);
    assert_eq!(ROW_PROJECT_WIDTH, 118.);
    // Logbook 固定列 + 尾槽总宽（标签 164 + 优先级 92 + 项目 118 + 完成 64 + 尾槽 48 = 486），
    // 普通列表固定列 + 尾槽为 378；元信息图标槽为固定 34 占位。
    let logbook_fixed = LOGBOOK_TAG_WIDTH
        + ROW_PRIORITY_WIDTH
        + ROW_PROJECT_WIDTH
        + LOGBOOK_DONE_TIME_WIDTH
        + ROW_TRAILING_WIDTH;
    assert_eq!(logbook_fixed, 486.);
    assert_eq!(LOGBOOK_META_STRIP_WIDTH, 34.);
}

#[test]
fn list_view_row_layout_constants_are_stable() {
    use orbit_gpui::logic::{
        LIST_PRIORITY_BAR_WIDTH, LIST_ROW_CHECK_SLOT, LIST_ROW_CHECKBOX, LIST_ROW_TRAILING_WIDTH,
    };
    // 普通列表双行任务行：20px 勾选框 + 12px 间距 = 32px 槽；行尾固定 56px 槽
    // （两枚 24px 按钮 + 8px 间距）；多选态左缘优先级竖条宽 4px。
    assert_eq!(LIST_ROW_CHECKBOX, 20.);
    assert_eq!(LIST_ROW_CHECK_SLOT, 32.);
    assert_eq!(LIST_ROW_TRAILING_WIDTH, 56.);
    assert_eq!(LIST_PRIORITY_BAR_WIDTH, 4.);
    assert_eq!(LIST_ROW_CHECK_SLOT - LIST_ROW_CHECKBOX, 12.);
    // 行尾两枚 24px 图标钮 + 8px 间距 = 56px 固定槽。
    assert_eq!(LIST_ROW_TRAILING_WIDTH, 24. * 2. + 8.);
}

#[test]
fn logbook_done_clock_formats_local_hhmm_and_keeps_epoch_zero() {
    use chrono::{Local, TimeZone};
    use orbit_gpui::logic::logbook_done_clock;
    assert_eq!(logbook_done_clock(None), "—");
    let expected_zero = Local
        .timestamp_millis_opt(0)
        .single()
        .map(|dt| dt.format("%H:%M").to_string())
        .unwrap_or_else(|| "—".into());
    assert_eq!(logbook_done_clock(Some(0)), expected_zero);

    let ms: i64 = 1_767_000_123_000; // 含非零分钟的毫秒时间戳
    let expected = Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|dt| dt.format("%H:%M").to_string())
        .unwrap_or_else(|| "—".into());
    assert_eq!(logbook_done_clock(Some(ms)), expected);
    assert!(logbook_done_clock(Some(ms)) != "—");
}

#[test]
fn logbook_sticky_header_tracks_active_group_and_push_transition() {
    use orbit_gpui::logic::{ListDoneDay, ListRow, logbook_sticky_header};
    let rows = vec![
        ListRow::DoneDay(Box::new(ListDoneDay {
            key: "d1".into(),
            label: "今天".into(),
            count: 2,
        })),
        ListRow::Task(0),
        ListRow::Task(1),
        ListRow::DoneDay(Box::new(ListDoneDay {
            key: "d2".into(),
            label: "12月26日 星期六".into(),
            count: 1,
        })),
        ListRow::Task(2),
        ListRow::DoneDay(Box::new(ListDoneDay {
            key: "none".into(),
            label: "更早".into(),
            count: 1,
        })),
        ListRow::Task(3),
    ];
    // day_height=34，两组之间隔 2 行 32px 任务 → 第二日头 y = 34 + 64 = 98。
    assert!(logbook_sticky_header(&[], 0., 34., 32., 30.).is_none());
    assert!(logbook_sticky_header(&rows, 0., 0., 32., 30.).is_none());

    // 顶部：吸在第一组，无推移。
    let top = logbook_sticky_header(&rows, 0., 34., 32., 30.).unwrap();
    assert_eq!(top.label, "今天");
    assert!(top.is_today);
    assert_eq!(top.translate_y, 0.);

    // 组内滚动（scroll_top=50）：吸顶不推移。
    let inside = logbook_sticky_header(&rows, 50., 34., 32., 30.).unwrap();
    assert_eq!(inside.label, "今天");
    assert_eq!(inside.translate_y, 0.);

    // 临界推移：下一日头 y=98，scroll_top=78 时距吸顶 20px，translate_y = 20 - 34 = -14。
    let pushing = logbook_sticky_header(&rows, 78., 34., 32., 30.).unwrap();
    assert_eq!(pushing.label, "今天");
    assert!((pushing.translate_y - (-14.)).abs() < 1e-4);

    // 恰好抵达下一日头：切换到新组，回到 0 偏移。
    let next = logbook_sticky_header(&rows, 98., 34., 32., 30.).unwrap();
    assert_eq!(next.label, "12月26日 星期六");
    assert!(!next.is_today);
    assert_eq!(next.translate_y, 0.);

    // 滚到底（越过「更早」头 y = 98 + 34 + 32 = 164）：当前组为「更早」，下方无下一组故不推移。
    let bottom = logbook_sticky_header(&rows, 200., 34., 32., 30.).unwrap();
    assert_eq!(bottom.label, "更早");
    assert_eq!(bottom.translate_y, 0.);

    // 负滚动（弹性回弹）按 0 处理；全为任务行时无日头可吸。
    let bounced = logbook_sticky_header(&rows, -40., 34., 32., 30.).unwrap();
    assert_eq!(bounced.label, "今天");
    assert_eq!(bounced.translate_y, 0.);
    assert!(logbook_sticky_header(&[ListRow::Task(0)], 0., 34., 32., 30.).is_none());
}

/// 任务预览点击状态机：点同一任务且预览块展开 → 收回；否则选中并展开。
#[test]
fn detail_click_action_toggles_same_task_and_opens_otherwise() {
    use orbit_gpui::logic::{DetailClickAction, detail_click_action};
    // 未选中 / 仅手动开着空态预览：点击任务都应展开预览块。
    assert_eq!(detail_click_action(None, false, 7), DetailClickAction::Open);
    assert_eq!(detail_click_action(None, true, 7), DetailClickAction::Open);
    // 同一任务且预览块展开：再次点击收回。
    assert_eq!(
        detail_click_action(Some(7), true, 7),
        DetailClickAction::Collapse
    );
    // 面板被手动收起后，再点同一任务应重新展开。
    assert_eq!(
        detail_click_action(Some(7), false, 7),
        DetailClickAction::Open
    );
    // 点击另一条任务：切换详情内容，预览块保持展开。
    assert_eq!(
        detail_click_action(Some(7), true, 8),
        DetailClickAction::Switch
    );
    assert_eq!(
        detail_click_action(Some(7), false, 8),
        DetailClickAction::Switch
    );
}

#[test]
fn logbook_total_hint_only_shows_when_filtered_without_duplicate_wording() {
    use orbit_gpui::logic::logbook_total_hint;
    assert_eq!(logbook_total_hint(false, 21_254), None);
    let hint = logbook_total_hint(true, 21_254).unwrap();
    assert_eq!(hint, "筛选自 21254 条");
    assert!(!hint.contains("累计完成"));
    assert!(!hint.contains("共 "));
}

/// 分隔条预览纯几何：侧栏向右拖变宽、详情栏向左拖变宽；预览线对准目标面板边缘，
/// 目标宽度按各自合规区间钳制（详情栏还受视口 45% 上限收紧）。
#[test]
fn split_preview_advance_clamps_width_and_anchors_guide_line() {
    use orbit_gpui::ui::splitter::{SplitPreview, SplitSide};

    // 侧栏：从 248 起向右拖 100 → 348，预览线 x = 宽度。
    let sidebar = SplitPreview::start(SplitSide::Sidebar, 244., 248., 1280.);
    let moved = sidebar.advance(344., 1280.);
    assert_eq!((moved.width, moved.line_x), (348., 348.));
    // 钳制：拖过右上限 / 左下限。
    assert_eq!(sidebar.advance(2000., 1280.).width, theme::NAV_MAX_WIDTH);
    assert_eq!(sidebar.advance(-2000., 1280.).width, theme::NAV_MIN_WIDTH);

    // 详情栏：从 348 起向左拖 100 → 448；预览线贴视口右缘内缩纸面间距后的卡片左缘。
    let gap = f32::from(theme::paper_gap());
    let details = SplitPreview::start(SplitSide::Details, 800., 348., 1280.);
    assert_eq!(details.line_x, 1280. - gap - 348.);
    let moved = details.advance(700., 1280.);
    assert_eq!(moved.width, 448.);
    assert_eq!(moved.line_x, 1280. - gap - 448.);
    // 向右拖变窄 → 钳到下限 280；1920 宽视口向左拖满 → 钳到 640。
    assert_eq!(
        details.advance(2000., 1280.).width,
        theme::DETAILS_MIN_WIDTH
    );
    assert_eq!(
        details.advance(-2000., 1920.).width,
        theme::DETAILS_MAX_WIDTH
    );
    // 窄视口：按 45% 视口上限收紧（900 * 0.45 = 405）。
    let narrow = SplitPreview::start(SplitSide::Details, 600., 348., 900.);
    let widened = narrow.advance(-2000., 900.);
    assert_eq!(widened.width, 900. * theme::DETAILS_WINDOW_SHARE);
    assert_eq!(widened.line_x, 900. - gap - widened.width);
}

/// 悬浮快速添加展开判定：悬浮/有输入/已选日期提醒等工具/聚焦/弹层任一为真即展开，全假才回收。
#[test]
fn quick_add_floating_expands_when_any_trigger_active() {
    assert!(!state::quick_add_floating_expanded(
        false, false, false, false, false
    ));
    assert!(state::quick_add_floating_expanded(
        true, false, false, false, false
    ));
    assert!(state::quick_add_floating_expanded(
        false, true, false, false, false
    ));
    // 已选截止/提醒/优先级/项目（无文字输入）也算有内容，不得回收。
    assert!(state::quick_add_floating_expanded(
        false, false, true, false, false
    ));
    assert!(state::quick_add_floating_expanded(
        false, false, false, true, false
    ));
    assert!(state::quick_add_floating_expanded(
        false, false, false, false, true
    ));
}

/// 展开进度：32→0、400→1、中点 0.5，越界夹紧，退化区间返回 1。
#[test]
fn quick_add_reveal_progress_clamps_between_collapsed_and_expanded() {
    assert_eq!(state::quick_add_reveal_progress(32., 32., 400.), 0.);
    assert_eq!(state::quick_add_reveal_progress(400., 32., 400.), 1.);
    assert!((state::quick_add_reveal_progress(216., 32., 400.) - 0.5).abs() < 1e-4);
    assert_eq!(state::quick_add_reveal_progress(0., 32., 400.), 0.);
    assert_eq!(state::quick_add_reveal_progress(500., 32., 400.), 1.);
    assert_eq!(state::quick_add_reveal_progress(100., 100., 100.), 1.);
}

/// 标题栏 / 页面动作行带原生窗口控件命中区（`WindowControlArea`）。
/// 官方 gpui 0.3.0 的缓存视图复用帧时不重放 `window_control_hitboxes`，
/// 这两块若走 `.cached(...)` 的 ChromeView，缓存帧会丢失拖动与三键命中。
#[test]
fn window_control_chrome_is_not_cached() {
    let app_src = include_str!("../src/app.rs");
    let chrome_src = include_str!("../src/app/chrome.rs");
    for kind in ["Toolbar", "PageBar"] {
        let marker = format!("ChromeKind::{kind}");
        assert!(
            !app_src.contains(&marker) && !chrome_src.contains(&marker),
            "{marker} 不能以缓存视图承载：原生窗口控件命中盒只在 paint 登记，缓存复用帧会丢"
        );
    }
}

/// 菜单定位辅助：触发区 (x, y, w, h) + 对齐方式 + 菜单尺寸 + 视口 → 落位 (x, y)。
fn menu_origin_for(
    bounds: (f32, f32, f32, f32),
    align: orbit_gpui::ui::menu::MenuAlign,
    menu: (f32, f32),
    viewport: (f32, f32),
) -> (f32, f32) {
    use gpui::{Bounds, point, px, size};
    use orbit_gpui::ui::menu::{MenuAnchor, menu_origin};
    let anchor = MenuAnchor::Bounds {
        bounds: Bounds {
            origin: point(px(bounds.0), px(bounds.1)),
            size: size(px(bounds.2), px(bounds.3)),
        },
        align,
    };
    let origin = menu_origin(
        anchor,
        size(px(menu.0), px(menu.1)),
        size(px(viewport.0), px(viewport.1)),
    );
    (f32::from(origin.x), f32::from(origin.y))
}

/// 菜单下方放不下时必须翻到触发区上方并留 4px 间距，不能盖住触发区（底栏快捷添加曾中招）。
#[test]
fn menu_flips_above_trigger_without_covering_it() {
    use orbit_gpui::ui::menu::MenuAlign;
    let (x, y) = menu_origin_for(
        (100., 650., 300., 30.),
        MenuAlign::Start,
        (220., 200.),
        (1280., 800.),
    );
    assert_eq!((x, y), (100., 446.));
    assert!(y + 200. <= 650. - 4., "菜单底边须停在触发区上沿之外：y={y}");
}

/// 上下都放不下超高菜单时选空间更大的一侧并钳在视口内，不能翻到顶部压住触发区。
#[test]
fn tall_menu_stays_below_when_below_has_more_space() {
    use orbit_gpui::ui::menu::MenuAlign;
    let (x, y) = menu_origin_for(
        (100., 60., 300., 30.),
        MenuAlign::Start,
        (220., 700.),
        (1280., 800.),
    );
    assert_eq!((x, y), (100., 92.));
    assert!(y > 60. + 30. - 1., "菜单不得盖住触发区：y={y}");
}

/// 左对齐触发区贴近右缘时，菜单按视口边距最小左移，不整体甩到触发区左侧。
#[test]
fn start_menu_shifts_inside_right_viewport_margin() {
    use orbit_gpui::ui::menu::MenuAlign;
    let (x, y) = menu_origin_for(
        (1180., 100., 60., 30.),
        MenuAlign::Start,
        (220., 200.),
        (1280., 800.),
    );
    assert_eq!((x, y), (1052., 134.));
    assert_eq!(x + 220., 1280. - 8.);
}

/// 右对齐（行尾值区）：菜单右缘贴触发区右缘，左侧放不下时钳到视口左边距。
#[test]
fn end_menu_aligns_to_trigger_right_edge() {
    use orbit_gpui::ui::menu::MenuAlign;
    assert_eq!(
        menu_origin_for(
            (900., 100., 300., 30.),
            MenuAlign::End,
            (220., 200.),
            (1280., 800.),
        ),
        (980., 134.)
    );
    assert_eq!(
        menu_origin_for(
            (100., 100., 60., 30.),
            MenuAlign::End,
            (220., 200.),
            (1280., 800.),
        ),
        (8., 134.)
    );
}

/// 居中对齐（批量图标条）：菜单水平中线对齐触发区中线。
#[test]
fn center_menu_aligns_to_trigger_midpoint() {
    use orbit_gpui::ui::menu::MenuAlign;
    let (x, y) = menu_origin_for(
        (1000., 100., 32., 30.),
        MenuAlign::Center,
        (220., 200.),
        (1280., 800.),
    );
    assert_eq!((x, y), (906., 134.));
}

/// 光标锚点（右键菜单）：右/下越界时翻到光标另一侧，并统一收进 8px 视口边距。
#[test]
fn point_menu_flips_and_clamps_to_viewport_margin() {
    use gpui::{point, px, size};
    use orbit_gpui::ui::menu::{MenuAnchor, menu_origin};
    let origin = menu_origin(
        MenuAnchor::Point(point(px(1279.), px(799.))),
        size(px(220.), px(200.)),
        size(px(1280.), px(800.)),
    );
    assert_eq!((f32::from(origin.x), f32::from(origin.y)), (1052., 592.));
}

/// HyperOS 加载指示几何（移动端 OrbitSpinner / flutter_miuix 同源）：
/// 描边 8%、绕行点半径 10%、轨道半径 = 环半径 − 2×点半径；四方位偏移顺时针推进；
/// 极小尺寸不产生负半径。
#[test]
fn spinner_geometry_matches_hyperos_ratios() {
    use orbit_gpui::ui::spinner::{DOT_RATIO, PERIOD_MS, STROKE_RATIO, metrics};
    assert_eq!(STROKE_RATIO, 0.08);
    assert_eq!(DOT_RATIO, 0.10);
    assert_eq!(PERIOD_MS, 800);
    for size in [12., 14., 20., 24., 40.] {
        let m = metrics(size);
        assert!((m.stroke - size * 0.08).abs() < 1e-4, "size={size}");
        assert!(
            (m.ring - (size - m.stroke) / 2.).abs() < 1e-4,
            "size={size}"
        );
        assert!((m.dot - size * 0.10).abs() < 1e-4, "size={size}");
        assert!(
            (m.orbit - (m.ring - 2. * m.dot)).abs() < 1e-4,
            "size={size}"
        );
        // 点外缘不压到环描边内缘（HyperOS 轨道与点之间留缝）。
        assert!(m.orbit + m.dot < m.ring - m.stroke / 2., "size={size}");
        // 细环与绕行点都收在 size×size 占位内。
        assert!(m.ring + m.stroke / 2. <= size / 2. + 1e-3, "size={size}");
    }
}

#[test]
fn spinner_dot_orbits_clockwise_from_three_oclock() {
    use orbit_gpui::ui::spinner::{dot_offset, metrics};
    let m = metrics(24.);
    let eps = 1e-3;
    let (x, y) = dot_offset(24., 0.);
    assert!((x - m.orbit).abs() < eps && y.abs() < eps);
    let (x, y) = dot_offset(24., 0.25);
    assert!(x.abs() < eps && (y - m.orbit).abs() < eps);
    let (x, y) = dot_offset(24., 0.5);
    assert!((x + m.orbit).abs() < eps && y.abs() < eps);
    let (x, y) = dot_offset(24., 0.75);
    assert!(x.abs() < eps && (y + m.orbit).abs() < eps);
    let (x, y) = dot_offset(24., 1.);
    assert!((x - m.orbit).abs() < eps && y.abs() < eps);
}

#[test]
fn spinner_geometry_clamps_tiny_sizes() {
    use orbit_gpui::ui::spinner::{dot_offset, metrics};
    for size in [0., 1., 2.] {
        let m = metrics(size);
        assert!(m.stroke >= 0. && m.ring >= 0. && m.dot >= 0. && m.orbit >= 0.);
        let (x, y) = dot_offset(size, 0.37);
        assert!(x.is_finite() && y.is_finite());
    }
}

/// R74 动效审计：浮层入场姿态纯函数 + 弹簧/错峰揭示的「只取一次缓动」口径。
///
/// 背景：R67–R73 的 9 处弹簧动画同时挂了 `with_easing(spring_ease())` 又在闭包
/// 里调 `spring_progress(delta)`，等于把弹簧套了两次——约 150ms 就撞到终值，
/// 280ms 动画的后 ~130ms 空转；错峰揭示同样把 `ease_out` 套在总体时钟上，
/// 全部条目在 ~40% 时长内播完。这里锁住修正后的口径。
#[test]
fn r74_overlay_enter_poses_and_single_spring_clock() {
    use orbit_gpui::ui::motion::{
        DIALOG_RISE_PX, MENU_ENTER_MS, NUDGE, REVEAL_TOTAL_MS, STAGGER_MAX_MS, TOAST_ENTER_MS,
        TOAST_LIFT_PX, TOOLTIP_ENTER_MS, TOOLTIP_RISE_PX, dialog_rise, menu_enter_offset,
        reveal_ease, reveal_offset, reveal_opacity, reveal_progress, spring_progress, toast_enter,
        tooltip_enter,
    };
    // 菜单：140ms 淡入 + 4px 上浮。
    assert_eq!(MENU_ENTER_MS, 140);
    assert_eq!(menu_enter_offset(0.), NUDGE);
    assert_eq!(menu_enter_offset(1.), 0.);
    assert_eq!(menu_enter_offset(2.), 0., "越界进度钳到终态");
    assert!(menu_enter_offset(0.5) > 0. && menu_enter_offset(0.5) < NUDGE);

    // 提示：110ms 淡入 + 2px 上浮，端点精确。
    assert_eq!(TOOLTIP_ENTER_MS, 110);
    assert_eq!(tooltip_enter(0.), (0., TOOLTIP_RISE_PX));
    assert_eq!(tooltip_enter(1.), (1., 0.));
    let (opacity, rise) = tooltip_enter(0.5);
    assert!((0. ..=1.).contains(&opacity) && rise > 0. && rise < TOOLTIP_RISE_PX);

    // 对话框：pose.scale 96%→100% 映射成 8px→0 上浮（与 presence 缩放同曲线）。
    assert_eq!(dialog_rise(1.), 0.);
    assert!((dialog_rise(0.96) - DIALOG_RISE_PX).abs() < 1e-4);
    assert!((dialog_rise(0.98) - DIALOG_RISE_PX / 2.).abs() < 1e-4);
    assert_eq!(dialog_rise(1.2), 0., "越界上钳到落位");
    assert_eq!(dialog_rise(0.5), DIALOG_RISE_PX, "越界下钳到起始上浮");

    // Toast：弹簧单次驱动上浮，透明度钳到 0..1（不随过冲越界）。
    assert_eq!(TOAST_ENTER_MS, 260);
    assert_eq!(toast_enter(0.), (0., TOAST_LIFT_PX));
    let (opacity, lift) = toast_enter(1.);
    assert!((opacity - 1.).abs() < 1e-6 && lift.abs() < 1e-6);
    let mut peak = 0f32;
    let mut min_lift = f32::MAX;
    let mut max_lift = f32::MIN;
    for step in 0..=100 {
        let (opacity, lift) = toast_enter(step as f32 / 100.);
        assert!((0. ..=1.).contains(&opacity), "透明度必须钳在 0..1");
        peak = peak.max(opacity);
        min_lift = min_lift.min(lift);
        max_lift = max_lift.max(lift);
    }
    assert!(peak <= 1.0);
    assert!(max_lift <= TOAST_LIFT_PX);
    assert!(
        min_lift < 0.0,
        "弹簧过冲应在位移上体现（负 lift = 越过落位点）"
    );
    assert!(
        min_lift > -1.0,
        "过冲位移有界（3.7% × 14px ≈ 0.52px，不产生可见抖动）"
    );

    // 错峰揭示：线性总体时钟——0.39 时末尾项还没开始，0.4 时首项已大半、末尾刚起步。
    assert_eq!(reveal_progress(0.39, 11), 0.);
    assert!(reveal_progress(0.4, 0) > 0.7);
    assert!(reveal_progress(0.4, 11) < 0.05);
    assert_eq!(reveal_progress(1., 11), 1.);
    assert_eq!(reveal_ease(0.), 0.);
    assert_eq!(reveal_ease(1.), 1.);
    assert!(reveal_ease(0.5) > 0.5, "ease-out 前半段快于线性");
    assert_eq!(reveal_opacity(1.3), 1.);
    assert_eq!(reveal_offset(0.), 6.);
    assert_eq!(reveal_offset(1.), 0.);
    assert!(reveal_offset(0.5) < 3., "位移按 ease-out 收敛更快");
    assert_eq!(STAGGER_MAX_MS + 220, REVEAL_TOTAL_MS);

    // 单次弹簧（280ms 窗）的真实分布：0.2 处约 0.57（双套用时已 1.04），
    // 0.5 处轻过冲、0.9 处回到终值附近——不再提前撞线空转。
    assert!(spring_progress(0.2) > 0.5 && spring_progress(0.2) < 0.7);
    assert!(spring_progress(0.5) > 1.0);
    assert!((spring_progress(0.9) - 1.).abs() < 0.02);
}

#[test]
fn overlay_exit_pose_curves_and_reduced_motion_contract() {
    use orbit_gpui::ui::motion::{ExitKind, OVERLAY_EXIT_MS, overlay_exit_pose};

    let start = overlay_exit_pose(0., ExitKind::Center, false);
    assert!(!start.done);
    assert_eq!(start.opacity, 1.);
    assert_eq!(start.scrim, 1.);
    assert_eq!(start.rise, 0.);
    assert_eq!(start.slide_x, 0.);

    let mid = overlay_exit_pose(OVERLAY_EXIT_MS as f32 / 2., ExitKind::Center, false);
    assert!(!mid.done);
    assert!(
        mid.opacity > 0. && mid.opacity < 1.,
        "中途为连续中间不透明度"
    );
    assert!(mid.scrim > 0. && mid.scrim < 1., "遮罩同步淡变，不硬切");
    assert!(mid.rise < 0., "居中浮层向上轻收");

    let end = overlay_exit_pose(OVERLAY_EXIT_MS as f32, ExitKind::Center, false);
    assert!(end.done && end.opacity == 0. && end.scrim == 0.);

    // 抽屉向右侧收走，正向水平滑出且透明度同步下降。
    let drw = overlay_exit_pose(OVERLAY_EXIT_MS as f32 / 2., ExitKind::Drawer, false);
    assert!(drw.slide_x > 0., "抽屉退场向右侧滑出");
    assert!(drw.opacity > 0. && drw.opacity < 1.);

    // 减少动效：零时间直接落终态（不渲染残影）。
    let reduced = overlay_exit_pose(0., ExitKind::Center, true);
    assert!(reduced.done && reduced.opacity == 0. && reduced.scrim == 0.);
}

#[test]
fn toast_exit_pose_and_leave_duration_alignment() {
    use orbit_gpui::ui::motion;
    use orbit_gpui::ui::toast::{LEAVE_DURATION_MS, leave_ms, toast_exit_pose};

    assert_eq!(leave_ms(false) as u64, motion::EXIT.as_millis() as u64);
    assert_eq!(LEAVE_DURATION_MS, motion::EXIT.as_millis() as u64);
    assert_eq!(leave_ms(true), 0, "减少动效不留 0ms 空盒等待 tick");

    let start = toast_exit_pose(0., false);
    assert!(!start.done && start.slot == 1. && start.opacity == 1.);
    let mid = toast_exit_pose(LEAVE_DURATION_MS as f32 / 2., false);
    assert!(
        mid.slot > 0. && mid.slot < 1.,
        "槽位高度随退场同步收起，避免移除瞬跳"
    );
    assert!(mid.opacity > 0. && mid.opacity < 1. && mid.offset_x > 0.);
    let end = toast_exit_pose(LEAVE_DURATION_MS as f32, false);
    assert!(end.done && end.slot == 0. && end.opacity == 0.);
    assert!(toast_exit_pose(0., true).done);
}

/// R76：二级模态弹层（日期选择器 / 标签管理 / 规划今天 / 分诊 / 回顾客器等）
/// 进出场契约——退场窗与根级对话框淡出同源（100ms）、遮罩 167ms 淡入 / 100ms 淡出、
/// 减少动效恒实色不进退场窗，`ModalMotion` 代次令牌保证重复关闭幂等与重开作废旧定时器。
#[test]
fn r76_modal_motion_scrim_and_reentry_contract() {
    use orbit_gpui::ui::modal::{LEAVE_MS, ModalMotion, leave_wait_ms, scrim_alpha};
    use orbit_gpui::ui::presence::EXIT_FADE_MS;
    use orbit_gpui::ui::scrim;

    // 退场窗与根级对话框淡出窗同源，不再各写一套 167ms/120ms 硬编码。
    assert_eq!(LEAVE_MS, EXIT_FADE_MS);
    assert_eq!(scrim::FADE_MS, 167);
    // 减少动效：退场窗等待归零（当帧收口，不留残影/零时长动画）。
    assert_eq!(leave_wait_ms(false), LEAVE_MS);
    assert_eq!(leave_wait_ms(true), 0);

    // 遮罩入场：167ms 线性到 1（与根级共享遮罩同速）。
    assert_eq!(scrim_alpha(0., None, false), 0.);
    assert!((scrim_alpha(83.5, None, false) - 0.5).abs() < 1e-4);
    assert_eq!(scrim_alpha(167., None, false), 1.);
    assert_eq!(scrim_alpha(900., None, false), 1.);
    // 遮罩离场：100ms 线性到 0；入场未满就从当前值继续收，不跳回满格。
    assert_eq!(scrim_alpha(400., Some(0.), false), 1.);
    assert!((scrim_alpha(400., Some(50.), false) - 0.5).abs() < 1e-4);
    assert_eq!(scrim_alpha(400., Some(100.), false), 0.);
    assert!((scrim_alpha(83.5, Some(50.), false) - 0.25).abs() < 1e-4);
    // 减少动效：遮罩恒实色；NaN 等非法输入钳到安全值不产生 NaN 透传。
    assert_eq!(scrim_alpha(0., Some(10.), true), 1.);
    assert_eq!(scrim_alpha(f32::NAN, Some(f32::NAN), false), 0.);
    assert_eq!(scrim_alpha(400., Some(f32::NAN), false), 1.);

    // 状态机：open → 入场（未退场）→ begin_leave(seq) → 重复关闭幂等 →
    // 退场窗内重开作废旧代次 → settle 收口后旧代次不再生效 → 可再次进入退场。
    let mut motion = ModalMotion::default();
    assert!(!motion.is_leaving());
    motion.open();
    assert!(!motion.is_leaving());
    let entered = motion.pose();
    assert!(
        entered.opacity < 1. && entered.scale < 1.,
        "打开起点在入场姿态（淡入中 + 未落位），不是瞬间满格硬切"
    );
    let seq1 = motion.begin_leave().expect("首次关闭应进入退场窗");
    assert!(motion.is_leaving());
    assert!(
        motion.begin_leave().is_none(),
        "退场窗内重复关闭幂等，不重播退场"
    );
    assert!(motion.still_leaving(seq1));
    // 姿态继续从当前值收场（不透明不反弹到满格）。
    let leaving = motion.pose();
    assert!(leaving.opacity <= 1. && !leaving.settled);

    // 退场窗内重开：代次变化，旧定时器醒来不得把新会话收口。
    motion.open();
    assert!(!motion.is_leaving());
    assert!(!motion.still_leaving(seq1), "重开必须作废旧退场定时器");
    let seq2 = motion.begin_leave().expect("重开后应能再次进入退场窗");
    assert_ne!(seq1, seq2);
    motion.settle();
    assert!(!motion.is_leaving());
    assert!(!motion.still_leaving(seq2), "收口后旧定时器不再生效");
    motion.open();
    assert!(motion.begin_leave().is_some(), "收口后可再次打开并退场");
}

#[test]
fn calendar_month_and_year_view_adapt_to_short_viewport() {
    use orbit_gpui::logic::{
        CalendarMonthCellDensity, calendar_month_cell_density, calendar_month_cell_height,
        calendar_year_min_grid_height, calendar_year_month_height, calendar_year_scrollable,
    };

    // 常规 1280×832：月历日格约 93.7px，日期 + 农历 + 圆点完整显示；年视图无需滚动。
    let regular = calendar_month_cell_height(832.);
    assert!((regular - 93.6667).abs() < 0.01);
    assert_eq!(
        calendar_month_cell_density(regular, 1.),
        CalendarMonthCellDensity {
            lunar: true,
            dots: true
        }
    );
    assert!(!calendar_year_scrollable(832., 1.));

    // 最小窗 900×600：日格 55px，农历行放不下 → 只保留日期 + 任务圆点；
    // 年视图月块压到 83.5px 会叠字 → 改为最小可读高度 + 纵向滚动。
    let compact = calendar_month_cell_height(600.);
    assert!((compact - 55.).abs() < 0.01);
    assert_eq!(
        calendar_month_cell_density(compact, 1.),
        CalendarMonthCellDensity {
            lunar: false,
            dots: true
        }
    );
    assert!(calendar_year_scrollable(600., 1.));
    assert!(calendar_year_min_grid_height(1.) > calendar_year_month_height(600.) * 4.);

    // 大字号档（1.231）：日格 55px 连圆点行也放不下 → 只留日期；年视图需滚动。
    assert_eq!(
        calendar_month_cell_density(compact, 1.231),
        CalendarMonthCellDensity {
            lunar: false,
            dots: false
        }
    );
    assert!(calendar_year_scrollable(832., 1.231));

    // 非法输入钳到安全值，不产生负高度/NaN。
    assert_eq!(calendar_month_cell_height(f32::NAN), 0.);
    assert_eq!(calendar_year_month_height(-10.), 0.);
    let clamped = calendar_month_cell_density(10., f32::NAN);
    assert!(!clamped.lunar && !clamped.dots);
    // 层级不变量：显示农历时必显示圆点（不会出现「有农历没圆点」的错档）。
    for height in 0..200 {
        let density = calendar_month_cell_density(height as f32, 1.);
        assert!(!density.lunar || density.dots);
    }
}

#[test]
fn snapshot_task_lookup_matches_linear_scan_across_local_writes() {
    let mut snapshot = orbit_gpui::service::Snapshot::default();
    for id in [7_i64, 11, 13, 19] {
        snapshot.insert_task_local(local_item(id, 0, None), &[], None, 0);
    }
    let assert_matches = |snapshot: &orbit_gpui::service::Snapshot| {
        for id in [7_i64, 11, 13, 19, 404] {
            let expected = snapshot
                .tasks
                .iter()
                .find(|task| task.id == id)
                .map(|task| task.id);
            assert_eq!(
                snapshot.task(id).map(|task| task.id),
                expected,
                "Snapshot::task 必须与线性扫描逐项一致（id={id}）"
            );
        }
    };
    assert_matches(&snapshot);
    assert!(snapshot.task(11).is_some());
    assert!(snapshot.task(404).is_none());

    // 替换：内容变化后下标表仍指向同一行。
    let mut replaced = snapshot.task(13).cloned().expect("task 13");
    replaced.title = "替换后的标题".into();
    snapshot.replace_task_local(replaced, 0);
    assert_eq!(
        snapshot.task(13).map(|task| task.title.as_str()),
        Some("替换后的标题")
    );
    assert_matches(&snapshot);

    // 删除：摘除后查不到，其余行下标不串位。
    assert!(snapshot.remove_task_local(11, 0).is_some());
    assert!(snapshot.task(11).is_none());
    assert_matches(&snapshot);
}

/// R81：快照截止索引（due_counts 有序 range）与全表扫描逐项一致：
/// 插入 / 替换（改截止、完成、取消完成、清截止）/ 删除后，多个 now 取值下结果一致。
#[test]
fn snapshot_overdue_boundary_matches_linear_scan_across_local_writes() {
    let mut snapshot = orbit_gpui::service::Snapshot::default();
    let assert_matches = |snapshot: &orbit_gpui::service::Snapshot| {
        for now in [0_i64, 100, 250, 500, 650, 999, 5_000] {
            assert_eq!(
                snapshot.next_overdue_boundary_after(now),
                logic::next_overdue_boundary(&snapshot.tasks, now),
                "快照截止索引边界必须与全表扫描一致（now={now}）"
            );
        }
    };
    snapshot.insert_task_local(local_item(1, 0, Some(1000)), &[], None, 0);
    snapshot.insert_task_local(local_item(2, 0, Some(300)), &[], None, 0);
    snapshot.insert_task_local(local_item(3, 1, Some(200)), &[], None, 0);
    snapshot.insert_task_local(local_item(4, 0, None), &[], None, 0);
    assert_eq!(snapshot.next_overdue_boundary_after(100), Some(300));
    assert_matches(&snapshot);

    // 替换：改截止；完成后不再计入；取消完成后重新计入；清截止后不计入。
    let mut moved = snapshot.task(2).cloned().expect("task 2");
    moved.due_date = Some(400);
    snapshot.replace_task_local(moved.clone(), 0);
    assert_eq!(snapshot.next_overdue_boundary_after(100), Some(400));
    assert_matches(&snapshot);
    moved.done = 1;
    snapshot.replace_task_local(moved.clone(), 0);
    assert_eq!(snapshot.next_overdue_boundary_after(100), Some(1000));
    assert_matches(&snapshot);
    moved.done = 0;
    moved.due_date = None;
    snapshot.replace_task_local(moved, 0);
    assert_matches(&snapshot);

    // 删除：摘除最早的未来截止后边界推进到下一条（此处无剩余未来截止 → None）。
    assert!(snapshot.remove_task_local(1, 0).is_some());
    assert_eq!(snapshot.next_overdue_boundary_after(100), None);
    assert_matches(&snapshot);
}

/// R82：本地项目夹具（活跃/归档、排序位由参数指定）。
fn local_project(
    id: i64,
    archived: i32,
    sort_order: f64,
) -> orbit_core::models::business::TodoProject {
    orbit_core::models::business::TodoProject {
        id,
        uuid: format!("proj-{id}"),
        title: format!("项目-{id}"),
        description: None,
        hex_color: "#3B82F6".into(),
        sort_order,
        parent_uuid: None,
        review_interval_days: None,
        review_last_at: None,
        review_snooze_until: None,
        is_archived: archived,
        is_deleted: 0,
        created_at: id,
        updated_at: id,
        deleted_at: None,
        version: 1,
    }
}

/// R82：快照项目索引（project_by_id 下标表）与线性扫描逐项一致：
/// 本地新建（归档不入活跃表）/替换（改名/重排/归档切换）后查找结果与排序逐项一致。
#[test]
fn snapshot_project_lookup_matches_linear_scan_across_local_writes() {
    let mut snapshot = orbit_gpui::service::Snapshot::default();
    let assert_matches = |snapshot: &orbit_gpui::service::Snapshot| {
        for id in [3_i64, 5, 8, 13, 404] {
            let expected = snapshot
                .projects
                .iter()
                .find(|project| project.id == id)
                .map(|project| project.id);
            assert_eq!(
                snapshot.project(id).map(|project| project.id),
                expected,
                "Snapshot::project 必须与线性扫描逐项一致（id={id}）"
            );
        }
    };
    snapshot.insert_project_local(local_project(5, 0, 5.0));
    snapshot.insert_project_local(local_project(3, 0, 3.0));
    snapshot.insert_project_local(local_project(8, 1, 8.0));
    assert_matches(&snapshot);
    assert!(snapshot.project(8).is_none(), "归档项目不进活跃项目索引");
    assert!(snapshot.project(404).is_none());

    // 替换：同序改名后索引仍指向同一项目。
    let mut edited = snapshot.project(5).cloned().expect("project 5");
    edited.title = "改名后的项目".into();
    snapshot.update_project_local(edited);
    assert_eq!(
        snapshot.project(5).map(|project| project.title.as_str()),
        Some("改名后的项目")
    );
    assert_matches(&snapshot);

    // 替换：sort_order 前移触发重排（下标整体位移）后索引仍逐项一致。
    let mut moved = snapshot.project(3).cloned().expect("project 3");
    moved.sort_order = 99.0;
    snapshot.update_project_local(moved);
    assert_eq!(snapshot.projects.last().map(|p| p.id), Some(3));
    assert_matches(&snapshot);

    // 替换：归档切换后活跃表移除、归档表插入，索引不再命中。
    let mut archived = snapshot.project(5).cloned().expect("project 5");
    archived.is_archived = 1;
    snapshot.update_project_local(archived);
    assert!(snapshot.project(5).is_none());
    assert!(snapshot.archived_projects.iter().any(|p| p.id == 5));
    assert_matches(&snapshot);

    // 新建尾插：索引随插入顺序可取。
    snapshot.insert_project_local(local_project(13, 0, 13.0));
    assert_eq!(snapshot.project(13).map(|project| project.id), Some(13));
    assert_matches(&snapshot);
}

/// R89：Logbook 过滤单槽缓存与全表 `filter_logbook` 逐项一致；同键命中复用 Rc，
/// 快照代次/日界/范围/项目变更后自动失效并重算。
#[test]
fn logbook_filter_cache_matches_scan_and_reuses_hit() {
    use orbit_gpui::logic::{LogbookFilterCache, LogbookProject, LogbookRange, filter_logbook};

    let day = 86_400_000i64;
    let today_zero = logic::day_start(1_700_000_000_000);
    let make = |id: i64, done: i32, done_at: Option<i64>, project_id: Option<i64>| {
        orbit_core::models::business::TodoTaskListItem {
            id,
            title: format!("任务 {id}"),
            description: None,
            project_id,
            priority: 0,
            status: if done == 0 {
                "pending".into()
            } else {
                "done".into()
            },
            done,
            done_at,
            due_date: None,
            start_date: None,
            repeat_mode: 0,
            percent_done: 0.0,
            position: id as f64,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: today_zero - 100 * day,
            updated_at: done_at.unwrap_or(today_zero),
        }
    };
    let tasks = vec![
        make(1, 1, Some(today_zero + 12 * 3_600_000), Some(7)),
        make(2, 1, Some(today_zero - 3 * day + 9 * 3_600_000), Some(8)),
        make(3, 1, Some(today_zero - 20 * day), Some(7)),
        make(4, 0, None, Some(7)),
    ];

    let mut cache = LogbookFilterCache::default();
    let assert_matches = |cache: &mut LogbookFilterCache,
                          rev: u64,
                          today: i64,
                          range: LogbookRange,
                          project: LogbookProject,
                          label: &str|
     -> std::rc::Rc<Vec<usize>> {
        let expected = filter_logbook(&tasks, today, range, project);
        let actual = cache.get(rev, &tasks, today, range, project);
        assert_eq!(*actual, expected, "{label}：缓存结果必须与全表过滤逐项一致");
        actual
    };

    let first = assert_matches(
        &mut cache,
        1,
        today_zero,
        LogbookRange::Days7,
        LogbookProject::All,
        "初始 Days7/All",
    );
    assert_eq!(*first, vec![0, 1], "近 7 天应命中今天与 3 天前完成的两条");
    let hit = assert_matches(
        &mut cache,
        1,
        today_zero,
        LogbookRange::Days7,
        LogbookProject::All,
        "同键命中",
    );
    assert!(
        std::rc::Rc::ptr_eq(&first, &hit),
        "同键命中必须复用同一份 Rc（O(1) 零扫描）"
    );

    let wide = assert_matches(
        &mut cache,
        1,
        today_zero,
        LogbookRange::Days30,
        LogbookProject::All,
        "扩大范围 Days30",
    );
    assert_eq!(*wide, vec![0, 1, 2]);
    assert!(!std::rc::Rc::ptr_eq(&wide, &first));

    let scoped = assert_matches(
        &mut cache,
        1,
        today_zero,
        LogbookRange::Days30,
        LogbookProject::Project(8),
        "项目范围",
    );
    assert_eq!(*scoped, vec![1]);

    let next_day = assert_matches(
        &mut cache,
        1,
        today_zero + day,
        LogbookRange::Days7,
        LogbookProject::All,
        "跨日失效",
    );
    assert_eq!(*next_day, vec![0, 1]);

    let rev_changed = assert_matches(
        &mut cache,
        2,
        today_zero,
        LogbookRange::Days7,
        LogbookProject::All,
        "快照代次变化失效",
    );
    assert_eq!(*rev_changed, vec![0, 1]);
}
