//! 壳层偏好：数据目录下的 `rune_settings.json`（设备 ID、主题档、字号/侧栏宽度）。
//!
//! 与 Tauri 的 localStorage / GPUI 的 `settings.json` 同语义但**独立文件**（差异 D2）：
//! 不读 WebView2 LevelDB；任务数据仍走同一 SQLite。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const FILE_NAME: &str = "rune_settings.json";

/// 自定义主题：名称 + 强调色 + 基底亮暗（Tauri `CustomTheme` 同语义，存本机偏好）。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CustomTheme {
    pub id: String,
    pub name: String,
    /// `#RRGGBB`
    pub accent: String,
    /// true = 深色基底，false = 浅色。
    pub dark: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Prefs {
    #[serde(default)]
    pub device_id: Option<String>,
    /// "system" / "light" / "dark"
    #[serde(default)]
    pub theme_mode: Option<String>,
    /// 主题预设 id（default / obsidian / deep-sea / twilight / emerald-night / daylight）。
    #[serde(default)]
    pub theme_preset: Option<String>,
    /// 手动覆盖的侧栏折叠态（None = 未干预，按窄窗断点自动；R47）。
    #[serde(default)]
    pub sidebar_collapsed: Option<bool>,
    /// 侧栏未分组虚拟项的前驱项目 id（None = 最前；R47 拖拽排序持久化）。
    #[serde(default)]
    pub sidebar_ungrouped_after: Option<i64>,
    #[serde(default)]
    pub sidebar_width: Option<f32>,
    #[serde(default)]
    pub font_scale_level: Option<u8>,
    #[serde(default)]
    pub font_weight_level: Option<u8>,
    #[serde(default)]
    pub hide_completed: Option<bool>,
    /// 自定义主题列表与当前激活项（R13）。
    #[serde(default)]
    pub custom_themes: Option<Vec<CustomTheme>>,
    #[serde(default)]
    pub custom_theme_id: Option<String>,
    /// 详情描述悬浮预览：开关 + 防呆延迟（毫秒；默认开 + 800）。
    #[serde(default)]
    pub desc_preview_enabled: Option<bool>,
    #[serde(default)]
    pub desc_preview_delay_ms: Option<i64>,
    /// 每日容量预算（分钟；None = 未设，今日条只报已排量）。
    #[serde(default)]
    pub capacity_budget: Option<i64>,
    /// 新建持续提醒的默认间隔（分钟；Tauri `todo_constant_interval_default` 同口径，
    /// 只作初值——单条提醒仍可在编辑器中覆盖）。
    #[serde(default)]
    pub constant_interval_default_min: Option<i64>,
    /// 首次收进托盘的系统提示是否已展示（只提示一次）。
    #[serde(default)]
    pub tray_hint_shown: Option<bool>,
    /// 日历周起始：0 = 周一，1 = 周日。
    #[serde(default)]
    pub calendar_week_start: Option<u8>,
    #[serde(default)]
    pub calendar_show_weeks: Option<bool>,
    #[serde(default)]
    pub calendar_lunar: Option<bool>,
    /// 日历日期口径：0 = 按截止 / 1 = 按开始（R8-4）。
    #[serde(default)]
    pub calendar_date_field: Option<u8>,
    /// 主窗口逻辑尺寸（关闭时最后一次定期落盘；位置由系统恢复）。
    #[serde(default)]
    pub window_width: Option<f32>,
    #[serde(default)]
    pub window_height: Option<f32>,
    /// 详情面板宽度（拖拽 280–560）。
    #[serde(default)]
    pub detail_width: Option<f32>,
    /// 视图布局（R-20）：视图档 / 快捷视图 / 看板分组 / 表格排序/列宽/显隐 /
    /// 日历档与跨度；启动恢复上次形态。
    #[serde(default)]
    pub view_mode: Option<String>,
    #[serde(default)]
    pub quick_view: Option<String>,
    #[serde(default)]
    pub board_group: Option<String>,
    #[serde(default)]
    pub table_sort: Option<String>,
    #[serde(default)]
    pub table_widths: Option<Vec<f32>>,
    #[serde(default)]
    pub table_hidden: Option<Vec<bool>>,
    #[serde(default)]
    pub calendar_mode: Option<String>,
    #[serde(default)]
    pub calendar_span: Option<i64>,
    /// 开机自启（Rune login item，带 `--hidden`）。
    #[serde(default)]
    pub autostart: Option<bool>,
}

pub fn path(data_dir: &Path) -> PathBuf {
    data_dir.join(FILE_NAME)
}

/// 读偏好；文件缺失回落默认，损坏时把坏文件隔离为 `.corrupt-<ts>.json` 并回落默认。
pub fn load(data_dir: &Path) -> Prefs {
    let source = path(data_dir);
    let Ok(raw) = std::fs::read_to_string(&source) else {
        return Prefs::default();
    };
    match serde_json::from_str(&raw) {
        Ok(prefs) => prefs,
        Err(error) => {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_secs())
                .unwrap_or(0);
            let backup = data_dir.join(format!("rune_settings.corrupt-{stamp}.json"));
            if std::fs::rename(&source, &backup).is_ok() {
                log::warn!(
                    "[settings] 偏好文件损坏，已隔离到 {}：{error}",
                    backup.display()
                );
            } else {
                log::warn!("[settings] 偏好文件损坏且隔离失败：{error}");
            }
            Prefs::default()
        }
    }
}

/// 原子写（tmp + rename）；失败只记日志，不影响 UI。
pub fn save(data_dir: &Path, prefs: &Prefs) {
    let target = path(data_dir);
    let tmp = target.with_extension("json.tmp");
    let Ok(raw) = serde_json::to_vec_pretty(prefs) else {
        return;
    };
    if std::fs::write(&tmp, raw).is_ok() {
        let _ = std::fs::rename(&tmp, &target);
    }
}

/// 窗口位置（物理桌面像素；与 `rune::WindowPlacement` 同字段子集）。
///
/// 独立 `window_placement.json`：位置随拖动高频变化，不能与 3s 布局落盘共用
/// `rune_settings.json`（两者 load-modify-save 会互相覆盖）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub scale: f64,
    pub maximized: bool,
}

const PLACEMENT_FILE: &str = "window_placement.json";
/// 拖动节流：1s 内只写一次（Rune `on_placement` 空闲合并后仍可能连发）。
static LAST_PLACEMENT_WRITE: std::sync::Mutex<Option<(std::time::Instant, Placement)>> =
    std::sync::Mutex::new(None);

pub fn load_placement(data_dir: &Path) -> Option<Placement> {
    let raw = std::fs::read_to_string(data_dir.join(PLACEMENT_FILE)).ok()?;
    let placement: Placement = serde_json::from_str(&raw).ok()?;
    (placement.w >= 900 && placement.h >= 600).then_some(placement)
}

/// 保存窗口位置；1s 内同几何变更跳过（拖动/缩放连续事件）。
pub fn save_placement(data_dir: &Path, placement: Placement) {
    let Ok(mut last) = LAST_PLACEMENT_WRITE.lock() else {
        return;
    };
    if let Some((at, previous)) = last.as_ref()
        && *previous == placement
        && at.elapsed() < std::time::Duration::from_secs(1)
    {
        return;
    }
    *last = Some((std::time::Instant::now(), placement));
    drop(last);
    write_placement(data_dir, placement);
}

/// 拖动/缩放期异步落盘：UI 线程只覆盖待写值，200ms 静默后由后台线程写盘
/// （移动/缩放每帧几何都在变，同步 tmp+rename 会在慢盘上卡 UI；末次位置不丢）。
static PLACEMENT_PENDING: std::sync::Mutex<Option<(std::path::PathBuf, Placement)>> =
    std::sync::Mutex::new(None);
static PLACEMENT_WAKE: std::sync::Condvar = std::sync::Condvar::new();
static PLACEMENT_WORKER: std::sync::Once = std::sync::Once::new();

pub fn queue_placement(data_dir: &Path, placement: Placement) {
    PLACEMENT_WORKER.call_once(|| {
        std::thread::Builder::new()
            .name("orbit-placement".into())
            .spawn(|| {
                loop {
                    let Ok(mut pending) = PLACEMENT_PENDING.lock() else {
                        return;
                    };
                    while pending.is_none() {
                        pending = match PLACEMENT_WAKE.wait(pending) {
                            Ok(guard) => guard,
                            Err(_) => return,
                        };
                    }
                    // 200ms 合并窗：期间每来一个新事件就重置等待，安静后写最新值。
                    loop {
                        let (guard, timeout) = match PLACEMENT_WAKE
                            .wait_timeout(pending, std::time::Duration::from_millis(200))
                        {
                            Ok(pair) => pair,
                            Err(_) => return,
                        };
                        pending = guard;
                        if timeout.timed_out() {
                            break;
                        }
                    }
                    let item = pending.take();
                    drop(pending);
                    if let Some((dir, placement)) = item {
                        write_placement(&dir, placement);
                    }
                }
            })
            .ok();
    });
    if let Ok(mut pending) = PLACEMENT_PENDING.lock() {
        *pending = Some((data_dir.to_path_buf(), placement));
        PLACEMENT_WAKE.notify_one();
    }
}

fn write_placement(data_dir: &Path, placement: Placement) {
    let raw = serde_json::to_vec_pretty(&placement).unwrap_or_default();
    let target = data_dir.join(PLACEMENT_FILE);
    let tmp = target.with_extension("json.tmp");
    if std::fs::write(&tmp, raw).is_ok() {
        let _ = std::fs::rename(&tmp, &target);
    }
}

/// 设备 ID：首次启动生成并持久化；已有值直接复用。
pub fn ensure_device_id(data_dir: &Path) -> String {
    let mut prefs = load(data_dir);
    if let Some(id) = prefs.device_id.as_ref().filter(|s| !s.is_empty()) {
        return id.clone();
    }
    let id = generate_device_id();
    prefs.device_id = Some(id.clone());
    save(data_dir, &prefs);
    id
}

/// 32 位十六进制设备 ID：机器名 + 启动时刻 + 进程号 + 单调计数，足够区分设备。
fn generate_device_id() -> String {
    use std::hash::{Hash, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::env::var("COMPUTERNAME")
        .unwrap_or_default()
        .hash(&mut hasher);
    now.hash(&mut hasher);
    std::process::id().hash(&mut hasher);
    SEQ.fetch_add(1, Ordering::Relaxed).hash(&mut hasher);
    format!(
        "{:016x}{:016x}",
        hasher.finish(),
        now.rotate_left(17) ^ 0x9e37_79b9_7f4a_7c15
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn corrupt_prefs_are_isolated_and_defaults_returned() {
        let dir =
            std::env::temp_dir().join(format!("orbit-rune-corrupt-prefs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        std::fs::write(super::path(&dir), "{not json").expect("write corrupt");
        let prefs = super::load(&dir);
        assert!(prefs.device_id.is_none(), "损坏文件应回落默认偏好");
        let backup = std::fs::read_dir(&dir)
            .expect("read dir")
            .filter_map(Result::ok)
            .any(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("rune_settings.corrupt-")
            });
        assert!(backup, "损坏偏好应隔离为 .corrupt-<ts>.json");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
