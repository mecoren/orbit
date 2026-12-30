//! paths — 云端同步文件路径常量与构造函数
//!
//! 集中管理云同步的云端文件路径，避免路径字符串散落。
//!
//! ## 云端布局（初始版本）
//! 单清单 + 表级分桶布局，不保留旧路径回退（曾带来多段回退与每轮额外
//! HEAD/GET 请求，已整体移除）。
//!
//! ```text
//! {base_path}/
//! ├─ crypto/config                                # 加密元数据（无扩展名，跨设备分发 Key）
//! ├─ manifest.orsync                              # 唯一真相源：epoch + generation + 表分桶索引 + 墓碑水位线
//! ├─ tables/{table}/{bucket:02}.orsync            # 第 0 代（遗留）表级行分桶
//! ├─ tombstones/{table}/{YYYY-MM}.orsync          # 第 0 代（遗留）墓碑分桶
//! ├─ gen/{generation}/tables/{table}/{bucket:02}.orsync    # 第 N 代（rekey）表级行分桶
//! ├─ gen/{generation}/tombstones/{table}/{YYYY-MM}.orsync  # 第 N 代（rekey）墓碑分桶
//! └─ assets/{hash}.orsync                         # 附件内容寻址（≥8MiB 走既有分片/续传通道）
//! ```
//!
//! ## 代次命名空间（rekey 原子化）
//! 表桶/墓碑按清单里的 `generation` 隔离：`generation == 0` 是改造前的遗留布局，
//! `generation >= 1` 走独立前缀 `gen/{generation}/`。rekey 时把全部数据写入一个
//! **全新代次**，全部成功后才 CAS 切换清单指针，最后清理旧代次——旧密文在切换
//! 前不被原地覆盖，也无需把旧密文常驻内存做回滚备份。
//! WebDAV 无 multipart 标准协议，≥8MiB 附件改落同级 `assets_parts/{hash}/`
//! （`head.json` 明文清单 + `NNNNNN.bin` 密文分片，S4）；分片根目录与
//! `assets` 共用 `{base_path}` 前缀，由适配器按入站路径推导（F23）。

/// 加密元数据路径（保持不变，无扩展名）
///
/// 用户明确要求 `crypto/config` 路径不改名，避免破坏新设备加入流程。
/// 内容为 SyncCryptoMeta JSON（salt + encrypted_data_key + nonce + iterations）。
pub const CRYPTO_CONFIG_PATH: &str = "crypto/config";

/// 同步载荷扩展名（唯一格式）
pub const SYNC_EXTENSION: &str = ".orsync";

/// 云端清单路径（唯一真相源）
pub const MANIFEST_PATH: &str = "manifest.orsync";

/// 上一版清单路径（回滚点辅助）
///
/// 每次成功写入新清单前，把上一版清单密文原样另存一份。语义边界：
/// 非 rekey 轮的分桶对象是**按桶号覆盖写**的，因此本文件只能恢复「本次未被覆盖的桶」
/// 的索引视图；它提供的是清单级诊断/辅助回滚，而非完整时间点快照
/// （完整快照由 `.orfullsync` 全量备份承担）。rekey（force）轮走独立代次前缀，
/// 旧代次在清单切换前不受影响，切换后由 `gc` 统一清理旧代次对象。
///
/// F64（2026-10-01 第六轮）：rekey（force）轮例外——改存**本版**新 Key 密文。
/// 上一版是旧 Key 密文，保留即旧 Key 密文残留，且是无效回滚点（新 Key 世界
/// 解不开，恢复它会把全体设备引回 KeyMismatch）。
pub const MANIFEST_PREV_PATH: &str = "manifest.prev.orsync";

/// 表分桶目录前缀
pub const TABLES_DIR: &str = "tables";

/// 墓碑分桶目录前缀
pub const TOMBSTONES_DIR: &str = "tombstones";

/// 附件目录前缀
pub const ASSETS_DIR: &str = "assets";

/// 代次命名空间根前缀（`generation >= 1` 使用；第 0 代为遗留布局）
pub const GENERATIONS_DIR: &str = "gen";

/// 代次命名空间前缀：`gen/{generation}`；遗留代次 0 无独立前缀（返回 `None`）
pub fn generation_prefix(generation: u64) -> Option<String> {
    (generation > 0).then(|| format!("{GENERATIONS_DIR}/{generation}"))
}

/// 构造表分桶路径：`tables/{table}/{bucket:02}.orsync`（第 0 代）或
/// `gen/{generation}/tables/{table}/{bucket:02}.orsync`（第 N 代）
///
/// `bucket` 为 uuid 稳定哈希取模得到的桶号（见 `chunk::bucket_of_uuid`），
/// 两位零填充便于对象存储按 key 字典序列举。
pub fn table_bucket_path(table: &str, bucket: u32, generation: u64) -> String {
    match generation_prefix(generation) {
        Some(prefix) => format!("{prefix}/{TABLES_DIR}/{table}/{bucket:02}{SYNC_EXTENSION}"),
        None => format!("{TABLES_DIR}/{table}/{bucket:02}{SYNC_EXTENSION}"),
    }
}

/// 构造墓碑分桶路径：`tombstones/{table}/{YYYY-MM}.orsync`（第 0 代）或
/// `gen/{generation}/tombstones/{table}/{YYYY-MM}.orsync`（第 N 代）
///
/// 分桶键为墓碑删除时间（本地时区）的年月字符串，供水位线安全回收。
pub fn tombstone_bucket_path(table: &str, bucket: &str, generation: u64) -> String {
    match generation_prefix(generation) {
        Some(prefix) => format!("{prefix}/{TOMBSTONES_DIR}/{table}/{bucket}{SYNC_EXTENSION}"),
        None => format!("{TOMBSTONES_DIR}/{table}/{bucket}{SYNC_EXTENSION}"),
    }
}

/// 构造附件路径：`assets/{hash}.orsync`
pub fn asset_path(hash: &str) -> String {
    format!("{ASSETS_DIR}/{hash}{SYNC_EXTENSION}")
}

/// 剥离同步载荷后缀，供附件 hash 提取复用（无后缀时原样返回）
pub fn strip_sync_extension(name: &str) -> &str {
    name.strip_suffix(SYNC_EXTENSION).unwrap_or(name)
}

/// 判断同步错误是否表示「资源不存在」（404）
///
/// 委托给 `SyncError::is_not_found()`，保留此函数以维持调用方兼容。
pub fn is_not_found_error(err: &crate::sync::error::SyncError) -> bool {
    err.is_not_found()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_bucket_path_is_zero_padded() {
        assert_eq!(
            table_bucket_path("todo_tasks", 7, 0),
            "tables/todo_tasks/07.orsync"
        );
        assert_eq!(
            table_bucket_path("todo_tasks", 63, 0),
            "tables/todo_tasks/63.orsync"
        );
    }

    #[test]
    fn tombstone_bucket_path_uses_month_key() {
        assert_eq!(
            tombstone_bucket_path("todo_tasks", "2026-09", 0),
            "tombstones/todo_tasks/2026-09.orsync"
        );
    }

    #[test]
    fn generation_paths_are_isolated_from_legacy_layout() {
        assert_eq!(
            table_bucket_path("todo_tasks", 7, 42),
            "gen/42/tables/todo_tasks/07.orsync"
        );
        assert_eq!(
            tombstone_bucket_path("todo_tasks", "2026-09", 42),
            "gen/42/tombstones/todo_tasks/2026-09.orsync"
        );
        assert_ne!(
            table_bucket_path("todo_tasks", 7, 42),
            table_bucket_path("todo_tasks", 7, 0)
        );
        assert!(generation_prefix(0).is_none());
        assert_eq!(generation_prefix(42).as_deref(), Some("gen/42"));
    }

    #[test]
    fn manifest_and_asset_paths_are_stable() {
        assert_eq!(MANIFEST_PATH, "manifest.orsync");
        assert_eq!(asset_path("abc123"), "assets/abc123.orsync");
        assert_eq!(CRYPTO_CONFIG_PATH, "crypto/config");
    }

    #[test]
    fn strip_sync_extension_removes_only_known_suffix() {
        assert_eq!(strip_sync_extension("abc.orsync"), "abc");
        assert_eq!(strip_sync_extension("abc"), "abc");
        assert_eq!(strip_sync_extension("abc.waitsync"), "abc.waitsync");
    }
}
