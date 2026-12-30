//! full_sync_backup_api — 全量同步备份业务编排层
//!
//! 桥接 `full_sync_backup` 核心模块与 `business_api` / `sync_crypto` 服务，
//! 提供 Tauri / FRB 可直接调用的 async API。
//!
//! 主要功能：
//! - `export_full_sync_backup`：导出全量备份到本地文件（默认 `.orfullsync`）
//! - `import_full_sync_backup`：从 `.orfullsync` 文件全量覆盖恢复（兼容遗留 `.waitfullsync` / `.orsync`）
//! - `peek_full_sync_manifest`：读取备份清单（不解密整个 ZIP）
//! - `list_backups` / `delete_backup` / `keep_latest_backup`：备份文件管理
//! - `get_backup_prefs` / `save_backup_prefs`：偏好设置
//! - `calculate_next_backup_at`：调度时间计算（v4）

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::api::business_api;
use crate::context;
use crate::db::repository::import_type_validator::{
    ColumnMeta, load_table_columns_in_tx, normalize_fields_with_columns,
};
use crate::db::repository::sync_config_repo::SyncConfigRepo;
use crate::full_sync_backup::backup_naming::generate_backup_filename_with_name;
use crate::full_sync_backup::backup_prefs::BackupPrefs;
use crate::full_sync_backup::backup_repository::{
    BackupEntry, MAX_AUTO_BACKUPS, delete_backup as repo_delete_backup,
    keep_latest_backup as repo_keep_latest, list_backups as repo_list_backups, prune_backups,
    resolve_backup_dir,
};
use crate::full_sync_backup::decoder::decode_backup;
use crate::full_sync_backup::error::{FullSyncBackupError, FullSyncBackupResult};
use crate::full_sync_backup::manifest::BackupManifest;
use crate::full_sync_backup::scheduler::calculate_next_backup_at;
use crate::full_sync_backup::{load_prefs, save_prefs};
use crate::models::sync_config::SyncConfigRecord;
use crate::sync::engine::{self, SyncConfig as EngineSyncConfig};
use crate::sync_adapters::traits::{RemoteFile, SyncAdapter};
use crate::sync_crypto::SyncCryptoService;

/// 导出结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportResult {
    pub file_path: String,
    pub file_size: u64,
    pub table_counts: BTreeMap<String, usize>,
    pub manifest: BackupManifest,
    /// 云端备份路径（仅上传成功时有值）
    pub cloud_path: Option<String>,
    /// 是否成功上传到云端
    pub cloud_uploaded: bool,
    /// 云端上传错误信息（上传失败时有值，不阻塞本地备份）
    pub cloud_error: Option<String>,
    /// 本地备份文件路径（写入成功时有值）
    #[serde(default)]
    pub local_path: Option<String>,
    /// 本地写入错误信息（写入失败时有值）
    #[serde(default)]
    pub local_error: Option<String>,
}

/// 导入结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportResult {
    pub success_count: i64,
    pub error_count: i64,
    pub errors: Vec<String>,
    pub manifest: BackupManifest,
    pub needs_restart: bool,
}

/// schema 版本号（来自 schema_migrations 表）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchemaVersion {
    pub version: i64,
}

/// 备份触发来源（融合后唯一导出入口按此分支应用开关约束）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackupOrigin {
    /// 定时自动备份（受 backup_prefs local/cloud 开关约束）
    Auto,
    /// 手动立即备份（不受 backup_prefs 开关约束）
    Manual,
}

/// 导出全量同步备份（融合后的唯一入口）
///
/// 融合自动备份与手动全量备份：
/// - `origin=Auto`：受备份偏好开关约束（云/本地均关时返回错误）；供定时调度守护使用。
/// - `origin=Manual`：不受开关约束（即时导出，始终尝试写入本地，`upload_cloud` 时额外上传）
/// - 密码来源：复用调用方传入的已解锁 `SyncCryptoService`（桌面/移动各持自身的共享单例），
///   不再手动传入密码。调用方须先 `unlock`，未解锁返回可读错误。
pub async fn export_full_sync_backup(
    pool: &SqlitePool,
    app_data_dir: &Path,
    svc: &SyncCryptoService,
    origin: BackupOrigin,
    cloud_config: Option<EngineSyncConfig>,
    upload_cloud: bool,
) -> FullSyncBackupResult<ExportResult> {
    let (local_enabled, cloud_enabled) = match origin {
        BackupOrigin::Auto => {
            let prefs = load_prefs(app_data_dir)?;
            ensure_any_switch_enabled(&prefs)?;
            (prefs.local_backup_enabled, prefs.cloud_backup_enabled)
        }
        BackupOrigin::Manual => (true, upload_cloud),
    };

    // 复用调用方已解锁态的缓存同步密码（未解锁返回清晰错误）
    ensure_unlocked(svc)?;
    let sync_password = svc
        .get_unlocked_password()
        .ok_or_else(|| FullSyncBackupError::InvalidState("同步密码未解锁".to_string()))?;

    export_full_sync_backup_inner(
        pool,
        app_data_dir,
        &sync_password,
        cloud_config,
        local_enabled,
        cloud_enabled,
        // 自动备份参与份数轮转；手动导出是用户显式动作，不主动删历史文件
        matches!(origin, BackupOrigin::Auto),
    )
    .await
}

/// 前置校验：同步加密已解锁
///
/// 全量备份使用「已解锁态缓存的原始同步密码」做密码级 PBKDF2（见 encoder），
/// 因此导出/导入前必须要求 `SyncCryptoService` 处于解锁状态，未解锁返回可读错误。
fn ensure_unlocked(svc: &SyncCryptoService) -> FullSyncBackupResult<()> {
    if svc.is_unlocked() {
        Ok(())
    } else {
        Err(FullSyncBackupError::InvalidState(
            "执行全量备份前请先解锁同步密码".to_string(),
        ))
    }
}

/// 偏好驱动导出的前置校验：云端与本地开关均为关闭时拒绝执行
fn ensure_any_switch_enabled(prefs: &BackupPrefs) -> FullSyncBackupResult<()> {
    if !prefs.cloud_backup_enabled && !prefs.local_backup_enabled {
        return Err(FullSyncBackupError::InvalidState(
            "云端备份与本地备份开关均为关闭，请至少开启一项后再执行备份".to_string(),
        ));
    }
    Ok(())
}

/// 导出公共实现
///
/// v6 重构流程（云端 → 本地 两阶段，分别记录 sync_history）：
/// 1. 用 SyncCryptoService::unlock 校验同步密码（失败立即返回）
/// 2. 立即 lock，不持久化解锁状态
/// 3. 读取 device_id / device_name（device_name 来自 sync_config.json）
/// 4. 遍历 FULL_BACKUP_TABLES 读取业务表数据
/// 5. 查 schema_migrations 当前版本
/// 6. 构造 manifest（填充 device_name）+ encode_backup（单次编码）
/// 7. 生成文件名（device_name 优先，device_id 回退）
/// 8. 【云端阶段】`cloud_enabled` 且提供 cloud_config 时上传字节到云端
///    - 记录 sync_history(sync_type="cloud_full_backup", status=success/failed)
///    - 失败不中断，继续执行本地阶段
/// 9. 【本地阶段】`local_enabled` 时写入 `{backup_dir}/{filename}`（自动覆盖）
///    - 记录 sync_history(sync_type="local_full_backup", status=success/failed)
///    - 若 keep_latest=true，扫描删除其他备份
///
/// 云端上传失败不会阻塞本地备份，错误信息会写入 `ExportResult.cloud_error`。
///
/// 表读取失败会**中止整个导出**（F71）：只有「表不存在」（迁移前旧库）才跳过。
/// 宁可让用户看到失败并可重试，也不产出一份缺表的「完整」备份。
#[allow(clippy::too_many_arguments)]
async fn export_full_sync_backup_inner(
    pool: &SqlitePool,
    app_data_dir: &Path,
    sync_password: &str,
    cloud_config_in: Option<EngineSyncConfig>,
    local_enabled: bool,
    cloud_enabled: bool,
    auto_prune: bool,
) -> FullSyncBackupResult<ExportResult> {
    // 1. 读取 device_id / device_name
    //    （解锁校验与密码读取由上层 export_full_sync_backup 完成，
    //     内层仅消费已解锁态缓存的原始密码做编码）
    //    这里的空串只作为备份 manifest 的来源元数据，不进 cloud_sync 的
    //    manifest/Checkpoint；云端增量写入另有 push::ensure_device_id 防线。
    let device_id = context::get_device_id().unwrap_or_default().to_string();
    let device_name = read_device_name_from_config(app_data_dir);

    // 3. 查 schema 版本 + 时间戳（表数据由 v2 导出器逐表分页读，不再在此整表物化）
    //
    // F71 的失败处置（表不存在可跳过 / 表在但读不出来必须中止）已下沉到
    // `full_sync_backup_v2_api::export_v2_to_file`，口径不变。
    let schema_version = query_schema_version(pool).await?;
    let now_ts = Utc::now().timestamp();

    // 7. 解析备份目录 + 生成文件名
    let prefs = load_prefs(app_data_dir)?;

    let backup_dir = resolve_backup_dir(app_data_dir, prefs.local_path.as_deref());
    // 仅在启用本地备份时创建目录，避免残留空目录
    if local_enabled {
        std::fs::create_dir_all(&backup_dir)?;
    }
    let filename = generate_backup_filename_with_name(&device_name, &device_id, Utc::now());

    // 6b. v2 流式导出：直接写临时文件后原子落位，峰值不再与库大小相关
    //
    // 说明：云端上传仍需要一份完整字节（适配器接口是 `&[u8]`），故这里在
    // 需要上传时把文件读回内存——**本批只解耦本地路径**；云端流式化是 M1
    // 的第三层（需要改三协议适配器签名），不在本批范围。
    let staged = backup_dir.join(format!("{filename}.staged"));
    let (file_size, v2_counts) = super::full_sync_backup_v2_api::export_v2_to_file(
        pool,
        &staged,
        sync_password,
        &device_id,
        Some(device_name.clone()),
    )
    .await?;
    let table_counts = v2_counts;
    let manifest = BackupManifest::new(
        device_id.clone(),
        Some(device_name.clone()),
        schema_version,
        table_counts.clone(),
        now_ts,
        env!("CARGO_PKG_VERSION").to_string(),
    );

    // ===== 8. 云端阶段 =====
    // 根据开关屏蔽 cloud_config：关闭云端备份时视为无云端配置
    let cloud_config = if cloud_enabled { cloud_config_in } else { None };

    // 提前记录是否有云端配置（cloud_config 在 if let Some(config) 中会被部分 move，
    // 后续无法再调用 cloud_config.is_some()，故用独立布尔变量记录）
    let has_cloud_config = cloud_config.is_some();
    let mut cloud_path: Option<String> = None;
    let mut cloud_uploaded = false;
    let mut cloud_error: Option<String> = None;
    if let Some(config) = cloud_config {
        // M1：从已生成的 v2 文件流式上传，不再整包读入内存。
        // 适配器未覆盖 `upload_file` 时会退回「整包读入 + upload_owned」
        // （默认实现），行为不变，只是没有流式收益。
        match engine::create_adapter(&config) {
            Ok(adapter) => {
                match upload_backup_file(
                    &*adapter,
                    &config.base_path,
                    &staged,
                    file_size,
                    &filename,
                )
                .await
                {
                    Ok(path) => {
                        cloud_path = Some(path);
                        cloud_uploaded = true;
                    }
                    Err(e) => {
                        cloud_error = Some(e.to_string());
                    }
                }
            }
            Err(e) => {
                cloud_error = Some(format!("创建云端适配器失败: {}", e));
            }
        }
    }
    // 记录云端阶段历史（无 cloud_config 时跳过云端阶段，不写历史）
    if has_cloud_config {
        let cloud_status = if cloud_uploaded { "success" } else { "failed" };
        if let Err(e) = insert_sync_history(
            pool,
            "cloud_full_backup",
            cloud_status,
            now_ts,
            0,
            0,
            0,
            cloud_error.as_deref(),
        )
        .await
        {
            log::warn!("[backup] 云端备份历史写入失败: {e}");
        }
    }

    // ===== 9. 本地阶段（受 local_enabled 开关控制）=====
    // 关闭本地备份时跳过文件写入与历史记录，仅保留云端阶段结果。
    // v2 已把内容写到 `staged`，本地阶段只是一次 rename（同分区原子操作），
    // 不再有「整包字节再写一遍」的内存与 IO 开销。
    let target_path = backup_dir.join(&filename);
    let mut local_path: Option<String> = None;
    let mut local_error: Option<String> = None;
    if local_enabled {
        let staged_for_move = staged.clone();
        let target_for_move = target_path.clone();
        match std::fs::rename(&staged_for_move, &target_for_move) {
            Ok(()) => {
                local_path = Some(target_path.to_string_lossy().to_string());
                // 清理旧备份失败不影响本次备份成功（新文件已落盘），
                // 但必须留日志：否则「备份目录只增不减」会完全没有痕迹。
                let rotation = if prefs.keep_latest {
                    repo_keep_latest(&backup_dir, &target_path)
                } else if auto_prune {
                    prune_backups(&backup_dir, MAX_AUTO_BACKUPS)
                } else {
                    Ok(Vec::new())
                };
                if let Err(e) = rotation {
                    log::warn!(
                        "[backup] 备份轮转失败（目录 {}）: {e}",
                        backup_dir.display()
                    );
                }
            }
            Err(e) => {
                local_error = Some(e.to_string());
            }
        }
        let local_status = if local_error.is_none() {
            "success"
        } else {
            "failed"
        };
        if let Err(e) = insert_sync_history(
            pool,
            "local_full_backup",
            local_status,
            now_ts,
            0,
            0,
            0,
            local_error.as_deref(),
        )
        .await
        {
            // 历史写入失败不影响备份本体，但排障页会缺一行，需可回溯
            log::warn!("[backup] 本地备份历史写入失败: {e}");
        }
    }
    // 本地备份关闭时：跳过文件写入与历史记录，backup_dir 留空亦无副作用。
    // 此时 staged 文件必须清掉，否则每次云端备份都会在备份目录留一个孤儿。
    if !local_enabled {
        let _ = std::fs::remove_file(&staged);
    }

    Ok(ExportResult {
        file_path: local_path.clone().unwrap_or_default(),
        file_size,
        table_counts,
        manifest,
        cloud_path,
        cloud_uploaded,
        cloud_error,
        local_path,
        local_error,
    })
}

/// 将数据库中的同步配置记录转换为同步引擎配置
///
/// - `protocol` 为 `local` 时返回 `None`（本地同步不上传云端）
/// - 移动端：`device_id` 字段复用为 access_key，`credential` 复用为 secret_key
/// - `region` 直接取自 DB 记录；`device_name` 使用 device_id 兜底
pub fn engine_config_from_record(record: &SyncConfigRecord) -> Option<EngineSyncConfig> {
    let adapter_type = record.protocol.to_lowercase();
    if adapter_type == "local" {
        return None;
    }
    // 全量备份云端副本走自己的上传链路，此 device_id 只用于 manifest 元数据
    // 与 device_name 兜底；云端**增量同步**的配置构造已统一走
    // require_device_id（桌面 sync_runtime / 移动 orbit-flutter），写入侧另有
    // push::ensure_device_id 最终防线。
    let device_id = context::get_device_id().unwrap_or_default().to_string();
    Some(EngineSyncConfig {
        adapter_type,
        endpoint: record.endpoint.clone(),
        bucket: record.bucket.clone(),
        region: record.region.clone(),
        access_key: record.device_id.clone(),
        secret_key: record.credential.clone(),
        base_path: record.path.clone(),
        device_id: device_id.clone(),
        device_name: device_id,
        timeout_secs: record.timeout.max(0) as u64,
        skip_tls_verify: record.skip_tls_verify != 0,
        session_token: record.session_token.clone(),
    })
}

/// 从数据库读取激活同步配置，并转换为云端备份所需的引擎配置
///
/// 未配置或仅配置本地同步时返回 `None`。
pub async fn get_active_cloud_config_from_db(
    pool: &SqlitePool,
) -> FullSyncBackupResult<Option<EngineSyncConfig>> {
    let repo = SyncConfigRepo::new(pool.clone());
    let record = repo
        .get_active_config()
        .await
        .map_err(|e| FullSyncBackupError::Other(format!("读取同步配置失败: {}", e)))?;
    Ok(record.as_ref().and_then(engine_config_from_record))
}

/// 将备份字节直接上传到云端
///
/// 云端路径为 `{base_path}/backups/{filename}`，与同步包 `{base_path}/*.orsync` 区分存放。
/// 上传失败返回错误，不阻塞本地备份已成功的事实。
///
/// 供 `export_full_sync_backup` 在「云端 → 本地」两阶段流程中复用编码字节，
/// 避免先写本地文件再读取的开销。
pub async fn upload_backup_bytes(
    adapter: &dyn SyncAdapter,
    base_path: &str,
    bytes: &[u8],
    filename: &str,
) -> FullSyncBackupResult<String> {
    let cloud_path = format!("{}/backups/{}", base_path.trim_end_matches('/'), filename);
    adapter
        .upload(&cloud_path, bytes)
        .await
        .map_err(|e| FullSyncBackupError::Other(format!("云端上传失败: {}", e)))?;
    Ok(cloud_path)
}

/// 从本地文件流式上传备份（M1 云端流式化：不再把整包读进内存）
///
/// 与 [`upload_backup_bytes`] 的目标路径与语义完全一致，区别只在请求体
/// 来源：适配器按块从 `local_path` 读，内存峰值 = 单块大小。备份包是
/// 最大的一类载荷，此前为了上传必须 `std::fs::read` 整包——把已经流式化
/// 好的 v2 备份又打回整包驻留。
pub async fn upload_backup_file(
    adapter: &dyn SyncAdapter,
    base_path: &str,
    local_path: &std::path::Path,
    total_len: u64,
    filename: &str,
) -> FullSyncBackupResult<String> {
    let cloud_path = format!("{}/backups/{}", base_path.trim_end_matches('/'), filename);
    adapter
        .upload_file(&cloud_path, local_path, total_len)
        .await
        .map_err(|e| FullSyncBackupError::Other(format!("云端上传失败: {}", e)))?;
    Ok(cloud_path)
}

/// v7: 列出云端备份目录下所有 `.orfullsync` 文件（兼容遗留 `.waitfullsync` / `.orsync`）
///
/// 云端路径为 `{base_path}/backups/`，与同步包 `{base_path}/*.orsync` 区分存放。
/// 仅返回备份扩展名结尾的条目，按最后修改时间倒序排列。
/// RemoteFile 的 name 字段为相对 `{base_path}/backups/` 的文件名。
pub async fn list_cloud_backups(
    adapter: &dyn SyncAdapter,
    base_path: &str,
) -> FullSyncBackupResult<Vec<RemoteFile>> {
    use crate::full_sync_backup::backup_naming::{FILE_EXTENSION, LEGACY_FILE_EXTENSIONS};
    let cloud_dir = format!("{}/backups", base_path.trim_end_matches('/'));
    // v7: 必须使用 list_all_files，list_files 会过滤掉备份后缀
    let mut files = adapter
        .list_all_files(&cloud_dir)
        .await
        .map_err(|e| FullSyncBackupError::Other(format!("列出云端备份失败: {}", e)))?;
    // 仅保留备份文件（默认 .orfullsync，兼容遗留扩展名）
    files.retain(|f| {
        f.name.ends_with(FILE_EXTENSION)
            || LEGACY_FILE_EXTENSIONS
                .iter()
                .any(|ext| f.name.ends_with(ext))
    });
    // 按最后修改时间倒序（最新在前）
    files.sort_by_key(|f| std::cmp::Reverse(f.last_modified));
    Ok(files)
}

/// v7: 从云端下载指定备份文件
///
/// `cloud_path` 为云端完整对象路径（如 `{base_path}/backups/xxx.orfullsync`；
/// 调用方从 list_cloud_backups 返回的条目 name 自行拼装）。
/// 返回文件字节内容，供 peek_manifest / import 使用。
pub async fn download_cloud_backup(
    adapter: &dyn SyncAdapter,
    cloud_path: &str,
) -> FullSyncBackupResult<Vec<u8>> {
    adapter
        .download(cloud_path)
        .await
        // A13：适配器返回 `Bytes`，这里 `to_vec()` 是**边界转换**——备份字节要交给
        // 双端壳（Tauri 序列化 / FRB 传输）继续持有，属既有 API 契约，不在本轮改；
        // core 内部的下载链路（分桶/清单/附件）已无整包复制。
        .map(|bytes| bytes.to_vec())
        .map_err(|e| FullSyncBackupError::Other(format!("下载云端备份失败: {}", e)))
}

/// 从 `sync_config.json` 读取 device_name（仅供备份文件名联动使用）
///
/// 桌面端 sync_config 由 `desktop-tauri/src-tauri/src/commands/sync_cmd.rs::SyncConfigData` 管理，
/// 本函数以松耦合方式读取（仅取 device_name 字段），避免 rust_core 反向依赖 desktop 代码。
/// 文件不存在或字段缺失时返回空串（由调用方回退到 device_id）。
///
/// 加密优先：若全局 `EncryptedConfigStorage` 已注册，从 `sync_config.enc` 读取；
/// 否则降级到明文 `sync_config.json`。
fn read_device_name_from_config(app_data_dir: &Path) -> String {
    // 加密存储优先
    if let Some(storage) = crate::config_enc::get_global_storage()
        && let Ok(Some(cfg)) = storage.load::<serde_json::Value>("sync_config")
        && let Some(name) = cfg.get("device_name").and_then(|v| v.as_str())
    {
        return name.to_string();
    }
    // 降级：明文 sync_config.json
    let path = app_data_dir.join("sync_config.json");
    if let Ok(content) = std::fs::read_to_string(&path)
        && let Ok(cfg) = serde_json::from_str::<serde_json::Value>(&content)
        && let Some(name) = cfg.get("device_name").and_then(|v| v.as_str())
    {
        return name.to_string();
    }
    String::new()
}

/// 内部便捷函数：插入一条同步历史并立即更新状态
///
/// 供 `export_full_sync_backup` 在云端阶段和本地阶段分别调用，
/// 记录 `cloud_full_backup` / `local_full_backup` 两条历史。
#[allow(clippy::too_many_arguments)] // 与 sync_history_repo::update_status 同列集
async fn insert_sync_history(
    pool: &SqlitePool,
    sync_type: &str,
    status: &str,
    ts: i64,
    pulled: i64,
    pushed: i64,
    conflict: i64,
    error: Option<&str>,
) -> FullSyncBackupResult<()> {
    use crate::db::repository::sync_history_repo;
    let id = sync_history_repo::insert(pool, sync_type, status, ts)
        .await
        .map_err(|e| FullSyncBackupError::Other(format!("写入同步历史失败: {}", e)))?;
    sync_history_repo::update_status(pool, id, status, ts, pulled, pushed, conflict, error)
        .await
        .map_err(|e| FullSyncBackupError::Other(format!("更新同步历史失败: {}", e)))?;
    Ok(())
}

/// 备份自洽性闸门：清单声明的表集合必须与 `business/*.json` 条目集合一致（F88）
///
/// ## 为什么需要这道闸门
///
/// 恢复流程的两个阶段遍历的是**互相独立的来源**：
/// - DELETE 阶段遍历 `manifest.table_counts`（`import_full_sync_backup` 第 5 步）；
/// - INSERT 阶段遍历 `decoded.table_data`（第 6 步）。
///
/// 二者不一致时会出现两类静默损坏：
///
/// 1. **清单有、JSON 没有**（包被截断损坏，或被人为构造）：该表被物理
///    `DELETE` 清空、一条都没插回去。而这条路径**不产生任何 error**——
///    表是存在的、只是 JSON 缺失，既不进 `total_errors` 也不影响
///    `success_count`——恢复照样报「成功」。**整表数据无声消失。**
/// 2. **JSON 有、清单没有**：该表不会被清空，新数据叠加在旧数据上；
///    撞上 `UNIQUE(uuid)` 才报错，没撞就是重复行。
///
/// ## 为什么不改成「取交集」
///
/// 交集会让残包**静默恢复成一份不完整的数据**，用户无从察觉。宁可中止。
///
/// ## 合法备份为何必然一致
///
/// 导出侧在同一个 `Ok` 分支里同时写入 `table_counts` 与 `table_data`
/// （`export_full_sync_backup`），且表读取失败时直接**中止导出**而非产出
/// 残包；`build_zip_bytes` 又只遍历 `table_data`。所以不自洽只可能来自
/// 损坏或人为构造，两种都该拒绝。
///
/// 只校验白名单内的表：不在 `FULL_BACKUP_TABLES` 的名字在 DELETE/INSERT
/// 两个阶段都会被跳过，不构成数据风险。
fn ensure_backup_self_consistent(
    manifest: &BackupManifest,
    table_data: &BTreeMap<String, String>,
) -> FullSyncBackupResult<()> {
    for (table_name, declared) in &manifest.table_counts {
        if !business_api::FULL_BACKUP_TABLES.contains(&table_name.as_str()) {
            continue;
        }
        if !table_data.contains_key(table_name) {
            return Err(FullSyncBackupError::InvalidFormat(format!(
                "备份不完整：清单声明表 {table_name}（{declared} 条）但缺少 \
                 business/{table_name}.json。已中止恢复——继续下去会清空该表却写不回任何数据。\
                 请改用另一份备份文件"
            )));
        }
    }
    for table_name in table_data.keys() {
        if business_api::FULL_BACKUP_TABLES.contains(&table_name.as_str())
            && !manifest.table_counts.contains_key(table_name)
        {
            return Err(FullSyncBackupError::InvalidFormat(format!(
                "备份不自洽：含 business/{table_name}.json 但清单未声明该表。已中止恢复——\
                 否则该表不会被清空，新数据会叠加在旧数据上"
            )));
        }
    }
    Ok(())
}

/// 全量恢复预检：清单里的每张表必须在白名单内且当前库真实存在。
///
/// 必须在开启事务/删除任何行之前调用——否则恢复走到一半才发现表不可用，
/// 只能依赖回滚兜底；预检失败时原库完全不动。
pub(crate) async fn ensure_restore_manifest_tables(
    pool: &SqlitePool,
    table_counts: &BTreeMap<String, usize>,
) -> FullSyncBackupResult<()> {
    for table_name in table_counts.keys() {
        if !business_api::FULL_BACKUP_TABLES.contains(&table_name.as_str()) {
            return Err(FullSyncBackupError::InvalidFormat(format!(
                "备份包含当前版本不支持的业务表 {table_name}，已中止恢复"
            )));
        }
        let exists: (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?")
                .bind(table_name)
                .fetch_one(pool)
                .await?;
        if exists.0 == 0 {
            return Err(FullSyncBackupError::InvalidFormat(format!(
                "当前数据库缺少备份声明的表 {table_name}，已中止恢复"
            )));
        }
    }
    Ok(())
}

/// 从 `.orfullsync` 文件全量覆盖恢复（兼容遗留 `.waitfullsync`）
///
/// 流程：
/// 1. 读取文件字节
/// 2. decode_backup 解密 + 解压（密码错误立即返回）
/// 3. 校验 manifest format_version
/// 4. 校验 schema_version（可选忽略不匹配）
/// 5. 备份自洽性闸门（`ensure_backup_self_consistent`，必须在开事务之前）
/// 6. 开启事务：遍历业务表 DELETE FROM <table>
/// 7. 遍历 business/*.json，直接 INSERT 保留备份原始字段（含 uuid/created_at 等）
/// 8. 事务提交
///
/// 与 `business_api::create_record_void` 的关键差异：
/// - 不生成新 uuid，保留备份原始 uuid（保证跨设备同步一致性）
/// - 不重置 created_at/updated_at/version，保留备份原始值
/// - 在事务中执行，支持全量覆盖恢复的原子性
pub async fn import_full_sync_backup(
    pool: &SqlitePool,
    svc: &SyncCryptoService,
    bytes: &[u8],
    ignore_schema_mismatch: bool,
) -> FullSyncBackupResult<ImportResult> {
    // 复用调用方已解锁态的缓存同步密码（未解锁返回清晰错误）
    ensure_unlocked(svc)?;
    let sync_password = svc
        .get_unlocked_password()
        .ok_or_else(|| FullSyncBackupError::InvalidState("同步密码未解锁".to_string()))?;

    // 1. 解码：v2 容器走流式导入，v1 走原有整包解码
    //
    // 分流依据只有 magic（`OFS2` vs `OFS1`/`WFS1`），不依赖文件扩展名——
    // 用户可能把 v2 备份改名成 .orsync 或反之。
    if super::full_sync_backup_v2_api::is_v2_backup(bytes) {
        let result = super::full_sync_backup_v2_api::import_v2_bytes(
            pool,
            bytes,
            &sync_password,
            ignore_schema_mismatch,
        )
        .await?;
        // P1-2：与 v1 / from_path 路径同口径——整体替换本地数据后必须失效同步账本，
        // 否则恢复出的行会被旧水位线判干净而漏推，回收站守卫线也会陈旧。
        invalidate_sync_ledger(pool, svc).await;
        return Ok(result);
    }

    let decoded = decode_backup(bytes, &sync_password)?;

    // 2. 校验 manifest format_version
    decoded.manifest.validate_format_version()?;

    // 3. 校验 schema_version
    let current_schema = query_schema_version(pool).await?;
    if decoded.manifest.schema_version != current_schema && !ignore_schema_mismatch {
        return Err(FullSyncBackupError::SchemaVersionMismatch {
            backup: decoded.manifest.schema_version,
            current: current_schema,
        });
    }

    // 4. 备份自洽性闸门（必须在开启事务**之前**判定，见 `ensure_backup_self_consistent`）
    ensure_backup_self_consistent(&decoded.manifest, &decoded.table_data)?;
    // 表存在性/白名单同样前置检查，失败时原库尚未被 DELETE
    ensure_restore_manifest_tables(pool, &decoded.manifest.table_counts).await?;

    // 5. 开启事务：全量覆盖恢复
    let mut tx = pool.begin().await?;

    let mut total_success: i64 = 0;
    let mut total_errors: Vec<String> = Vec::new();

    // 遍历 manifest 中的所有业务表，先 DELETE 再 INSERT
    for table_name in decoded.manifest.table_counts.keys() {
        // 校验表名在白名单内（防 SQL 注入）
        if !business_api::FULL_BACKUP_TABLES.contains(&table_name.as_str()) {
            total_errors.push(format!("{}: 表名不在白名单", table_name));
            continue;
        }

        // 检查表是否存在（schema 变更场景：备份时的表在当前库可能已不存在）
        let table_exists: (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?")
                .bind(table_name)
                .fetch_one(&mut *tx)
                .await
                .map_err(FullSyncBackupError::Db)?;

        if table_exists.0 == 0 {
            total_errors.push(format!("{}: 表不存在，跳过", table_name));
            continue;
        }

        // DELETE FROM <table>（物理删除，包括软删除的）
        let delete_sql = format!("DELETE FROM \"{}\"", table_name);
        if let Err(e) = sqlx::query(&delete_sql).execute(&mut *tx).await {
            return Err(FullSyncBackupError::Db(e));
        }
    }

    // 按 FULL_BACKUP_TABLES 的父先子后顺序写入——business/*.json 收集在
    // BTreeMap 中天然是字母序，子表会先于 todo_tasks 插入并触发外键失败。
    for table_name in business_api::FULL_BACKUP_TABLES {
        let Some(json_str) = decoded.table_data.get(*table_name) else {
            continue;
        };

        let records: Vec<serde_json::Map<String, serde_json::Value>> =
            match serde_json::from_str(json_str) {
                Ok(v) => v,
                Err(e) => {
                    total_errors.push(format!("{table_name}: JSON 解析失败: {e}"));
                    continue;
                }
            };
        let declared = decoded
            .manifest
            .table_counts
            .get(*table_name)
            .copied()
            .unwrap_or(0);
        if records.len() != declared {
            total_errors.push(format!(
                "{table_name}: 清单声明 {declared} 条，实际 {} 条",
                records.len()
            ));
            continue;
        }

        // 加载该表列元数据，用于对导入字段按声明类型规范化
        let columns = match load_table_columns_in_tx(&mut tx, table_name).await {
            Ok(cols) => cols,
            Err(e) => {
                total_errors.push(format!("{table_name}: 加载表结构失败: {e}"));
                continue;
            }
        };

        for (idx, record) in records.iter().enumerate() {
            match insert_record_raw_in_tx(&mut tx, table_name, record, &columns).await {
                Ok(()) => total_success += 1,
                Err(e) => {
                    total_errors.push(format!("{table_name} 第 {} 条: {e}", idx + 1));
                }
            }
        }
    }

    // 恢复是全量覆盖：任何一行写失败都只能整体回滚，绝不能把已 DELETE
    // 的空库/半库提交出去（错误详情仍随 Err 文本返回给壳层）
    if !total_errors.is_empty() {
        let detail = total_errors
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("; ");
        let count = total_errors.len();
        tx.rollback().await?;
        return Err(FullSyncBackupError::InvalidFormat(format!(
            "恢复失败（{count} 处），已回滚，原数据未改动：{detail}"
        )));
    }

    // 提交事务
    tx.commit().await?;

    // F5 拼音索引：恢复是「先 DELETE 再裸 INSERT」的全量覆盖，索引行全部失配
    // （幽灵 + 缺失并存）——无条件置脏，由下一次拼音查询入口对账一次
    // （docs/07 #104；即便备份里不含待办表，索引也必须重对账）
    if let Err(e) = crate::db::search_pinyin::mark_dirty(pool).await {
        log::warn!("[full_backup] 拼音索引置脏失败（恢复后拼音检索可能漏命中）: {e}");
    }

    // 6. 失效同步账本（F54，2026-09-30 第六轮）
    invalidate_sync_ledger(pool, svc).await;

    let error_count = total_errors.len() as i64;
    Ok(ImportResult {
        success_count: total_success,
        error_count,
        errors: total_errors,
        manifest: decoded.manifest,
        needs_restart: false,
    })
}

/// 失效同步账本：删 `sync_state.json` + 重置激活配置的 `last_synced_at`
///
/// ## 为什么「整体替换本地数据」必须调用（F54，2026-09-30 第六轮）
///
/// 账本（`sync_state.json`）里的桶指纹快照与 F41 增量水位线，只对**被替换前**
/// 的那份数据成立。全量备份导入把业务表整体换成备份内容后，若账本原样保留：
///
/// 1. 恢复出的行 `updated_at` 早于旧水位线，且桶内行数与远端 `ChunkRef.count`
///    相同时，该桶被判「干净」而**漏推** → 云端与本地静默分歧；
/// 2. `sync_configs.last_synced_at`（回收站物理清理守卫线）陈旧，会让恢复出的
///    软删行被提前物理清理（`trash_api` 按它放行 `DELETE`），后续 pull 又把它
///    复活——删除/复活的抖动。
///
/// 处置与 `sync_disconnect` 同口径（那边显式 `SyncStateStore::clear()` 并注明
/// 「下次配置后触发全量重推」）：同一性质的操作不得两套口径。
///
/// 失败只记日志、不上抛：导入已提交，账本失效属后续加固，不能反过来把一次
/// 成功的恢复报成失败（用户会重试并再次覆盖）。最坏情形也只是多传一轮全量。
async fn invalidate_sync_ledger(pool: &SqlitePool, svc: &SyncCryptoService) {
    if let Err(e) = crate::cloud_sync::state::SyncStateStore::new(svc.app_data_dir()).clear() {
        log::warn!("[full_backup] 失效同步账本失败（不阻塞恢复完成）: {e}");
    } else {
        log::info!("[full_backup] 已清除 sync_state.json，下次同步触发全量重推");
    }

    let repo = SyncConfigRepo::new(pool.clone());
    match repo.get_active_config().await {
        Ok(Some(record)) => {
            if let Err(e) = repo.reset_last_synced_at(record.id).await {
                log::warn!("[full_backup] 重置激活配置 last_synced_at 失败: {e}");
            }
        }
        Ok(None) => log::info!("[full_backup] 无激活云同步配置，跳过 last_synced_at 重置"),
        Err(e) => log::warn!("[full_backup] 读取激活云同步配置失败: {e}"),
    }
}

/// 在事务中直接 INSERT 记录，保留 JSON 中的原始字段
///
/// 与 `generic_repo::create_record_by_json_void` 的区别：
/// - 不生成新 uuid，保留备份原始 uuid（跨设备同步一致性）
/// - 不重置 created_at/updated_at/version，保留备份原始值
/// - 在事务中执行，支持全量覆盖恢复的原子性
/// - 按目标表列声明类型对字段值进行规范化，防止字符串写入 INTEGER 列等类型不匹配问题
///
/// 列名经 `validate_column_name` 校验（只允许字母/数字/下划线），防 SQL 注入。
///
/// `pub(crate)`：v2 流式导入（`full_sync_backup_v2_api`）复用同一写库口径，
/// 避免两套 INSERT 语义漂移（尤其是列类型规范化）。
pub(crate) async fn insert_record_raw_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    table: &str,
    fields: &serde_json::Map<String, serde_json::Value>,
    columns: &HashMap<String, ColumnMeta>,
) -> Result<(), String> {
    use crate::db::repository::generic_repo::{push_json_value, validate_column_name};

    // 按目标表列声明类型规范化字段值，strict=true 确保非法类型直接失败
    let normalized =
        normalize_fields_with_columns(fields, columns, true).map_err(|e| e.to_string())?;

    let mut q: sqlx::QueryBuilder<'_, sqlx::Sqlite> = sqlx::QueryBuilder::new("INSERT INTO ");
    q.push(table);
    q.push(" (");

    let mut first = true;
    for key in normalized.keys() {
        validate_column_name(key).map_err(|e| e.to_string())?;
        if !first {
            q.push(", ");
        }
        q.push(key);
        first = false;
    }
    q.push(") VALUES (");

    let mut first = true;
    for val in normalized.values() {
        if !first {
            q.push(", ");
        }
        push_json_value(&mut q, val);
        first = false;
    }
    q.push(")");

    q.build()
        .execute(&mut **tx)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// 读取备份清单（不解密整个 ZIP，仅用于预览）
///
/// 注意：当前实现仍调用 decode_backup（需要密码才能解密），
/// 因为 manifest 在加密的 ZIP 内部，无法不解密直接读取。
/// 密码复用已解锁态缓存的同步密码，未解锁时返回错误。
pub async fn peek_full_sync_manifest(
    svc: &SyncCryptoService,
    bytes: &[u8],
) -> FullSyncBackupResult<BackupManifest> {
    ensure_unlocked(svc)?;
    let sync_password = svc
        .get_unlocked_password()
        .ok_or_else(|| FullSyncBackupError::InvalidState("同步密码未解锁".to_string()))?;
    // v2 只读 header + 首帧元数据，不碰正文（与 v1 整包解码相比省掉全部正文解密）
    if super::full_sync_backup_v2_api::is_v2_backup(bytes) {
        return Ok(super::full_sync_backup_v2_api::peek_v2_meta(bytes, &sync_password)?.manifest);
    }
    let decoded = decode_backup(bytes, &sync_password)?;
    Ok(decoded.manifest)
}

/// 恢复预览抽样条数：确认框内展示备份中的前 N 条存活任务
pub const BACKUP_PREVIEW_SAMPLE: usize = 10;

/// 备份中的单条任务预览（恢复确认框展示用，只取展示字段）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreviewTask {
    pub title: String,
    pub status: String,
    pub done: bool,
    pub due_date: Option<i64>,
    pub priority: i64,
    /// 所属项目名（同备份内 todo_projects 按 project_id 解析；解析不到为 None）
    pub project: Option<String>,
    pub is_deleted: bool,
}

/// 备份内任务统计（恢复决策用：存活/已完成/墓碑一目了然）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskPreviewStats {
    pub total: usize,
    pub alive: usize,
    pub done: usize,
    pub deleted: usize,
}

/// 备份恢复预览：清单统计 + 前 N 条任务抽样 + 版本比对
///
/// 只读不写库，供恢复确认框展示「恢复前先看清备份里有什么」。
/// `pool` 仅用于读取当前库 schema 版本做 mismatch 预判，不读业务表。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupPreview {
    pub manifest: BackupManifest,
    /// 前 N 条存活任务（按备份存储顺序，跳过墓碑行）
    pub sample_tasks: Vec<PreviewTask>,
    pub task_stats: TaskPreviewStats,
    /// 备份 schema_version 与当前库不一致时为 true（恢复会走强制二次确认）
    pub schema_mismatch: bool,
    pub current_schema_version: i64,
}

/// 读取备份恢复预览（解密 + 抽样，不写库）
///
/// 失败场景与 import 一致：未解锁 / 密码不对（备份由其他密码加密）直接返回，
/// 调用方（Tauri 命令）透传可读错误给前端展示。
pub async fn peek_backup_preview(
    pool: &SqlitePool,
    svc: &SyncCryptoService,
    bytes: &[u8],
) -> FullSyncBackupResult<BackupPreview> {
    ensure_unlocked(svc)?;
    let sync_password = svc
        .get_unlocked_password()
        .ok_or_else(|| FullSyncBackupError::InvalidState("同步密码未解锁".to_string()))?;

    // v2：只解预览需要的两张表（任务 + 项目），不解整包
    let (manifest, table_data) = if super::full_sync_backup_v2_api::is_v2_backup(bytes) {
        let (meta, data) = super::full_sync_backup_v2_api::peek_v2_tables(
            bytes,
            &sync_password,
            &["todo_tasks", "todo_projects"],
        )?;
        (meta.manifest, data)
    } else {
        let decoded = decode_backup(bytes, &sync_password)?;
        (decoded.manifest, decoded.table_data)
    };

    let (sample_tasks, task_stats) = extract_task_preview(&table_data, BACKUP_PREVIEW_SAMPLE);
    let current_schema_version = query_schema_version(pool).await?;
    let schema_mismatch = manifest.schema_version != current_schema_version;
    Ok(BackupPreview {
        manifest,
        sample_tasks,
        task_stats,
        schema_mismatch,
        current_schema_version,
    })
}

/// 从**文件路径**导入备份（移动端按路径过桥；v2 全程流式，v1 仍需整包）
///
/// 与 [`import_full_sync_backup`] 语义完全一致，区别只在读取方式：
/// - v2 容器：`BufReader` 逐帧读，峰值 = 一帧明文 + 一帧密文，与备份体积无关；
/// - v1 容器：v1 是整包 ZIP，天然需要整份字节才能解压，故内部读入后走原路径。
///
/// 这条入口存在的意义是**跨 FFI 不搬整包**：移动端选完文件把路径交过来即可，
/// 不必先把几十上百 MB 读成 `List<int>` 再过桥（那等于双份驻留）。
pub async fn import_full_sync_backup_from_path(
    pool: &SqlitePool,
    svc: &SyncCryptoService,
    path: &std::path::Path,
    ignore_schema_mismatch: bool,
) -> FullSyncBackupResult<ImportResult> {
    ensure_unlocked(svc)?;
    let sync_password = svc
        .get_unlocked_password()
        .ok_or_else(|| FullSyncBackupError::InvalidState("同步密码未解锁".to_string()))?;

    if super::full_sync_backup_v2_api::is_v2_backup_path(path)? {
        let result = super::full_sync_backup_v2_api::import_v2_from_path(
            pool,
            path,
            &sync_password,
            ignore_schema_mismatch,
        )
        .await?;
        // 与 bytes 入口同口径：恢复后失效同步账本
        invalidate_sync_ledger(pool, svc).await;
        return Ok(result);
    }

    // v1：整包读入后走既有路径（v1 无法流式，这是格式决定的）
    let bytes = std::fs::read(path)?;
    import_full_sync_backup(pool, svc, &bytes, ignore_schema_mismatch).await
}

/// 从**文件路径**读取备份恢复预览（移动端按路径过桥）
///
/// v2 只解预览需要的两张表；v1 仍整包解码。
pub async fn peek_backup_preview_from_path(
    pool: &SqlitePool,
    svc: &SyncCryptoService,
    path: &std::path::Path,
) -> FullSyncBackupResult<BackupPreview> {
    ensure_unlocked(svc)?;
    let sync_password = svc
        .get_unlocked_password()
        .ok_or_else(|| FullSyncBackupError::InvalidState("同步密码未解锁".to_string()))?;

    let (manifest, table_data) = if super::full_sync_backup_v2_api::is_v2_backup_path(path)? {
        let (meta, data) = super::full_sync_backup_v2_api::peek_v2_tables_from_path(
            path,
            &sync_password,
            &["todo_tasks", "todo_projects"],
        )?;
        (meta.manifest, data)
    } else {
        let bytes = std::fs::read(path)?;
        let decoded = decode_backup(&bytes, &sync_password)?;
        (decoded.manifest, decoded.table_data)
    };

    let (sample_tasks, task_stats) = extract_task_preview(&table_data, BACKUP_PREVIEW_SAMPLE);
    let current_schema_version = query_schema_version(pool).await?;
    let schema_mismatch = manifest.schema_version != current_schema_version;
    Ok(BackupPreview {
        manifest,
        sample_tasks,
        task_stats,
        schema_mismatch,
        current_schema_version,
    })
}

/// 读取备份清单（按路径版；v2 只读 header + 首帧）
pub async fn peek_full_sync_manifest_from_path(
    svc: &SyncCryptoService,
    path: &std::path::Path,
) -> FullSyncBackupResult<BackupManifest> {
    ensure_unlocked(svc)?;
    let sync_password = svc
        .get_unlocked_password()
        .ok_or_else(|| FullSyncBackupError::InvalidState("同步密码未解锁".to_string()))?;
    if super::full_sync_backup_v2_api::is_v2_backup_path(path)? {
        return Ok(
            super::full_sync_backup_v2_api::peek_v2_meta_from_path(path, &sync_password)?.manifest,
        );
    }
    let bytes = std::fs::read(path)?;
    Ok(decode_backup(&bytes, &sync_password)?.manifest)
}

/// 从解码后的表数据抽取任务预览（纯函数：全量统计 + 前 N 条存活抽样）
///
/// 防御性解析：单行字段缺失回落默认值，整表解析失败按空表处理（统计为零），
/// 不阻断 manifest 统计展示。
fn extract_task_preview(
    table_data: &BTreeMap<String, String>,
    sample_limit: usize,
) -> (Vec<PreviewTask>, TaskPreviewStats) {
    use std::collections::HashMap;

    // 同备份内项目 id → 名称（备份保留原始 id，同一包内可直接关联）
    let mut project_names: HashMap<i64, String> = HashMap::new();
    if let Some(projects_json) = table_data.get("todo_projects")
        && let Ok(projects) = serde_json::from_str::<Vec<serde_json::Value>>(projects_json)
    {
        for p in &projects {
            if let (Some(id), Some(title)) = (
                p.get("id").and_then(|v| v.as_i64()),
                p.get("title").and_then(|v| v.as_str()),
            ) {
                project_names.insert(id, title.to_string());
            }
        }
    }

    let mut stats = TaskPreviewStats {
        total: 0,
        alive: 0,
        done: 0,
        deleted: 0,
    };
    let mut samples = Vec::new();

    let tasks: Vec<serde_json::Value> = table_data
        .get("todo_tasks")
        .and_then(|json| serde_json::from_str(json).ok())
        .unwrap_or_default();

    for t in &tasks {
        let is_deleted = t.get("is_deleted").and_then(|v| v.as_i64()).unwrap_or(0) == 1;
        let done = t.get("done").and_then(|v| v.as_i64()).unwrap_or(0) == 1
            || t.get("status").and_then(|v| v.as_str()) == Some("done");
        stats.total += 1;
        if is_deleted {
            stats.deleted += 1;
            continue;
        }
        stats.alive += 1;
        if done {
            stats.done += 1;
        }
        if samples.len() >= sample_limit {
            continue;
        }
        let project = t
            .get("project_id")
            .and_then(|v| v.as_i64())
            .and_then(|id| project_names.get(&id).cloned());
        samples.push(PreviewTask {
            title: t
                .get("title")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("（无标题）")
                .to_string(),
            status: t
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("pending")
                .to_string(),
            done,
            due_date: t.get("due_date").and_then(|v| v.as_i64()),
            priority: t.get("priority").and_then(|v| v.as_i64()).unwrap_or(0),
            project,
            is_deleted,
        });
    }

    (samples, stats)
}

/// 列出备份目录下的所有 `.orfullsync` 文件（兼容遗留扩展名）
pub async fn list_backups(app_data_dir: &Path) -> FullSyncBackupResult<Vec<BackupEntry>> {
    let prefs = load_prefs(app_data_dir)?;
    let backup_dir = resolve_backup_dir(app_data_dir, prefs.local_path.as_deref());
    repo_list_backups(&backup_dir)
}

/// 删除指定备份文件
pub async fn delete_backup(file_path: &Path) -> FullSyncBackupResult<()> {
    repo_delete_backup(file_path)
}

/// 仅保留最新备份：删除 keep_file 之外的所有备份
pub async fn keep_latest_backup(
    app_data_dir: &Path,
    keep_file: &Path,
) -> FullSyncBackupResult<Vec<PathBuf>> {
    let prefs = load_prefs(app_data_dir)?;
    let backup_dir = resolve_backup_dir(app_data_dir, prefs.local_path.as_deref());
    repo_keep_latest(&backup_dir, keep_file)
}

/// 读取备份偏好设置
pub async fn get_backup_prefs(app_data_dir: &Path) -> FullSyncBackupResult<BackupPrefs> {
    load_prefs(app_data_dir)
}

/// 保存备份偏好设置（含 v4 调度字段）
///
/// 保存前自动校验调度配置有效性
pub async fn save_backup_prefs(
    app_data_dir: &Path,
    prefs: &BackupPrefs,
) -> FullSyncBackupResult<()> {
    prefs.validate_schedule()?;
    save_prefs(app_data_dir, prefs)
}

/// 计算下一次备份时间戳（v4 调度器核心入口）
///
/// 桌面端 Tauri managed state 与移动端 Riverpod provider 共用此函数
pub fn calculate_next_backup(now_ts: i64, prefs: &BackupPrefs) -> i64 {
    calculate_next_backup_at(now_ts, prefs)
}

/// 更新调度器状态：触发后调用，更新 last_backup_at 与 next_backup_at
pub async fn update_scheduler_state_after_trigger(
    app_data_dir: &Path,
    triggered_at: i64,
) -> FullSyncBackupResult<BackupPrefs> {
    let mut prefs = load_prefs(app_data_dir)?;
    prefs.last_backup_at = triggered_at;
    prefs.next_backup_at = calculate_next_backup_at(triggered_at, &prefs);
    save_prefs(app_data_dir, &prefs)?;
    Ok(prefs)
}

/// 查询当前数据库 schema 版本
///
/// sqlx::migrate! 在 SQLite 中维护 `_sqlx_migrations` 元表，
/// 本函数读取其中 `success = 1` 的最大 version 作为当前 schema 版本。
/// 若该表尚不存在（例如尚未运行过迁移），则返回 0，避免首次备份即报错。
pub async fn query_schema_version(pool: &SqlitePool) -> FullSyncBackupResult<i64> {
    // 先检查元表是否存在，避免在旧库/空库上直接查询不存在的表
    let table_exists: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='_sqlx_migrations'",
    )
    .fetch_one(pool)
    .await
    .map_err(|e| FullSyncBackupError::Other(format!("查询 schema_migrations 失败: {}", e)))?;

    if table_exists.0 == 0 {
        return Ok(0);
    }

    let row: (Option<i64>,) =
        sqlx::query_as("SELECT MAX(version) FROM _sqlx_migrations WHERE success = 1")
            .fetch_one(pool)
            .await
            .map_err(|e| {
                FullSyncBackupError::Other(format!("查询 schema_migrations 失败: {}", e))
            })?;
    Ok(row.0.unwrap_or(0))
}

// ============================================================================
// 恢复预览单测
// ============================================================================

#[cfg(test)]
mod preview_tests {
    use super::*;
    use crate::api::business_api::{create_todo_project, create_todo_task, delete_todo_task};
    use crate::models::business::{TodoProjectCreateInput, TodoTaskCreateInput};

    async fn setup_db() -> SqlitePool {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./src/db/migrations")
            .run(&pool)
            .await
            .unwrap();
        pool
    }

    fn task_input(title: &str) -> TodoTaskCreateInput {
        TodoTaskCreateInput {
            title: title.to_string(),
            ..Default::default()
        }
    }

    /// 抽样只取存活任务：12 条中 1 条墓碑 → 样本 10 条封顶，统计 12/11/2/1
    #[test]
    fn extract_task_preview_skips_tombstones_and_caps_sample() {
        let mut table_data = BTreeMap::new();
        table_data.insert(
            "todo_projects".to_string(),
            r#"[{"id":7,"title":"工作"}]"#.to_string(),
        );
        let mut rows = Vec::new();
        for i in 0..12 {
            let done = if i < 2 { 1 } else { 0 };
            let deleted = if i == 11 { 1 } else { 0 };
            rows.push(format!(
                r#"{{"id":{},"title":"任务{}","status":"{}","done":{},"is_deleted":{},"priority":2,"project_id":7}}"#,
                i + 1,
                i + 1,
                if done == 1 { "done" } else { "pending" },
                done,
                deleted,
            ));
        }
        table_data.insert("todo_tasks".to_string(), format!("[{}]", rows.join(",")));

        let (samples, stats) = extract_task_preview(&table_data, BACKUP_PREVIEW_SAMPLE);

        assert_eq!(stats.total, 12);
        assert_eq!(stats.deleted, 1);
        assert_eq!(stats.alive, 11);
        assert_eq!(stats.done, 2);
        assert_eq!(samples.len(), 10);
        assert!(samples.iter().all(|s| !s.is_deleted));
        assert_eq!(samples[0].title, "任务1");
        assert_eq!(samples[0].project.as_deref(), Some("工作"));
        assert!(samples[0].done);
    }

    /// 缺字段回落默认值：空标题→（无标题），缺 status→pending，整表坏 JSON→空统计
    #[test]
    fn extract_task_preview_defensive_defaults() {
        let mut table_data = BTreeMap::new();
        table_data.insert(
            "todo_tasks".to_string(),
            r#"[{"id":1,"title":"","project_id":999}]"#.to_string(),
        );
        let (samples, stats) = extract_task_preview(&table_data, BACKUP_PREVIEW_SAMPLE);
        assert_eq!(stats.total, 1);
        assert_eq!(stats.alive, 1);
        assert_eq!(samples.len(), 1);
        assert_eq!(samples[0].title, "（无标题）");
        assert_eq!(samples[0].status, "pending");
        assert_eq!(samples[0].project, None);

        let mut broken = BTreeMap::new();
        broken.insert("todo_tasks".to_string(), "not-json".to_string());
        let (samples, stats) = extract_task_preview(&broken, BACKUP_PREVIEW_SAMPLE);
        assert!(samples.is_empty());
        assert_eq!(stats.total, 0);
    }

    /// 端到端：建库 12 任务（含 1 墓碑 2 完成）→ 导出 → 预览不断言写库
    ///
    /// 导出口径只收录存活行（manifest table_counts 注释：未删除记录数），
    /// 故预览统计为 total 11 / deleted 0 / alive 11 / done 2。
    #[tokio::test]
    async fn peek_backup_preview_roundtrip() {
        let pool = setup_db().await;
        let tmp = tempfile::TempDir::new().unwrap();
        let svc = SyncCryptoService::new(tmp.path());
        svc.init("preview-pw-123").unwrap();

        let project = create_todo_project(
            &pool,
            &TodoProjectCreateInput {
                title: "工作".to_string(),
                description: None,
                hex_color: None,
                sort_order: None,
                parent_uuid: None,
            },
        )
        .await
        .unwrap();
        for i in 0..12 {
            let done = if i < 2 { Some(1) } else { None };
            let status = if i < 2 {
                Some("done".to_string())
            } else {
                None
            };
            let t = create_todo_task(
                &pool,
                &TodoTaskCreateInput {
                    title: format!("任务{}", i + 1),
                    project_id: Some(project.id),
                    done,
                    status,
                    ..task_input("")
                },
            )
            .await
            .unwrap();
            if i == 11 {
                delete_todo_task(&pool, t.id).await.unwrap();
            }
        }

        let exported =
            export_full_sync_backup(&pool, tmp.path(), &svc, BackupOrigin::Manual, None, false)
                .await
                .unwrap();
        let bytes = std::fs::read(&exported.file_path).unwrap();

        let preview = peek_backup_preview(&pool, &svc, &bytes).await.unwrap();
        assert_eq!(preview.task_stats.total, 11);
        assert_eq!(preview.task_stats.deleted, 0);
        assert_eq!(preview.task_stats.alive, 11);
        assert_eq!(preview.task_stats.done, 2);
        assert_eq!(preview.sample_tasks.len(), 10);
        assert_eq!(preview.sample_tasks[0].project.as_deref(), Some("工作"));
        assert!(!preview.schema_mismatch);
        assert_eq!(
            preview.current_schema_version,
            preview.manifest.schema_version
        );
        assert_eq!(preview.manifest.table_counts.get("todo_tasks"), Some(&11));
    }

    /// 未解锁时预览直接拒绝（不触碰解密）
    #[tokio::test]
    async fn peek_backup_preview_requires_unlock() {
        let pool = setup_db().await;
        let tmp = tempfile::TempDir::new().unwrap();
        let svc = SyncCryptoService::new(tmp.path());
        let err = peek_backup_preview(&pool, &svc, b"whatever")
            .await
            .unwrap_err();
        assert!(err.to_string().contains("解锁"));
    }
}

// ============================================================================
// F71：表读取失败必须中止导出（不再静默产出缺表的「完整」备份）
// ============================================================================

#[cfg(test)]
mod backup_self_consistency_tests {
    use super::*;

    fn manifest_with(counts: &[(&str, usize)]) -> BackupManifest {
        BackupManifest::new(
            "dev-001".to_string(),
            Some("Test Device".to_string()),
            1,
            counts
                .iter()
                .map(|(t, c)| ((*t).to_string(), *c))
                .collect::<BTreeMap<String, usize>>(),
            Utc::now().timestamp(),
            "0.3.7".to_string(),
        )
    }

    fn data_for(tables: &[&str]) -> BTreeMap<String, String> {
        tables
            .iter()
            .map(|t| ((*t).to_string(), "[]".to_string()))
            .collect()
    }

    /// 自洽的备份必须放行（闸门不能误伤正常路径）
    #[test]
    fn consistent_backup_passes() {
        let manifest = manifest_with(&[("todo_projects", 3), ("todo_tasks", 7)]);
        let data = data_for(&["todo_projects", "todo_tasks"]);
        ensure_backup_self_consistent(&manifest, &data)
            .expect("清单与 business/*.json 一致时必须放行");
    }

    /// 空备份（无表）也放行
    #[test]
    fn empty_backup_passes() {
        let manifest = manifest_with(&[]);
        ensure_backup_self_consistent(&manifest, &data_for(&[])).expect("空备份必须放行");
    }

    /// F88 核心：清单声明了表却缺 JSON → 必须中止，否则该表被 DELETE 空
    #[test]
    fn manifest_table_without_json_is_rejected() {
        let manifest = manifest_with(&[("todo_projects", 3), ("todo_tasks", 7)]);
        // todo_tasks 的 business/todo_tasks.json 丢失（包被截断）
        let data = data_for(&["todo_projects"]);

        let err = ensure_backup_self_consistent(&manifest, &data)
            .expect_err("清单有表而 JSON 缺失必须中止恢复");
        match err {
            FullSyncBackupError::InvalidFormat(msg) => {
                assert!(msg.contains("todo_tasks"), "错误须点名缺失的表: {msg}");
                assert!(msg.contains("已中止恢复"), "错误须说明已中止: {msg}");
            }
            other => panic!("应报格式错误，实际: {other:?}"),
        }
    }

    /// 反向：有多余 JSON 但清单未声明 → 必须中止，否则新旧数据叠加
    #[test]
    fn extra_json_without_manifest_entry_is_rejected() {
        let manifest = manifest_with(&[("todo_projects", 3)]);
        let data = data_for(&["todo_projects", "todo_tasks"]);

        let err = ensure_backup_self_consistent(&manifest, &data)
            .expect_err("多余 business/*.json 必须中止恢复");
        match err {
            FullSyncBackupError::InvalidFormat(msg) => {
                assert!(msg.contains("todo_tasks"), "错误须点名多余的表: {msg}");
            }
            other => panic!("应报格式错误，实际: {other:?}"),
        }
    }

    /// 非白名单的表名不参与判定（它在 DELETE/INSERT 两阶段都会被跳过，
    /// 不构成数据风险；早期版本遗留的表名不应因此把恢复堵死）
    #[test]
    fn non_whitelisted_tables_are_ignored() {
        let manifest = manifest_with(&[("todo_projects", 1), ("rec_books", 2)]);
        let data = data_for(&["todo_projects"]);
        ensure_backup_self_consistent(&manifest, &data).expect("非白名单表缺失不得阻断恢复");

        // 反向：非白名单的 JSON 多出来也不该报错
        let manifest = manifest_with(&[("todo_projects", 1)]);
        let data = data_for(&["todo_projects", "rec_books"]);
        ensure_backup_self_consistent(&manifest, &data).expect("非白名单表多余不得阻断恢复");
    }
}

// ============================================================================

#[cfg(test)]
mod export_table_guard_tests {
    use super::*;

    async fn setup_db() -> SqlitePool {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./src/db/migrations")
            .run(&pool)
            .await
            .unwrap();
        pool
    }

    /// 表**在**但读不出来（列结构异常）→ 中止导出，且不落任何备份文件
    ///
    /// 造态用「同名壳表」：保留 `todo_saved_filters` 这个名字但去掉 `is_deleted`
    /// 列，于是查询报 `no such column: is_deleted`，而 `sqlite_master` 里表确实存在——
    /// 正是旧实现会 `continue` 静默跳过的分支。
    #[tokio::test]
    async fn unreadable_table_aborts_export() {
        let pool = setup_db().await;
        let tmp = tempfile::TempDir::new().unwrap();
        sqlx::query("ALTER TABLE todo_saved_filters RENAME TO todo_saved_filters_orig")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(
            "CREATE TABLE todo_saved_filters (id INTEGER PRIMARY KEY AUTOINCREMENT, uuid TEXT)",
        )
        .execute(&pool)
        .await
        .unwrap();

        let err =
            export_full_sync_backup_inner(&pool, tmp.path(), "pw-123456", None, true, false, false)
                .await
                .expect_err("表读取失败必须中止导出");
        match err {
            FullSyncBackupError::Other(msg) => {
                assert!(msg.contains("todo_saved_filters"), "错误应点明表名: {msg}");
                assert!(msg.contains("导出中止"), "错误应说明未产出备份: {msg}");
            }
            other => panic!("应为 Other(中止原因)，实际: {other:?}"),
        }
        // 中止必须发生在写文件之前：app_data_dir 下不应留下任何备份
        let leftovers: Vec<_> = std::fs::read_dir(tmp.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.contains(".orfullsync"))
            .collect();
        assert!(
            leftovers.is_empty(),
            "中止后不应留下备份文件: {leftovers:?}"
        );
    }

    /// 表**不存在**（迁移前旧库）→ 仍按预期跳过并继续，manifest 不含该表
    #[tokio::test]
    async fn missing_table_is_still_skipped() {
        let pool = setup_db().await;
        let tmp = tempfile::TempDir::new().unwrap();
        sqlx::query("DROP TABLE todo_saved_filters")
            .execute(&pool)
            .await
            .unwrap();

        let result = export_full_sync_backup_inner(
            &pool,
            tmp.path(),
            "pw-123456",
            None,
            false,
            false,
            false,
        )
        .await
        .expect("缺表属预期情形，不应中止导出");

        assert!(
            !result
                .manifest
                .table_counts
                .contains_key("todo_saved_filters"),
            "跳过的表不应进 manifest"
        );
        assert!(
            result.manifest.table_counts.contains_key("todo_tasks"),
            "其余表必须照常导出"
        );
    }

    /// 「跳过 vs 中止」的分流依据：口径要能区分缺表与在表
    ///
    /// 该逻辑已随导出改 v2 流式下沉到 `full_sync_backup_v2_api::table_present`，
    /// 此处保留同一判据的回归锚点（直接查 sqlite_master，不靠错误文案匹配）。
    #[tokio::test]
    async fn table_presence_distinguishes_missing_from_present() {
        let pool = setup_db().await;
        let present: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?")
                .bind("todo_tasks")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(present, 1, "todo_tasks 必须存在");
        let missing: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?")
                .bind("no_such_table_here")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(missing, 0, "不存在的表必须判 0");
    }
}
