//! Rune 壳性能记分板（无窗口、headless）。
//!
//! 仅本地/CI 基准使用，不进 release 包：
//! `cargo run --release --example scorecard -- --datasets 1000,20000,100000 --out target/tmp/rune-scorecard.json`
//!
//! 口径：
//! - 夹具走 core `dev_seed_api::seed_demo_data`（单事务），按任务数落独立数据目录，已种过则复用；
//! - 分配字节用 example 内自定义 `GlobalAlloc` 统计（只影响本二进制）；
//! - 每个工作负载多次取中位；毫秒为墙钟耗时，分配字节为操作期累计申请量；
//! - 每项“旧基线”在本文件内以冻结实现原地复刻（不引用生产路径），新路径走真实生产 API，
//!   两边在同一个快照数据上对拍，比值即记分板倍率。

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashSet;
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use orbit_core::api::dev_seed_api::{DevSeedPlan, seed_demo_data};
use orbit_core::api::stats_api::{StatsProjectFact, StatsTaskChange, StatsTaskFact};
use orbit_core::db::lifecycle;
use orbit_core::db::pool::init_pool_unencrypted;
use orbit_rune::logic;
use orbit_rune::search_index::TaskSearchIndex;
use orbit_rune::service::{self, Snapshot};
use serde_json::{Map, Value, json};
use sqlx::SqlitePool;
use tokio::runtime::Runtime;

static TOTAL_ALLOC: AtomicU64 = AtomicU64::new(0);
static LIVE_ALLOC: AtomicU64 = AtomicU64::new(0);

struct CountingAllocator;

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let size = layout.size() as u64;
        TOTAL_ALLOC.fetch_add(size, Ordering::Relaxed);
        LIVE_ALLOC.fetch_add(size, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE_ALLOC.fetch_sub(layout.size() as u64, Ordering::Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let size = layout.size() as u64;
        TOTAL_ALLOC.fetch_add(size, Ordering::Relaxed);
        LIVE_ALLOC.fetch_add(size, Ordering::Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let old = layout.size() as u64;
        let new = new_size as u64;
        if new >= old {
            TOTAL_ALLOC.fetch_add(new - old, Ordering::Relaxed);
            LIVE_ALLOC.fetch_add(new - old, Ordering::Relaxed);
        } else {
            LIVE_ALLOC.fetch_sub(old - new, Ordering::Relaxed);
        }
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn reset_total() {
    TOTAL_ALLOC.store(0, Ordering::Relaxed);
}

fn total_alloc() -> u64 {
    TOTAL_ALLOC.load(Ordering::Relaxed)
}

fn live_alloc() -> u64 {
    LIVE_ALLOC.load(Ordering::Relaxed)
}

fn median(values: &mut [f64]) -> f64 {
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        values[mid]
    } else {
        (values[mid - 1] + values[mid]) / 2.0
    }
}

fn median_u64(values: &mut [u64]) -> u64 {
    values.sort_unstable();
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        values[mid]
    } else {
        (values[mid - 1] + values[mid]) / 2
    }
}

fn round_ms(ms: f64) -> f64 {
    (ms * 1_000_000.0).round() / 1_000_000.0
}

struct Args {
    datasets: Vec<i64>,
    seed_dir: PathBuf,
    out: Option<PathBuf>,
}

fn parse_args() -> Args {
    let mut datasets = vec![1000_i64, 20_000, 100_000];
    let mut seed_dir = PathBuf::from("target/tmp/rune-scorecard");
    let mut out = None;
    let mut iter = std::env::args().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--datasets" => {
                if let Some(raw) = iter.next() {
                    datasets = raw
                        .split(',')
                        .filter_map(|part| part.trim().parse::<i64>().ok())
                        .filter(|value| *value > 0)
                        .collect();
                }
            }
            "--seed-dir" => {
                if let Some(raw) = iter.next() {
                    seed_dir = PathBuf::from(raw);
                }
            }
            "--out" => {
                if let Some(raw) = iter.next() {
                    out = Some(PathBuf::from(raw));
                }
            }
            other => {
                eprintln!("未知参数：{other}");
                std::process::exit(2);
            }
        }
    }
    if datasets.is_empty() {
        eprintln!("--datasets 不能为空");
        std::process::exit(2);
    }
    Args {
        datasets,
        seed_dir,
        out,
    }
}

fn runtime() -> Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .thread_name("scorecard-core")
        .build()
        .expect("create tokio runtime")
}

async fn ensure_seeded(pool: &SqlitePool, tasks: i64) {
    let existing: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM todo_tasks WHERE uuid LIKE 'dev-seed-%'")
            .fetch_one(pool)
            .await
            .unwrap_or((0,));
    if existing.0 == tasks {
        return;
    }
    let result = seed_demo_data(pool, &DevSeedPlan { tasks })
        .await
        .unwrap_or_else(|error| panic!("seed {tasks} tasks failed: {error}"));
    eprintln!(
        "seeded tasks={} subtasks={} reminders={} elapsed={}ms",
        result.created.tasks, result.created.subtasks, result.created.reminders, result.elapsed_ms
    );
}

fn fixture_dir(root: &Path, tasks: i64) -> PathBuf {
    root.join(format!("tasks-{tasks}"))
}

/// 冻结旧基线：删除 = `retain` + 全表重建 `task_by_id` + 全量重算计数与今日条。
///
/// 与 R66 之前的 `Snapshot::remove_tasks` 实现逐行等价（不含后续 swap_remove 优化）。
fn legacy_remove_tasks(snapshot: &mut Snapshot, id: i64) {
    let set: HashSet<i64> = [id].into_iter().collect();
    snapshot.tasks.retain(|task| !set.contains(&task.id));
    snapshot.task_by_id.clear();
    for (index, task) in snapshot.tasks.iter().enumerate() {
        snapshot.task_by_id.insert(task.id, index);
    }
    snapshot.task_label_index.remove(&id);
    snapshot.task_reminders.remove(&id);
    snapshot.reminder_task_ids.remove(&id);
    snapshot.attachment_task_ids.remove(&id);
    snapshot.open_subtask_task_ids.remove(&id);
    snapshot.relation_task_ids.remove(&id);
    snapshot.relation_counts.remove(&id);
    snapshot.recompute_counts();
}

fn measure_dataset(tasks: i64, root: &Path, rt: &Runtime) -> Map<String, Value> {
    let dir = fixture_dir(root, tasks);
    std::fs::create_dir_all(&dir).expect("create fixture dir");
    let db_path = lifecycle::db_path(&dir);
    let pool = rt
        .block_on(init_pool_unencrypted(&db_path))
        .expect("init pool");
    rt.block_on(ensure_seeded(&pool, tasks));

    // 暖机：不计量，排除首次连接/页缓存冷启动。
    let warm = rt
        .block_on(service::load_snapshot(&pool))
        .expect("warm snapshot");
    drop(warm);

    // 1) 快照装载（= 写后整快照 reload 基线）：耗时 / 累计分配 / 驻留净增。
    let mut load_ms_runs = Vec::new();
    let mut load_alloc_runs = Vec::new();
    let mut retained_runs = Vec::new();
    let mut snapshot = None;
    for _ in 0..3 {
        drop(snapshot.take());
        let live_before = live_alloc();
        reset_total();
        let started = Instant::now();
        let loaded = rt
            .block_on(service::load_snapshot(&pool))
            .expect("load snapshot");
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        let allocated = total_alloc();
        let retained = live_alloc().saturating_sub(live_before);
        load_ms_runs.push(elapsed);
        load_alloc_runs.push(allocated);
        retained_runs.push(retained);
        snapshot = Some(loaded);
    }
    let snapshot = snapshot.expect("snapshot");
    let task_count = snapshot.tasks.len() as i64;
    let today = logic::local_today_zero();
    let now_ms = logic::now_ms();

    // 2) 摘要/计数全量重算（冻结基线）vs 增量差量（生产 `task_count_delta`）。
    let mut full_ms_runs = Vec::new();
    let mut full_alloc_runs = Vec::new();
    for _ in 0..5 {
        let mut snap = snapshot.clone();
        reset_total();
        let started = Instant::now();
        snap.recompute_counts();
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        let allocated = total_alloc();
        black_box((snap.all, snap.undone, snap.today_load.load_minutes));
        full_ms_runs.push(elapsed);
        full_alloc_runs.push(allocated);
    }
    let probe_task = snapshot
        .tasks
        .iter()
        .find(|task| task.done == 0)
        .or_else(|| snapshot.tasks.first())
        .expect("probe task");
    let old_fact = logic::TaskCountFact::of(probe_task);
    let mut toggled_task = probe_task.clone();
    toggled_task.done = if toggled_task.done == 0 { 1 } else { 0 };
    toggled_task.done_at = (toggled_task.done != 0).then_some(now_ms);
    let new_fact = logic::TaskCountFact::of(&toggled_task);
    let delta_iterations = 20_000usize;
    let mut delta_ms_runs = Vec::new();
    let mut delta_alloc_runs = Vec::new();
    for _ in 0..5 {
        reset_total();
        let started = Instant::now();
        let mut acc = 0i64;
        for _ in 0..delta_iterations {
            let delta = logic::task_count_delta(Some(old_fact), Some(new_fact), today);
            acc += delta.done + delta.today + delta.today_load_minutes + delta.today_done;
        }
        let elapsed = started.elapsed().as_secs_f64() * 1000.0 / delta_iterations as f64;
        let allocated = total_alloc() / delta_iterations as u64;
        black_box(acc);
        delta_ms_runs.push(elapsed);
        delta_alloc_runs.push(allocated);
    }

    // 3) 单任务详情 patch：新路径（增量计数）vs 冻结基线（patch + 全量 recompute_counts）。
    //    同一快照上交替 A/B 状态累计 100 次后取均摊，消除毫秒级调度抖动（Windows
    //    时间片在并发构建负载下可达 ~20µs，单次计时会把微秒级新路径完全淹没）。
    let detail = rt
        .block_on(service::load_detail(&pool, probe_task.id))
        .expect("load detail");
    let detail_original = detail.clone();
    let mut detail_toggled = detail.clone();
    if let Some(data) = detail_toggled.detail.as_mut() {
        data.task.done = if data.task.done == 0 { 1 } else { 0 };
        data.task.done_at = (data.task.done != 0).then_some(now_ms);
    }
    let patch_iterations = 100usize;
    let mut patch_ms_runs = Vec::new();
    let mut patch_alloc_runs = Vec::new();
    for _ in 0..3 {
        let mut snap = snapshot.clone();
        reset_total();
        let started = Instant::now();
        for step in 0..patch_iterations {
            let source = if step % 2 == 0 {
                &detail_toggled
            } else {
                &detail_original
            };
            assert!(
                snap.patch_from_detail(source),
                "patch_from_detail must converge"
            );
        }
        let elapsed = started.elapsed().as_secs_f64() * 1000.0 / patch_iterations as f64;
        let allocated = total_alloc() / patch_iterations as u64;
        black_box((
            snap.all,
            snap.undone,
            snap.done,
            snap.today_load.load_minutes,
        ));
        patch_ms_runs.push(elapsed);
        patch_alloc_runs.push(allocated);
    }
    let patch_base_iterations = 30usize;
    let mut patch_base_ms_runs = Vec::new();
    let mut patch_base_alloc_runs = Vec::new();
    for _ in 0..3 {
        let mut snap = snapshot.clone();
        reset_total();
        let started = Instant::now();
        for step in 0..patch_base_iterations {
            let source = if step % 2 == 0 {
                &detail_toggled
            } else {
                &detail_original
            };
            assert!(
                snap.patch_from_detail(source),
                "baseline patch must converge"
            );
            snap.recompute_counts();
        }
        let elapsed = started.elapsed().as_secs_f64() * 1000.0 / patch_base_iterations as f64;
        let allocated = total_alloc() / patch_base_iterations as u64;
        black_box((
            snap.all,
            snap.undone,
            snap.done,
            snap.today_load.load_minutes,
        ));
        patch_base_ms_runs.push(elapsed);
        patch_base_alloc_runs.push(allocated);
    }

    // 4) 本地删除：新路径（O(1) swap_remove + 增量计数）vs 冻结基线（retain + 全表重建）；
    //    多条去重目标均摊，消除单次计时调度抖动。
    let delete_iterations = 100usize;
    let delete_ids: Vec<i64> = snapshot
        .tasks
        .iter()
        .take(delete_iterations)
        .map(|task| task.id)
        .collect();
    let mut delete_ms_runs = Vec::new();
    let mut delete_alloc_runs = Vec::new();
    for _ in 0..3 {
        let mut snap = snapshot.clone();
        reset_total();
        let started = Instant::now();
        for id in &delete_ids {
            assert!(snap.remove_tasks(&[*id]), "remove_tasks must converge");
        }
        let elapsed = started.elapsed().as_secs_f64() * 1000.0 / delete_iterations as f64;
        let allocated = total_alloc() / delete_iterations as u64;
        black_box((
            snap.all,
            snap.undone,
            snap.task_by_id.len(),
            snap.tasks.len(),
        ));
        delete_ms_runs.push(elapsed);
        delete_alloc_runs.push(allocated);
    }
    let delete_base_iterations = 20usize;
    let mut delete_base_ms_runs = Vec::new();
    let mut delete_base_alloc_runs = Vec::new();
    for _ in 0..3 {
        let mut snap = snapshot.clone();
        reset_total();
        let started = Instant::now();
        for id in delete_ids.iter().take(delete_base_iterations) {
            legacy_remove_tasks(&mut snap, *id);
        }
        let elapsed = started.elapsed().as_secs_f64() * 1000.0 / delete_base_iterations as f64;
        let allocated = total_alloc() / delete_base_iterations as u64;
        black_box((
            snap.all,
            snap.undone,
            snap.task_by_id.len(),
            snap.tasks.len(),
        ));
        delete_base_ms_runs.push(elapsed);
        delete_base_alloc_runs.push(allocated);
    }

    // 5) 视图基线行（TaskRef）刷新：新路径（单行增量 refresh）vs 基线（整表 build_task_refs）。
    let mut ref_build_ms_runs = Vec::new();
    let mut ref_build_alloc_runs = Vec::new();
    for _ in 0..3 {
        reset_total();
        let started = Instant::now();
        let refs = logic::build_task_refs(&snapshot.tasks, today, now_ms);
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        let allocated = total_alloc();
        black_box(refs.len());
        ref_build_ms_runs.push(elapsed);
        ref_build_alloc_runs.push(allocated);
    }
    let mut refs = logic::build_task_refs(&snapshot.tasks, today, now_ms);
    let probe_index = *snapshot
        .task_by_id
        .get(&probe_task.id)
        .expect("probe index");
    let refresh_iterations = 200_000usize;
    let mut ref_refresh_ms_runs = Vec::new();
    let mut ref_refresh_alloc_runs = Vec::new();
    for _ in 0..5 {
        reset_total();
        let started = Instant::now();
        for step in 0..refresh_iterations {
            let task = if step % 2 == 0 {
                &snapshot.tasks[probe_index]
            } else {
                &toggled_task
            };
            logic::refresh_task_ref(&mut refs[probe_index], probe_index, task, today, now_ms);
        }
        let elapsed = started.elapsed().as_secs_f64() * 1000.0 / refresh_iterations as f64;
        let allocated = total_alloc() / refresh_iterations as u64;
        black_box(refs[probe_index].done);
        ref_refresh_ms_runs.push(elapsed);
        ref_refresh_alloc_runs.push(allocated);
    }

    // 6) 关键词搜索：冻结基线（全量 title+description 扫描）vs 内存倒排索引查询。
    let search_query = "QP000123";
    let search_needle = search_query.to_lowercase();
    let mut search_scan_ms_runs = Vec::new();
    let mut search_scan_alloc_runs = Vec::new();
    for _ in 0..5 {
        reset_total();
        let started = Instant::now();
        let mut hits = 0usize;
        for task in &snapshot.tasks {
            if logic::contains_ci(&task.title, &search_needle)
                || task
                    .description
                    .as_deref()
                    .is_some_and(|description| logic::contains_ci(description, &search_needle))
            {
                hits += 1;
            }
        }
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        let allocated = total_alloc();
        black_box(hits);
        search_scan_ms_runs.push(elapsed);
        search_scan_alloc_runs.push(allocated);
    }
    reset_total();
    let search_build_started = Instant::now();
    let search_index = TaskSearchIndex::build(&snapshot.tasks);
    let search_index_build_ms = search_build_started.elapsed().as_secs_f64() * 1000.0;
    let search_index_build_alloc = total_alloc();
    let search_index_bytes = search_index.approx_bytes() as u64;
    let search_query_iterations = 2000usize;
    reset_total();
    let search_query_started = Instant::now();
    for _ in 0..search_query_iterations {
        let matched = search_index.matching_indices(&snapshot.tasks, search_query);
        black_box(matched.map(|rows| rows.len()));
    }
    let search_index_query_ms =
        search_query_started.elapsed().as_secs_f64() * 1000.0 / search_query_iterations as f64;
    let search_index_query_alloc = total_alloc() / search_query_iterations as u64;
    black_box(search_index_build_alloc);

    // 7) 统计页：整库聚合基线（DB 七路聚合）vs 本地写后增量（core StatsIndex 应用单任务变更）。
    let mut stats_ms_runs = Vec::new();
    let mut stats_alloc_runs = Vec::new();
    for _ in 0..2 {
        reset_total();
        let started = Instant::now();
        let aggregate = rt
            .block_on(service::stats_aggregate(&pool, None))
            .expect("stats aggregate");
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        let allocated = total_alloc();
        black_box((aggregate.overview.total, aggregate.overview.done));
        stats_ms_runs.push(elapsed);
        stats_alloc_runs.push(allocated);
    }
    let (mut stats_aggregate, mut stats_index) = rt
        .block_on(service::stats_aggregate_with_index(&pool, None))
        .expect("stats aggregate with index");
    let stats_now = logic::now_ms();
    let stats_old = StatsTaskFact::from_fields(
        probe_task.done,
        probe_task.done_at,
        probe_task.project_id,
        probe_task.priority,
    );
    let stats_new = StatsTaskFact::from_fields(
        toggled_task.done,
        toggled_task.done_at,
        toggled_task.project_id,
        toggled_task.priority,
    );
    let stats_projects = {
        let mut out: Vec<StatsProjectFact> = Vec::new();
        for id in [stats_old.project_id, stats_new.project_id]
            .into_iter()
            .flatten()
        {
            if out.iter().any(|project| project.id == id) {
                continue;
            }
            if let Some(project) = snapshot
                .project_index
                .get(&id)
                .and_then(|&index| snapshot.projects.get(index))
            {
                out.push(StatsProjectFact {
                    id: project.id,
                    uuid: project.uuid.clone(),
                    title: project.title.clone(),
                    hex_color: project.hex_color.clone(),
                });
            }
        }
        out
    };
    let change_up = StatsTaskChange {
        old: Some(stats_old),
        new: Some(stats_new),
        projects: stats_projects.clone(),
        now_ms: stats_now,
    };
    let change_down = StatsTaskChange {
        old: Some(stats_new),
        new: Some(stats_old),
        projects: stats_projects,
        now_ms: stats_now,
    };
    let stats_iterations = 2000usize;
    let mut stats_after_ms_runs = Vec::new();
    let mut stats_after_alloc_runs = Vec::new();
    for _ in 0..5 {
        reset_total();
        let started = Instant::now();
        let mut ok = true;
        for _ in 0..stats_iterations {
            ok &= stats_index.apply_task_change(&mut stats_aggregate, &change_up);
            ok &= stats_index.apply_task_change(&mut stats_aggregate, &change_down);
        }
        let elapsed = started.elapsed().as_secs_f64() * 1000.0 / (stats_iterations * 2) as f64;
        let allocated = total_alloc() / (stats_iterations * 2) as u64;
        assert!(ok, "stats index incremental must apply");
        black_box(stats_aggregate.overview.done);
        stats_after_ms_runs.push(elapsed);
        stats_after_alloc_runs.push(allocated);
    }

    let mut row = Map::new();
    row.insert("tasks".into(), json!(task_count));
    row.insert(
        "snapshotLoadMs".into(),
        json!(round_ms(median(&mut load_ms_runs))),
    );
    row.insert(
        "snapshotLoadAllocBytes".into(),
        json!(median_u64(&mut load_alloc_runs)),
    );
    row.insert(
        "snapshotRetainedBytes".into(),
        json!(median_u64(&mut retained_runs)),
    );
    row.insert(
        "summaryFullScanMs".into(),
        json!(round_ms(median(&mut full_ms_runs))),
    );
    row.insert(
        "summaryFullScanAllocBytes".into(),
        json!(median_u64(&mut full_alloc_runs)),
    );
    row.insert(
        "summaryDeltaMs".into(),
        json!(round_ms(median(&mut delta_ms_runs))),
    );
    row.insert(
        "summaryDeltaAllocBytes".into(),
        json!(median_u64(&mut delta_alloc_runs)),
    );
    row.insert(
        "localPatchMs".into(),
        json!(round_ms(median(&mut patch_ms_runs))),
    );
    row.insert(
        "localPatchAllocBytes".into(),
        json!(median_u64(&mut patch_alloc_runs)),
    );
    row.insert(
        "localPatchBaselineMs".into(),
        json!(round_ms(median(&mut patch_base_ms_runs))),
    );
    row.insert(
        "localPatchBaselineAllocBytes".into(),
        json!(median_u64(&mut patch_base_alloc_runs)),
    );
    row.insert(
        "localDeleteMs".into(),
        json!(round_ms(median(&mut delete_ms_runs))),
    );
    row.insert(
        "localDeleteAllocBytes".into(),
        json!(median_u64(&mut delete_alloc_runs)),
    );
    row.insert(
        "localDeleteBaselineMs".into(),
        json!(round_ms(median(&mut delete_base_ms_runs))),
    );
    row.insert(
        "localDeleteBaselineAllocBytes".into(),
        json!(median_u64(&mut delete_base_alloc_runs)),
    );
    row.insert(
        "taskRefBuildMs".into(),
        json!(round_ms(median(&mut ref_build_ms_runs))),
    );
    row.insert(
        "taskRefBuildAllocBytes".into(),
        json!(median_u64(&mut ref_build_alloc_runs)),
    );
    row.insert(
        "taskRefRefreshMs".into(),
        json!(round_ms(median(&mut ref_refresh_ms_runs))),
    );
    row.insert(
        "taskRefRefreshAllocBytes".into(),
        json!(median_u64(&mut ref_refresh_alloc_runs)),
    );
    row.insert(
        "searchScanMs".into(),
        json!(round_ms(median(&mut search_scan_ms_runs))),
    );
    row.insert(
        "searchScanAllocBytes".into(),
        json!(median_u64(&mut search_scan_alloc_runs)),
    );
    row.insert(
        "searchIndexBuildMs".into(),
        json!(round_ms(search_index_build_ms)),
    );
    row.insert(
        "searchIndexBuildAllocBytes".into(),
        json!(search_index_build_alloc),
    );
    row.insert("searchIndexBytes".into(), json!(search_index_bytes));
    row.insert(
        "searchIndexQueryMs".into(),
        json!(round_ms(search_index_query_ms)),
    );
    row.insert(
        "searchIndexQueryAllocBytes".into(),
        json!(search_index_query_alloc),
    );
    row.insert(
        "statsAggregateMs".into(),
        json!(round_ms(median(&mut stats_ms_runs))),
    );
    row.insert(
        "statsAggregateAllocBytes".into(),
        json!(median_u64(&mut stats_alloc_runs)),
    );
    row.insert(
        "statsAfterToggleMs".into(),
        json!(round_ms(median(&mut stats_after_ms_runs))),
    );
    row.insert(
        "statsAfterToggleAllocBytes".into(),
        json!(median_u64(&mut stats_after_alloc_runs)),
    );

    drop(snapshot);
    rt.block_on(pool.close());
    row
}

fn main() {
    let args = parse_args();
    std::fs::create_dir_all(&args.seed_dir).expect("create seed dir");
    let rt = runtime();
    let mut datasets = Map::new();
    for tasks in args.datasets {
        eprintln!("measuring tasks={tasks}");
        let row = measure_dataset(tasks, &args.seed_dir, &rt);
        datasets.insert(tasks.to_string(), Value::Object(row));
    }
    let payload = json!({
        "schema": 1,
        "datasets": datasets,
    });
    let text = serde_json::to_string_pretty(&payload).expect("serialize scorecard");
    if let Some(out) = &args.out {
        if let Some(parent) = out.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(out, &text).expect("write scorecard json");
        println!("{}", out.display());
    } else {
        println!("{text}");
    }
}
