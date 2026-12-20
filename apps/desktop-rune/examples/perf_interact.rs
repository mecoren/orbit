//! 交互场景性能探针：`HeadlessStepper` 虚拟时钟下测
//! idle / 切看板 / 切列表 / 滚轮滚动 / 打开详情 的帧耗时。
//!
//! 与 `scripts/perf_probe.py`（真机冷/暖启与内存）互补：本探针量的是
//! **交互帧**的 update/layout/paint/encode，读数由 `perf-metrics/rune-gate.mjs`
//! 在 `interaction` 段校验。输出 JSON 到 `--out`（默认 `target/tmp/perf-interact.json`）。
//!
//! ```text
//! ORBIT_DATA_DIR=target/tmp/rune20k \
//!   cargo run --release --features tooling --example perf_interact -- --out target/tmp/perf-interact.json
//! ```

use std::time::Duration;

use orbit_rune::state::{Boot, State};
use rune::tooling::HeadlessStepperConfig;
use rune::{App, ColorScheme, Titlebar};

fn main() {
    let out = arg_value("--out").unwrap_or_else(|| "target/tmp/perf-interact.json".to_string());
    let app = App::new(orbit_rune::desktop_spec())
        .titlebar(Titlebar::new(48.0).controls(false))
        .color_scheme(ColorScheme::System)
        .settle_ready(Duration::from_secs(30), |s: &State| {
            !matches!(s.boot, Boot::Checking)
        });
    let config = HeadlessStepperConfig {
        size: Some((1280.0, 832.0)),
        fps: 60.0,
        dark: true,
        settle_passes: 3,
        ..Default::default()
    };
    let mut st = app.headless_stepper(config).expect("headless GPU");
    st.step_frame().expect("boot frame");

    // 首屏定稿：空过 20 帧再开录，排除启动装载帧。
    for _ in 0..20 {
        st.step_frame().expect("settle frame");
    }

    let mut report = Vec::<Scenario>::new();
    // 首屏自检：boot 未就绪时后面的按 key 注入会 panic，把状态打出来定位数据目录问题。
    let keys: Vec<String> = st
        .runtime()
        .elements()
        .iter()
        .filter_map(|element| element.key.clone())
        .filter(|key| key.contains("view-") || key.contains("boot") || key.contains("unlock"))
        .collect();
    eprintln!(
        "perf_interact: boot={:?} rows={} keys={keys:?}",
        std::mem::discriminant(&st.state().boot),
        st.state().rows.len(),
    );
    measure(&mut st, "idle", 30, None, &mut report);
    measure(
        &mut st,
        "tap-board",
        30,
        Some(Input::Tap("view-board".into())),
        &mut report,
    );
    measure(
        &mut st,
        "tap-list",
        30,
        Some(Input::Tap("view-list".into())),
        &mut report,
    );
    // 打开详情放在滚动之前：滚动后首行会移出可见区，click 会因 clipped 拒绝。
    let task = st.state().rows.iter().find_map(|row| match row {
        orbit_rune::logic::ListRow::Task(index) => Some(st.state().task_refs[*index].id),
        _ => None,
    });
    if let Some(id) = task {
        let key = format!("task-{id}");
        measure(&mut st, "open-task", 40, Some(Input::Tap(key)), &mut report);
        // 关闭详情再滚动：否则滚轮会落到详情面板的滚动区。
        st.runtime_mut().click("detail-close");
        for _ in 0..20 {
            st.step_frame().expect("close detail frame");
        }
    }
    measure(
        &mut st,
        "scroll-list",
        40,
        Some(Input::Wheel {
            x: 700.0,
            y: 520.0,
            dx: 0.0,
            dy: -360.0,
        }),
        &mut report,
    );

    let json = serde_json::json!({
        "schema": 1,
        "size": [1280.0, 832.0],
        "fps": 60.0,
        "scenarios": report,
    });
    if let Some(dir) = std::path::Path::new(&out).parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(&out, serde_json::to_string_pretty(&json).expect("json")).expect("write report");
    println!("{out}");
}

enum Input {
    Tap(String),
    Wheel { x: f32, y: f32, dx: f32, dy: f32 },
}

#[derive(serde::Serialize)]
struct Scenario {
    name: &'static str,
    frames: usize,
    update_p50: f64,
    update_p95: f64,
    update_max: f64,
    layout_p95: f64,
    paint_p95: f64,
    encode_p95: f64,
    gpu_p50: Option<f64>,
    instances: u32,
    cache_hits: u32,
    cache_misses: u32,
    /// 本场景全部录制帧的 memo / paint-keep 命中与重建累计（定位动画帧重建热点）。
    memo_hits: u64,
    memo_misses: u64,
    paint_hits: u64,
    paint_misses: u64,
}

/// 跑一个场景：先注入一次输入（如有），再空步 `frames` 帧，聚合各阶段耗时。
fn measure(
    st: &mut rune::tooling::HeadlessStepper<State>,
    name: &'static str,
    frames: usize,
    input: Option<Input>,
    report: &mut Vec<Scenario>,
) {
    st.clear_timings_history();
    st.set_record_history(true);
    match input {
        Some(Input::Tap(key)) => st.runtime_mut().click(&key),
        Some(Input::Wheel { x, y, dx, dy }) => st.runtime_mut().wheel_xy(x, y, dx, dy),
        None => {}
    }
    for _ in 0..frames {
        st.step_frame().expect("frame");
    }
    st.set_record_history(false);
    let history = st.timings_history();
    let mut update: Vec<f64> = history.iter().map(|t| t.update_ms).collect();
    let mut layout: Vec<f64> = history.iter().map(|t| t.layout_ms).collect();
    let mut paint: Vec<f64> = history.iter().map(|t| t.paint_ms).collect();
    let mut encode: Vec<f64> = history.iter().map(|t| t.encode_ms).collect();
    let mut gpu: Vec<f64> = history.iter().filter_map(|t| t.gpu_ms).collect();
    let last = history.last();
    let memo_hits: u64 = history
        .iter()
        .map(|t| u64::from(t.cache_counts.memo_hits))
        .sum();
    let memo_misses: u64 = history
        .iter()
        .map(|t| u64::from(t.cache_counts.memo_misses))
        .sum();
    let paint_hits: u64 = history
        .iter()
        .map(|t| u64::from(t.cache_counts.paint_hits))
        .sum();
    let paint_misses: u64 = history
        .iter()
        .map(|t| u64::from(t.cache_counts.paint_misses))
        .sum();
    if std::env::var_os("ORBIT_PERF_DUMP").is_some() {
        for (index, timing) in history.iter().enumerate() {
            eprintln!(
                "{name} f{index}: upd={:.2} layout={:.2} paint={:.2} memo={}/{} paint={}/{}",
                timing.update_ms,
                timing.layout_ms,
                timing.paint_ms,
                timing.cache_counts.memo_hits,
                timing.cache_counts.memo_misses,
                timing.cache_counts.paint_hits,
                timing.cache_counts.paint_misses,
            );
        }
    }
    report.push(Scenario {
        name,
        frames: history.len(),
        update_p50: percentile(&mut update, 0.50),
        update_p95: percentile(&mut update, 0.95),
        update_max: update.iter().copied().fold(0.0, f64::max),
        layout_p95: percentile(&mut layout, 0.95),
        paint_p95: percentile(&mut paint, 0.95),
        encode_p95: percentile(&mut encode, 0.95),
        gpu_p50: (!gpu.is_empty()).then(|| percentile(&mut gpu, 0.50)),
        instances: last.map_or(0, |t| t.instance_count),
        cache_hits: last.map_or(0, |t| t.cache_hits),
        cache_misses: last.map_or(0, |t| t.cache_misses),
        memo_hits,
        memo_misses,
        paint_hits,
        paint_misses,
    });
}

/// 最近秩百分位（升序，空表给 0）。
fn percentile(values: &mut [f64], p: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(|a, b| a.total_cmp(b));
    let rank = ((values.len() - 1) as f64 * p).round() as usize;
    values[rank.min(values.len() - 1)]
}

fn arg_value(flag: &str) -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == flag {
            return args.next();
        }
    }
    None
}
