//! 首屏快照验证探针（与 GPUI `examples/verify_snapshot.rs` 同目的）。
//!
//! 用法（明文库；先停止其它壳，避免 WAL 争用）：
//!   cargo run --release --example verify_snapshot -- target/tmp/rune100k 100000
//!
//! 校验：装载条数等于预期、`tasks_truncated == false`、完成/未完成计数自洽。
//! 退出码 0 才算通过；截断或计数不一致直接 exit 1，供发版/大库验收脚本调用。

use std::path::PathBuf;

use orbit_core::db::pool::init_pool_unencrypted;
use orbit_rune::service::load_snapshot;

fn main() {
    let mut args = std::env::args().skip(1);
    let dir: PathBuf = args
        .next()
        .expect("用法：verify_snapshot <数据目录> [预期任务数]")
        .into();
    let expected: Option<usize> = args.next().map(|value| {
        value
            .parse()
            .unwrap_or_else(|error| panic!("预期任务数不是整数：{error}"))
    });

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");
    let db = dir.join("orbit.db");
    let pool = rt
        .block_on(init_pool_unencrypted(&db))
        .unwrap_or_else(|error| panic!("打开数据库失败（{}）：{error}", db.display()));
    let snapshot = rt
        .block_on(load_snapshot(&pool))
        .unwrap_or_else(|error| panic!("装载快照失败：{error}"));

    println!(
        "tasks={} truncated={} done={} undone={} today={} week={} projects={} labels={}",
        snapshot.tasks.len(),
        snapshot.tasks_truncated,
        snapshot.done,
        snapshot.undone,
        snapshot.today,
        snapshot.week,
        snapshot.projects.len(),
        snapshot.labels.len(),
    );

    let mut failed = false;
    if snapshot.tasks_truncated {
        eprintln!("FAIL：快照被截断（上限未覆盖当前数据量）");
        failed = true;
    }
    if let Some(expected) = expected
        && snapshot.tasks.len() != expected
        && !snapshot.tasks_truncated
    {
        eprintln!(
            "FAIL：任务数 {} 与预期 {expected} 不一致",
            snapshot.tasks.len()
        );
        failed = true;
    }
    if snapshot.all != snapshot.done + snapshot.undone {
        eprintln!(
            "FAIL：all={} != done={} + undone={}",
            snapshot.all, snapshot.done, snapshot.undone
        );
        failed = true;
    }

    rt.block_on(pool.close());
    if failed {
        std::process::exit(1);
    }
    println!("VERIFY_SNAPSHOT_OK");
}
