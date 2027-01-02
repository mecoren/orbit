//! GPUI 壳性能记分板（无窗口、headless）。
//!
//! 仅本地/CI 基准使用，不进 release 包：
//! `cargo run --release --example scorecard -- --datasets 1000,20000,100000 --out target/tmp/gpui-scorecard.json`
//!
//! 口径：
//! - 夹具走 core `dev_seed_api::seed_demo_data`（单事务），按任务数落独立数据目录，已种过则复用；
//! - 分配字节用 example 内自定义 `GlobalAlloc` 统计（只影响本二进制）；
//! - 每个工作负载多次取中位；毫秒为墙钟耗时，分配字节为操作期累计申请量。

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashSet;
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use chrono::{Datelike, Local};
use orbit_core::api::dev_seed_api::{DevSeedPlan, seed_demo_data};
use orbit_core::api::stats_api;
use orbit_core::db::lifecycle;
use orbit_core::db::pool::init_pool_unencrypted;
use orbit_gpui::logic;
use orbit_gpui::service;
use orbit_gpui::state::{Prefs, QuickView, Selection};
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

fn round_ms(ms: f64) -> f64 {
    (ms * 100.0).round() / 100.0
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

struct Args {
    datasets: Vec<i64>,
    seed_dir: PathBuf,
    out: Option<PathBuf>,
}

fn parse_args() -> Args {
    let mut datasets = vec![1000_i64, 20_000, 100_000];
    let mut seed_dir = PathBuf::from("target/tmp/gpui-scorecard");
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
    let task_count = snapshot.tasks.len();

    // 2) 列表投影（默认 All 视图 + hide_done）：耗时 / 分配。
    let prefs = Prefs::default();
    let selection = Selection::QuickView(QuickView::All);
    let collapsed = HashSet::new();
    let mut projection_ms = Vec::new();
    let mut projection_alloc = Vec::new();
    for _ in 0..5 {
        reset_total();
        let started = Instant::now();
        let projection =
            logic::build_list_projection(&snapshot.tasks, selection, &prefs, "", &collapsed, None);
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        let allocated = total_alloc();
        black_box((projection.rows.len(), projection.indices.len()));
        projection_ms.push(elapsed);
        projection_alloc.push(allocated);
    }
    let projection =
        logic::build_list_projection(&snapshot.tasks, selection, &prefs, "", &collapsed, None);

    // 3) 关键词扫描基线（全量 title+description，ASCII 小写 needle 零分配快路径）
    //    与内存倒排索引查询（同一真实稀有查询 `QP000123` 只在描述里命中一条）。
    let search_query = "QP000123";
    let search_needle = "qp000123";
    let mut search_ms = Vec::new();
    let mut search_alloc = Vec::new();
    for _ in 0..5 {
        reset_total();
        let started = Instant::now();
        let mut hits = 0usize;
        for task in &snapshot.tasks {
            if logic::contains_ci(&task.title, search_needle)
                || task
                    .description
                    .as_deref()
                    .is_some_and(|description| logic::contains_ci(description, search_needle))
            {
                hits += 1;
            }
        }
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        let allocated = total_alloc();
        black_box(hits);
        search_ms.push(elapsed);
        search_alloc.push(allocated);
    }
    reset_total();
    let build_started = Instant::now();
    let search_index = orbit_gpui::search_index::TaskSearchIndex::build(&snapshot.tasks);
    let search_index_build_ms = build_started.elapsed().as_secs_f64() * 1000.0;
    let search_index_build_alloc = total_alloc();
    let search_index_bytes = search_index.approx_bytes() as u64;
    let query_iterations = 2000usize;
    reset_total();
    let query_started = Instant::now();
    for _ in 0..query_iterations {
        let matched = search_index.matching_indices(&snapshot.tasks, search_query);
        black_box(matched.map(|rows| rows.len()));
    }
    let search_index_query_ms =
        query_started.elapsed().as_secs_f64() * 1000.0 / query_iterations as f64;
    let search_index_query_alloc = total_alloc() / query_iterations as u64;
    black_box(search_index_build_alloc);

    // 3c) 单字符关键词检索（R87）：全表 keyword_matches 扫描（ASCII 单字逐任务拼音转换）
    //     vs 倒排索引一元组通道。夹具字符 `v` 在种子标题/描述/拼音中均不命中。
    let unigram_query = "v";
    let unigram_indexed_hits = search_index
        .matching_indices(&snapshot.tasks, unigram_query)
        .expect("单字符查询走一元组索引");
    assert!(
        unigram_indexed_hits.is_empty(),
        "夹具应选择不命中的单字符查询（用于单字符检索指标）"
    );
    let mut unigram_scan_ms = Vec::new();
    for _ in 0..5 {
        let started = Instant::now();
        let mut hits = 0usize;
        for task in &snapshot.tasks {
            if logic::keyword_matches(task, unigram_query) {
                hits += 1;
            }
        }
        assert_eq!(
            hits,
            unigram_indexed_hits.len(),
            "单字符全表扫描命中必须与索引一致"
        );
        unigram_scan_ms.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    let unigram_iterations = 2000usize;
    let unigram_started = Instant::now();
    for _ in 0..unigram_iterations {
        let hits = search_index
            .matching_indices(&snapshot.tasks, unigram_query)
            .map_or(usize::MAX, |rows| rows.len());
        black_box(hits);
    }
    let search_unigram_query_ms =
        unigram_started.elapsed().as_secs_f64() * 1000.0 / unigram_iterations as f64;
    let search_unigram_scan_ms = median(&mut unigram_scan_ms);

    // 3c2) Logbook 过滤（R89）：全表 filter_logbook 基线 vs 同快照代次/日界/范围/项目
    //      单槽缓存命中（重复读取 O(1)；夹具近 7 天必有完成任务）。
    let logbook_today_zero =
        logic::SummaryDeltaContext::new(Local::now().timestamp_millis()).today_zero;
    let logbook_range = logic::LogbookRange::Days7;
    let logbook_project = logic::LogbookProject::All;
    let logbook_expected = logic::filter_logbook(
        &snapshot.tasks,
        logbook_today_zero,
        logbook_range,
        logbook_project,
    );
    assert!(
        !logbook_expected.is_empty(),
        "夹具近 7 天应有已完成任务（用于 Logbook 过滤指标）"
    );
    let mut logbook_scan_ms = Vec::new();
    for _ in 0..5 {
        let started = Instant::now();
        let rows = logic::filter_logbook(
            &snapshot.tasks,
            logbook_today_zero,
            logbook_range,
            logbook_project,
        );
        assert_eq!(rows, logbook_expected, "Logbook 全表过滤必须与缓存口径一致");
        black_box(rows.len());
        logbook_scan_ms.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    let logbook_scan_median = median(&mut logbook_scan_ms);
    let mut logbook_cache = logic::LogbookFilterCache::default();
    let logbook_first = logbook_cache.get(
        1,
        &snapshot.tasks,
        logbook_today_zero,
        logbook_range,
        logbook_project,
    );
    assert_eq!(*logbook_first, logbook_expected);
    let logbook_iterations = 5000usize;
    let mut logbook_sink = 0usize;
    let logbook_started = Instant::now();
    for _ in 0..logbook_iterations {
        let rows = logbook_cache.get(
            1,
            &snapshot.tasks,
            logbook_today_zero,
            logbook_range,
            logbook_project,
        );
        logbook_sink += rows.len();
    }
    let logbook_cached_ms =
        logbook_started.elapsed().as_secs_f64() * 1000.0 / logbook_iterations as f64;
    assert!(logbook_sink > 0, "Logbook 缓存命中应返回近 7 天完成下标");
    black_box(logbook_sink);

    // 3b) 关键词高亮：冻结旧实现（逐字符 Vec<char> 小写展开）vs 快路径 highlight_ranges。
    let highlight_rows: Vec<String> = (0..100)
        .map(|index| format!("Sprint planning report item {index:03} review"))
        .collect();
    let highlight_query = "report";
    assert_eq!(
        logic::highlight_ranges(&highlight_rows[0], highlight_query),
        legacy_highlight_ranges(&highlight_rows[0], highlight_query)
    );
    let highlight_iterations = 200usize;
    let highlight_rows_total = (highlight_iterations * highlight_rows.len()) as u64;
    reset_total();
    let legacy_started = Instant::now();
    let mut highlight_sink = 0usize;
    for _ in 0..highlight_iterations {
        for row in &highlight_rows {
            highlight_sink += legacy_highlight_ranges(row, highlight_query).len();
        }
    }
    let highlight_legacy_ms =
        legacy_started.elapsed().as_secs_f64() * 1000.0 / highlight_rows_total as f64;
    let highlight_legacy_alloc = total_alloc() / highlight_rows_total;
    reset_total();
    let fast_started = Instant::now();
    for _ in 0..highlight_iterations {
        for row in &highlight_rows {
            highlight_sink += logic::highlight_ranges(row, highlight_query).len();
        }
    }
    let highlight_fast_ms =
        fast_started.elapsed().as_secs_f64() * 1000.0 / highlight_rows_total as f64;
    let highlight_fast_alloc = total_alloc() / highlight_rows_total;
    black_box((highlight_sink, highlight_legacy_alloc, highlight_fast_alloc));

    // 4) 视图物化对比：
    //    a. 旧路径冻结基线（整表 clone 可见任务，生产已不再使用）；
    //    b. 新路径零拷贝绑定（只共享可见下标 Rc + 借用快照任务切片）。
    let mut clone_ms = Vec::new();
    let mut clone_alloc = Vec::new();
    for _ in 0..3 {
        reset_total();
        let started = Instant::now();
        let owned: Vec<orbit_core::models::business::TodoTaskListItem> = projection
            .indices
            .iter()
            .filter_map(|index| snapshot.tasks.get(*index).cloned())
            .collect();
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        let allocated = total_alloc();
        black_box(owned.len());
        drop(owned);
        clone_ms.push(elapsed);
        clone_alloc.push(allocated);
    }
    let indices = std::rc::Rc::new(projection.indices);
    let mut view_bind_ms = Vec::new();
    let mut view_bind_alloc = Vec::new();
    // 单次绑定仅一次 Rc 指针克隆，低于 Windows 计时器分辨率；循环 2000 次取均摊。
    let bind_iterations = 2000usize;
    for _ in 0..5 {
        reset_total();
        let started = Instant::now();
        let mut sink = 0usize;
        for _ in 0..bind_iterations {
            let bound_indices = std::rc::Rc::clone(&indices);
            let bound_tasks = snapshot.tasks.as_slice();
            let bound_first = bound_indices
                .first()
                .and_then(|index| bound_tasks.get(*index));
            sink = sink.wrapping_add(
                bound_indices.len() + bound_tasks.len() + usize::from(bound_first.is_some()),
            );
            black_box(sink);
            drop(bound_indices);
        }
        let elapsed = started.elapsed().as_secs_f64() * 1000.0 / bind_iterations as f64;
        let allocated = total_alloc() / bind_iterations as u64;
        view_bind_ms.push(elapsed);
        view_bind_alloc.push(allocated);
    }

    // 5) 摘要/快捷计数增量（写后只算 old/new 两条差量，对照全表单遍扫描）。
    let summary_ctx = logic::SummaryDeltaContext::new(Local::now().timestamp_millis());
    let summary_full_ms = {
        let mut runs = Vec::new();
        for _ in 0..5 {
            let started = Instant::now();
            let mut total = logic::SummaryTaskDelta::default();
            for task in &snapshot.tasks {
                let delta = logic::summary_task_delta_for(task, &summary_ctx);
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
            let (my_day, planned) =
                logic::special_quick_view_counts(&snapshot.tasks, summary_ctx.today_zero);
            black_box((
                total.overdue,
                total.today_done,
                total.today_planned_minutes,
                my_day,
                planned,
            ));
            runs.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        median(&mut runs)
    };
    let summary_after_write_ms = {
        let base = snapshot
            .tasks
            .iter()
            .find(|task| task.done == 0)
            .or_else(|| snapshot.tasks.first())
            .cloned()
            .expect("snapshot task");
        let mut toggled = base.clone();
        toggled.done = if base.done == 0 { 1 } else { 0 };
        toggled.done_at = (toggled.done != 0).then_some(summary_ctx.now);
        let mut runs = Vec::new();
        for _ in 0..5 {
            let started = Instant::now();
            let mut acc = 0i64;
            for _ in 0..1000 {
                let old_delta = logic::summary_task_delta_for(&base, &summary_ctx);
                let new_delta = logic::summary_task_delta_for(&toggled, &summary_ctx);
                acc += old_delta.overdue
                    + new_delta.overdue
                    + old_delta.today_done
                    + new_delta.today_done
                    + old_delta.priority_counts[0]
                    + new_delta.priority_counts[0];
            }
            black_box(acc);
            runs.push(started.elapsed().as_secs_f64() * 1000.0 / 1000.0);
        }
        median(&mut runs)
    };

    // 6) 本地增量补丁（写路径新实现）：插入/删除只改快照与索引，不重拉整快照。
    let mut local_snapshot = snapshot;
    // 侧栏「我的一天 / 计划内」计数：首屏/跨日回落全表扫描（基线）vs 快照增量字段 O(1)。
    assert_eq!(
        local_snapshot.my_day_zero, summary_ctx.today_zero,
        "快照装载与摘要上下文的本地日零点必须一致"
    );
    let quick_counts_scan_ms = {
        let mut runs = Vec::new();
        for _ in 0..5 {
            let started = Instant::now();
            let (my_day, planned) =
                logic::special_quick_view_counts(&local_snapshot.tasks, summary_ctx.today_zero);
            black_box((my_day, planned));
            runs.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        median(&mut runs)
    };
    let quick_counts_o1_ms = {
        let mut runs = Vec::new();
        for _ in 0..5 {
            let started = Instant::now();
            let mut acc = 0i64;
            for _ in 0..1000 {
                let (my_day, planned) =
                    local_snapshot.quick_view_special_counts(summary_ctx.today_zero);
                acc += my_day + planned;
            }
            black_box(acc);
            runs.push(started.elapsed().as_secs_f64() * 1000.0 / 1000.0);
        }
        median(&mut runs)
    };
    // 任务按 id 查找（R80）：全表线性扫描最坏情形（表尾命中，整表扫一遍）vs 快照 task_by_id 下标表 O(1)。
    let lookup_id = local_snapshot.tasks.last().expect("snapshot tasks").id;
    assert_eq!(
        local_snapshot
            .tasks
            .iter()
            .find(|task| task.id == lookup_id)
            .map(|task| task.id),
        local_snapshot.task(lookup_id).map(|task| task.id),
        "task 查找必须与线性扫描逐项一致"
    );
    let task_lookup_scan_ms = {
        let mut runs = Vec::new();
        for _ in 0..5 {
            let started = Instant::now();
            let found = local_snapshot
                .tasks
                .iter()
                .find(|task| task.id == lookup_id)
                .map_or(0, |task| task.id);
            black_box(found);
            runs.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        median(&mut runs)
    };
    let task_lookup_indexed_ms = {
        let mut runs = Vec::new();
        for _ in 0..5 {
            let started = Instant::now();
            let mut acc = 0i64;
            for _ in 0..1000 {
                acc += local_snapshot.task(lookup_id).map_or(0, |task| task.id);
            }
            black_box(acc);
            runs.push(started.elapsed().as_secs_f64() * 1000.0 / 1000.0);
        }
        median(&mut runs)
    };
    // 逾期边界推进（R81）：全表扫描 vs 快照 due_counts 有序索引 range O(log N)。
    let overdue_probe_now = summary_ctx.today_zero;
    let expected_overdue_boundary =
        logic::next_overdue_boundary(&local_snapshot.tasks, overdue_probe_now);
    assert_eq!(
        local_snapshot.next_overdue_boundary_after(overdue_probe_now),
        expected_overdue_boundary,
        "快照截止索引推进必须与全表扫描逐项一致"
    );
    assert!(
        expected_overdue_boundary.is_some(),
        "夹具应存在未完成未来截止任务（用于逾期边界指标）"
    );
    let overdue_boundary_scan_ms = {
        let mut runs = Vec::new();
        for _ in 0..5 {
            let started = Instant::now();
            let boundary = logic::next_overdue_boundary(&local_snapshot.tasks, overdue_probe_now);
            black_box(boundary);
            runs.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        median(&mut runs)
    };
    let overdue_boundary_indexed_ms = {
        let mut runs = Vec::new();
        for _ in 0..5 {
            let started = Instant::now();
            let mut acc = 0i64;
            for _ in 0..1000 {
                acc += local_snapshot
                    .next_overdue_boundary_after(overdue_probe_now)
                    .unwrap_or(0);
            }
            black_box(acc);
            runs.push(started.elapsed().as_secs_f64() * 1000.0 / 1000.0);
        }
        median(&mut runs)
    };
    // 项目按 id 查找（R82）：全表 projects.iter().find 最坏情形（表尾命中）vs 快照 project_by_id 下标表 O(1)。
    let project_base_id = 800_000_000_i64;
    let project_now_ms = Local::now().timestamp_millis();
    for offset in 0..tasks {
        local_snapshot
            .insert_project_local(synthetic_project(project_base_id + offset, project_now_ms));
    }
    let project_lookup_id = local_snapshot
        .projects
        .last()
        .expect("snapshot projects")
        .id;
    assert_eq!(
        local_snapshot
            .projects
            .iter()
            .find(|project| project.id == project_lookup_id)
            .map(|project| project.id),
        local_snapshot
            .project(project_lookup_id)
            .map(|project| project.id),
        "project 查找必须与线性扫描逐项一致"
    );
    let project_lookup_scan_ms = {
        let mut runs = Vec::new();
        for _ in 0..5 {
            let started = Instant::now();
            let found = local_snapshot
                .projects
                .iter()
                .find(|project| project.id == project_lookup_id)
                .map_or(0, |project| project.id);
            black_box(found);
            runs.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        median(&mut runs)
    };
    let project_lookup_indexed_ms = {
        let mut runs = Vec::new();
        for _ in 0..5 {
            let started = Instant::now();
            let mut acc = 0i64;
            for _ in 0..1000 {
                acc += local_snapshot
                    .project(project_lookup_id)
                    .map_or(0, |project| project.id);
            }
            black_box(acc);
            runs.push(started.elapsed().as_secs_f64() * 1000.0 / 1000.0);
        }
        median(&mut runs)
    };
    let now_ms = Local::now().timestamp_millis();
    let base_id = 900_000_000_i64 + tasks;
    let mut local_create_ms = Vec::new();
    let mut local_create_alloc = Vec::new();
    for batch in 0..3 {
        let mut elapsed = 0.0;
        let mut allocated = 0u64;
        for step in 0..200 {
            let id = base_id + (batch * 1000 + step) as i64;
            let task = synthetic_task(id, "scorecard-local-create", now_ms);
            reset_total();
            let started = Instant::now();
            local_snapshot.insert_task_local(task, &[1, 2], Some((id, now_ms + 60_000)), now_ms);
            elapsed += started.elapsed().as_secs_f64() * 1000.0;
            allocated += total_alloc();
            black_box(local_snapshot.remove_task_local(id, now_ms));
        }
        local_create_ms.push(elapsed / 200.0);
        local_create_alloc.push(allocated / 200);
    }
    let mut local_delete_ms = Vec::new();
    let mut local_delete_alloc = Vec::new();
    for _ in 0..3 {
        reset_total();
        let started = Instant::now();
        for _ in 0..100 {
            let mid = local_snapshot.tasks.len() / 2;
            let id = local_snapshot.tasks[mid].id;
            black_box(local_snapshot.remove_task_local(id, now_ms));
        }
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        local_delete_ms.push(elapsed / 100.0);
        local_delete_alloc.push(total_alloc() / 100);
    }

    // 6b) 标签反查索引：稀有标签（命中 3 条）对照全表逐任务扫 task_label_index。
    let rare_label_id = 900_000_777_i64;
    let mut sample_indices = vec![
        0usize,
        local_snapshot.tasks.len() / 2,
        local_snapshot.tasks.len().saturating_sub(1),
    ];
    sample_indices.sort_unstable();
    sample_indices.dedup();
    for &index in &sample_indices {
        if let Some(task_id) = local_snapshot.tasks.get(index).map(|task| task.id) {
            local_snapshot.attach_label_local(task_id, rare_label_id);
        }
    }
    let rare_label_hits = local_snapshot.label_task_indices(rare_label_id).len();
    assert_eq!(
        rare_label_hits,
        local_snapshot.tasks.len().min(3),
        "稀有标签命中数"
    );
    let mut label_scan_ms = Vec::new();
    for _ in 0..5 {
        let started = Instant::now();
        let mut hits = 0usize;
        for task in &local_snapshot.tasks {
            if local_snapshot
                .task_label_index
                .get(&task.id)
                .is_some_and(|ids| ids.contains(&rare_label_id))
            {
                hits += 1;
            }
        }
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        black_box(hits);
        label_scan_ms.push(elapsed);
    }
    let label_lookup_iterations = 2000usize;
    let mut label_index_ms_runs = Vec::new();
    let mut label_index_alloc_runs = Vec::new();
    for _ in 0..5 {
        reset_total();
        let started = Instant::now();
        for _ in 0..label_lookup_iterations {
            let hits = local_snapshot
                .label_task_indices(black_box(rare_label_id))
                .len();
            black_box(hits);
        }
        label_index_ms_runs
            .push(started.elapsed().as_secs_f64() * 1000.0 / label_lookup_iterations as f64);
        label_index_alloc_runs.push(total_alloc() / label_lookup_iterations as u64);
    }
    let label_prefilter = |task: &orbit_core::models::business::TodoTaskListItem| {
        local_snapshot
            .task_label_index
            .get(&task.id)
            .is_some_and(|ids| ids.contains(&rare_label_id))
    };
    let mut label_projection_scan_ms = Vec::new();
    for _ in 0..5 {
        let started = Instant::now();
        let projection = logic::build_list_projection(
            &local_snapshot.tasks,
            selection,
            &prefs,
            "",
            &collapsed,
            Some(&label_prefilter),
        );
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        black_box((projection.rows.len(), projection.indices.len()));
        label_projection_scan_ms.push(elapsed);
    }
    let rare_candidates = local_snapshot.label_task_indices(rare_label_id);
    let label_projection_iterations = 200usize;
    let mut label_projection_index_ms_runs = Vec::new();
    for _ in 0..5 {
        let started = Instant::now();
        let mut sink = 0usize;
        for _ in 0..label_projection_iterations {
            let projection = logic::build_list_projection_indexed(
                &local_snapshot.tasks,
                None,
                Some(rare_candidates),
                selection,
                &prefs,
                "",
                &collapsed,
                Some(&label_prefilter),
            );
            sink = sink.wrapping_add(projection.rows.len() + projection.indices.len());
            black_box(sink);
        }
        label_projection_index_ms_runs
            .push(started.elapsed().as_secs_f64() * 1000.0 / label_projection_iterations as f64);
    }
    let full_label_projection = logic::build_list_projection(
        &local_snapshot.tasks,
        selection,
        &prefs,
        "",
        &collapsed,
        Some(&label_prefilter),
    );
    let indexed_label_projection = logic::build_list_projection_indexed(
        &local_snapshot.tasks,
        None,
        Some(rare_candidates),
        selection,
        &prefs,
        "",
        &collapsed,
        Some(&label_prefilter),
    );
    assert_eq!(
        indexed_label_projection.indices, full_label_projection.indices,
        "标签候选投影必须与全量扫描同序"
    );
    assert_eq!(
        indexed_label_projection.rows.len(),
        full_label_projection.rows.len()
    );

    // 6c) 项目反查索引：稀有项目（命中 3 条）对照全表逐任务扫 project_id 与候选投影。
    let rare_project_id = 900_000_991_i64;
    for index in &sample_indices {
        if let Some(mut task) = local_snapshot.tasks.get(*index).cloned() {
            task.project_id = Some(rare_project_id);
            local_snapshot.replace_task_local(task, now_ms);
        }
    }
    let rare_project_hits = local_snapshot.project_task_indices(rare_project_id).len();
    assert_eq!(
        rare_project_hits,
        local_snapshot.tasks.len().min(3),
        "稀有项目命中数"
    );
    let rare_project_scope: HashSet<i64> = HashSet::from([rare_project_id]);
    let mut project_scan_ms = Vec::new();
    for _ in 0..5 {
        let started = Instant::now();
        let mut hits = 0usize;
        for task in &local_snapshot.tasks {
            if task
                .project_id
                .is_some_and(|project_id| rare_project_scope.contains(&project_id))
            {
                hits += 1;
            }
        }
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        black_box(hits);
        project_scan_ms.push(elapsed);
    }
    let project_lookup_iterations = 2000usize;
    let mut project_index_ms_runs = Vec::new();
    let mut project_index_alloc_runs = Vec::new();
    for _ in 0..5 {
        reset_total();
        let started = Instant::now();
        for _ in 0..project_lookup_iterations {
            let hits = local_snapshot
                .project_task_indices(black_box(rare_project_id))
                .len();
            black_box(hits);
        }
        project_index_ms_runs
            .push(started.elapsed().as_secs_f64() * 1000.0 / project_lookup_iterations as f64);
        project_index_alloc_runs.push(total_alloc() / project_lookup_iterations as u64);
    }
    let project_prefilter = |task: &orbit_core::models::business::TodoTaskListItem| {
        task.project_id
            .is_some_and(|project_id| rare_project_scope.contains(&project_id))
    };
    let mut project_projection_scan_ms = Vec::new();
    for _ in 0..5 {
        let started = Instant::now();
        let projection = logic::build_list_projection(
            &local_snapshot.tasks,
            selection,
            &prefs,
            "",
            &collapsed,
            Some(&project_prefilter),
        );
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        black_box((projection.rows.len(), projection.indices.len()));
        project_projection_scan_ms.push(elapsed);
    }
    let rare_project_candidates = local_snapshot.project_task_indices(rare_project_id);
    // 1000 次均摊压噪：候选投影单次仅 4µs 级，迭代过少易被调度抖动放大出 ≠1000× 的假红线。
    let project_projection_iterations = 1000usize;
    let mut project_projection_index_ms_runs = Vec::new();
    for _ in 0..5 {
        let started = Instant::now();
        let mut sink = 0usize;
        for _ in 0..project_projection_iterations {
            let projection = logic::build_list_projection_indexed(
                &local_snapshot.tasks,
                None,
                Some(rare_project_candidates),
                selection,
                &prefs,
                "",
                &collapsed,
                Some(&project_prefilter),
            );
            sink = sink.wrapping_add(projection.rows.len() + projection.indices.len());
            black_box(sink);
        }
        project_projection_index_ms_runs
            .push(started.elapsed().as_secs_f64() * 1000.0 / project_projection_iterations as f64);
    }
    let full_project_projection = logic::build_list_projection(
        &local_snapshot.tasks,
        selection,
        &prefs,
        "",
        &collapsed,
        Some(&project_prefilter),
    );
    let indexed_project_projection = logic::build_list_projection_indexed(
        &local_snapshot.tasks,
        None,
        Some(rare_project_candidates),
        selection,
        &prefs,
        "",
        &collapsed,
        Some(&project_prefilter),
    );
    assert_eq!(
        indexed_project_projection.indices, full_project_projection.indices,
        "项目候选投影必须与全量扫描同序"
    );
    assert_eq!(
        indexed_project_projection.rows.len(),
        full_project_projection.rows.len()
    );
    drop(local_snapshot);

    // 6) 统计聚合（core 只读 API）与本地写后增量刷新。
    let year = Local::now().year() as i64;
    let mut stats_ms = Vec::new();
    let mut stats_alloc = Vec::new();
    for _ in 0..3 {
        reset_total();
        let started = Instant::now();
        let aggregate = rt
            .block_on(stats_api::aggregate(&pool, Some(year)))
            .expect("stats aggregate");
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        let allocated = total_alloc();
        black_box(aggregate.by_project.len());
        stats_ms.push(elapsed);
        stats_alloc.push(allocated);
    }
    let (mut incremental_agg, mut incremental_index) = rt
        .block_on(stats_api::aggregate_with_index(&pool, Some(year)))
        .expect("stats aggregate with index");
    let done_row: Option<(i64, Option<i64>, Option<i64>, i64)> = rt
        .block_on(
            sqlx::query_as(
                "SELECT done, done_at, project_id, priority FROM todo_tasks \
                 WHERE is_deleted = 0 AND done = 1 AND done_at IS NOT NULL LIMIT 1",
            )
            .fetch_optional(&pool),
        )
        .expect("query done row");
    let (old_fact, new_fact) = match done_row {
        Some((_, done_at, project_id, priority)) => (
            stats_api::StatsTaskFact {
                done: 1,
                done_at,
                project_id,
                priority,
            },
            stats_api::StatsTaskFact {
                done: 0,
                done_at: None,
                project_id,
                priority,
            },
        ),
        None => (
            stats_api::StatsTaskFact {
                done: 1,
                done_at: Some(Local::now().timestamp_millis()),
                project_id: None,
                priority: 0,
            },
            stats_api::StatsTaskFact {
                done: 0,
                done_at: None,
                project_id: None,
                priority: 0,
            },
        ),
    };
    let mut stats_after_toggle_ms = Vec::new();
    let mut stats_after_toggle_alloc = Vec::new();
    for _ in 0..5 {
        let now = Local::now().timestamp_millis();
        let change = stats_api::StatsTaskChange {
            old: Some(old_fact),
            new: Some(new_fact),
            projects: Vec::new(),
            now_ms: now,
        };
        reset_total();
        let started = Instant::now();
        let applied = incremental_index.apply_task_change(&mut incremental_agg, &change);
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        let allocated = total_alloc();
        assert!(applied, "统计增量应可精确应用");
        black_box(incremental_agg.overview.total);
        let revert = stats_api::StatsTaskChange {
            old: Some(new_fact),
            new: Some(old_fact),
            projects: Vec::new(),
            now_ms: now,
        };
        assert!(incremental_index.apply_task_change(&mut incremental_agg, &revert));
        stats_after_toggle_ms.push(elapsed);
        stats_after_toggle_alloc.push(allocated);
    }

    // 6) 写路径基线：创建任务（DB 写）与「创建 + 整快照刷新」。
    let mut create_ms = Vec::new();
    let mut create_reload_ms = Vec::new();
    let mut create_reload_alloc = Vec::new();
    for sample in 0..3 {
        let title = format!("scorecard-create-{}-{sample}", std::process::id());
        let started = Instant::now();
        let task = rt
            .block_on(service::create_task_full(
                &pool,
                title.clone(),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                false,
            ))
            .expect("create task");
        let id = task.id;
        create_ms.push(started.elapsed().as_secs_f64() * 1000.0);

        reset_total();
        let started = Instant::now();
        let reloaded = rt
            .block_on(service::load_snapshot(&pool))
            .expect("reload after create");
        create_reload_ms.push(started.elapsed().as_secs_f64() * 1000.0);
        create_reload_alloc.push(total_alloc());
        black_box(reloaded.tasks.len());

        rt.block_on(async {
            let _ = service::delete_task(&pool, id).await;
            let _ = service::purge_task(&pool, id).await;
        });
    }

    // 7) 删除任务（DB 写）基线。
    let mut delete_ms = Vec::new();
    for sample in 0..3 {
        let title = format!("scorecard-delete-{}-{sample}", std::process::id());
        let id = rt
            .block_on(service::create_task_full(
                &pool, title, None, None, None, None, None, None, None, false,
            ))
            .expect("create cleanup task")
            .id;
        let started = Instant::now();
        rt.block_on(service::delete_task(&pool, id))
            .expect("delete task");
        delete_ms.push(started.elapsed().as_secs_f64() * 1000.0);
        rt.block_on(service::purge_task(&pool, id)).ok();
    }

    let mut out = Map::new();
    out.insert("tasks".into(), json!(tasks));
    out.insert("snapshotTasks".into(), json!(task_count));
    out.insert(
        "snapshotLoadMs".into(),
        json!(round_ms(median(&mut load_ms_runs))),
    );
    out.insert(
        "snapshotLoadAllocBytes".into(),
        json!(median_u64(&mut load_alloc_runs)),
    );
    out.insert(
        "snapshotRetainedBytes".into(),
        json!(median_u64(&mut retained_runs)),
    );
    out.insert(
        "listProjectionMs".into(),
        json!(round_ms(median(&mut projection_ms))),
    );
    out.insert(
        "listProjectionAllocBytes".into(),
        json!(median_u64(&mut projection_alloc)),
    );
    out.insert(
        "searchScanMs".into(),
        json!(round_ms(median(&mut search_ms))),
    );
    out.insert(
        "searchScanAllocBytes".into(),
        json!(median_u64(&mut search_alloc)),
    );
    out.insert(
        "highlightLegacyMs".into(),
        json!(round_precise(highlight_legacy_ms, 6)),
    );
    out.insert(
        "highlightFastMs".into(),
        json!(round_precise(highlight_fast_ms, 6)),
    );
    out.insert(
        "highlightLegacyAllocBytes".into(),
        json!(highlight_legacy_alloc),
    );
    out.insert(
        "highlightFastAllocBytes".into(),
        json!(highlight_fast_alloc),
    );
    out.insert(
        "searchUnigramScanMs".into(),
        json!(round_precise(search_unigram_scan_ms, 4)),
    );
    out.insert(
        "searchUnigramQueryMs".into(),
        json!(round_precise(search_unigram_query_ms, 7)),
    );
    out.insert(
        "logbookFilterScanMs".into(),
        json!(round_precise(logbook_scan_median, 4)),
    );
    out.insert(
        "logbookFilterCachedMs".into(),
        json!(round_precise(logbook_cached_ms, 7)),
    );
    out.insert(
        "searchIndexBuildMs".into(),
        json!(round_precise(search_index_build_ms, 3)),
    );
    out.insert(
        "searchIndexQueryMs".into(),
        json!(round_precise(search_index_query_ms, 6)),
    );
    out.insert("searchIndexBytes".into(), json!(search_index_bytes));
    out.insert(
        "searchIndexQueryAllocBytes".into(),
        json!(search_index_query_alloc),
    );
    out.insert(
        "visibleCloneMs".into(),
        json!(round_precise(median(&mut clone_ms), 4)),
    );
    out.insert(
        "visibleCloneAllocBytes".into(),
        json!(median_u64(&mut clone_alloc)),
    );
    out.insert(
        "viewBindMs".into(),
        json!(round_precise(median(&mut view_bind_ms), 6)),
    );
    out.insert(
        "viewBindAllocBytes".into(),
        json!(median_u64(&mut view_bind_alloc)),
    );
    out.insert(
        "statsAggregateMs".into(),
        json!(round_ms(median(&mut stats_ms))),
    );
    out.insert(
        "statsAggregateAllocBytes".into(),
        json!(median_u64(&mut stats_alloc)),
    );
    out.insert(
        "statsAfterToggleMs".into(),
        json!(round_precise(median(&mut stats_after_toggle_ms), 4)),
    );
    out.insert(
        "statsAfterToggleAllocBytes".into(),
        json!(median_u64(&mut stats_after_toggle_alloc)),
    );
    out.insert(
        "summaryFullScanMs".into(),
        json!(round_precise(summary_full_ms, 4)),
    );
    out.insert(
        "summaryAfterWriteMs".into(),
        json!(round_precise(summary_after_write_ms, 7)),
    );
    out.insert(
        "quickCountsScanMs".into(),
        json!(round_precise(quick_counts_scan_ms, 4)),
    );
    out.insert(
        "quickCountsO1Ms".into(),
        json!(round_precise(quick_counts_o1_ms, 7)),
    );
    out.insert(
        "taskLookupScanMs".into(),
        json!(round_precise(task_lookup_scan_ms, 4)),
    );
    out.insert(
        "taskLookupIndexedMs".into(),
        json!(round_precise(task_lookup_indexed_ms, 7)),
    );
    out.insert(
        "overdueBoundaryScanMs".into(),
        json!(round_precise(overdue_boundary_scan_ms, 4)),
    );
    out.insert(
        "overdueBoundaryIndexedMs".into(),
        json!(round_precise(overdue_boundary_indexed_ms, 7)),
    );
    out.insert(
        "projectLookupScanMs".into(),
        json!(round_precise(project_lookup_scan_ms, 4)),
    );
    out.insert(
        "projectLookupIndexedMs".into(),
        json!(round_precise(project_lookup_indexed_ms, 7)),
    );
    out.insert(
        "taskCreateMs".into(),
        json!(round_ms(median(&mut create_ms))),
    );
    out.insert(
        "reloadAfterCreateMs".into(),
        json!(round_ms(median(&mut create_reload_ms))),
    );
    out.insert(
        "reloadAfterCreateAllocBytes".into(),
        json!(median_u64(&mut create_reload_alloc)),
    );
    out.insert(
        "taskDeleteMs".into(),
        json!(round_ms(median(&mut delete_ms))),
    );
    out.insert(
        "localCreateMs".into(),
        json!(round_precise(median(&mut local_create_ms), 4)),
    );
    out.insert(
        "localCreateAllocBytes".into(),
        json!(median_u64(&mut local_create_alloc)),
    );
    out.insert(
        "localDeleteMs".into(),
        json!(round_precise(median(&mut local_delete_ms), 4)),
    );
    out.insert(
        "localDeleteAllocBytes".into(),
        json!(median_u64(&mut local_delete_alloc)),
    );
    out.insert(
        "labelFilterScanMs".into(),
        json!(round_precise(median(&mut label_scan_ms), 4)),
    );
    out.insert(
        "labelFilterIndexMs".into(),
        json!(round_precise(median(&mut label_index_ms_runs), 7)),
    );
    out.insert(
        "labelFilterIndexAllocBytes".into(),
        json!(median_u64(&mut label_index_alloc_runs)),
    );
    out.insert(
        "labelProjectionScanMs".into(),
        json!(round_precise(median(&mut label_projection_scan_ms), 4)),
    );
    out.insert(
        "labelProjectionIndexMs".into(),
        json!(round_precise(
            median(&mut label_projection_index_ms_runs),
            6
        )),
    );
    out.insert(
        "projectFilterScanMs".into(),
        json!(round_precise(median(&mut project_scan_ms), 4)),
    );
    out.insert(
        "projectFilterIndexMs".into(),
        json!(round_precise(median(&mut project_index_ms_runs), 7)),
    );
    out.insert(
        "projectFilterIndexAllocBytes".into(),
        json!(median_u64(&mut project_index_alloc_runs)),
    );
    out.insert(
        "projectProjectionScanMs".into(),
        json!(round_precise(median(&mut project_projection_scan_ms), 4)),
    );
    out.insert(
        "projectProjectionIndexMs".into(),
        json!(round_precise(
            median(&mut project_projection_index_ms_runs),
            6
        )),
    );
    out
}

/// 冻结的旧高亮实现（R72 基线，仅记分板对照用）：每字符分配一个 `Vec<char>`。
fn legacy_highlight_ranges(text: &str, query: &str) -> Vec<std::ops::Range<usize>> {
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

fn synthetic_task(
    id: i64,
    title: &str,
    now_ms: i64,
) -> orbit_core::models::business::TodoTaskListItem {
    orbit_core::models::business::TodoTaskListItem {
        id,
        title: title.to_string(),
        description: None,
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
        created_at: now_ms,
        updated_at: now_ms,
    }
}

fn synthetic_project(id: i64, now_ms: i64) -> orbit_core::models::business::TodoProject {
    orbit_core::models::business::TodoProject {
        id,
        uuid: format!("proj-{id}"),
        title: format!("项目 {id}"),
        description: None,
        hex_color: "#3B82F6".to_string(),
        sort_order: id as f64,
        parent_uuid: None,
        review_interval_days: None,
        review_last_at: None,
        review_snooze_until: None,
        is_archived: 0,
        is_deleted: 0,
        created_at: now_ms,
        updated_at: now_ms,
        deleted_at: None,
        version: 1,
    }
}

fn round_precise(value: f64, digits: i32) -> f64 {
    let factor = 10_f64.powi(digits);
    (value * factor).round() / factor
}

fn main() {
    let args = parse_args();
    let _ = orbit_core::context::set_device_id(format!("gpui-scorecard-{}", std::process::id()));
    let rt = runtime();
    let mut datasets = Map::new();
    for tasks in args.datasets {
        eprintln!("scorecard: measuring dataset {tasks}");
        let metrics = measure_dataset(tasks, &args.seed_dir, &rt);
        datasets.insert(tasks.to_string(), Value::Object(metrics));
    }
    let payload = json!({
        "schema": 1,
        "generatedAt": chrono::Utc::now().to_rfc3339(),
        "datasets": datasets,
    });
    let text = serde_json::to_string_pretty(&payload).expect("serialize scorecard");
    if let Some(out) = args.out {
        if let Some(parent) = out.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(&out, format!("{text}\n")).expect("write scorecard json");
        eprintln!("scorecard: wrote {}", out.display());
    } else {
        println!("{text}");
    }
}
