//! ui_preferences_api — 双壳 UI 偏好镜像（Tauri localStorage ↔ GPUI settings.json）
//!
//! ## 定位
//!
//! Tauri 壳的外观/视图偏好存 localStorage，GPUI 壳存 `gpui/settings.json`；
//! 两壳共用同一数据目录。本模块提供第三份**键值镜像** `ui_preferences.json`：
//! 值保留 Tauri localStorage 的原始字符串形态（JSON 原样），两壳按同一组键
//! 读写，切换壳时偏好不丢。
//!
//! ## 口径
//!
//! - **不做语义转换**：`values` 是 `键 -> 原始字符串`，Tauri 侧可直接回填
//!   localStorage；GPUI 侧只在读取时解析自己认识的键。
//! - **合并不是整份覆盖**：`merge` 读旧文件后只改传入的键（`None` = 删除），
//!   未知键（另一壳独有的视图态）原样保留。
//! - **last-writer-wins**：`updated_at` 由调用方给当前毫秒时间戳，写入时取
//!   `max(now, old)`，时钟回拨不会让镜像倒流；两壳各自用本地文件 mtime /
//!   `synced_at` 与它比较决定导入还是导出。
//! - **冲突策略（键级 LWW）**：不做三方合并；同一键以最后一次 `merge` 的值为准，
//!   删除（`None`）与覆盖同权。两壳同时在各自本地改同一键时，后导出的一方覆盖
//!   先导出的一方；不同键互不影响。若未来要逐键时间戳，需升 schema 版本，而不是
//!   在壳层猜「谁更新」。
//! - **损坏不阻断**：JSON 解析失败时隔离为 `.corrupt-<ms>` 并返回 `None`，
//!   两壳按「无镜像」继续本地启动，不拿坏档覆盖设置。
//! - 原子写：`fs_util::write_atomic`（同目录临时文件 + rename）。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::CoreResult;
use crate::fs_util::{quarantine_corrupt_file, write_atomic};

/// 共享镜像文件名（应用数据目录下）。
pub const FILE_NAME: &str = "ui_preferences.json";
/// 当前 schema 版本。
pub const VERSION: u32 = 1;

/// 双壳 UI 偏好镜像。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPreferences {
    /// schema 版本（后续键改名时递增，读取方按需忽略未知键）。
    pub version: u32,
    /// 最后写入时间（纪元毫秒）；两壳用它判断谁更新。
    pub updated_at: i64,
    /// `localStorage 键 -> 原始字符串值`；未知键保留。
    pub values: BTreeMap<String, String>,
}

impl Default for UiPreferences {
    fn default() -> Self {
        Self {
            version: VERSION,
            updated_at: 0,
            values: BTreeMap::new(),
        }
    }
}

/// 镜像文件路径。
pub fn path(data_dir: &Path) -> PathBuf {
    data_dir.join(FILE_NAME)
}

/// 读取镜像：不存在返回 `None`；损坏则隔离留证后返回 `None`。
pub fn read(data_dir: &Path) -> CoreResult<Option<UiPreferences>> {
    let path = path(data_dir);
    let raw = match std::fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    match serde_json::from_str::<UiPreferences>(&raw) {
        Ok(mut preferences) => {
            if preferences.version == 0 {
                preferences.version = VERSION;
            }
            Ok(Some(preferences))
        }
        Err(error) => {
            log::warn!("ui_preferences 解析失败，已隔离留证：{error}");
            let _ = quarantine_corrupt_file(&path);
            Ok(None)
        }
    }
}

/// 合并写入：`Some` 覆盖、`None` 删除，其余键原样保留；返回写入后的完整镜像。
///
/// `now_ms` 由调用方提供当前时间；`updated_at` 取 `max(now, 旧值)` 防时钟回拨。
pub fn merge(
    data_dir: &Path,
    updates: &BTreeMap<String, Option<String>>,
    now_ms: i64,
) -> CoreResult<UiPreferences> {
    let mut preferences = read(data_dir)?.unwrap_or_default();
    for (key, value) in updates {
        match value {
            Some(value) => {
                preferences.values.insert(key.clone(), value.clone());
            }
            None => {
                preferences.values.remove(key);
            }
        }
    }
    preferences.version = VERSION;
    preferences.updated_at = now_ms.max(preferences.updated_at);
    let raw = serde_json::to_vec_pretty(&preferences)?;
    write_atomic(&path(data_dir), &raw)?;
    Ok(preferences)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn updates(pairs: &[(&str, Option<&str>)]) -> BTreeMap<String, Option<String>> {
        pairs
            .iter()
            .map(|(key, value)| (key.to_string(), value.map(str::to_string)))
            .collect()
    }

    #[test]
    fn merge_creates_and_reads_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let written = merge(
            dir.path(),
            &updates(&[("theme_mode", Some("dark")), ("font_size_level", Some("2"))]),
            1_000,
        )
        .unwrap();
        assert_eq!(written.version, VERSION);
        assert_eq!(written.updated_at, 1_000);
        let read_back = read(dir.path()).unwrap().unwrap();
        assert_eq!(
            read_back.values.get("theme_mode").map(String::as_str),
            Some("dark")
        );
    }

    #[test]
    fn merge_preserves_unknown_keys_and_deletes_none() {
        let dir = tempfile::tempdir().unwrap();
        merge(
            dir.path(),
            &updates(&[
                ("theme_mode", Some("dark")),
                ("todo_view_mode", Some("list")),
            ]),
            1_000,
        )
        .unwrap();
        let merged = merge(
            dir.path(),
            &updates(&[("theme_mode", Some("light")), ("todo_view_mode", None)]),
            2_000,
        )
        .unwrap();
        assert_eq!(
            merged.values.get("theme_mode").map(String::as_str),
            Some("light")
        );
        assert!(!merged.values.contains_key("todo_view_mode"));
        assert_eq!(merged.updated_at, 2_000);
    }

    #[test]
    fn updated_at_never_goes_backwards() {
        let dir = tempfile::tempdir().unwrap();
        merge(dir.path(), &updates(&[("theme_mode", Some("dark"))]), 5_000).unwrap();
        let merged = merge(
            dir.path(),
            &updates(&[("theme_mode", Some("light"))]),
            1_000,
        )
        .unwrap();
        assert_eq!(merged.updated_at, 5_000);
    }

    /// 冲突策略：同一键后写覆盖先写（键级 LWW），不同键互不影响，删除同权。
    #[test]
    fn same_key_last_writer_wins_across_shells() {
        let dir = tempfile::tempdir().unwrap();
        // 壳 A 导出 dark，壳 B 稍后导出 light：后写者生效。
        merge(dir.path(), &updates(&[("theme_mode", Some("dark"))]), 1_000).unwrap();
        let merged = merge(
            dir.path(),
            &updates(&[
                ("theme_mode", Some("light")),
                ("font_size_level", Some("3")),
            ]),
            2_000,
        )
        .unwrap();
        assert_eq!(
            merged.values.get("theme_mode").map(String::as_str),
            Some("light")
        );
        assert_eq!(
            merged.values.get("font_size_level").map(String::as_str),
            Some("3")
        );
        // 后写删除同样生效；未涉及的第三个键仍保留旧值。
        merge(dir.path(), &updates(&[("theme_mode", None)]), 3_000).unwrap();
        merge(
            dir.path(),
            &updates(&[("font_size_level", Some("2"))]),
            4_000,
        )
        .unwrap();
        let read_back = read(dir.path()).unwrap().unwrap();
        assert!(!read_back.values.contains_key("theme_mode"));
        assert_eq!(
            read_back.values.get("font_size_level").map(String::as_str),
            Some("2")
        );
    }

    #[test]
    fn corrupt_file_is_quarantined_and_read_returns_none() {
        let dir = tempfile::tempdir().unwrap();
        let file = path(dir.path());
        std::fs::write(&file, "{not json").unwrap();
        assert!(read(dir.path()).unwrap().is_none());
        assert!(!file.exists(), "坏档应被移走");
        let entries: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(
            entries.iter().any(|name| name.contains(".corrupt-")),
            "应留下 .corrupt 证据：{entries:?}"
        );
    }
}
