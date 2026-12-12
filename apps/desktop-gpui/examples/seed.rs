//! 生成性能验收用的 dev-seed 库（仅本地使用，不进 release 包）。
//!
//! 用法：`cargo run --example seed -- <数据目录> [任务数，默认 20000]`
//! 之后用 `ORBIT_DATA_DIR=<数据目录> target/release/orbit-gpui.exe` 打开。
//! 生成走 core `dev_seed_api`（单事务、可重复执行会先清上一批样本）。

use std::path::PathBuf;

use orbit_core::api::dev_seed_api::{DevSeedPlan, seed_demo_data};

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(dir) = args.next() else {
        eprintln!("用法：cargo run --example seed -- <数据目录> [任务数]");
        std::process::exit(2);
    };
    // 上限放到 100k：终态压测档与 `service.rs` 的装载上限同口径。
    let tasks = args
        .next()
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(20_000)
        .clamp(1, 100_000);
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap_or_else(|error| {
        eprintln!("创建数据目录失败：{error}");
        std::process::exit(1);
    });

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
        let orbit_gpui::service::BootOutcome::Ready { pool, .. } = outcome else {
            eprintln!("目标库已设置主密码，请使用未加密的验收目录");
            std::process::exit(1);
        };
        let result = seed_demo_data(&pool, &DevSeedPlan { tasks })
            .await
            .unwrap_or_else(|error| {
                eprintln!("生成样本数据失败：{error}");
                std::process::exit(1);
            });
        println!(
            "seed ok: tasks={} subtasks={} reminders={} comments={} elapsed={}ms dir={}",
            result.created.tasks,
            result.created.subtasks,
            result.created.reminders,
            result.created.comments,
            result.elapsed_ms,
            dir.display()
        );
    });
}
