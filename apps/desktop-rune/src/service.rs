//! 核心服务层：orbit-core 数据库生命周期 + 首屏快照 + 写路径。
//!
//! UI 线程禁止 block_on：所有 SQL 调用都投递到进程内唯一的 tokio runtime，
//! 结果经 `Msg` 回到 `poll`（与 GPUI `service.rs` 同口径）：
//! - 主密码是否设置决定「解锁页」还是「明文库直接启动」；
//! - 数据库路径 = `<app_data_dir>/orbit.db`，主密码元数据 = `master_auth.json`；
//! - debug 构建使用 `cn.wait.orbit.dev`，release 使用 `cn.wait.orbit`；
//! - 支持默认目录下的 `data_dir_override.json` 覆盖。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};

use chrono::{Local, TimeZone};
use orbit_core::api::business_api;
use orbit_core::api::todo_api::{ProjectedTaskLabel, TaskLabelsProjection};
use orbit_core::crypto::master_auth::{db_key_to_hex, unlock_master_auth};
use orbit_core::db::lifecycle;
use orbit_core::db::pool::{init_pool, init_pool_unencrypted};
use orbit_core::models::business::{
    ListFilter, TodoLabel, TodoProject, TodoTaskCreateInput, TodoTaskListItem, TodoTaskUpdateInput,
};
use sqlx::SqlitePool;
use tokio::runtime::Runtime;

use crate::settings;

pub const APP_IDENTIFIER: &str = "cn.wait.orbit";
pub const DEV_IDENTIFIER: &str = "cn.wait.orbit.dev";
pub const OVERRIDE_FILE_NAME: &str = "data_dir_override.json";

/// 首屏快照：侧栏角标 + 全部任务（与 GPUI `Snapshot` 删减版）。
#[derive(Default, Clone)]
pub struct Snapshot {
    pub all: i64,
    pub undone: i64,
    pub done: i64,
    pub today: i64,
    pub week: i64,
    pub favorite: i64,
    pub projects: Vec<TodoProject>,
    pub labels: Vec<TodoLabel>,
    pub project_undone: HashMap<i64, i64>,
    pub ungrouped_undone: i64,
    pub tasks: Vec<TodoTaskListItem>,
    pub task_labels: HashMap<i64, Vec<ProjectedTaskLabel>>,
    pub tasks_truncated: bool,
}

#[derive(Clone)]
pub enum Msg {
    UnlockRequired,
    Ready {
        pool: SqlitePool,
        snapshot: Box<Snapshot>,
    },
    Snapshot(Box<Snapshot>),
    Failed(String),
    Unlocked {
        pool: SqlitePool,
        snapshot: Box<Snapshot>,
    },
    /// 写路径失败：页面顶部错误横幅显示。
    Error(String),
    /// 写路径成功、正在重载（仅用于状态栏/忙碌提示）。
    Reloading,
    /// 回收站装载完成。
    Trash(Vec<orbit_core::models::business::TodoTask>),
}

/// 解析生效数据目录（与 Tauri `data_dir.rs` / GPUI `resolve_data_dir` 同口径）。
pub fn resolve_data_dir() -> PathBuf {
    if let Some(custom) = std::env::var_os("ORBIT_DATA_DIR") {
        let custom = PathBuf::from(custom);
        if custom.is_absolute() {
            let _ = std::fs::create_dir_all(&custom);
            return custom;
        }
    }
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    let identifier = if cfg!(debug_assertions) {
        DEV_IDENTIFIER
    } else {
        APP_IDENTIFIER
    };
    let default_dir = base.join(identifier);
    let _ = std::fs::create_dir_all(&default_dir);

    let override_path = default_dir.join(OVERRIDE_FILE_NAME);
    if override_path.exists()
        && let Ok(content) = std::fs::read_to_string(&override_path)
        && let Ok(config) = serde_json::from_str::<DataDirOverride>(&content)
    {
        let custom = PathBuf::from(&config.data_dir);
        if custom.is_dir() {
            return custom;
        }
    }
    default_dir
}

#[derive(serde::Deserialize)]
struct DataDirOverride {
    data_dir: String,
}

/// 本地时区「今天零点」毫秒时间戳（与前端 `todayZero` 同口径）。
pub fn local_today_zero() -> i64 {
    let now = Local::now();
    let midnight = now.date_naive().and_hms_opt(0, 0, 0).unwrap_or_default();
    Local
        .from_local_datetime(&midnight)
        .single()
        .map(|dt| dt.timestamp_millis())
        .unwrap_or_else(|| now.timestamp_millis() - now.timestamp_millis().rem_euclid(86_400_000))
}

pub enum BootOutcome {
    UnlockRequired,
    Ready {
        pool: SqlitePool,
        snapshot: Box<Snapshot>,
    },
}

/// 启动任务（需要 `'static` 才能投递到 tokio runtime）。
pub async fn boot_dir(dir: PathBuf) -> Result<BootOutcome, String> {
    let _ = orbit_core::context::set_device_id(settings::ensure_device_id(&dir));
    let db_path = lifecycle::db_path(&dir);
    if lifecycle::has_master_auth(&dir) {
        return Ok(BootOutcome::UnlockRequired);
    }
    let pool = init_pool_unencrypted(&db_path)
        .await
        .map_err(|e| format!("数据库初始化失败：{e}"))?;
    let snapshot = load_snapshot(&pool)
        .await
        .map_err(|e| format!("首屏数据加载失败：{e}"))?;
    Ok(BootOutcome::Ready {
        pool,
        snapshot: Box::new(snapshot),
    })
}

pub async fn unlock_dir(dir: PathBuf, password: String) -> Result<(SqlitePool, Snapshot), String> {
    let _ = orbit_core::context::set_device_id(settings::ensure_device_id(&dir));
    let meta = lifecycle::load_master_auth(&dir)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "主密码元数据不存在".to_string())?;
    let (db_key, upgraded) = unlock_master_auth(&password, &meta).map_err(|e| e.to_string())?;
    if let Some(meta) = upgraded {
        lifecycle::save_master_auth(&dir, &meta).map_err(|e| e.to_string())?;
    }
    let pragma_key = format!("x'{}'", db_key_to_hex(&db_key));
    let pool = init_pool(&lifecycle::db_path(&dir), Some(&pragma_key))
        .await
        .map_err(|e| format!("加密数据库初始化失败：{e}"))?;
    let snapshot = load_snapshot(&pool)
        .await
        .map_err(|e| format!("首屏数据加载失败：{e}"))?;
    Ok((pool, snapshot))
}

/// 装载首屏快照：计数从已装载任务单遍聚合（与 GPUI 同口径，逾期算入今天/近 7 天）。
pub async fn load_snapshot(pool: &SqlitePool) -> Result<Snapshot, String> {
    let today_zero = local_today_zero();
    let today_end = today_zero + 86_400_000;
    let week_end = today_end + 6 * 86_400_000;

    let mut tasks = business_api::list_todo_tasks(
        pool,
        &ListFilter {
            page: 1,
            page_size: 50_001,
            ..Default::default()
        },
    )
    .await
    .map_err(|e| e.to_string())?;
    let tasks_truncated = tasks.len() > 50_000;
    if tasks_truncated {
        tasks.truncate(50_000);
    }

    let mut undone = 0i64;
    let mut done = 0i64;
    let mut today = 0i64;
    let mut week = 0i64;
    let mut favorite = 0i64;
    let mut project_undone: HashMap<i64, i64> = HashMap::new();
    let mut ungrouped_undone = 0i64;
    for task in &tasks {
        if task.done != 0 {
            done += 1;
            continue;
        }
        undone += 1;
        if task.due_date.is_some_and(|due| due < today_end) {
            today += 1;
        }
        if task.due_date.is_some_and(|due| due < week_end) {
            week += 1;
        }
        if task.is_favorite != 0 {
            favorite += 1;
        }
        match task.project_id {
            Some(id) => *project_undone.entry(id).or_insert(0) += 1,
            None => ungrouped_undone += 1,
        }
    }

    let list_filter = ListFilter {
        page: 1,
        page_size: 500,
        ..Default::default()
    };
    let (projects, labels, label_groups) = tokio::join!(
        business_api::list_todo_projects(pool, &list_filter),
        business_api::list_todo_labels(pool, &list_filter),
        orbit_core::api::todo_api::task_labels_projection(pool),
    );
    let projects = projects.map_err(|e| e.to_string())?;
    let labels = labels.map_err(|e| e.to_string())?;
    let mut task_labels: HashMap<i64, Vec<ProjectedTaskLabel>> = HashMap::new();
    if let Ok(groups) = label_groups {
        for TaskLabelsProjection { task_id, labels } in groups {
            task_labels.insert(task_id, labels);
        }
    }

    Ok(Snapshot {
        all: undone + done,
        undone,
        done,
        today,
        week,
        favorite,
        projects,
        labels,
        project_undone,
        ungrouped_undone,
        tasks,
        task_labels,
        tasks_truncated,
    })
}

// ── 写路径（全部经 core，不在壳层复刻业务规则） ──────────────────────────────

pub async fn complete(pool: &SqlitePool, id: i64) -> Result<(), String> {
    orbit_core::api::todo_api::complete_todo_task(pool, id)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub async fn uncomplete(pool: &SqlitePool, id: i64) -> Result<(), String> {
    let input = TodoTaskUpdateInput {
        status: Some("pending".to_string()),
        done: Some(0),
        done_at: Some(None),
        ..empty_task_update()
    };
    business_api::update_todo_task(pool, id, &input)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub async fn create_task(
    pool: &SqlitePool,
    title: String,
    due_date: Option<i64>,
) -> Result<(), String> {
    business_api::create_todo_task(
        pool,
        &TodoTaskCreateInput {
            title,
            due_date,
            ..Default::default()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn create_project(pool: &SqlitePool, title: String) -> Result<i64, String> {
    business_api::create_todo_project(
        pool,
        &orbit_core::models::business::TodoProjectCreateInput {
            title,
            description: None,
            hex_color: Some("#3b82f6".to_string()),
            sort_order: None,
            parent_uuid: None,
        },
    )
    .await
    .map(|p| p.id)
    .map_err(|e| e.to_string())
}

pub async fn create_task_full(
    pool: &SqlitePool,
    title: String,
    due: Option<i64>,
    priority: i32,
    project_id: Option<i64>,
) -> Result<(), String> {
    business_api::create_todo_task(
        pool,
        &TodoTaskCreateInput {
            title,
            due_date: due,
            priority: Some(priority),
            project_id,
            ..Default::default()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn update_task_text(
    pool: &SqlitePool,
    id: i64,
    title: String,
    description: Option<String>,
) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            title: Some(title),
            description: Some(description),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn delete_task(pool: &SqlitePool, id: i64) -> Result<(), String> {
    business_api::delete_todo_task(pool, id)
        .await
        .map_err(|e| e.to_string())
}

pub async fn set_favorite(pool: &SqlitePool, id: i64, favorite: bool) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            is_favorite: Some(if favorite { 1 } else { 0 }),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn set_my_day(pool: &SqlitePool, id: i64, on: bool) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            my_day_date: Some(if on { Some(local_today_zero()) } else { None }),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn set_priority(pool: &SqlitePool, id: i64, priority: i32) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            priority: Some(priority),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn set_due(pool: &SqlitePool, id: i64, due: Option<i64>) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            due_date: Some(due),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn set_project(
    pool: &SqlitePool,
    id: i64,
    project_id: Option<i64>,
) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            project_id: Some(project_id),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn update_title(pool: &SqlitePool, id: i64, title: String) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            title: Some(title),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// 更新输入的「全空」基底（core 增字段时编译失败，强制同步）。
pub fn empty_task_update() -> TodoTaskUpdateInput {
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

/// 回收站：软删任务（deleted_at 降序）。
pub async fn load_trash(
    pool: &SqlitePool,
) -> Result<Vec<orbit_core::models::business::TodoTask>, String> {
    orbit_core::api::trash_api::list_trashed_tasks(pool)
        .await
        .map_err(|e| e.to_string())
}

pub async fn restore_task(pool: &SqlitePool, id: i64) -> Result<(), String> {
    orbit_core::api::trash_api::restore_todo_task(pool, id)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub async fn purge_task(pool: &SqlitePool, id: i64) -> Result<(), String> {
    orbit_core::api::trash_api::purge_todo_task(pool, id)
        .await
        .map_err(|e| e.to_string())
}

pub async fn purge_all(pool: &SqlitePool) -> Result<u64, String> {
    orbit_core::api::trash_api::purge_all_trashed_tasks(pool)
        .await
        .map_err(|e| e.to_string())
}

/// 单例 runtime：UI 与后台任务共用（GPUI 同口径）。
pub fn new_runtime() -> Arc<Runtime> {
    Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("orbit-rune-svc")
            .build()
            .expect("build tokio runtime"),
    )
}

/// 投递一个产出 `Msg` 的异步任务，完成后唤醒 UI。
pub fn kick<F>(rt: &Arc<Runtime>, tx: &Sender<Msg>, waker: &rune::Waker, fut: F)
where
    F: std::future::Future<Output = Msg> + Send + 'static,
{
    let tx = tx.clone();
    let waker = waker.clone();
    rt.spawn(async move {
        let msg = fut.await;
        let _ = tx.send(msg);
        waker();
    });
}

/// 写完重载快照（失败只报错，不清空现有数据）。
pub fn kick_reload(rt: &Arc<Runtime>, tx: &Sender<Msg>, waker: &rune::Waker, pool: SqlitePool) {
    kick(rt, tx, waker, async move {
        match load_snapshot(&pool).await {
            Ok(s) => Msg::Snapshot(Box::new(s)),
            Err(e) => Msg::Error(e),
        }
    });
}

/// 数据目录（供附件/日志路径使用）。
pub fn attachments_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("attachments")
}

/// 首屏可见任务数（状态栏/测试用）。
pub fn visible_task_count(rx: &Receiver<Msg>) -> usize {
    let _ = rx;
    0
}
