//! GPUI 主路径工作流回归（无 WebDriver）：真实临时库 + `service.rs` 包装层。
//!
//! 覆盖 docs/22 P1-4/P1-6 登记的三条桌面主路径：
//! 1. 任务全生命周期：创建 → 完成 → 取消完成 → 删除 → 恢复 → 彻底删除；
//! 2. 同步配置：保存 → 读取 → 空密码/空令牌沿用已存凭据；
//! 3. 全量备份：导出 → 改动库 → 导入恢复（数据回到备份时点）。
//!
//! 口径与 Tauri Playwright 冒烟/Rune workflow 用例一致：走壳层 `service::*`
//! 与 `load_snapshot` 真值收敛，不依赖渲染窗口或交互桌面。

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use orbit_core::db::lifecycle;
use orbit_core::db::pool::init_pool_unencrypted;
use orbit_core::models::sync_config::SyncConfigSaveInput;
use orbit_core::sync_crypto::SyncCryptoService;
use orbit_gpui::service;
use sqlx::SqlitePool;
use tokio::runtime::Runtime;

/// 测试临时目录：Drop 时清理，避免失败路径残留夹具。
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "orbit-gpui-workflow-{tag}-{}-{nanos}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create workflow temp dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn runtime() -> Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime")
}

async fn open_plaintext(dir: &TempDir) -> SqlitePool {
    let db = lifecycle::db_path(dir.path());
    init_pool_unencrypted(&db)
        .await
        .expect("init plaintext pool")
}

fn find_task_id(snapshot: &service::Snapshot, title: &str) -> i64 {
    snapshot
        .tasks
        .iter()
        .find(|task| task.title == title)
        .unwrap_or_else(|| panic!("快照缺少任务：{title}"))
        .id
}

/// 主路径 1：创建 → 完成 → 取消完成 → 软删 → 回收站恢复 → 删除 → 彻底删除。
#[test]
fn workflow_create_complete_trash_restore_purge() {
    let dir = TempDir::new("lifecycle");
    let rt = runtime();
    rt.block_on(async {
        let pool = open_plaintext(&dir).await;
        let due = service::local_today_zero() + 3_600_000;

        service::create_task(&pool, "流程-完成".to_string(), None, Some(due), Some(2))
            .await
            .expect("create completed candidate");
        service::create_task(&pool, "流程-删除".to_string(), None, None, None)
            .await
            .expect("create trash candidate");

        let snapshot = service::load_snapshot(&pool).await.expect("snapshot");
        assert_eq!((snapshot.all, snapshot.undone, snapshot.done), (2, 2, 0));
        let completed_id = find_task_id(&snapshot, "流程-完成");
        let trashed_id = find_task_id(&snapshot, "流程-删除");

        // 完成：普通任务不派生下一期，快照计数与行状态同步收敛。
        let result = service::complete_task(&pool, completed_id)
            .await
            .expect("complete task");
        assert!(result.next_instance.is_none(), "普通任务不应派生下一期");
        assert_eq!(result.task.done, 1);
        let snapshot = service::load_snapshot(&pool).await.expect("snapshot");
        assert_eq!((snapshot.all, snapshot.undone, snapshot.done), (2, 1, 1));
        let completed = snapshot
            .tasks
            .iter()
            .find(|task| task.id == completed_id)
            .expect("completed row");
        assert_eq!(completed.done, 1);
        assert!(completed.done_at.is_some());

        // 取消完成：回到未完成，done_at 清空。
        service::uncomplete_task(&pool, completed_id)
            .await
            .expect("uncomplete task");
        let snapshot = service::load_snapshot(&pool).await.expect("snapshot");
        assert_eq!((snapshot.all, snapshot.undone, snapshot.done), (2, 2, 0));
        let restored_pending = snapshot
            .tasks
            .iter()
            .find(|task| task.id == completed_id)
            .expect("pending row");
        assert_eq!(restored_pending.done, 0);
        assert!(restored_pending.done_at.is_none());

        // 软删：列表摘行、回收站可见。
        service::delete_task(&pool, trashed_id)
            .await
            .expect("soft delete");
        let snapshot = service::load_snapshot(&pool).await.expect("snapshot");
        assert_eq!(snapshot.all, 1, "软删任务应从列表摘除");
        let trash = service::load_trash(&pool).await.expect("trash");
        assert_eq!(
            trash.iter().map(|task| task.id).collect::<Vec<_>>(),
            vec![trashed_id]
        );

        // 恢复：从回收站回到列表。
        service::restore_task(&pool, trashed_id)
            .await
            .expect("restore");
        let snapshot = service::load_snapshot(&pool).await.expect("snapshot");
        assert_eq!(snapshot.all, 2);
        assert!(snapshot.tasks.iter().any(|task| task.id == trashed_id));

        // 再次删除并彻底清除：回收站清空、列表只剩另一条。
        service::delete_task(&pool, trashed_id)
            .await
            .expect("soft delete again");
        service::purge_task(&pool, trashed_id).await.expect("purge");
        assert!(
            service::load_trash(&pool).await.expect("trash").is_empty(),
            "彻底删除后回收站应为空"
        );
        let snapshot = service::load_snapshot(&pool).await.expect("snapshot");
        assert_eq!(snapshot.all, 1);
        assert_eq!(snapshot.tasks[0].id, completed_id);

        pool.close().await;
    });
}

/// 主路径 2：同步配置保存/读取；空凭据字段沿用既有记录（设置页留空语义）。
#[test]
fn workflow_sync_config_roundtrip_preserves_credentials() {
    let dir = TempDir::new("sync-config");
    let rt = runtime();
    rt.block_on(async {
        let pool = open_plaintext(&dir).await;
        let input = |endpoint: &str| SyncConfigSaveInput {
            id: None,
            protocol: "webdav".to_string(),
            endpoint: endpoint.to_string(),
            bucket: String::new(),
            region: String::new(),
            path: "/orbit".to_string(),
            device_id: "workflow-device".to_string(),
            credential: "workflow-secret".to_string(),
            encryption_key_id: String::new(),
            merge_strategy: "lww".to_string(),
            sync_mode: "incremental".to_string(),
            max_update_age_hours: 0,
            is_encrypted: 1,
            is_active: 1,
            is_auto_sync: 0,
            sync_interval: 0,
            sync_on_change: 0,
            concurrent_reqs: 4,
            timeout: 30,
            skip_tls_verify: 0,
            session_token: "workflow-session".to_string(),
            targets: "[]".to_string(),
            local_path: None,
            schedule_type: "manual".to_string(),
            schedule_time: None,
            schedule_weekday: None,
            sync_scope: "all".to_string(),
            full_sync_interval: 0,
            history_keep_count: 20,
            notify_progress: 1,
        };

        let saved = service::save_sync_config(&pool, input("https://dav.example.com"))
            .await
            .expect("save sync config");
        assert!(saved.id > 0);
        assert_eq!(saved.credential, "workflow-secret");
        let active = service::sync_config_record(&pool)
            .await
            .expect("read sync config")
            .expect("active config exists");
        assert_eq!(active.endpoint, "https://dav.example.com");
        assert_eq!(active.session_token, "workflow-session");

        // 设置页留空密码/令牌保存：沿用既有凭据，只更新其它字段。
        let mut update = input("https://dav2.example.com");
        update.credential.clear();
        update.session_token.clear();
        let updated = service::save_sync_config(&pool, update)
            .await
            .expect("update sync config");
        assert_eq!(updated.id, saved.id, "应更新既有激活配置而非新建");
        assert_eq!(updated.endpoint, "https://dav2.example.com");
        assert_eq!(updated.credential, "workflow-secret");
        assert_eq!(updated.session_token, "workflow-session");
        assert_eq!(
            service::sync_config_record(&pool)
                .await
                .expect("read updated")
                .expect("active config")
                .endpoint,
            "https://dav2.example.com"
        );

        pool.close().await;
    });
}

/// 主路径 3：设置同步密码 → 导出全量备份 → 改动库 → 导入恢复回到备份时点。
#[test]
fn workflow_backup_export_and_restore_roundtrip() {
    let dir = TempDir::new("backup");
    let rt = runtime();
    rt.block_on(async {
        let pool = open_plaintext(&dir).await;
        service::create_task(
            &pool,
            "备份-保留".to_string(),
            None,
            Some(service::local_today_zero() + 3_600_000),
            Some(1),
        )
        .await
        .expect("seed backup task 1");
        service::create_task(&pool, "备份-第二".to_string(), None, None, None)
            .await
            .expect("seed backup task 2");

        let crypto = SyncCryptoService::new(dir.path());
        service::sync_crypto_init(&crypto, "workflow-backup-pw").expect("init sync crypto");
        assert_eq!(service::sync_crypto_status(&crypto), (true, true));

        let export = service::backup_export(&pool, dir.path(), &crypto, false)
            .await
            .expect("export backup");
        let path = export.local_path.clone().expect("本地备份路径");
        let size = export.file_size;
        assert!(export.local_error.is_none() && size > 0);
        let backup_path = PathBuf::from(&path);
        assert!(backup_path.exists(), "备份文件应落盘：{path}");
        let listed = service::backup_list(dir.path())
            .await
            .expect("list backups");
        assert!(!listed.is_empty(), "备份列表应包含刚导出的文件");

        // 改动库：删一条、加一条，再导入备份应完整回到备份时点。
        let snapshot = service::load_snapshot(&pool).await.expect("snapshot");
        let keep_id = find_task_id(&snapshot, "备份-保留");
        service::delete_task(&pool, keep_id)
            .await
            .expect("mutate delete");
        service::create_task(&pool, "备份-脏数据".to_string(), None, None, None)
            .await
            .expect("mutate create");
        assert_eq!(service::load_snapshot(&pool).await.expect("mutated").all, 2);

        let (success, errors) = service::backup_import(&pool, &crypto, &backup_path, false)
            .await
            .expect("import backup");
        assert!(success > 0, "导入应至少成功恢复一张表");
        assert_eq!(errors, 0, "导入不应有失败表");

        let restored = service::load_snapshot(&pool).await.expect("restored");
        let titles: Vec<&str> = restored
            .tasks
            .iter()
            .map(|task| task.title.as_str())
            .collect();
        assert_eq!(restored.all, 2, "恢复后任务数应回到备份时点");
        assert!(titles.contains(&"备份-保留"));
        assert!(titles.contains(&"备份-第二"));
        assert!(!titles.contains(&"备份-脏数据"), "备份后的脏数据应被覆盖");

        pool.close().await;
    });
}

/// 本地增量补丁 ↔ 全新 `load_snapshot` 的逐字段等价（写路径零整快照重载的正确性护栏）。
#[test]
fn local_snapshot_patches_match_full_reload() {
    use orbit_core::api::dev_seed_api::{DevSeedPlan, seed_demo_data};
    use orbit_core::models::business::TodoTaskListItem;
    use orbit_gpui::service::Snapshot;

    fn compare_task(a: &TodoTaskListItem, b: &TodoTaskListItem, stage: &str) {
        assert_eq!(a.id, b.id, "{stage}: id");
        assert_eq!(a.title, b.title, "{stage}: title");
        assert_eq!(a.description, b.description, "{stage}: description");
        assert_eq!(a.project_id, b.project_id, "{stage}: project_id");
        assert_eq!(a.priority, b.priority, "{stage}: priority");
        assert_eq!(a.status, b.status, "{stage}: status");
        assert_eq!(a.done, b.done, "{stage}: done");
        assert_eq!(a.done_at, b.done_at, "{stage}: done_at");
        assert_eq!(a.due_date, b.due_date, "{stage}: due_date");
        assert_eq!(a.start_date, b.start_date, "{stage}: start_date");
        assert_eq!(a.repeat_mode, b.repeat_mode, "{stage}: repeat_mode");
        assert_eq!(a.percent_done, b.percent_done, "{stage}: percent_done");
        assert_eq!(a.position, b.position, "{stage}: position");
        assert_eq!(a.is_favorite, b.is_favorite, "{stage}: is_favorite");
        assert_eq!(a.my_day_date, b.my_day_date, "{stage}: my_day_date");
        assert_eq!(
            a.duration_minutes, b.duration_minutes,
            "{stage}: duration_minutes"
        );
        assert_eq!(a.is_deleted, b.is_deleted, "{stage}: is_deleted");
        assert_eq!(a.created_at, b.created_at, "{stage}: created_at");
        assert_eq!(a.updated_at, b.updated_at, "{stage}: updated_at");
    }

    fn assert_equivalent(local: &Snapshot, truth: &Snapshot, stage: &str) {
        assert_eq!(
            (
                local.all,
                local.undone,
                local.done,
                local.today,
                local.week,
                local.favorite
            ),
            (
                truth.all,
                truth.undone,
                truth.done,
                truth.today,
                truth.week,
                truth.favorite
            ),
            "{stage}: counts"
        );
        assert_eq!(
            local.project_undone, truth.project_undone,
            "{stage}: project_undone"
        );
        assert_eq!(
            local.ungrouped_undone, truth.ungrouped_undone,
            "{stage}: ungrouped_undone"
        );
        assert_eq!(
            local.next_overdue_ms, truth.next_overdue_ms,
            "{stage}: next_overdue_ms"
        );
        assert_eq!(
            local.tasks_truncated, truth.tasks_truncated,
            "{stage}: truncated"
        );

        let mut local_tasks: Vec<&TodoTaskListItem> = local.tasks.iter().collect();
        let mut truth_tasks: Vec<&TodoTaskListItem> = truth.tasks.iter().collect();
        local_tasks.sort_by_key(|task| task.id);
        truth_tasks.sort_by_key(|task| task.id);
        assert_eq!(local_tasks.len(), truth_tasks.len(), "{stage}: task count");
        for (a, b) in local_tasks.iter().zip(truth_tasks.iter()) {
            compare_task(a, b, stage);
        }
        assert_eq!(
            local.task_by_id.len(),
            local.tasks.len(),
            "{stage}: id index size"
        );
        for (index, task) in local.tasks.iter().enumerate() {
            assert_eq!(
                local.task_by_id.get(&task.id).copied(),
                Some(index),
                "{stage}: id index mismatch for {}",
                task.id
            );
        }

        assert_eq!(
            local.task_primary_label, truth.task_primary_label,
            "{stage}: primary labels"
        );
        assert_eq!(
            local.task_label_index, truth.task_label_index,
            "{stage}: label index"
        );
        // 标签反查索引：快照任务顺序本地补丁与 DB reload 可以不同，语义按标签命中的
        // 任务 id 集合对拍；同时守住本地索引自身的升序与双向一致性不变量。
        for (label_id, indices) in &local.label_task_index {
            assert!(
                indices.windows(2).all(|pair| pair[0] < pair[1]),
                "{stage}: reverse label index order for {label_id}"
            );
            for &index in indices {
                let task_id = local.tasks[index].id;
                assert!(
                    local
                        .task_label_index
                        .get(&task_id)
                        .is_some_and(|ids| ids.contains(label_id)),
                    "{stage}: reverse label index dangling entry"
                );
            }
        }
        for (task_id, label_ids) in &local.task_label_index {
            let index = local.task_by_id[task_id];
            for label_id in label_ids {
                assert!(
                    local
                        .label_task_index
                        .get(label_id)
                        .is_some_and(|indices| indices.binary_search(&index).is_ok()),
                    "{stage}: label index missing reverse entry"
                );
            }
        }
        let label_ids: std::collections::BTreeSet<i64> = local
            .labels
            .iter()
            .map(|label| label.id)
            .chain(truth.labels.iter().map(|label| label.id))
            .collect();
        for label_id in label_ids {
            let local_ids: std::collections::BTreeSet<i64> = local
                .label_task_indices(label_id)
                .iter()
                .filter_map(|index| local.tasks.get(*index).map(|task| task.id))
                .collect();
            let truth_ids: std::collections::BTreeSet<i64> = truth
                .label_task_indices(label_id)
                .iter()
                .filter_map(|index| truth.tasks.get(*index).map(|task| task.id))
                .collect();
            assert_eq!(
                local_ids, truth_ids,
                "{stage}: reverse label ids for {label_id}"
            );
        }
        // 项目反查索引：升序 + 与任务 project_id 双向一致 + 全覆盖 + 按项目命中的 id 集合对拍。
        for (project_id, indices) in &local.project_task_index {
            assert!(
                !indices.is_empty(),
                "{stage}: empty reverse project index entry for {project_id}"
            );
            assert!(
                indices.windows(2).all(|pair| pair[0] < pair[1]),
                "{stage}: reverse project index order for {project_id}"
            );
            for &index in indices {
                assert_eq!(
                    local.tasks[index].project_id,
                    Some(*project_id),
                    "{stage}: reverse project index points at wrong project"
                );
            }
        }
        assert!(
            local
                .ungrouped_task_index
                .windows(2)
                .all(|pair| pair[0] < pair[1]),
            "{stage}: ungrouped index order"
        );
        let covered: usize = local
            .project_task_index
            .values()
            .map(Vec::len)
            .sum::<usize>()
            + local.ungrouped_task_index.len();
        assert_eq!(
            covered,
            local.tasks.len(),
            "{stage}: project index coverage"
        );
        for (index, task) in local.tasks.iter().enumerate() {
            match task.project_id {
                Some(project_id) => assert!(
                    local
                        .project_task_indices(project_id)
                        .binary_search(&index)
                        .is_ok(),
                    "{stage}: project index missing task {project_id}"
                ),
                None => assert!(
                    local.ungrouped_task_indices().binary_search(&index).is_ok(),
                    "{stage}: ungrouped index missing entry"
                ),
            }
        }
        let project_keys: std::collections::BTreeSet<Option<i64>> =
            local.tasks.iter().map(|task| task.project_id).collect();
        for key in project_keys {
            let ids_of = |snapshot: &Snapshot| -> std::collections::BTreeSet<i64> {
                let indices: &[usize] = match key {
                    Some(project_id) => snapshot.project_task_indices(project_id),
                    None => snapshot.ungrouped_task_indices(),
                };
                indices
                    .iter()
                    .filter_map(|index| snapshot.tasks.get(*index).map(|task| task.id))
                    .collect()
            };
            assert_eq!(
                ids_of(local),
                ids_of(truth),
                "{stage}: reverse project ids for {key:?}"
            );
        }
        assert_eq!(
            local.reminder_task_ids, truth.reminder_task_ids,
            "{stage}: reminder ids"
        );
        assert_eq!(
            local.attachment_task_ids, truth.attachment_task_ids,
            "{stage}: attachment ids"
        );
        assert_eq!(
            local.open_subtask_task_ids, truth.open_subtask_task_ids,
            "{stage}: subtask ids"
        );
        assert_eq!(
            local.relation_task_ids, truth.relation_task_ids,
            "{stage}: relation ids"
        );
        assert_eq!(
            local.task_reminders.len(),
            truth.task_reminders.len(),
            "{stage}: reminder map"
        );
        for (task_id, rows) in &local.task_reminders {
            let mut local_rows: Vec<(i64, i64)> =
                rows.iter().map(|row| (row.id, row.remind_at)).collect();
            local_rows.sort_unstable();
            let mut truth_rows: Vec<(i64, i64)> = truth
                .task_reminders
                .get(task_id)
                .map(|rows| rows.iter().map(|row| (row.id, row.remind_at)).collect())
                .unwrap_or_default();
            truth_rows.sort_unstable();
            assert_eq!(local_rows, truth_rows, "{stage}: reminders for {task_id}");
        }
        assert_eq!(
            serde_json::to_value(&local.projects).unwrap(),
            serde_json::to_value(&truth.projects).unwrap(),
            "{stage}: projects"
        );
        assert_eq!(
            serde_json::to_value(&local.archived_projects).unwrap(),
            serde_json::to_value(&truth.archived_projects).unwrap(),
            "{stage}: archived_projects"
        );
        assert_eq!(
            serde_json::to_value(&local.labels).unwrap(),
            serde_json::to_value(&truth.labels).unwrap(),
            "{stage}: labels"
        );
        assert_eq!(
            serde_json::to_value(&local.templates).unwrap(),
            serde_json::to_value(&truth.templates).unwrap(),
            "{stage}: templates"
        );
        assert_eq!(
            serde_json::to_value(&local.saved_filters).unwrap(),
            serde_json::to_value(&truth.saved_filters).unwrap(),
            "{stage}: saved_filters"
        );
        assert_eq!(local.holidays, truth.holidays, "{stage}: holidays");
        for query in ["QP", "报告", "整理", "本地补丁", "001"] {
            let matched_ids = |snapshot: &Snapshot| -> Option<Vec<i64>> {
                let mut ids: Vec<i64> = snapshot
                    .search_index()
                    .matching_indices(&snapshot.tasks, query)?
                    .into_iter()
                    .map(|index| snapshot.tasks[index].id)
                    .collect();
                ids.sort_unstable();
                Some(ids)
            };
            assert_eq!(
                matched_ids(local),
                matched_ids(truth),
                "{stage}: search index mismatch for {query}"
            );
        }
    }

    let dir = TempDir::new("local-patch");
    let rt = runtime();
    rt.block_on(async {
        let pool = open_plaintext(&dir).await;
        seed_demo_data(&pool, &DevSeedPlan { tasks: 400 })
            .await
            .expect("seed demo data");
        let mut local = service::load_snapshot(&pool)
            .await
            .expect("initial snapshot");
        let now = chrono::Local::now().timestamp_millis();
        let label_id = local.labels.first().expect("seed label").id;
        let project_id = local.projects.first().map(|project| project.id);
        let due = service::local_today_zero() + 2 * 86_400_000;

        // 1) 快速添加等价：创建任务 + 挂标签 + 建提醒 → 本地插入。
        let created = service::create_task_full(
            &pool,
            "本地补丁-新建".to_string(),
            project_id,
            Some(due),
            None,
            Some(2),
            Some(45),
            None,
            None,
            false,
        )
        .await
        .expect("create task");
        let created_id = created.id;
        service::attach_label(&pool, created_id, label_id)
            .await
            .expect("attach label");
        let reminder_id = service::create_reminder(&pool, created_id, due)
            .await
            .expect("create reminder");
        local.insert_task_local(
            service::task_list_item(&created),
            &[label_id],
            Some((reminder_id, due)),
            now,
        );
        let truth = service::load_snapshot(&pool)
            .await
            .expect("snapshot after create");
        assert_equivalent(&local, &truth, "after local create");

        // 2) 标签挂/卸本地投影。
        let existing_id = truth
            .tasks
            .iter()
            .find(|task| task.id != created_id && !local.task_label_index.contains_key(&task.id))
            .expect("seed task without label")
            .id;
        service::toggle_task_label(&pool, existing_id, label_id, false)
            .await
            .expect("attach existing label");
        local.attach_label_local(existing_id, label_id);
        let truth = service::load_snapshot(&pool)
            .await
            .expect("snapshot after attach");
        assert_equivalent(&local, &truth, "after local attach label");
        service::toggle_task_label(&pool, existing_id, label_id, true)
            .await
            .expect("detach existing label");
        local.detach_label_local(existing_id, label_id);
        let truth = service::load_snapshot(&pool)
            .await
            .expect("snapshot after detach");
        assert_equivalent(&local, &truth, "after local detach label");

        // 3) 已有任务新增提醒。
        let remind_at = now + 123_456_789;
        let extra_reminder = service::create_reminder(&pool, existing_id, remind_at)
            .await
            .expect("create existing reminder");
        local.add_reminder_local(existing_id, extra_reminder, remind_at);
        let truth = service::load_snapshot(&pool)
            .await
            .expect("snapshot after reminder");
        assert_equivalent(&local, &truth, "after local reminder");

        // 4) 新建项目本地插入。
        let project = service::create_project(&pool, "本地补丁项目".to_string())
            .await
            .expect("create project");
        local.insert_project_local(project);
        let truth = service::load_snapshot(&pool)
            .await
            .expect("snapshot after project");
        assert_equivalent(&local, &truth, "after local project");

        // 5) 删除（尾部新建任务 + 中间存量任务，校验下标重排）。
        service::delete_task(&pool, created_id)
            .await
            .expect("delete created");
        local
            .remove_task_local(created_id, now)
            .expect("local remove created");
        let truth = service::load_snapshot(&pool)
            .await
            .expect("snapshot after delete");
        assert_equivalent(&local, &truth, "after local delete created");

        let mid_id = truth.tasks[truth.tasks.len() / 2].id;
        service::delete_task(&pool, mid_id)
            .await
            .expect("delete middle");
        local
            .remove_task_local(mid_id, now)
            .expect("local remove middle");
        let truth = service::load_snapshot(&pool)
            .await
            .expect("snapshot after delete middle");
        assert_equivalent(&local, &truth, "after local delete middle");

        // 6) 重复任务完成本地补丁：完成行 + 提醒投影转移 + 派生下一期/克隆子任务。
        let repeat_due = service::local_today_zero() + 3 * 86_400_000;
        let repeat_task = service::create_task_full(
            &pool,
            "本地补丁-重复".to_string(),
            None,
            Some(repeat_due),
            None,
            Some(2),
            Some(30),
            Some((1, 1, 0)),
            None,
            false,
        )
        .await
        .expect("create repeat task");
        let repeat_id = repeat_task.id;
        service::create_reminder(&pool, repeat_id, repeat_due)
            .await
            .expect("repeat reminder");
        orbit_core::api::business_api::create_todo_subtask(
            &pool,
            &orbit_core::models::business::TodoSubtaskCreateInput {
                task_id: repeat_id,
                title: "重复子任务".into(),
                position: None,
                parent_uuid: None,
            },
        )
        .await
        .expect("repeat subtask");
        // 以 setup 后的真值快照作为本地基线，再走完成补丁。
        let mut local = service::load_snapshot(&pool)
            .await
            .expect("snapshot before repeat complete");
        let completed = service::complete_task(&pool, repeat_id)
            .await
            .expect("complete repeat task");
        assert!(
            completed.next_instance.is_some(),
            "重复任务完成应派生下一期"
        );
        let next_id = completed
            .next_instance
            .as_ref()
            .map(|next| next.task.id)
            .expect("next id");
        local.apply_completed_local(&completed, now);
        let truth = service::load_snapshot(&pool)
            .await
            .expect("snapshot after repeat complete");
        assert_equivalent(&local, &truth, "after local repeat complete");
        let next_local = local
            .tasks
            .iter()
            .find(|task| task.id == next_id)
            .expect("local next instance");
        assert_eq!(next_local.done, 0);
        assert!(
            local.task_reminders.contains_key(&next_id),
            "下一期携带平移后的提醒投影"
        );
        assert!(
            local.open_subtask_task_ids.contains(&next_id),
            "下一期克隆子任务计入存在性标记"
        );

        // 7) 复制任务本地插入（含克隆子任务的存在性标记）。
        let (dup, dup_has_open) = service::duplicate_task(&pool, repeat_id)
            .await
            .expect("duplicate task");
        local.insert_task_local(service::task_list_item(&dup), &[], None, now);
        if dup_has_open {
            local.mark_open_subtasks_local(dup.id);
        }
        let truth = service::load_snapshot(&pool)
            .await
            .expect("snapshot after duplicate");
        assert_equivalent(&local, &truth, "after local duplicate");

        // 8) 项目归档 / 编辑本地替换（排序与原列表一致）。
        let project_id = truth.projects[0].id;
        let archived = service::update_project(&pool, project_id, None, None, Some(1))
            .await
            .expect("archive project");
        local.update_project_local(archived);
        let truth = service::load_snapshot(&pool)
            .await
            .expect("snapshot after archive");
        assert_equivalent(&local, &truth, "after local archive project");
        let edited = service::edit_project(
            &pool,
            project_id,
            "本地补丁改名".into(),
            "#123456".into(),
            None,
            7,
        )
        .await
        .expect("edit project");
        local.update_project_local(edited);
        let truth = service::load_snapshot(&pool)
            .await
            .expect("snapshot after edit project");
        assert_equivalent(&local, &truth, "after local edit project");
        let restored = service::update_project(&pool, project_id, None, None, Some(0))
            .await
            .expect("restore project");
        local.update_project_local(restored);
        let truth = service::load_snapshot(&pool)
            .await
            .expect("snapshot after unarchive");
        assert_equivalent(&local, &truth, "after local unarchive project");

        // 9) 拖拽重排本地 position 更新（不整快照 reload）。
        let dragged_id = truth.tasks[0].id;
        let new_position = truth
            .tasks
            .iter()
            .map(|task| task.position)
            .fold(0f64, f64::max)
            + 100.0;
        let moved = service::update_task_position(&pool, dragged_id, new_position)
            .await
            .expect("update position");
        local.replace_task_local(service::task_list_item(&moved), now);
        let truth = service::load_snapshot(&pool)
            .await
            .expect("snapshot after drag position");
        assert_equivalent(&local, &truth, "after local drag position");

        // 10) 批量标签挂/卸本地投影（多任务一次收口，与全新快照对拍）。
        let batch_ids: Vec<i64> = truth
            .tasks
            .iter()
            .filter(|task| !local.task_label_index.contains_key(&task.id))
            .take(2)
            .map(|task| task.id)
            .collect();
        assert_eq!(batch_ids.len(), 2, "至少两条无标签任务用于批量标签对拍");
        for id in &batch_ids {
            service::toggle_task_label(&pool, *id, label_id, false)
                .await
                .expect("batch attach label");
            local.attach_label_local(*id, label_id);
        }
        let truth = service::load_snapshot(&pool)
            .await
            .expect("snapshot after batch label attach");
        assert_equivalent(&local, &truth, "after batch label attach");
        for id in &batch_ids {
            service::toggle_task_label(&pool, *id, label_id, true)
                .await
                .expect("batch detach label");
            local.detach_label_local(*id, label_id);
        }
        let truth = service::load_snapshot(&pool)
            .await
            .expect("snapshot after batch label detach");
        assert_equivalent(&local, &truth, "after batch label detach");

        // 11) 更换项目本地替换：项目反查索引在「原项目 → 未分组 → 另一项目」间迁移。
        let move_id = truth
            .tasks
            .iter()
            .find(|task| task.project_id.is_some())
            .expect("seed task with project")
            .id;
        let original_project = truth.tasks[truth.task_by_id[&move_id]].project_id;
        let other_project = truth
            .projects
            .iter()
            .map(|project| project.id)
            .find(|id| Some(*id) != original_project)
            .expect("second seed project");
        for (target, label) in [(None, "ungrouped"), (Some(other_project), "other project")] {
            service::update_task_patch(&pool, move_id, serde_json::json!({ "project_id": target }))
                .await
                .expect("update task project");
            let truth = service::load_snapshot(&pool)
                .await
                .expect("snapshot after project move");
            let moved_row = truth
                .tasks
                .iter()
                .find(|task| task.id == move_id)
                .expect("moved task")
                .clone();
            assert_eq!(moved_row.project_id, target, "target project mismatch");
            local.replace_task_local(moved_row, now);
            assert_equivalent(
                &local,
                &truth,
                &format!("after local project move to {label}"),
            );
        }

        pool.close().await;
    });
}
