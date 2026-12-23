//! 大库快照正确性探针（仅本地验收/压测用，不进 release 包）。
//!
//! 用法：`cargo run --release --example verify_snapshot -- <数据目录> <任务数>`
//! 数据目录先用 `examples/seed.rs` 生成。探针验证：
//! - 100k 装载不截断（`tasks_truncated == false`）；
//! - 关键词搜索命中标题/描述且计数确定；
//! - 完成/未完成筛选与快照计数、core 统计聚合三方一致；
//! - 六档排序在 100k 规模下保持有序且不丢行。

use std::collections::HashSet;
use std::path::PathBuf;

use chrono::{Datelike, Local};
use orbit_core::api::stats_api;
use orbit_gpui::logic;
use orbit_gpui::service;
use orbit_gpui::state::{Prefs, QuickView, Selection, SortDir, SortKey};

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(dir) = args.next() else {
        eprintln!("用法：cargo run --release --example verify_snapshot -- <数据目录> <任务数>");
        std::process::exit(2);
    };
    let total: usize = args
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or(100_000);
    let dir = PathBuf::from(dir);

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("create tokio runtime");
    runtime.block_on(async move {
        let outcome = orbit_gpui::service::boot_dir(dir.clone())
            .await
            .unwrap_or_else(|error| {
                eprintln!("打开数据目录失败：{error}");
                std::process::exit(1);
            });
        let service::BootOutcome::Ready { pool, snapshot } = outcome else {
            eprintln!("目标库已设置主密码，请使用未加密的验收目录");
            std::process::exit(1);
        };

        assert!(
            !snapshot.tasks_truncated,
            "{} 条数据触发截断（上限 {}）",
            total,
            service::SNAPSHOT_TASK_LIMIT
        );

        // 种子数据 2% 是回收站墓碑（i % 50 == 0 且 i > 0），默认列表不含它们。
        let tombstone = (1..total).filter(|i| i % 50 == 0).count();
        let active = total - tombstone;
        assert_eq!(
            snapshot.tasks.len(),
            active,
            "装载行数与种子公式不一致（tombstone={tombstone}）"
        );

        // 完成档：i % 10 < 3；墓碑行不计入快照计数。
        let done_formula = (0..total)
            .filter(|i| i % 10 < 3 && (*i == 0 || i % 50 != 0))
            .count() as i64;
        assert_eq!(snapshot.done, done_formula, "已完成计数与种子公式不一致");
        assert_eq!(
            snapshot.undone,
            active as i64 - done_formula,
            "未完成计数与种子公式不一致"
        );

        let all = Selection::QuickView(QuickView::All);
        let done = Selection::QuickView(QuickView::Done);
        let undone = Selection::QuickView(QuickView::Undone);
        let prefs = Prefs {
            hide_done: false,
            ..Default::default()
        };
        let collapsed = HashSet::new();

        // 搜索：描述里的唯一标记 `QP9999）`（带全角右括号，避免前缀命中 QP99990…）。
        let hit = logic::build_list_projection(
            &snapshot.tasks,
            all,
            &prefs,
            "QP9999）",
            &collapsed,
            None,
        );
        assert_eq!(hit.indices.len(), 1, "描述关键词应唯一命中 #9999");
        assert!(snapshot.tasks[hit.indices[0]].title.contains("#9999"));

        // 标题前缀命中全部存活行（关键词过滤不丢行）。
        let all_hit = logic::build_list_projection(
            &snapshot.tasks,
            all,
            &prefs,
            "【示例】",
            &collapsed,
            None,
        );
        assert_eq!(all_hit.indices.len(), active, "全量关键词过滤丢行");

        // 完成/未完成筛选与快照计数一致。
        let done_view =
            logic::build_list_projection(&snapshot.tasks, done, &prefs, "", &collapsed, None);
        let undone_view =
            logic::build_list_projection(&snapshot.tasks, undone, &prefs, "", &collapsed, None);
        assert_eq!(done_view.indices.len() as i64, snapshot.done);
        assert_eq!(undone_view.indices.len() as i64, snapshot.undone);

        // 六档排序：行数不变、可重复、关键档位单调。
        for (key, dir) in [
            (SortKey::Due, SortDir::Asc),
            (SortKey::Start, SortDir::Asc),
            (SortKey::Priority, SortDir::Desc),
            (SortKey::Title, SortDir::Asc),
            (SortKey::Created, SortDir::Desc),
            (SortKey::Manual, SortDir::Asc),
        ] {
            let mut sorted = snapshot.tasks.clone();
            logic::sort_tasks(&mut sorted, key, dir);
            assert_eq!(sorted.len(), active, "{key:?} 排序丢行");
            let mut again = sorted.clone();
            logic::sort_tasks(&mut again, key, dir);
            assert!(
                sorted.iter().zip(&again).all(|(a, b)| a.id == b.id),
                "{key:?} 排序不可重复"
            );
            if key == SortKey::Priority {
                assert!(
                    sorted.windows(2).all(|pair| pair[0].priority >= pair[1].priority),
                    "优先级降序不单调"
                );
            }
        }

        // 走两侧壳共用的 stats_api::aggregate（Tauri stats_aggregate / GPUI 统计页同源），
        // 避免验证探针额外暴露一个只有 example 调用的 core 能力。
        let stats = stats_api::aggregate(&pool, Some(Local::now().year() as i64))
            .await
            .unwrap_or_else(|error| {
                eprintln!("统计聚合失败：{error}");
                std::process::exit(1);
            });
        assert_eq!(
            stats.overview.total,
            active as i64,
            "统计总数与装载行数不一致"
        );
        assert_eq!(
            stats.overview.done,
            done_formula,
            "统计完成数与种子公式不一致"
        );
        assert_eq!(
            stats.overview.pending,
            active as i64 - done_formula,
            "统计未完成数与种子公式不一致"
        );

        println!(
            "VERIFY_SNAPSHOT_OK total={total} active={active} done={} undone={} search=1 all_keyword={}",
            snapshot.done, snapshot.undone, all_hit.indices.len()
        );
    });
}
