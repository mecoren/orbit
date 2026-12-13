//! UI 偏好镜像命令（双壳共享 `ui_preferences.json`，薄壳转发）。
//!
//! 业务与 schema 在 `orbit_core::api::ui_preferences_api`；本文件只解析数据目录
//! 与当前时间。Tauri 前端在 React 挂载前 `read` 一次、之后按 localStorage 变更
//! `merge`；GPUI 壳直接读写同一文件。

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use orbit_core::api::ui_preferences_api::{self, UiPreferences};
use tauri::AppHandle;

use super::data_dir;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

/// 读取共享镜像（不存在/损坏时返回 null，前端按本地 localStorage 继续）。
#[tauri::command]
pub async fn ui_preferences_read(app: AppHandle) -> Result<Option<UiPreferences>, String> {
    let dir = data_dir::resolve_app_data_dir(&app)?;
    ui_preferences_api::read(&dir).map_err(|error| error.to_string())
}

/// 合并写入：`values` 里 `null` 表示删除该键，其余键原样保留。
#[tauri::command]
pub async fn ui_preferences_merge(
    app: AppHandle,
    values: BTreeMap<String, Option<String>>,
) -> Result<UiPreferences, String> {
    let dir = data_dir::resolve_app_data_dir(&app)?;
    ui_preferences_api::merge(&dir, &values, now_ms()).map_err(|error| error.to_string())
}
