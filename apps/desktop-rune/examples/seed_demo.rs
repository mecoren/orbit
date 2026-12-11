//! 开发夹具：向 `ORBIT_DATA_DIR`（或 `--dir`）的明文库写入演示任务。
//!
//! ```bash
//! cargo run --example seed_demo -- --dir D:/tmp/orbit-demo --count 40 --reset
//! ```
//!
//! 仅用于截图/交互验收与性能压测（`--count 20000`），不参与生产构建。

use std::path::PathBuf;

use chrono::{Local, TimeZone};
use orbit_core::api::business_api;
use orbit_core::db::lifecycle;
use orbit_core::db::pool::init_pool_unencrypted;
use orbit_core::models::business::{
    TodoProjectCreateInput, TodoTaskCreateInput, TodoTaskUpdateInput,
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut dir = std::env::var_os("ORBIT_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("D:/tmp/orbit-demo"));
    let mut count = 40usize;
    let mut reset = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--dir" => {
                if let Some(v) = args.get(i + 1) {
                    dir = PathBuf::from(v);
                }
                i += 2;
            }
            "--count" => {
                if let Some(v) = args.get(i + 1) {
                    count = v.parse().unwrap_or(40);
                }
                i += 2;
            }
            "--reset" => {
                reset = true;
                i += 1;
            }
            _ => i += 1,
        }
    }
    std::fs::create_dir_all(&dir).expect("create data dir");
    if reset {
        for name in [
            "orbit.db",
            "orbit.db-shm",
            "orbit.db-wal",
            "master_auth.json",
        ] {
            let _ = std::fs::remove_file(dir.join(name));
        }
    }
    let _ = orbit_core::context::set_device_id("rune-demo-device".to_string());

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");
    let count = rt.block_on(seed(dir, count));
    println!("SEED_OK tasks={count}");
}

async fn seed(dir: PathBuf, count: usize) -> i64 {
    let pool = init_pool_unencrypted(&lifecycle::db_path(&dir))
        .await
        .expect("open db");
    let existed = business_api::list_todo_projects(
        &pool,
        &orbit_core::models::business::ListFilter {
            page: 1,
            page_size: 500,
            ..Default::default()
        },
    )
    .await
    .map(|p| p.iter().any(|p| p.title == "工作"))
    .unwrap_or(false);

    let project_ids = if existed {
        Vec::new()
    } else {
        let mut ids = Vec::new();
        for (title, color) in [
            ("工作", "#3b82f6"),
            ("生活", "#22c55e"),
            ("学习", "#f59e0b"),
        ] {
            let project = business_api::create_todo_project(
                &pool,
                &TodoProjectCreateInput {
                    title: title.to_string(),
                    description: None,
                    hex_color: Some(color.to_string()),
                    sort_order: None,
                    parent_uuid: None,
                },
            )
            .await
            .expect("create project");
            ids.push(project.id);
        }
        ids
    };

    let today = local_midnight();
    let titles = [
        "整理本周会议纪要",
        "回复客户邮件",
        "跑步 5 公里",
        "阅读《设计数据密集型应用》",
        "修复列表滚动抖动",
        "准备周会演示",
        "给妈妈打电话",
        "梳理下季度 OKR",
        "学习 Rune 布局系统",
        "补充单元测试",
        "提交报销单",
        "清理桌面与下载目录",
    ];
    let mut created = 0i64;
    let mut first_task: Option<i64> = None;
    for i in 0..count {
        let title = format!("{} · {}", titles[i % titles.len()], i + 1);
        let due = match i % 6 {
            0 => Some(today + 18 * 3_600_000),
            1 => Some(today + 86_400_000 + 18 * 3_600_000),
            2 => Some(today - 86_400_000 + 18 * 3_600_000),
            3 => Some(today + 3 * 86_400_000 + 18 * 3_600_000),
            4 => Some(today + 10 * 86_400_000 + 18 * 3_600_000),
            _ => None,
        };
        let priority = (i % 6) as i32;
        let project = if project_ids.is_empty() {
            None
        } else {
            Some(project_ids[i % project_ids.len()])
        };
        let task = business_api::create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title,
                description: if i % 4 == 0 {
                    Some(
                        "## 背景\n演示用描述：支持 **粗体**、*斜体*、`行内代码` 与 ~~删除线~~。\n\n- 列表项一\n- [x] 已完成项\n\n> 引用一段说明\n\n```rust\nlet done = true;\n```\n\n---\n[链接](https://example.com)"
                            .to_string(),
                    )
                } else {
                    None
                },
                project_id: project,
                priority: Some(priority),
                due_date: due,
                ..Default::default()
            },
        )
        .await
        .expect("create task");
        if i % 5 == 0 {
            let _ = business_api::update_todo_task(
                &pool,
                task.id,
                &TodoTaskUpdateInput {
                    is_favorite: Some(1),
                    ..empty_update()
                },
            )
            .await;
        }
        if i % 7 == 0 {
            let _ = business_api::update_todo_task(
                &pool,
                task.id,
                &TodoTaskUpdateInput {
                    my_day_date: Some(Some(today)),
                    ..empty_update()
                },
            )
            .await;
        }
        if i % 9 == 0 {
            let _ = orbit_core::api::todo_api::complete_todo_task(&pool, task.id).await;
        }
        first_task.get_or_insert(task.id);
        created += 1;
    }

    // 演示标签 / 模板 / 保存筛选器（截图与目检用；已有则跳过）。
    let has_labels = business_api::list_todo_labels(
        &pool,
        &orbit_core::models::business::ListFilter {
            page: 1,
            page_size: 500,
            ..Default::default()
        },
    )
    .await
    .map(|labels| !labels.is_empty())
    .unwrap_or(false);
    if !has_labels {
        for (title, color) in [
            ("工作", "#3B82F6"),
            ("生活", "#F59E0B"),
            ("紧急", "#EF4444"),
            ("学习", "#8B5CF6"),
        ] {
            let _ = business_api::create_todo_label(
                &pool,
                &orbit_core::models::business::TodoLabelCreateInput {
                    title: title.to_string(),
                    hex_color: Some(color.to_string()),
                },
            )
            .await;
        }
    }
    let has_templates = orbit_core::api::template_api::list_templates(&pool)
        .await
        .map(|items| !items.is_empty())
        .unwrap_or(false);
    if !has_templates {
        let _ = orbit_core::api::template_api::create_template(
            &pool,
            &orbit_core::models::business::TodoTemplateCreateInput {
                name: "周报".to_string(),
                payload: r#"{"title":"写周报","notes":"整理本周进展","priority":2,"due_offset_days":1,"subtasks":["汇总进展","列出风险"]}"#.to_string(),
                sort_order: None,
            },
        )
        .await;
    }
    let has_filters = orbit_core::api::saved_filter_api::list_saved_filters(&pool)
        .await
        .map(|items| !items.is_empty())
        .unwrap_or(false);
    if !has_filters {
        for (name, conditions) in [
            ("高优先级", r#"{"priority_min":3}"#),
            ("7 天内到期", r#"{"due_within_days":7}"#),
            ("仅收藏", r#"{"favorite_only":true}"#),
        ] {
            let _ = orbit_core::api::saved_filter_api::create_saved_filter(
                &pool,
                &orbit_core::models::business::TodoSavedFilterCreateInput {
                    name: name.to_string(),
                    conditions: conditions.to_string(),
                    sort_order: None,
                },
            )
            .await;
        }
    }

    // 首条任务补详情演示数据（标签/子任务/评论/提醒），供截图与目检。
    if let Some(task_id) = first_task {
        if let Ok(label) = business_api::create_todo_label(
            &pool,
            &orbit_core::models::business::TodoLabelCreateInput {
                title: "重点".to_string(),
                hex_color: Some("#ef4444".to_string()),
            },
        )
        .await
        {
            let _ = business_api::create_todo_task_label(
                &pool,
                &orbit_core::models::business::TodoTaskLabelCreateInput {
                    task_id,
                    label_id: label.id,
                },
            )
            .await;
        }
        for (idx, title) in ["确认议程", "预约会议室", "整理数据"].iter().enumerate() {
            if let Ok(subtask) = business_api::create_todo_subtask(
                &pool,
                &orbit_core::models::business::TodoSubtaskCreateInput {
                    task_id,
                    title: (*title).to_string(),
                    position: Some(idx as f64),
                    parent_uuid: None,
                },
            )
            .await
                && idx == 0
            {
                let _ =
                    orbit_core::api::todo_api::toggle_todo_subtask_done(&pool, subtask.id, true)
                        .await;
            }
        }
        let _ = business_api::create_todo_comment(
            &pool,
            &orbit_core::models::business::TodoCommentCreateInput {
                task_id,
                content: "记得附上上周的完成数据。".to_string(),
            },
        )
        .await;
        let _ = business_api::create_todo_reminder(
            &pool,
            &orbit_core::models::business::TodoReminderCreateInput {
                task_id,
                remind_at: today + 2 * 3_600_000,
                is_constant: 0,
                constant_interval_ms: 300_000,
            },
        )
        .await;
    }
    created
}

fn local_midnight() -> i64 {
    let now = Local::now();
    let midnight = now.date_naive().and_hms_opt(0, 0, 0).unwrap_or_default();
    Local
        .from_local_datetime(&midnight)
        .single()
        .map(|d| d.timestamp_millis())
        .unwrap_or_else(|| now.timestamp_millis() - now.timestamp_millis().rem_euclid(86_400_000))
}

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
