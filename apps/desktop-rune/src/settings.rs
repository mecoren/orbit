//! 壳层偏好：数据目录下的 `rune_settings.json`（设备 ID、主题档、字号/侧栏宽度）。
//!
//! 与 Tauri 的 localStorage / GPUI 的 `settings.json` 同语义但**独立文件**（差异 D2）：
//! 不读 WebView2 LevelDB；任务数据仍走同一 SQLite。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const FILE_NAME: &str = "rune_settings.json";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Prefs {
    #[serde(default)]
    pub device_id: Option<String>,
    /// "system" / "light" / "dark"
    #[serde(default)]
    pub theme_mode: Option<String>,
    #[serde(default)]
    pub sidebar_collapsed: Option<bool>,
    #[serde(default)]
    pub sidebar_width: Option<f32>,
    #[serde(default)]
    pub font_scale_level: Option<u8>,
    #[serde(default)]
    pub font_weight_level: Option<u8>,
    #[serde(default)]
    pub hide_completed: Option<bool>,
    /// 日历周起始：0 = 周一，1 = 周日。
    #[serde(default)]
    pub calendar_week_start: Option<u8>,
    #[serde(default)]
    pub calendar_show_weeks: Option<bool>,
    #[serde(default)]
    pub calendar_lunar: Option<bool>,
    /// 主窗口逻辑尺寸（关闭时最后一次定期落盘；位置由系统恢复）。
    #[serde(default)]
    pub window_width: Option<f32>,
    #[serde(default)]
    pub window_height: Option<f32>,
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

/// 读偏好；文件缺失/损坏一律回落默认（不阻断启动）。
pub fn load(data_dir: &Path) -> Prefs {
    std::fs::read_to_string(path(data_dir))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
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
