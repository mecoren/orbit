use std::time::Instant;

use orbit_core::models::business::TodoTaskListItem;
use orbit_gpui::logic::{self, DAY_MS};
use orbit_gpui::state::{Prefs, QuickView, Selection, SortKey};

fn main() {
    let today = logic::today_zero();
    let mut tasks = Vec::with_capacity(28_000);
    for i in 0..21_254i64 {
        let day_offset = (i * 7_177) % 6_177;
        let ms = today - day_offset * DAY_MS + ((i * 1_234_567) % (24 * 3_600_000));
        tasks.push(TodoTaskListItem {
            id: 10_000 + i,
            title: format!("已完成任务 {i} 的标题文字"),
            description: None,
            project_id: Some(i % 12),
            priority: (i % 4) as i32,
            status: "done".into(),
            done: 1,
            done_at: Some(ms),
            due_date: Some(ms - DAY_MS),
            start_date: None,
            repeat_mode: 0,
            percent_done: 100.0,
            position: i as f64,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: ms - 10 * DAY_MS,
            updated_at: ms,
        });
    }
    tasks.reverse();

    let mut title_prefs = Prefs {
        sort_key: SortKey::Title,
        ..Prefs::default()
    };
    let t0 = Instant::now();
    let proj_title = logic::build_list_projection(
        &tasks,
        Selection::QuickView(QuickView::Done),
        &title_prefs,
        "",
        &Default::default(),
        None,
    );
    let proj_title_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let t1 = Instant::now();
    let proj_manual = logic::build_list_projection(
        &tasks,
        Selection::QuickView(QuickView::Done),
        &Prefs::default(),
        "",
        &Default::default(),
        None,
    );
    let proj_manual_ms = t1.elapsed().as_secs_f64() * 1000.0;

    let t2 = Instant::now();
    for _ in 0..60 {
        std::hint::black_box(logic::summarize_logbook(&tasks, &proj_manual.indices));
    }
    let summarize_60_ms = t2.elapsed().as_secs_f64() * 1000.0;
    let t3 = Instant::now();
    let summary = logic::summarize_logbook(&tasks, &proj_manual.indices);
    let summarize_once_ms = t3.elapsed().as_secs_f64() * 1000.0;

    title_prefs.hide_done = false;
    let t4 = Instant::now();
    let all_title = logic::build_list_projection(
        &tasks,
        Selection::QuickView(QuickView::All),
        &title_prefs,
        "",
        &Default::default(),
        None,
    );
    let all_title_ms = t4.elapsed().as_secs_f64() * 1000.0;

    println!("summary={summary:?} tasks={}", tasks.len());
    println!(
        "Done 投影(Title 档, 新): {proj_title_ms:.1} ms (rows={})",
        proj_title.rows.len()
    );
    println!(
        "Done 投影(Manual 档, 新): {proj_manual_ms:.1} ms (rows={})",
        proj_manual.rows.len()
    );
    println!(
        "摘要单次: {summarize_once_ms:.2} ms；旧实现 60 帧重算总耗时: {summarize_60_ms:.1} ms（新实现随行缓存只算 1 次）"
    );
    println!(
        "参照 - All 视图 Title 排序(含拼音转写): {all_title_ms:.1} ms (rows={})",
        all_title.rows.len()
    );
}
