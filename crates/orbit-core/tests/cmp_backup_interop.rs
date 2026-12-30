//! CMP ↔ core `.orfullsync` 互通回归：Rust core 直接导入 CMP 导出的 OFS2 v2 备份。
//!
//! 夹具 `fixtures/cross-shell/cmp_core_v2_backup.orfullsync` 由 CMP 端
//! `CoreBackupFixtureTest` 生成并保持确定性；`core_v2_backup.orfullsync` 为反向夹具。

use base64::Engine as _;
use chrono::{Datelike, Timelike};
use orbit_core::api::full_sync_backup_v2_api::{import_v2_bytes, peek_v2_meta};
use sqlx::SqlitePool;

const PASSWORD: &str = "fixture-pass-123";

fn fixture(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/cross-shell")
        .join(format!("{name}.orfullsync.b64"));
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("读取夹具失败 {}: {e}", path.display()));
    base64::engine::general_purpose::STANDARD
        .decode(text.trim())
        .expect("夹具 base64 解码失败")
}

async fn setup_db() -> SqlitePool {
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    sqlx::migrate!("./src/db/migrations")
        .run(&pool)
        .await
        .unwrap();
    pool
}

#[tokio::test]
async fn cmp_exported_ofs2_backup_imports_into_core() {
    let bytes = fixture("cmp_core_v2_backup");
    assert!(orbit_core::api::full_sync_backup_v2_api::is_v2_backup(
        &bytes
    ));

    let meta = peek_v2_meta(&bytes, PASSWORD).expect("peek CMP OFS2 失败");
    assert_eq!(meta.manifest.schema_version, 3);
    assert_eq!(meta.manifest.device_id, "cmp-device");
    assert_eq!(meta.manifest.table_counts.get("todo_projects"), Some(&1));
    assert_eq!(meta.manifest.table_counts.get("todo_tasks"), Some(&2));
    assert_eq!(meta.manifest.table_counts.get("todo_subtasks"), Some(&1));
    assert_eq!(meta.manifest.table_counts.get("todo_labels"), Some(&1));
    assert_eq!(meta.manifest.table_counts.get("todo_task_labels"), Some(&1));
    assert_eq!(meta.manifest.table_counts.get("todo_comments"), Some(&1));
    assert_eq!(meta.manifest.table_counts.get("todo_reminders"), Some(&1));
    assert_eq!(
        meta.manifest.table_counts.get("todo_saved_filters"),
        Some(&1)
    );
    assert_eq!(meta.manifest.table_counts.get("todo_templates"), Some(&1));

    let pool = setup_db().await;
    let result = import_v2_bytes(&pool, &bytes, PASSWORD, true)
        .await
        .expect("core 导入 CMP OFS2 失败");
    assert_eq!(result.error_count, 0, "{:?}", result.errors);

    let (title, desc, project_id, priority, status, favorite): (String, Option<String>, Option<i64>, i64, String, i64) =
        sqlx::query_as(
            "SELECT title, description, project_id, priority, status, is_favorite FROM todo_tasks WHERE id = 20",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(title, "来自 CMP");
    assert_eq!(desc.as_deref(), Some("CMP 描述"));
    assert_eq!(project_id, Some(10));
    assert_eq!(priority, 4);
    assert_eq!(status, "pending");
    assert_eq!(favorite, 1);

    let (due_ms, start_ms, repeat_mode, repeat_after, repeat_weekdays, repeat_end_type, repeat_end_param, duration):
        (Option<i64>, Option<i64>, i64, i64, i64, i64, i64, Option<i64>) = sqlx::query_as(
            "SELECT due_date, start_date, repeat_mode, repeat_after, repeat_weekdays, repeat_end_type, repeat_end_param, duration_minutes FROM todo_tasks WHERE id = 20",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
    let due = chrono::DateTime::from_timestamp_millis(due_ms.unwrap())
        .unwrap()
        .with_timezone(&chrono::Local);
    assert_eq!((due.hour(), due.minute()), (18, 0));
    assert_eq!(due.date_naive().num_days_from_ce() - 719_163, 18_900);
    let start = chrono::DateTime::from_timestamp_millis(start_ms.unwrap())
        .unwrap()
        .with_timezone(&chrono::Local);
    assert_eq!((start.hour(), start.minute()), (9, 0));
    assert_eq!(start.date_naive().num_days_from_ce() - 719_163, 18_901);
    assert_eq!(repeat_mode, 2);
    assert_eq!(repeat_after, 2);
    assert_eq!(repeat_weekdays, 5);
    assert_eq!(repeat_end_type, 1);
    let end = chrono::DateTime::from_timestamp_millis(repeat_end_param)
        .unwrap()
        .with_timezone(&chrono::Local);
    assert_eq!(end.date_naive().num_days_from_ce() - 719_163, 18_930);
    assert_eq!(duration, Some(45));

    let (proj_title, proj_color, review_days): (String, String, Option<i64>) = sqlx::query_as(
        "SELECT title, hex_color, review_interval_days FROM todo_projects WHERE id = 10",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(proj_title, "CMP 项目");
    assert_eq!(proj_color, "#123456");
    assert_eq!(review_days, Some(7));

    let (sub_task, sub_title, sub_done): (i64, String, i64) =
        sqlx::query_as("SELECT task_id, title, done FROM todo_subtasks WHERE task_id = 20 AND title = 'CMP 子任务'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        (sub_task, sub_title.as_str(), sub_done),
        (20, "CMP 子任务", 1)
    );

    let (tl_task, tl_label): (i64, i64) = sqlx::query_as(
        "SELECT task_id, label_id FROM todo_task_labels WHERE task_id = 20 AND label_id = 40",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((tl_task, tl_label), (20, 40));

    let comment: (i64, String) = sqlx::query_as(
        "SELECT task_id, content FROM todo_comments WHERE task_id = 20 AND content = 'CMP 评论'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(comment, (20, "CMP 评论".to_string()));

    let reminder: (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT task_id, remind_at, is_constant, constant_interval_ms FROM todo_reminders WHERE task_id = 20 AND remind_at = 1800000000000",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(reminder, (20, 1_800_000_000_000, 1, 600_000));

    let (rel_task, rel_other, rel_type): (i64, i64, String) = sqlx::query_as(
        "SELECT task_id, other_task_id, relation_type FROM todo_task_relations WHERE task_id = 20 AND other_task_id = 21",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((rel_task, rel_other, rel_type.as_str()), (20, 21, "blocks"));

    let (filter_name, conditions): (String, String) =
        sqlx::query_as("SELECT name, conditions FROM todo_saved_filters WHERE id = 80")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(filter_name, "CMP 筛选");
    let cond: serde_json::Value = serde_json::from_str(&conditions).unwrap();
    assert_eq!(cond["status"], "pending");
    assert_eq!(cond["priority_min"], 3);
    assert_eq!(cond["project_ids"], serde_json::json!([10]));
    assert_eq!(cond["label_ids"], serde_json::json!([40]));
    assert_eq!(cond["due_within_days"], 7);
    assert_eq!(cond["favorite_only"], true);
    assert_eq!(cond["has_reminder"], true);

    let (tpl_name, payload): (String, String) =
        sqlx::query_as("SELECT name, payload FROM todo_templates WHERE id = 90")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(tpl_name, "CMP 模板");
    let payload: serde_json::Value = serde_json::from_str(&payload).unwrap();
    assert_eq!(payload["title"], "模板标题");
    assert_eq!(payload["notes"], "模板备注");
    assert_eq!(payload["priority"], 2);
    assert_eq!(payload["due_offset_days"], 3);
    assert_eq!(payload["subtasks"], serde_json::json!(["步骤1", "步骤2"]));
}

#[tokio::test]
async fn core_exported_fixture_roundtrips_through_core() {
    let bytes = fixture("core_v2_backup");
    let pool = setup_db().await;
    // 固定夹具 schema_version=3，而当前迁移已到 0004（仅新增复合索引、不改列）。
    // 显式允许跨该纯索引版本导入，以继续验证跨壳字段/记录互通契约。
    let result = import_v2_bytes(&pool, &bytes, PASSWORD, true)
        .await
        .expect("core 自身夹具导入失败");
    assert_eq!(result.error_count, 0);
    let title: String = sqlx::query_scalar("SELECT title FROM todo_tasks WHERE id = 20")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(title, "来自 Flutter");
    let cloud: String = sqlx::query_scalar("SELECT title FROM todo_projects WHERE id = 10")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(cloud, "核心项目");
}
