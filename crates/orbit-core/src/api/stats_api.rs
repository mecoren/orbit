//! stats_api — 统计仪表盘（只读聚合，无新增表、不进同步白名单）
//!
//! 口径：以 `done_at`（完成时刻）为唯一事实来源，只统计存活任务
//!（`is_deleted=0`）；软删墓碑行进回收站后不参与统计（完成度不应因删行漂移）。
//! 日界：`done_at` 为 UTC 毫秒时间戳，分桶按**本地时区**日界
//!（chrono::Local，与前端 date-fns / Dart 本地日期语义一致）。日界换算在
//! Rust 侧完成后，SQL 仅按天数值 GROUP BY——单机单时区，无需参数化时区。
//!
//! 热力图按**年**聚合（2026-09-10 对齐 wait-home 活动热力图）：
//! - 当前年 = 滚动 365 天（今天往前 364 天到今天，跨年覆盖去年同日至今）；
//! - 历史年 = 完整 1 月 1 日 ~ 12 月 31 日；
//! - `available_years` 汇总有完成记录的年份（升序去重，空则回退 [当前年]），
//!   供 UI 右侧年份 pill 列表。
//!
//! 一次性聚合（overview / heatmap / streak / by_project / by_priority /
//! by_weekday / available_years 七路一次往返），单次 UI 渲染一调用即可。

use chrono::{Datelike, Offset, TimeZone, Utc};
use serde::Serialize;
use sqlx::SqlitePool;

use crate::error::CoreResult;

// ============================================================================
// 返回结构（serde 平铺给两端薄壳直读）
// ============================================================================

/// 总览卡：任务规模 + 近期完成节奏
#[derive(Debug, Clone, Serialize)]
pub struct StatsOverview {
    /// 存活任务总数
    pub total: i64,
    /// 未完成（done=0）
    pub pending: i64,
    /// 已完成（done=1 且 done_at 非空）
    pub done: i64,
    /// 近 7 天完成数（含今天，本地日界）
    pub done_last_7d: i64,
    /// 近 30 天完成数（含今天，本地日界）
    pub done_last_30d: i64,
}

/// 热力图单格（本地日期，YYYY-MM-DD）
#[derive(Debug, Clone, Serialize)]
pub struct HeatmapCell {
    /// 本地日期（YYYY-MM-DD）
    pub date: String,
    /// 当日完成数
    pub count: i64,
}

/// 热力图数据：按年逐日计数（含零完成日，前端直接铺格）
#[derive(Debug, Clone, Serialize)]
pub struct HeatmapData {
    /// 热力图年份（UI 传入的 year 原样回显）
    pub year: i64,
    /// 年份窗口首日（含）：当前年 = 今天往前 364 天；历史年 = {year}-01-01
    pub start_date: String,
    /// 窗口末日（含）：当前年 = 今天；历史年 = {year}-12-31
    pub end_date: String,
    pub cells: Vec<HeatmapCell>,
}

/// 连续完成天数（GitHub / TickTick 式 streak）
#[derive(Debug, Clone, Serialize)]
pub struct StreakData {
    /// 当前连续完成天数
    ///
    /// 断档规则：今天有完成 → 从今天往前数；今天没有 → 从昨天往前数（昨天
    /// 必须有完成才算 >0，否则 0，今天的不确定性不惩罚也不奖励）。
    pub current: i64,
    /// 历史最长连续天数
    pub best: i64,
    /// 今天（本地）是否已有完成
    pub done_today: bool,
}

/// 项目维度分布行（NULL 项目聚合为「未分组」）
///
/// `project_uuid` 而不是本地自增 `id`：统计结果要跨设备可比（端到端测试
/// 2026-11-10 实测 `by_project[].project_id` 三端不同，仅因项目插入顺序不同）。
/// 前端只拿它做列表 key / 未分组判据，不参与数据库查询。
#[derive(Debug, Clone, Serialize)]
pub struct ProjectDistRow {
    pub project_uuid: Option<String>,
    /// 项目名（未分组时 None，前端显示「未分组」）
    pub project_title: Option<String>,
    /// 项目自选色（未分组时 None；前端条形图按此着色，空串回落待办强调色）
    pub project_hex_color: Option<String>,
    /// 已完成任务数
    pub done_count: i64,
    /// 未完成任务数
    pub pending_count: i64,
}

/// 优先级分布行（priority 0-4，与种子选项 low..immediate 对齐）
#[derive(Debug, Clone, Serialize)]
pub struct PriorityDistRow {
    pub priority: i64,
    pub done_count: i64,
    pub pending_count: i64,
}

/// 星期分布行（weekday 0=周一 … 6=周日，与周日历一致）
#[derive(Debug, Clone, Serialize)]
pub struct WeekdayDistRow {
    pub weekday: i64,
    pub done_count: i64,
}

/// 单任务行的统计最小投影（overview / heatmap / streak / weekday /
/// project / priority 分布共用；一次全表扫描产出全部维度）。
#[derive(Debug, sqlx::FromRow)]
struct TaskStatRow {
    done: i64,
    done_at: Option<i64>,
    project_id: Option<i64>,
    priority: i64,
}

/// 天 → 毫秒
#[cfg(test)]
const DAY_MS: i64 = 86_400_000;

// ============================================================================
// 时间工具（本地时区日界）
// ============================================================================

/// 本地日期序号（days since epoch）——streak/窗口运算的整数域。
/// 2026-09-10 修正：原 ordinal0 + year*366 拼接在跨年边界不单调（12-31 与
/// 次年 1-1 相差 366-365 不等，滚动窗口起点直接暴露 366 格错位），
/// 换 num_days_from_ce 单调换算（chrono 内置历法，与 day_index_to_date 对偶）。
///
/// `pub(crate)`：digest_api 的「每日一次」记账键同用此口径（同一份日界换算，
/// 避免两处实现漂移）。
pub(crate) fn local_day_index(ts_ms: i64) -> i64 {
    let local = Utc
        .timestamp_millis_opt(ts_ms)
        .single()
        .unwrap_or_else(|| Utc.timestamp_millis_opt(0).single().unwrap())
        .with_timezone(&chrono::Local);
    local.num_days_from_ce() as i64 - 719_163 // 1970-01-01 起 0 基
}

// ============================================================================
// 聚合实现
// ============================================================================

/// 完成行的本地日期预计算（单遍 chrono 本地时区换算，供总览/热力图/streak/
/// 星期/年份五路复用；此前每路各自再转一次，100k 档约 5× 本地换算）。
#[derive(Clone, Copy)]
struct DoneDayInfo {
    day_idx: i64,
    weekday: i64,
    year: i64,
}

fn collect_done_days(rows: &[TaskStatRow]) -> Vec<DoneDayInfo> {
    // 本地时区偏移按 UTC 日缓存：日内（起/中/末三点）偏移不变则整日复用，
    // 把每行一次 chrono 本地换算降到每日 3 次；夏令时切换日回落逐行精确换算。
    // bounded: 键 = 完成时刻覆盖的 UTC 日数（数据时间跨度），函数返回即释放
    let mut offset_cache: std::collections::HashMap<i64, Option<i32>> =
        std::collections::HashMap::new();
    rows.iter()
        .filter(|row| row.done == 1)
        .filter_map(|row| row.done_at)
        .map(|ts| {
            let local = local_datetime_cached(ts, &mut offset_cache);
            DoneDayInfo {
                day_idx: local.num_days_from_ce() as i64 - 719_163,
                weekday: local.weekday().num_days_from_monday() as i64,
                year: local.year() as i64,
            }
        })
        .collect()
}

/// 某 UTC 时刻的本地时区偏移（秒）。
fn local_offset_secs(ts: i64) -> i32 {
    Utc.timestamp_millis_opt(ts)
        .single()
        .unwrap_or_else(|| Utc.timestamp_millis_opt(0).single().unwrap())
        .with_timezone(&chrono::Local)
        .offset()
        .fix()
        .local_minus_utc()
}

/// 带按日偏移缓存的本地时间换算；偏移在日内不稳定的日子回退 `chrono::Local`。
fn local_datetime_cached(
    ts: i64,
    cache: &mut std::collections::HashMap<i64, Option<i32>>,
) -> chrono::DateTime<chrono::FixedOffset> {
    let utc = Utc
        .timestamp_millis_opt(ts)
        .single()
        .unwrap_or_else(|| Utc.timestamp_millis_opt(0).single().unwrap());
    let day = ts.div_euclid(86_400_000);
    let offset = *cache.entry(day).or_insert_with(|| {
        let start = day * 86_400_000;
        let a = local_offset_secs(start);
        let b = local_offset_secs(start + 43_200_000);
        let c = local_offset_secs(start + 86_399_999);
        (a == b && b == c).then_some(a)
    });
    match offset {
        Some(secs) => chrono::FixedOffset::east_opt(secs)
            .expect("cached local offset in range")
            .from_utc_datetime(&utc.naive_utc()),
        None => utc.with_timezone(&chrono::Local).fixed_offset(),
    }
}

/// 一次性聚合入口（UI 单次调用拿到全部卡片；year 为热力图年份，None = 当前年）
pub async fn aggregate(pool: &SqlitePool, year: Option<i64>) -> CoreResult<StatsAggregate> {
    // 年份钳制到有意义的区间（避免离谱输入拉爆铺格循环）
    let current_year = chrono::Local::now().year() as i64;
    let year = year.unwrap_or(current_year).clamp(1900, 9999);

    // 五路 impl 共享同一份全表行与同一份完成行本地日期预计算；
    // 项目/优先级分布也在 Rust 侧同遍分桶（替代两条独立 SQL GROUP BY 全表扫描）
    let rows = fetch_stat_rows(pool).await?;
    let projects = fetch_project_meta(pool).await?;
    let done_days = collect_done_days(&rows);
    let overview = stats_overview_from_info(&rows, &done_days);
    let heatmap = stats_heatmap_from_info(&done_days, year);
    let streak = stats_streak_from_info(&done_days);
    let by_weekday = stats_by_weekday_from_info(&done_days);
    let available_years = stats_available_years_from_info(&done_days);
    let by_project = stats_by_project_from_rows(&rows, &projects);
    let by_priority = stats_by_priority_from_rows(&rows);

    Ok(StatsAggregate {
        overview,
        heatmap,
        streak,
        by_project,
        by_priority,
        by_weekday,
        available_years,
    })
}

/// 单任务行最小投影（仅供本模块测试构造，功能代码走一次性聚合）
pub async fn stats_overview(pool: &SqlitePool) -> CoreResult<StatsOverview> {
    let rows = fetch_stat_rows(pool).await?;
    stats_overview_impl(&rows).await
}

// bounded-by-lifecycle: 统计聚合的全表行临时集合，函数返回即释放（只读聚合必须全量扫）
async fn fetch_stat_rows(pool: &SqlitePool) -> CoreResult<Vec<TaskStatRow>> {
    // 优先走池连接原始 sqlite3 句柄定长列直读（100k 行免逐列 sqlx 解码）；
    // 任何错误回落通用异步通道，保证语义一致。
    if let Ok(rows) = crate::db::snapshot_fast::read_stats_rows(pool).await {
        return Ok(rows
            .into_iter()
            .map(|(done, done_at, project_id, priority)| TaskStatRow {
                done,
                done_at,
                project_id,
                priority,
            })
            .collect());
    }
    let rows: Vec<TaskStatRow> = sqlx::query_as(
        "SELECT done, done_at, project_id, priority FROM todo_tasks WHERE is_deleted = 0",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

fn stats_overview_from_info(rows: &[TaskStatRow], done_days: &[DoneDayInfo]) -> StatsOverview {
    let total = rows.len() as i64;
    let done = rows.iter().filter(|r| r.done == 1).count() as i64;
    let pending = total - done;

    let today_idx = local_day_index(now_ms());
    let in_last = |n: i64| {
        done_days
            .iter()
            .filter(|row| row.day_idx >= today_idx - (n - 1))
            .count() as i64
    };
    StatsOverview {
        total,
        pending,
        done,
        done_last_7d: in_last(7),
        done_last_30d: in_last(30),
    }
}

async fn stats_overview_impl(rows: &[TaskStatRow]) -> CoreResult<StatsOverview> {
    Ok(stats_overview_from_info(rows, &collect_done_days(rows)))
}

/// 热力图年份窗口（本地日期）：当前年 = 滚动 365 天（今天往前 364 天到今天，
/// 跨年覆盖去年同日至今，与 wait-home 活动热力图同口径）；历史年 = 完整年
fn heatmap_year_range(year: i64) -> (chrono::NaiveDate, chrono::NaiveDate) {
    let today_local = chrono::Local::now().date_naive();
    if year == today_local.year() as i64 {
        (today_local - chrono::Duration::days(364), today_local)
    } else {
        (
            chrono::NaiveDate::from_ymd_opt(year as i32, 1, 1).unwrap(),
            chrono::NaiveDate::from_ymd_opt(year as i32, 12, 31).unwrap(),
        )
    }
}

/// 天序号（days since epoch）→ 本地日期（窗口铺格用）
fn day_index_to_date(idx: i64) -> chrono::NaiveDate {
    chrono::NaiveDate::from_num_days_from_ce_opt(idx as i32 + 719_163)
        .unwrap_or_else(|| chrono::NaiveDate::from_ymd_opt(1970, 1, 1).unwrap())
}

fn stats_heatmap_from_info(done_days: &[DoneDayInfo], year: i64) -> HeatmapData {
    let (from, to) = heatmap_year_range(year);
    // 逐日铺格：日期序号整除即本地日界（chrono NaiveDate 全程本地语义，
    // 与 done_at 毫秒 → 本地日 index 的 local_day_index 口径一致）
    // 直接从 NaiveDate 取日序号：`and_utc().timestamp_millis()` 再经
    // `local_day_index` 换算会**多绕一次 UTC**，负偏移时区（UTC-5 等）整体
    // 前移一天——窗口变成「上一年 12-31 ~ 当年 12-30」，丢掉当年 12-31。
    // 东八区恰好正确，所以既有单测不会红。
    let start_idx = from.num_days_from_ce() as i64 - 719_163;
    let end_idx = to.num_days_from_ce() as i64 - 719_163;

    let mut counts: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
    for row in done_days {
        if row.day_idx >= start_idx && row.day_idx <= end_idx {
            *counts.entry(row.day_idx).or_insert(0) += 1;
        }
    }

    let total_days = (end_idx - start_idx + 1) as usize;
    let cells: Vec<HeatmapCell> = (0..total_days)
        .map(|offset| {
            let idx = start_idx + offset as i64;
            HeatmapCell {
                date: day_index_to_date(idx).format("%Y-%m-%d").to_string(),
                count: counts.get(&idx).copied().unwrap_or(0),
            }
        })
        .collect();

    HeatmapData {
        year,
        start_date: cells.first().map(|c| c.date.clone()).unwrap_or_default(),
        end_date: cells.last().map(|c| c.date.clone()).unwrap_or_default(),
        cells,
    }
}

#[cfg(test)]
async fn stats_heatmap_impl(rows: &[TaskStatRow], year: i64) -> CoreResult<HeatmapData> {
    Ok(stats_heatmap_from_info(&collect_done_days(rows), year))
}

/// 可选年份：汇总全部完成记录的年份（升序去重；无任何完成记录回退 [当前年]）。
/// 只按 done_at 聚合（与热力图同口径），不看创建时间——补录的历史完成也该能切到。
fn stats_available_years_from_info(done_days: &[DoneDayInfo]) -> Vec<i64> {
    let current_year = chrono::Local::now().year() as i64;
    let mut years: std::collections::BTreeSet<i64> = done_days
        .iter()
        .map(|row| row.year)
        .filter(|&y| (1900..=current_year).contains(&y))
        .collect();
    if years.is_empty() {
        years.insert(current_year);
    }
    years.into_iter().collect()
}

#[cfg(test)]
async fn stats_available_years_impl(rows: &[TaskStatRow]) -> CoreResult<Vec<i64>> {
    Ok(stats_available_years_from_info(&collect_done_days(rows)))
}

/// streak 双值计算（纯函数，单测注入固定日集）
fn compute_streak(done_indices: &std::collections::HashSet<i64>, today_idx: i64) -> StreakData {
    let done_today = done_indices.contains(&today_idx);

    // 当前连续：今天有完成从今天起，否则从昨天起（昨天无完成 → 0）
    let anchor = if done_today { today_idx } else { today_idx - 1 };
    let mut current = 0i64;
    let mut idx = anchor;
    while done_indices.contains(&idx) {
        current += 1;
        idx -= 1;
    }

    // 最长连续：排序去重后线性扫
    let mut best = 0i64;
    let mut sorted: Vec<i64> = done_indices.iter().copied().collect();
    sorted.sort_unstable();
    let mut run = 0i64;
    let mut prev: Option<i64> = None;
    for &i in &sorted {
        run = if prev == Some(i - 1) { run + 1 } else { 1 };
        best = best.max(run);
        prev = Some(i);
    }

    StreakData {
        current,
        best,
        done_today,
    }
}

fn stats_streak_from_info(done_days: &[DoneDayInfo]) -> StreakData {
    let today_idx = local_day_index(now_ms());
    let done_indices: std::collections::HashSet<i64> =
        done_days.iter().map(|row| row.day_idx).collect();
    compute_streak(&done_indices, today_idx)
}

#[cfg(test)]
async fn stats_streak_impl(rows: &[TaskStatRow]) -> CoreResult<StreakData> {
    Ok(stats_streak_from_info(&collect_done_days(rows)))
}

// bounded-by-data: GROUP BY 项目，结果集 = 项目数（百级），与任务总数无关
/// 项目分布元数据（id → (uuid, title, hex_color)；与旧 SQL LEFT JOIN 同口径含全部项目行）。
async fn fetch_project_meta(
    pool: &SqlitePool,
) -> CoreResult<std::collections::HashMap<i64, (String, String, String)>> {
    let rows: Vec<(i64, String, String, String)> =
        sqlx::query_as("SELECT id, uuid, title, hex_color FROM todo_projects")
            .fetch_all(pool)
            .await?;
    Ok(rows
        .into_iter()
        .map(|(id, uuid, title, hex_color)| (id, (uuid, title, hex_color)))
        .collect())
}

/// 项目分布：全表行单遍分桶（替代独立 SQL GROUP BY 全表扫描）。
///
/// 分组键仍按本地 project_id（NULL 归「未分组」），投影出 uuid：自增 id 在换机/
/// 清库重同步后会重排，直接透出会让同一份数据在三端产出不同结果。
/// 排序与旧 SQL `ORDER BY 4 DESC` 一致：按完成数降序（同分保持分组键升序）。
fn stats_by_project_from_rows(
    rows: &[TaskStatRow],
    projects: &std::collections::HashMap<i64, (String, String, String)>,
) -> Vec<ProjectDistRow> {
    let mut buckets: std::collections::BTreeMap<Option<i64>, (i64, i64)> =
        std::collections::BTreeMap::new();
    for row in rows {
        let entry = buckets.entry(row.project_id).or_default();
        if row.done == 1 {
            entry.0 += 1;
        } else {
            entry.1 += 1;
        }
    }
    let mut out: Vec<ProjectDistRow> = buckets
        .into_iter()
        .map(|(project_id, (done, pending))| {
            let meta = project_id.and_then(|id| projects.get(&id));
            ProjectDistRow {
                project_uuid: meta.map(|value| value.0.clone()),
                project_title: meta.map(|value| value.1.clone()),
                project_hex_color: meta.map(|value| value.2.clone()),
                done_count: done,
                pending_count: pending,
            }
        })
        .collect();
    out.sort_by_key(|right| std::cmp::Reverse(right.done_count));
    out
}

/// 优先级分布：全表行单遍分桶（结果行 = 实际出现的优先级档，升序）。
fn stats_by_priority_from_rows(rows: &[TaskStatRow]) -> Vec<PriorityDistRow> {
    let mut buckets: std::collections::BTreeMap<i64, (i64, i64)> =
        std::collections::BTreeMap::new();
    for row in rows {
        let entry = buckets.entry(row.priority).or_default();
        if row.done == 1 {
            entry.0 += 1;
        } else {
            entry.1 += 1;
        }
    }
    buckets
        .into_iter()
        .map(|(priority, (done, pending))| PriorityDistRow {
            priority,
            done_count: done,
            pending_count: pending,
        })
        .collect()
}

#[cfg(test)]
async fn stats_by_project_impl(pool: &SqlitePool) -> CoreResult<Vec<ProjectDistRow>> {
    let rows = fetch_stat_rows(pool).await?;
    let projects = fetch_project_meta(pool).await?;
    Ok(stats_by_project_from_rows(&rows, &projects))
}

#[cfg(test)]
async fn stats_by_priority_impl(pool: &SqlitePool) -> CoreResult<Vec<PriorityDistRow>> {
    let rows = fetch_stat_rows(pool).await?;
    Ok(stats_by_priority_from_rows(&rows))
}

fn stats_by_weekday_from_info(done_days: &[DoneDayInfo]) -> Vec<WeekdayDistRow> {
    // 星期分桶在 Rust 侧做（SQLite 无本地时区日界概念）；预计算见 DoneDayInfo。
    let mut counts = vec![0i64; 7];
    for row in done_days {
        counts[row.weekday as usize] += 1;
    }
    counts
        .into_iter()
        .enumerate()
        .map(|(wd, c)| WeekdayDistRow {
            weekday: wd as i64,
            done_count: c,
        })
        .collect()
}

#[cfg(test)]
async fn stats_by_weekday_impl(rows: &[TaskStatRow]) -> CoreResult<Vec<WeekdayDistRow>> {
    Ok(stats_by_weekday_from_info(&collect_done_days(rows)))
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// 一次性聚合结果
#[derive(Debug, Clone, Serialize)]
pub struct StatsAggregate {
    pub overview: StatsOverview,
    pub heatmap: HeatmapData,
    pub streak: StreakData,
    pub by_project: Vec<ProjectDistRow>,
    pub by_priority: Vec<PriorityDistRow>,
    pub by_weekday: Vec<WeekdayDistRow>,
    /// 热力图可选年份（升序；有完成记录的年份，空则 [当前年]）
    pub available_years: Vec<i64>,
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::business_api;
    use crate::api::business_api::create_todo_task;
    use crate::models::business::TodoTaskCreateInput;

    async fn setup_db() -> SqlitePool {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./src/db/migrations")
            .run(&pool)
            .await
            .unwrap();
        pool
    }

    fn input(title: &str) -> TodoTaskCreateInput {
        TodoTaskCreateInput {
            title: title.to_string(),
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

    /// 造一个已完成任务（done_at 指定）
    async fn seed_done(pool: &SqlitePool, title: &str, done_at: i64, priority: i32) {
        let mut inp = input(title);
        inp.priority = Some(priority);
        inp.done = Some(1);
        inp.done_at = Some(done_at);
        create_todo_task(pool, &inp).await.unwrap();
    }

    async fn seed_pending(pool: &SqlitePool, title: &str, priority: i32) {
        let mut inp = input(title);
        inp.priority = Some(priority);
        create_todo_task(pool, &inp).await.unwrap();
    }

    #[tokio::test]
    async fn overview_counts_and_recent_windows() {
        let pool = setup_db().await;
        let now = now_ms();
        // 今天 1 条、昨天 2 条、10 天前 3 条、60 天前 4 条，待办 2 条
        seed_done(&pool, "a", now, 0).await;
        seed_done(&pool, "b", now - DAY_MS - 3_600_000, 0).await;
        seed_done(&pool, "c", now - DAY_MS - 3_600_000, 0).await;
        seed_done(&pool, "d", now - 10 * DAY_MS, 0).await;
        seed_done(&pool, "e", now - 10 * DAY_MS, 0).await;
        seed_done(&pool, "f", now - 10 * DAY_MS, 0).await;
        seed_done(&pool, "g", now - 60 * DAY_MS, 0).await;
        seed_done(&pool, "h", now - 62 * DAY_MS, 0).await;
        seed_done(&pool, "i", now - 62 * DAY_MS, 0).await;
        seed_done(&pool, "j", now - 62 * DAY_MS, 0).await;
        seed_pending(&pool, "p1", 0).await;
        seed_pending(&pool, "p2", 1).await;

        let rows = fetch_stat_rows(&pool).await.unwrap();
        let o = stats_overview_impl(&rows).await.unwrap();
        assert_eq!(o.total, 12);
        assert_eq!(o.done, 10);
        assert_eq!(o.pending, 2);
        assert_eq!(o.done_last_7d, 3, "今天1 + 昨天2");
        assert_eq!(o.done_last_30d, 6, "再加10天前的3条");
    }

    #[tokio::test]
    async fn heatmap_current_year_rolling_window_and_history_year() {
        let pool = setup_db().await;
        let now = now_ms();
        seed_done(&pool, "t", now, 0).await;
        seed_done(&pool, "y", now - DAY_MS, 0).await;
        seed_done(&pool, "y2", now - DAY_MS, 0).await;

        // 当前年（不传 year）：滚动 365 天窗口
        let rows = fetch_stat_rows(&pool).await.unwrap();
        let h = stats_heatmap_impl(&rows, chrono::Local::now().year() as i64)
            .await
            .unwrap();
        assert_eq!(h.cells.len(), 365, "当前年 = 滚动 365 天");
        let last = h.cells.last().unwrap();
        assert_eq!(last.count, 1, "今天 1 条");
        assert_eq!(h.cells[363].count, 2, "昨天 2 条");
        assert_eq!(h.end_date, last_date_str());

        // 历史年：完整 1/1 ~ 12/31，共 365/366 格；去年同日之后无今天的数据
        let last_year = chrono::Local::now().year() as i64 - 1;
        let h2 = stats_heatmap_impl(&rows, last_year).await.unwrap();
        let expected_days = (chrono::NaiveDate::from_ymd_opt(last_year as i32, 12, 31).unwrap()
            - chrono::NaiveDate::from_ymd_opt(last_year as i32, 1, 1).unwrap())
        .num_days() as usize
            + 1;
        assert_eq!(h2.cells.len(), expected_days);
        assert_eq!(h2.start_date, format!("{last_year}-01-01"));
        assert_eq!(h2.end_date, format!("{last_year}-12-31"));
        // 去年完成（今天-1d 与今天都不落在去年窗口的尾部 = 全 0 除非跨年窗口）
        assert!(
            h2.cells
                .iter()
                .all(|c| c.date.starts_with(&format!("{last_year}-")))
        );
    }

    #[tokio::test]
    async fn available_years_collects_done_years_and_fallback() {
        let pool = setup_db().await;
        // 无完成记录 → [当前年]
        let rows = fetch_stat_rows(&pool).await.unwrap();
        let empty = stats_available_years_impl(&rows).await.unwrap();
        assert_eq!(empty, vec![chrono::Local::now().year() as i64]);

        // 今天 + 去年各一条完成 → 两年都可选（按 done_at，不看创建时间）
        let now = now_ms();
        seed_done(&pool, "t", now, 0).await;
        let last_year = chrono::Local::now().year() as i64 - 1;
        let last_year_ms = chrono::NaiveDate::from_ymd_opt(last_year as i32, 6, 1)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_utc()
            .timestamp_millis();
        seed_done(&pool, "old", last_year_ms, 0).await;

        // seed 后重拉行快照（上面的 rows 是空库时拉的）
        let rows = fetch_stat_rows(&pool).await.unwrap();
        let years = stats_available_years_impl(&rows).await.unwrap();
        assert!(years.contains(&last_year));
        assert!(years.contains(&(chrono::Local::now().year() as i64)));
        // 升序
        assert_eq!(years, {
            let mut v = years.clone();
            v.sort_unstable();
            v
        });
    }

    fn last_date_str() -> String {
        chrono::Local::now()
            .date_naive()
            .format("%Y-%m-%d")
            .to_string()
    }

    #[tokio::test]
    async fn streak_today_and_best() {
        let pool = setup_db().await;
        let now = now_ms();
        // 今天 + 前两天 → current 3；再在 10 天前放一条保证 best 不变 3
        for i in 0..3 {
            seed_done(&pool, &format!("s{i}"), now - i * DAY_MS, 0).await;
        }
        seed_done(&pool, "old", now - 10 * DAY_MS, 0).await;

        let rows = fetch_stat_rows(&pool).await.unwrap();
        let s = stats_streak_impl(&rows).await.unwrap();
        assert!(s.done_today);
        assert_eq!(s.current, 3);
        assert_eq!(s.best, 3);
    }

    #[tokio::test]
    async fn streak_zero_when_yesterday_missed() {
        let pool = setup_db().await;
        let now = now_ms();
        // 只有 10 天前的完成
        seed_done(&pool, "old", now - 10 * DAY_MS, 0).await;

        let rows = fetch_stat_rows(&pool).await.unwrap();
        let s = stats_streak_impl(&rows).await.unwrap();
        assert!(!s.done_today);
        assert_eq!(s.current, 0, "昨天无完成，当前连续为 0");
    }

    #[tokio::test]
    async fn by_priority_and_weekday_bucketing() {
        let pool = setup_db().await;
        let now = now_ms();
        seed_done(&pool, "hi", now, 3).await;
        seed_done(&pool, "hi2", now, 3).await;
        seed_pending(&pool, "lo", 0).await;

        let p = stats_by_priority_impl(&pool).await.unwrap();
        assert!(p.iter().any(|r| r.priority == 3 && r.done_count == 2));
        assert!(p.iter().any(|r| r.priority == 0 && r.pending_count == 1));

        let rows = fetch_stat_rows(&pool).await.unwrap();
        let w = stats_by_weekday_impl(&rows).await.unwrap();
        assert_eq!(w.len(), 7);
        assert_eq!(w.iter().map(|r| r.done_count).sum::<i64>(), 2, "2 条已完成");
    }

    #[tokio::test]
    async fn by_project_carries_project_hex_color() {
        let pool = setup_db().await;
        // 自建项目带自选色；未分组行无色（前端自定中性色）
        let proj = business_api::create_todo_project(
            &pool,
            &crate::models::business::TodoProjectCreateInput {
                title: "工作".to_string(),
                description: None,
                hex_color: Some("#2DB87A".to_string()),
                sort_order: None,
                parent_uuid: None,
            },
        )
        .await
        .unwrap();

        let mut inp = input("t1");
        inp.project_id = Some(proj.id);
        inp.done = Some(1);
        inp.done_at = Some(now_ms());
        create_todo_task(&pool, &inp).await.unwrap();
        seed_pending(&pool, "u1", 0).await;

        let rows = stats_by_project_impl(&pool).await.unwrap();
        let grouped = rows
            .iter()
            .find(|r| r.project_uuid.as_deref() == Some(proj.uuid.as_str()))
            .unwrap();
        assert_eq!(grouped.project_title.as_deref(), Some("工作"));
        assert_eq!(grouped.project_hex_color.as_deref(), Some("#2DB87A"));
        let ungrouped = rows.iter().find(|r| r.project_uuid.is_none()).unwrap();
        assert!(ungrouped.project_hex_color.is_none(), "未分组行不带色");
    }

    #[tokio::test]
    async fn aggregate_returns_all_sections() {
        let pool = setup_db().await;
        seed_done(&pool, "x", now_ms(), 0).await;
        let agg = aggregate(&pool, None).await.unwrap();
        assert_eq!(agg.overview.total, 1);
        assert_eq!(agg.heatmap.cells.len(), 365, "默认当前年 = 滚动 365 天");
        assert_eq!(agg.heatmap.year, chrono::Local::now().year() as i64);
        assert!(agg.streak.done_today);
        assert!(!agg.by_priority.is_empty());
        assert_eq!(agg.by_weekday.len(), 7);
        assert!(!agg.available_years.is_empty());
    }
}

// 纯函数直接测：streak 断档规则
#[cfg(test)]
mod streak_fn_tests {
    use super::compute_streak;
    use std::collections::HashSet;

    fn set(v: &[i64]) -> HashSet<i64> {
        v.iter().copied().collect()
    }

    #[test]
    fn streak_fn_break_rules() {
        // 今天无、昨天有前2 → current 2（昨天起算）
        let s = compute_streak(&set(&[9, 8]), 10);
        assert_eq!(s.current, 2);
        assert!(!s.done_today);

        // 今天有、昨天断 → current 1
        let s = compute_streak(&set(&[10, 8]), 10);
        assert_eq!(s.current, 1);
        assert!(s.done_today);

        // best 跨越断档取最长
        let s = compute_streak(&set(&[10, 9, 5, 4, 3, 2]), 10);
        assert_eq!(s.current, 2);
        assert_eq!(s.best, 4);
    }
}
