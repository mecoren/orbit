//! engine — SyncEngine 同步引擎主结构
//!
//! 整合 Push/Pull/附件同步流程，提供三种同步模式：
//! - `sync_now`：完整同步（Push + Pull + 附件），定时同步场景
//! - `push_only`：仅 Push，修改后立即同步场景
//! - `pull_then_push`：先 Pull 再 Push，启动页场景（先拉取远端变更再推送本地变更）
//!
//! ## 互斥控制
//! 使用 `tokio::sync::Mutex<Option<SyncGuard>>` 保证同一时刻只有一个同步任务运行。
//! 已有同步在运行时，新请求返回 `Ok(SyncResult::skipped())`（不阻塞、不报错）。
//!
//! ## FRB 桥接友好
//! `sync_now` 等方法返回 `String`（JSON 序列化的 SyncResult），规避 FRB struct opaque bug。
//! 桥接层（Tauri/FRB）负责构造 SyncEngine 并传递参数。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tokio::sync::Mutex;

use crate::cloud_sync::attachments::{sync_attachments_pull, sync_attachments_push};
use crate::cloud_sync::error::CloudSyncError;
use crate::cloud_sync::paths;
use crate::cloud_sync::progress::{NoopProgressSender, ProgressSender, SyncOrigin, SyncProgress};
use crate::cloud_sync::pull::pull_all;
use crate::cloud_sync::push::{push_all, push_all_force_full};
use crate::cloud_sync::state::{SyncState, SyncStateStore};
use crate::db::repository::sync_config_repo::SyncConfigRepo;
use crate::db::repository::sync_history_repo;
use crate::sync::cancel::SyncCancelToken;
use crate::sync_adapters::traits::SyncAdapter;
use crate::sync_crypto::SyncCryptoService;

/// 历史记录上限：增量同步类型各保留 50 条（insert 后 prune，超出删除最旧）
///
/// 全量备份类型（cloud_full_backup / local_full_backup）由
/// full_sync_backup_api 按 `history_keep_count` 偏好独立清理，此处不触碰。
const INCREMENTAL_HISTORY_KEEP: i64 = 50;

/// 增量同步类型常量（sync_history.sync_type 口径，api 层查询共用）
pub const SYNC_TYPE_SYNC_NOW: &str = "incremental";
pub const SYNC_TYPE_PUSH_ONLY: &str = "push_only";
pub const SYNC_TYPE_PULL_THEN_PUSH: &str = "pull_only";

/// 部分失败摘要文案（F55，2026-09-30 第六轮）
///
/// 表级错误隔离下 `errors` 条数受可同步表数（11）天然有界，但逐条铺开会让
/// 进度帧文案过长（指示器上是单行）。故最多列 3 条，其余折叠为计数。
/// 单条错误已由 `sync::error::brief` 钳长。
fn summarize_partial_failures(errors: &[String]) -> String {
    const MAX_LISTED: usize = 3;
    let head = errors
        .iter()
        .take(MAX_LISTED)
        .cloned()
        .collect::<Vec<_>>()
        .join("；");
    if errors.len() > MAX_LISTED {
        format!(
            "{} 个模块未能同步：{}（另有 {} 个未列出）",
            errors.len(),
            head,
            errors.len() - MAX_LISTED
        )
    } else {
        format!("{} 个模块未能同步：{}", errors.len(), head)
    }
}

/// 写一条增量同步历史（P1-17：增量同步此前零历史，成功率/耗时不可度量）
///
/// 口径：
/// - `skipped`（防重入跳过）**不记录**——未执行的同步不是历史
/// - `started_at_ms` 由调用方在进入 `*_inner` **之前**取，`finished_at` 取本函数
///   执行时刻；两者相减才是「耗时」（曾同传 now_ms，耗时恒 0.0s）
/// - 拉取/推送计数映射：模块数 + 附件数合并计入
///   （pushed = pushed_modules + uploaded_attachments，行级计数引擎不产出）
/// - `errors` 非空按 failed 记（整体 Ok 但模块级有错属于"部分失败"）
/// - `Err(Cancelled)` 按 cancelled 记（N33：用户主动取消不是故障，不算失败率）
/// - 取消不推进账本：`advances_ledger()` 只在 Ok 干净轮次成立，Err 分支
///   恒不置 clean——回收站守卫线必须停在最后一次完整同步
/// - 历史写入失败静默（`let _`）——观测数据不得阻塞同步主链
///
/// 本函数同时是 `sync_configs.last_synced_at` 的**唯一**回写点（F24）：
/// 三处同步模式与 force_sync（内部走 pull_then_push）全部经此漏斗，账本判据
/// 与历史 status 同口径。曾由各壳层各自回写，桌面手动路径把 skipped 和
/// errors 非空的部分失败也推进了守卫线。
async fn record_incremental_history(
    pool: &SqlitePool,
    sync_type: &str,
    started_at_ms: i64,
    result: &Result<SyncResult, CloudSyncError>,
) {
    // Ok(skipped) 是防重入跳过：没有真正执行，不产生历史
    if matches!(result, Ok(r) if r.skipped) {
        return;
    }
    let now_ms = chrono::Utc::now().timestamp_millis();
    let mut clean = false;
    let (status, pulled, pushed, conflicts, error) = match result {
        Ok(r) => {
            let pulled = r.pulled_modules as i64 + r.downloaded_attachments as i64;
            let pushed = r.pushed_modules as i64 + r.uploaded_attachments as i64;
            // F24：历史 status 与账本推进共用同一判据（skipped 已在上方提前返回）
            let ok = r.advances_ledger();
            let status = if ok { "success" } else { "failed" };
            clean = ok;
            // F37：多表失败合并入同一条历史。条数受可同步表数（11）天然有界，
            // 单条错误已由 `sync::error::brief` 钳长，无需再截总长
            let error = (!r.errors.is_empty()).then(|| r.errors.join("；"));
            (status, pulled, pushed, r.conflicts as i64, error)
        }
        Err(e) => {
            // N33：取消是用户操作而非故障，历史记 cancelled（中性色展示），
            // 「失败」只留给真正的错误，避免把主动取消算进失败率
            let status = if e.is_cancelled() {
                "cancelled"
            } else {
                "failed"
            };
            (status, 0, 0, 0, Some(e.to_string()))
        }
    };
    if clean {
        advance_last_synced_at(pool, now_ms).await;
    }
    // started_at 必须是真的开始时刻：此前 insert 与 update 都传 now_ms，
    // 导致每行 started_at == finished_at、双端历史「耗时」恒显示 0.0s
    // （2026-11-10 端到端测试在真机上发现，一次 205s 的全量轮也显示 0.0s）
    let started_at = started_at_ms.min(now_ms);
    let Ok(id) = sync_history_repo::insert(pool, sync_type, status, started_at).await else {
        return;
    };
    let _ = sync_history_repo::update_status(
        pool,
        id,
        status,
        now_ms,
        pulled,
        pushed,
        conflicts,
        error.as_deref(),
    )
    .await;
    // 清理同类型最旧历史，防表无限增长
    let _ = sync_history_repo::prune_by_type(pool, sync_type, INCREMENTAL_HISTORY_KEEP).await;
}

/// 推进激活配置的 `last_synced_at`（回收站物理清理的守卫线）
///
/// 未配置云同步（无激活行）时静默无操作；写失败静默——账本是观测辅助，
/// 不得让同步主链因它报错。
async fn advance_last_synced_at(pool: &SqlitePool, now_ms: i64) {
    let repo = SyncConfigRepo::new(pool.clone());
    if let Ok(Some(record)) = repo.get_active_config().await {
        let _ = repo.update_last_synced_at(record.id, now_ms).await;
    }
}

/// 同步结果汇总
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncResult {
    /// 推送的模块数
    pub pushed_modules: u32,
    /// 拉取的模块数
    pub pulled_modules: u32,
    /// 上传的附件数
    pub uploaded_attachments: u32,
    /// 下载的附件数
    pub downloaded_attachments: u32,
    /// 冲突裁决数（S28：merge LWW/复活裁决计数透传，多设备并发编辑的可见度）
    pub conflicts: u64,
    /// 耗时（毫秒）
    pub duration_ms: u64,
    /// 是否因已有同步在运行而跳过
    pub skipped: bool,
    /// 收集的错误信息（不阻塞整体流程）
    pub errors: Vec<String>,
    /// 本轮 pull 真正写入的表集合（F42：前端按表精确失效缓存）
    ///
    /// 附件变更不在此列：附件下载轮可能 `changed_tables` 为空但本地附件缓存
    /// 已更新，前端须同时看 `downloaded_attachments`（见 events.ts）。
    #[serde(default)]
    pub changed_tables: Vec<String>,
}

impl SyncResult {
    /// 构造"已跳过"结果（已有同步在运行）
    pub fn skipped() -> Self {
        Self {
            skipped: true,
            ..Default::default()
        }
    }

    /// 干净轮次判据（F24）：只有真正执行且无模块级错误才允许推进 `last_synced_at`
    ///
    /// `errors` 非空意味着部分表/墓碑没推上去（模块级失败只进 `errors`，不外抛），
    /// 而 `sync_configs.last_synced_at` 正是回收站物理清理的守卫线
    /// （`trash_api::purge_todo_tasks_before` 按 `deleted_at < last_synced_at` 放行）——
    /// 提前推进等于放开未推送的墓碑，对端 pull 时已删任务复活。
    pub fn advances_ledger(&self) -> bool {
        !self.skipped && self.errors.is_empty()
    }
}

/// 同步锁守卫：Drop 时自动重置运行标志并释放互斥锁
///
/// 持有 `OwnedMutexGuard<Option<()>>`，Drop 时先将内部值重置为 `None`
/// （表示同步结束），再由 OwnedMutexGuard 释放互斥锁。
/// 使用 `OwnedMutexGuard` 而非 `MutexGuard` 是为了能在 `async fn` 中跨
/// `.await` 持有且不受借检器生命周期约束（lock_owned 消费 Arc 克隆）。
pub struct SyncGuard {
    guard: tokio::sync::OwnedMutexGuard<Option<()>>,
}

impl Drop for SyncGuard {
    fn drop(&mut self) {
        // 重置运行标志为 None，使后续同步请求能识别"空闲"状态
        *self.guard = None;
    }
}

/// 自动补传 crypto bundle 的决策结果
///
/// 用于 `sync_data_key_from_cloud` 的 404/WrongPassword 容错分支，
/// 决定是否自动上传本地 crypto bundle 到云端。
#[derive(Debug, PartialEq, Eq)]
enum AutoUploadDecision {
    /// 云端无模块数据，可以安全补传本地 bundle
    Proceed,
    /// 本地无 Data Key，跳过补传（保持现有行为）
    Skip,
    /// 云端已有模块数据但与本地 Key 可能不一致，必须阻断补传
    /// 返回 KeyMismatch 引导用户走恢复流程
    Block,
}

/// 决策函数：根据云端状态和本地 Key 状态决定自动补传行为
///
/// 真值表：
/// | cloud_has_module_data | local_has_data_key | 决策     | 原因                                  |
/// |-----------------------|--------------------|----------|---------------------------------------|
/// | false                 | true               | Proceed  | 云端空，安全补传                       |
/// | false                 | false              | Skip     | 本地无 Key，无法补传                   |
/// | true                  | true               | Block    | 云端有数据，本地 Key 可能错，需恢复流程 |
/// | true                  | false              | Skip     | 本地无 Key，让上层走解锁流程            |
fn decide_auto_upload_behavior(
    cloud_has_module_data: bool,
    local_has_data_key: bool,
) -> AutoUploadDecision {
    if !local_has_data_key {
        AutoUploadDecision::Skip
    } else if cloud_has_module_data {
        AutoUploadDecision::Block
    } else {
        AutoUploadDecision::Proceed
    }
}

/// 拼接 base_path 与文件相对路径
///
/// `base_path` 为空时直接返回 `file_path`；否则返回 `{base_path}/{file_path}`，
/// 自动去除 base_path 末尾的 `/`，避免双斜杠。
fn join_base_path(base_path: &str, file_path: &str) -> String {
    if base_path.is_empty() {
        file_path.to_string()
    } else {
        format!("{}/{}", base_path.trim_end_matches('/'), file_path)
    }
}

/// Data Key 解密探针：用本地 Data Key 尝试解密云端清单
///
/// 在 `sync_data_key_from_cloud` 所有正常完成路径返回前调用，提前发现
/// "本地 Data Key 与云端加密数据不匹配"问题，避免进入 pull 流水后才报错。
///
/// # 返回值
/// - `Ok(())`：探针通过（Data Key 匹配），或云端无清单（首次同步，跳过），
///   或下载失败但非 404（宽松跳过，让 pull 自然报错）
/// - `Err(KeyMismatch)`：Data Key 与云端清单密文不匹配，必须走恢复流程
///
/// # 设计原则
/// - 404 视为"云端无清单"（首次同步），跳过探针返回 Ok
/// - 其他下载错误（网络故障等）宽松跳过，不阻塞同步
/// - 解密失败严格返回 KeyMismatch，让 UI 立即跳恢复页（而非跳解锁页）
pub(crate) async fn probe_data_key_with_manifest(
    raw_adapter: &dyn SyncAdapter,
    base_path: &str,
    data_key: &[u8],
) -> Result<(), CloudSyncError> {
    use crate::cloud_sync::crypto_io::decrypt_payload;
    use crate::cloud_sync::paths;

    let path = join_base_path(base_path, paths::MANIFEST_PATH);
    let bytes = match raw_adapter.download(&path).await {
        Ok(b) => b,
        Err(e) if e.is_not_found() => {
            log::info!("[probe] 云端无清单（404），跳过探针");
            return Ok(());
        }
        Err(e) => {
            log::info!("[probe] 下载清单失败（宽松跳过）: {e}");
            return Ok(());
        }
    };

    match decrypt_payload(&bytes, data_key) {
        Ok(_) => {
            log::info!("[probe] Data Key 解密探针成功：本地 Key 与云端清单匹配");
            Ok(())
        }
        Err(e) => {
            log::info!("[probe] Data Key 解密探针失败：本地 Key 与云端清单不匹配 ({e})");
            // 显式忽略 e（已是 KeyMismatch）：探针语义独立于 decrypt_payload 实现细节
            Err(CloudSyncError::KeyMismatch)
        }
    }
}

/// 探针阶段的 `KeyMismatch` 分流：从未成功同步过的设备判为密码错误
///
/// 探针在 pull 之前运行（快速失败），所以 pull 侧的首次同步分流拦截不到它。
/// 本机从未成功同步过时，解不开云端清单只可能是「第一次填错同步密码」，
/// 应引导重输密码（`password` 分类）；已同步过的设备才走 KeyMismatch 恢复流程。
fn classify_first_sync_key_error(
    err: CloudSyncError,
    state_store: &SyncStateStore,
) -> CloudSyncError {
    if !err.is_key_mismatch_error() {
        return err;
    }
    match state_store.load() {
        Ok(state) if crate::cloud_sync::never_synced(&state) => {
            log::info!(
                "[probe] 首次同步解不开云端清单：判为同步密码不一致（引导重输），\
                 而非 KeyMismatch 覆盖恢复"
            );
            crate::cloud_sync::first_sync_password_error()
        }
        _ => err,
    }
}

/// 云端同步引擎
///
/// 线程安全：内部所有字段都是 `Arc` 或 `Send + Sync`，可跨线程共享。
/// 典型用法：应用启动时创建单例，存入 Tauri State 或 Riverpod Provider。
#[derive(Clone)]
pub struct SyncEngine {
    db_pool: SqlitePool,
    crypto: SyncCryptoService,
    state_store: Arc<SyncStateStore>,
    progress_sender: Arc<dyn ProgressSender>,
    /// 同步互斥锁：Some(()) 表示同步进行中，None 表示空闲
    sync_lock: Arc<Mutex<Option<()>>>,
    /// N33 协作式取消令牌：每次成功拿到运行槽位后复位，壳层可并发置位
    cancel: Arc<SyncCancelToken>,
    /// 应用数据目录（同步前自动备份使用）
    app_data_dir: PathBuf,
    /// 同步密码缓存（解锁时由桥接层设置，同步前自动备份使用）
    ///
    /// 使用 `Arc<std::sync::Mutex<..>>` 实现内部可变性：
    /// `SyncEngine` 是 `Clone` 的，所有克隆共享同一份密码，
    /// 桥接层在 `sync_crypto_unlock` 成功后调用 `set_sync_password` 更新。
    /// 为 `None` 时跳过同步前备份（不阻塞同步本身）。
    sync_password: Arc<std::sync::Mutex<Option<String>>>,
}

impl SyncEngine {
    /// 创建同步引擎
    pub fn new(
        db_pool: SqlitePool,
        crypto: SyncCryptoService,
        app_data_dir: &Path,
        progress_sender: Arc<dyn ProgressSender>,
    ) -> Self {
        Self {
            db_pool,
            crypto,
            state_store: Arc::new(SyncStateStore::new(app_data_dir)),
            progress_sender,
            sync_lock: Arc::new(Mutex::new(None)),
            cancel: Arc::new(SyncCancelToken::new()),
            app_data_dir: app_data_dir.to_path_buf(),
            sync_password: Arc::new(std::sync::Mutex::new(None)),
        }
    }

    /// 数据库连接池（云端附件清理等诊断路径使用）
    pub(crate) fn pool(&self) -> &SqlitePool {
        &self.db_pool
    }

    /// 密钥服务（云端清单/引用桶解密用）
    pub(crate) fn crypto_service(&self) -> &SyncCryptoService {
        &self.crypto
    }

    /// 设置同步密码（同步前自动备份使用）
    ///
    /// 由桥接层在 `sync_crypto_unlock` 成功后调用。
    /// 密码以 `Arc<Mutex<..>>` 共享，所有 `SyncEngine` 克隆实例同步更新。
    pub fn set_sync_password(&self, password: String) {
        if let Ok(mut guard) = self.sync_password.lock() {
            *guard = Some(password);
        }
    }

    /// 清除同步密码（锁定时调用）
    pub fn clear_sync_password(&self) {
        if let Ok(mut guard) = self.sync_password.lock() {
            *guard = None;
        }
    }

    /// 获取同步密码的克隆（供备份逻辑使用）
    fn get_sync_password(&self) -> Option<String> {
        self.sync_password
            .lock()
            .ok()
            .and_then(|guard| guard.clone())
    }

    /// 创建引擎（使用 NoopProgressSender，用于测试或不需进度通知的场景）
    pub fn new_noop_progress(
        db_pool: SqlitePool,
        crypto: SyncCryptoService,
        app_data_dir: &Path,
    ) -> Self {
        Self::new(db_pool, crypto, app_data_dir, Arc::new(NoopProgressSender))
    }

    /// 获取同步状态
    pub fn get_state(&self) -> Result<SyncState, CloudSyncError> {
        self.state_store.load()
    }

    /// 检查同步是否正在运行
    ///
    /// S5（2026-09-13 探查，基线 P1-10）：try_lock 探测而非 lock().await
    /// 阻塞等待——原实现让调度器的「忙则跳过」实为「忙则挂起排队」，
    /// 限流长退避（锁最长持有 210s）期间 tick 任务全部挂起。
    ///
    /// 判定方向：同步进行中锁被 `SyncGuard` 持有 → try_lock 失败 → true；
    /// 空闲时锁可获取（`SyncGuard::drop` 已将内部值重置为 None）→ false。
    /// 历史版 `lock().await + guard.is_some()` 因 drop 重置内部值恒返回
    /// false，等价于探测永远失效。
    pub fn is_running(&self) -> bool {
        match self.sync_lock.try_lock() {
            Ok(guard) => guard.is_some(),
            Err(_) => true,
        }
    }

    /// 当前运行的取消令牌（N33）
    ///
    /// 供 api 层构造适配器时绑定；令牌本身可并发读写，壳层只能通过
    /// [`Self::request_cancel`] 置位。
    pub fn cancel_token(&self) -> &Arc<SyncCancelToken> {
        &self.cancel
    }

    /// 请求取消正在运行的同步（N33）
    ///
    /// 返回是否命中运行中的同步：空闲时返回 `false` 且**不置位**，
    /// 否则下一次同步会一开跑就自杀。
    ///
    /// 命中后各检查点会在一次远端请求 / 一片上传内返回
    /// `CloudSyncError::Cancelled`，不推进 `last_synced_at`，历史记
    /// `cancelled`。已完成的部分保持原样（pull 按表事务、push 按桶条件写）。
    pub fn request_cancel(&self) -> bool {
        if !self.is_running() {
            return false;
        }
        self.cancel.cancel();
        true
    }

    /// N33：阶段边界取消检查
    ///
    /// 适配器层已在每次远端调用前检查（`BasePathAdapter`）并在分片循环内
    /// 逐片检查（S3/WebDAV）；这里补的是「阶段之间」——上一阶段正常收尾
    /// （如纯本地备份、差集为空）而用户恰在此刻点了取消时，不再启动下一
    /// 阶段的云端读写。
    fn check_cancel(&self) -> Result<(), CloudSyncError> {
        self.cancel.check().map_err(CloudSyncError::from)
    }

    /// N33：取消感知的退避等待（分段探测）
    ///
    /// 限流长退避单档可达 120s，睡满再检查意味着用户点「取消」后要等两分钟
    /// 才落地——取消必须尽快可见。按 200ms 分段，命中取消立即返回。
    async fn sleep_unless_cancelled(&self, total: Duration) -> Result<(), CloudSyncError> {
        const SLICE: Duration = Duration::from_millis(200);
        let mut left = total;
        loop {
            self.check_cancel()?;
            if left.is_zero() {
                return Ok(());
            }
            let slice = left.min(SLICE);
            tokio::time::sleep(slice).await;
            left -= slice;
        }
    }

    /// 等待引擎空闲（供强制同步使用）
    ///
    /// `max_wait_ms` 内每 200ms 探测一次；超时返回 `false`（调用方据此
    /// 决定"跳过一次"还是"仍要尝试"——强制同步语义下通常直接尝试，
    /// 由 `acquire_lock` 判定）。
    pub async fn wait_idle(&self, max_wait_ms: u64) -> bool {
        let deadline = std::time::Instant::now() + Duration::from_millis(max_wait_ms);
        loop {
            if !self.is_running() {
                return true;
            }
            if std::time::Instant::now() >= deadline {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    /// 执行完整同步（Pull → Push + 附件）
    ///
    /// 流程（需求1：先拉取→对比→合并→本地存储→上传云端）：
    /// 1. 同步前自动备份（宽松模式）
    /// 2. Pull：从云端拉取远端变更，LWW 合并到本地数据库（本地存储）
    /// 3. Push：将合并后的本地数据上传到云端（上传云端）
    /// 4. 附件同步：Pull 附件 + Push 附件
    ///
    /// 与 `pull_then_push` 流程一致，作为「立即同步」的唯一入口。
    /// `push_only` 用于修改后立即推送（不拉取）。
    ///
    /// 若已有同步在运行，返回 `Ok(SyncResult::skipped())`。
    ///
    /// `origin` 标识事件来源（Background/Manual/Exit），随所有进度事件携带，
    /// UI 层据此过滤重复显示（右下角指示器仅响应 Background）。
    ///
    /// **功能⑤新增**：
    /// - 同步前自动备份（宽松模式：失败记录到 errors，不阻塞同步）
    /// - push_all/pull_all 业务级网络重试（3 次，2/4/8 秒指数退避，仅网络错误重试）
    ///
    /// **Fix-08**：Data Key 同步（`sync_data_key_from_cloud`）移入互斥锁内执行。
    /// 历史问题：该步骤曾在 api 层于锁外执行，并发触发两个同步入口时可同时
    /// 进行 Data Key 导入/解密探针，与另一路 pull 交错可能误报 KeyMismatch。
    /// 失败时补发 Error 进度事件。
    ///
    /// Done 事件仅在成功路径末尾发送；失败若不发事件，后台调度器只 eprintln，
    /// 前端悬浮指示器会永远停在最后一个 pushing/pulling 帧。
    ///
    /// ## 部分失败也是失败（F55，2026-09-30 第六轮）
    ///
    /// `push/pull` 是**表级错误隔离**：单表失败只记进 `result.errors`，整体
    /// 仍返回 `Ok`。该结果在历史表被记为 `failed`（`record_incremental_history`
    /// 用 `advances_ledger()`），但此前只发 `Done` 帧 → UI 说「同步完成」、
    /// 历史说「失败」。后台调度路径（桌面 `sync_scheduler`、移动
    /// `sync_on_change_scheduler`）不把返回值交给 UI，用户唯一可见信号就是
    /// 进度帧——等于被误导为成功。
    ///
    /// 故 `Ok` 且 `errors` 非空时**在 `Done` 之后再补一帧 `Error`**（带摘要）。
    /// 保留 `Done`：本轮拉到的数据确实已生效，不能因单表失败否定整轮；后发的
    /// `Error` 让指示器落到失败态并给出可读原因。
    fn emit_result_events(&self, origin: SyncOrigin, result: &Result<SyncResult, CloudSyncError>) {
        match result {
            // N33：取消是用户主动操作，不是故障——落 Error 帧会把双端指示器
            // 染成红色错误态。壳层靠命令 reject 的 catch 特判为中性提示
            Err(e) if e.is_cancelled() => {
                log::info!("[sync] 用户取消同步（{origin:?}），不发 Error 进度帧");
            }
            Err(e) => {
                self.progress_sender.send(SyncProgress::Error {
                    origin,
                    message: e.to_string(),
                    module: None,
                });
            }
            Ok(r) if !r.errors.is_empty() => {
                let summary = summarize_partial_failures(&r.errors);
                log::warn!("[sync] 部分模块同步失败：{summary}");
                self.progress_sender.send(SyncProgress::Error {
                    origin,
                    message: summary,
                    module: None,
                });
            }
            Ok(_) => {}
        }
    }

    pub async fn sync_now(
        &self,
        adapter: &dyn SyncAdapter,
        raw_adapter: &dyn SyncAdapter,
        base_path: &str,
        origin: SyncOrigin,
        device_id: &str,
        attachments_dir: &str,
    ) -> Result<SyncResult, CloudSyncError> {
        let started_at_ms = chrono::Utc::now().timestamp_millis();
        let r = self
            .sync_now_inner(
                adapter,
                raw_adapter,
                base_path,
                origin,
                device_id,
                attachments_dir,
            )
            .await;
        record_incremental_history(&self.db_pool, SYNC_TYPE_SYNC_NOW, started_at_ms, &r).await;
        self.emit_result_events(origin, &r);
        r
    }

    async fn sync_now_inner(
        &self,
        adapter: &dyn SyncAdapter,
        raw_adapter: &dyn SyncAdapter,
        base_path: &str,
        origin: SyncOrigin,
        device_id: &str,
        attachments_dir: &str,
    ) -> Result<SyncResult, CloudSyncError> {
        let _guard = match self.acquire_lock().await? {
            Some(g) => g,
            None => return Ok(SyncResult::skipped()),
        };

        let start = std::time::Instant::now();
        let mut result = SyncResult::default();

        // -1. Data Key 同步（锁内，关键错误阻塞后续 pull/push，非阻塞错误入 errors）
        self.sync_data_key_from_cloud(raw_adapter, base_path, &mut result)
            .await?;

        // 0. 同步前自动备份（宽松模式：失败不阻塞同步）
        self.backup_before_sync(&mut result).await;

        // N33：进入下一阶段（云端拉取）前检查取消
        self.check_cancel()?;

        // 1. Pull（业务级网络重试）：拉取远端变更 → LWW 合并 → 本地存储
        let pull_result = self
            .with_retry("pull_all", 3, || {
                pull_all(
                    &self.db_pool,
                    &self.crypto,
                    &self.state_store,
                    adapter,
                    self.progress_sender.as_ref(),
                    origin,
                )
            })
            .await?;
        result.pulled_modules = pull_result.pulled_modules;
        // S28：冲突裁决计数透传（merge → PullResult → SyncResult → 历史落库）
        result.conflicts += pull_result.conflicts;
        result.errors.extend(pull_result.errors);
        // F42：真正写入的表集合透传（前端按表精确失效缓存）
        result.changed_tables.extend(pull_result.changed_tables);

        // N33：Pull 已收尾（未抛错即代表远端调用都走完了），进 Push 前再查一次
        self.check_cancel()?;

        // 2. Push（业务级网络重试）：合并后的本地数据上传云端
        // P0-6：Pull 失败的模块本地仍是旧快照，跳过其 push 防陈旧数据覆盖云端
        let push_result = self
            .with_retry("push_all", 3, || {
                push_all(
                    &self.db_pool,
                    &self.crypto,
                    &self.state_store,
                    adapter,
                    self.progress_sender.as_ref(),
                    origin,
                    device_id,
                    &pull_result.failed_modules,
                )
            })
            .await?;
        result.pushed_modules = push_result.pushed_modules;
        // S8：push 模块间错误隔离后失败信息经 errors 透传（对齐 pull 侧口径）
        result.errors.extend(push_result.errors);

        // N33：进附件拉取前检查取消（模块数据已落盘，附件阶段可安全停在边界）
        self.check_cancel()?;

        // 3. 附件同步：先 Pull 附件（下载远端新增），再 Push 附件（上传本地新增）
        // S7（2026-09-13 探查，基线 P1-23）：附件流程包入 with_retry——此前仅在
        // 模块数据两侧有业务级长退避，附件遇限流/瞬态错误只有 HTTP 级 3 次短退避。
        let att_pull = self
            .with_retry("attachments_pull", 3, || {
                sync_attachments_pull(
                    &self.db_pool,
                    &self.crypto,
                    adapter,
                    self.progress_sender.as_ref(),
                    origin,
                    attachments_dir,
                )
            })
            .await?;
        result.downloaded_attachments = att_pull.downloaded;
        result.errors.extend(att_pull.errors);

        // N33：进附件推送前最后检查一次（下载半截已由内层清理）
        self.check_cancel()?;

        let att_push = self
            .with_retry("attachments_push", 3, || {
                sync_attachments_push(
                    &self.db_pool,
                    &self.crypto,
                    adapter,
                    self.progress_sender.as_ref(),
                    origin,
                    attachments_dir,
                )
            })
            .await?;
        result.uploaded_attachments = att_push.uploaded;
        result.errors.extend(att_push.errors);

        // N33：附件推送是最后阶段，收尾前再查一次取消，避免取消被附件项级错误
        // 收集吞掉后仍发 Done 并返回 Ok。
        self.check_cancel()?;

        result.duration_ms = start.elapsed().as_millis() as u64;

        // 4. 发送完成事件
        self.progress_sender.send(SyncProgress::Done {
            origin,
            duration_ms: result.duration_ms,
            pushed_modules: result.pushed_modules,
            pulled_modules: result.pulled_modules,
            uploaded_attachments: result.uploaded_attachments,
            downloaded_attachments: result.downloaded_attachments,
        });

        Ok(result)
    }

    /// 仅 Push（修改后立即同步场景）
    ///
    /// `origin` 标识事件来源：Background（useSyncOnChange）/ Exit（退出同步）。
    ///
    /// **Fix-08**：Data Key 同步移入互斥锁内执行（见 `sync_now` 文档）。
    pub async fn push_only(
        &self,
        adapter: &dyn SyncAdapter,
        raw_adapter: &dyn SyncAdapter,
        base_path: &str,
        origin: SyncOrigin,
        device_id: &str,
        attachments_dir: &str,
    ) -> Result<SyncResult, CloudSyncError> {
        let started_at_ms = chrono::Utc::now().timestamp_millis();
        let r = self
            .push_only_inner(
                adapter,
                raw_adapter,
                base_path,
                origin,
                device_id,
                attachments_dir,
            )
            .await;
        record_incremental_history(&self.db_pool, SYNC_TYPE_PUSH_ONLY, started_at_ms, &r).await;
        self.emit_result_events(origin, &r);
        r
    }

    async fn push_only_inner(
        &self,
        adapter: &dyn SyncAdapter,
        raw_adapter: &dyn SyncAdapter,
        base_path: &str,
        origin: SyncOrigin,
        device_id: &str,
        attachments_dir: &str,
    ) -> Result<SyncResult, CloudSyncError> {
        let _guard = match self.acquire_lock().await? {
            Some(g) => g,
            None => return Ok(SyncResult::skipped()),
        };

        let start = std::time::Instant::now();
        let mut result = SyncResult::default();

        // -1. Data Key 同步（锁内）：用错误的 Data Key 加密上传会导致
        // 云端数据无法被其他设备解密，必须先保证本地与云端 Key 一致。
        self.sync_data_key_from_cloud(raw_adapter, base_path, &mut result)
            .await?;

        // N33：进推送前检查取消
        self.check_cancel()?;

        // Push 数据（业务级网络重试，与 sync_now 同口径——此前裸调用让
        // 「修改后立即同步」在瞬断时零退避直接失败）
        let push_result = self
            .with_retry("push_all", 3, || {
                push_all(
                    &self.db_pool,
                    &self.crypto,
                    &self.state_store,
                    adapter,
                    self.progress_sender.as_ref(),
                    origin,
                    device_id,
                    // push_only 无 Pull 阶段，无失败模块可跳过
                    &[],
                )
            })
            .await?;
        result.pushed_modules = push_result.pushed_modules;
        // S8：模块间错误隔离后的失败信息透传
        result.errors.extend(push_result.errors);

        // N33：进附件推送前检查取消
        self.check_cancel()?;

        // Push 附件（S7：包入 with_retry，与 sync_now/pull_then_push 同口径）
        let att_push = self
            .with_retry("attachments_push", 3, || {
                sync_attachments_push(
                    &self.db_pool,
                    &self.crypto,
                    adapter,
                    self.progress_sender.as_ref(),
                    origin,
                    attachments_dir,
                )
            })
            .await?;
        result.uploaded_attachments = att_push.uploaded;
        result.errors.extend(att_push.errors);

        self.check_cancel()?;

        result.duration_ms = start.elapsed().as_millis() as u64;

        self.progress_sender.send(SyncProgress::Done {
            origin,
            duration_ms: result.duration_ms,
            pushed_modules: result.pushed_modules,
            pulled_modules: 0,
            uploaded_attachments: result.uploaded_attachments,
            downloaded_attachments: 0,
        });

        Ok(result)
    }

    /// 先 Pull 再 Push（启动页场景）
    ///
    /// 先拉取远端变更（合并到本地），再推送本地变更到远端。
    /// 保证启动时获取最新数据，同时不丢失本地新增。
    ///
    /// `origin` 标识事件来源（Background/Manual/Exit）。
    ///
    /// **功能⑤新增**：
    /// - 同步前自动备份（宽松模式：失败记录到 errors，不阻塞同步）
    /// - push_all/pull_all 业务级网络重试（3 次，2/4/8 秒指数退避，仅网络错误重试）
    ///
    /// **Fix-08**：Data Key 同步移入互斥锁内执行（见 `sync_now` 文档）。
    pub async fn pull_then_push(
        &self,
        adapter: &dyn SyncAdapter,
        raw_adapter: &dyn SyncAdapter,
        base_path: &str,
        origin: SyncOrigin,
        device_id: &str,
        attachments_dir: &str,
    ) -> Result<SyncResult, CloudSyncError> {
        let started_at_ms = chrono::Utc::now().timestamp_millis();
        let r = self
            .pull_then_push_inner(
                adapter,
                raw_adapter,
                base_path,
                origin,
                device_id,
                attachments_dir,
            )
            .await;
        record_incremental_history(&self.db_pool, SYNC_TYPE_PULL_THEN_PUSH, started_at_ms, &r)
            .await;
        self.emit_result_events(origin, &r);
        r
    }

    async fn pull_then_push_inner(
        &self,
        adapter: &dyn SyncAdapter,
        raw_adapter: &dyn SyncAdapter,
        base_path: &str,
        origin: SyncOrigin,
        device_id: &str,
        attachments_dir: &str,
    ) -> Result<SyncResult, CloudSyncError> {
        let _guard = match self.acquire_lock().await? {
            Some(g) => g,
            None => return Ok(SyncResult::skipped()),
        };

        let start = std::time::Instant::now();
        let mut result = SyncResult::default();

        // -1. Data Key 同步（锁内）：pull 前必须导入云端 Data Key，否则解密失败
        self.sync_data_key_from_cloud(raw_adapter, base_path, &mut result)
            .await?;

        // 0. 同步前自动备份（宽松模式：失败不阻塞同步）
        self.backup_before_sync(&mut result).await;

        // N33：进入下一阶段（云端拉取）前检查取消
        self.check_cancel()?;

        // 1. Pull 数据（业务级网络重试）
        let pull_result = self
            .with_retry("pull_all", 3, || {
                pull_all(
                    &self.db_pool,
                    &self.crypto,
                    &self.state_store,
                    adapter,
                    self.progress_sender.as_ref(),
                    origin,
                )
            })
            .await?;
        result.pulled_modules = pull_result.pulled_modules;
        // S28：冲突裁决计数透传（merge → PullResult → SyncResult → 历史落库）
        result.conflicts += pull_result.conflicts;
        result.errors.extend(pull_result.errors);
        // F42：真正写入的表集合透传（前端按表精确失效缓存）
        result.changed_tables.extend(pull_result.changed_tables);

        // N33：进附件拉取前检查取消
        self.check_cancel()?;

        // 2. Pull 附件（S7：包入 with_retry，与模块数据同口径）
        let att_pull = self
            .with_retry("attachments_pull", 3, || {
                sync_attachments_pull(
                    &self.db_pool,
                    &self.crypto,
                    adapter,
                    self.progress_sender.as_ref(),
                    origin,
                    attachments_dir,
                )
            })
            .await?;
        result.downloaded_attachments = att_pull.downloaded;
        result.errors.extend(att_pull.errors);

        // N33：进模块推送前检查取消
        self.check_cancel()?;

        // 3. Push 数据（合并后可能有新指纹需要推送，业务级网络重试）
        // P0-6：Pull 失败的模块本地仍是旧快照，跳过其 push 防陈旧数据覆盖云端
        let push_result = self
            .with_retry("push_all", 3, || {
                push_all(
                    &self.db_pool,
                    &self.crypto,
                    &self.state_store,
                    adapter,
                    self.progress_sender.as_ref(),
                    origin,
                    device_id,
                    &pull_result.failed_modules,
                )
            })
            .await?;
        result.pushed_modules = push_result.pushed_modules;
        // S8：模块间错误隔离后的失败信息透传（对齐 pull 侧口径）
        result.errors.extend(push_result.errors);

        // N33：进附件推送前检查取消
        self.check_cancel()?;

        // 4. Push 附件（S7：包入 with_retry）
        let att_push = self
            .with_retry("attachments_push", 3, || {
                sync_attachments_push(
                    &self.db_pool,
                    &self.crypto,
                    adapter,
                    self.progress_sender.as_ref(),
                    origin,
                    attachments_dir,
                )
            })
            .await?;
        result.uploaded_attachments = att_push.uploaded;
        result.errors.extend(att_push.errors);

        self.check_cancel()?;

        result.duration_ms = start.elapsed().as_millis() as u64;

        self.progress_sender.send(SyncProgress::Done {
            origin,
            duration_ms: result.duration_ms,
            pushed_modules: result.pushed_modules,
            pulled_modules: result.pulled_modules,
            uploaded_attachments: result.uploaded_attachments,
            downloaded_attachments: result.downloaded_attachments,
        });

        Ok(result)
    }

    /// 诊断加密状态：返回 Data Key 指纹和 sync_password 缓存状态
    ///
    /// 用于排查"同步密码未解锁"错误：
    /// - Data Key 是否在内存（unlock 是否成功）
    /// - sync_password 是否已注入引擎（cloudSyncSetPassword 是否调用）
    pub fn diagnose_crypto_state(&self) -> String {
        let dk = self.crypto.get_data_key();
        let dk_fp = dk
            .as_ref()
            .map(|k| data_key_fingerprint(k))
            .unwrap_or_else(|| "<none>".to_string());
        let has_password = self.get_sync_password().is_some();
        format!("data_key_fp={}, has_password={}", dk_fp, has_password,)
    }

    /// rekey 全量重传：用当前内存中的 Data Key 重加密并覆盖云端全部数据
    ///
    /// 三个场景共用（调用前 Data Key 必须已在内存中切换为新 Key）：
    /// - v2 改密（change_sync_password 后）：云端旧密码 Key 密文全部失效
    /// - v1→v2 迁移：确定性 Key 替换随机 Key
    /// - KeyMismatch 恢复「以本机为准」：放弃解不开的云端数据
    ///
    /// 步骤：
    /// 1. 清空 sync_state.json（所有模块失去 prev_state，push_all 必然全量重传，
    ///    且 P0-5 空数据覆盖守卫的 prev.is_some 条件不再成立）
    /// 2. push_all 全模块用新 Key 加密上传（含 global _meta）
    /// 3. 附件 is_uploaded 全部清零 → 重加密重传
    /// 4. 上传新 crypto/config 到云端（其他设备据此感知新 Key）
    ///
    /// **不做 Pull**：rekey 的语义就是「本机为准」，远端数据被有意覆盖。
    /// 附件重传依赖本地缓存（is_local_cached=1 的行会从本地文件读取）；
    /// 本地已删（仅存云端）的旧密文附件在 rekey 后不可恢复，这是
    /// 「以本机为准」的固有代价，调用方（UI）必须向用户明示。
    pub async fn rekey_cloud_reencrypt(
        &self,
        adapter: &dyn SyncAdapter,
        raw_adapter: &dyn SyncAdapter,
        base_path: &str,
        origin: SyncOrigin,
        device_id: &str,
        attachments_dir: &str,
    ) -> Result<SyncResult, CloudSyncError> {
        let r = self
            .rekey_cloud_reencrypt_inner(
                adapter,
                raw_adapter,
                base_path,
                origin,
                device_id,
                attachments_dir,
            )
            .await;
        self.emit_result_events(origin, &r);
        r
    }

    async fn rekey_cloud_reencrypt_inner(
        &self,
        adapter: &dyn SyncAdapter,
        raw_adapter: &dyn SyncAdapter,
        base_path: &str,
        origin: SyncOrigin,
        device_id: &str,
        attachments_dir: &str,
    ) -> Result<SyncResult, CloudSyncError> {
        let _guard = match self.acquire_lock().await? {
            Some(g) => g,
            None => {
                return Err(CloudSyncError::AlreadyRunning);
            }
        };

        let start = std::time::Instant::now();
        let mut result = SyncResult::default();

        // 前置：Data Key 必须在内存（调用方已切换/解锁）
        let data_key = self
            .crypto
            .get_data_key()
            .ok_or(CloudSyncError::CryptoLocked)?;
        log::info!(
            "[rekey] 开始全量重传（Data Key 指纹: {}）",
            data_key_fingerprint(&data_key)
        );

        // 1. 清空本地指纹账本：让 push_all 走全量而非增量
        self.state_store.clear()?;
        log::info!("[rekey] 已清空 sync_state.json（全模块强制重传）");

        // 2. 附件标记先清零（S32 顺序修正，2026-09-14 审查）
        //
        // 原顺序是「push_all → mark_all_unuploaded → 附件重传」：push_all
        // 硬失败中断时附件 is_uploaded 仍为 1，用户重试 rekey 后
        // sync_attachments_push 的 get_unuploaded 不含这些附件——云端
        // 留下「新 Key 模块 + 旧 Key 附件」混合态（其他设备解不开旧 Key
        // 附件且永不再重传）。清零提前到任何云端写入之前：重试 rekey 必然
        // 重新收集全部本地缓存附件，中断多少次都收敛到全量重传。
        let reset_count =
            crate::db::repository::attachment_repo::mark_all_unuploaded(&self.db_pool)
                .await
                .map_err(|e| CloudSyncError::Database {
                    message: format!("重置附件上传标记失败: {}", e),
                })?;
        log::info!(
            "[rekey] 附件 is_uploaded 清零 {} 条（先于任何云端写入）",
            reset_count
        );

        // 3. 全模块 Push（新 Key 加密）——必须走 force 全量：桶指纹是明文
        // 内容的哈希、与密钥无关，增量比对会跳过所有桶使 rekey 空转，
        // 云端整体停留旧 Key 密文（他端一律 KeyMismatch）。
        // skip_tables 为空：rekey 场景没有前置 Pull，不存在"Pull 失败模块"
        let push_result = self
            .with_retry("push_all_force_full", 3, || {
                push_all_force_full(
                    &self.db_pool,
                    &self.crypto,
                    &self.state_store,
                    adapter,
                    self.progress_sender.as_ref(),
                    origin,
                    device_id,
                    &[],
                )
            })
            .await?;
        result.pushed_modules = push_result.pushed_modules;
        // S8 联动 + F49（2026-09-30 第六轮）：rekey 语义是「以本机为准全量重加密
        // 重传」——任何模块失败都会留下「新 Key 模块 + 旧 Key 模块」的混合态密文。
        // 主防线已下沉到 `push_all_force_full`（`require_all_tables_ok`）：任一表
        // 失败会在**写入清单之前**返回 Err，故此处通常到不了。这条保留作二道
        // 防线（防将来 force 入口被复用而漏传该标志），并兜住「清单已写但仍有
        // 失败表」的任何回归。
        if push_result.failed_modules > 0 {
            return Err(CloudSyncError::Other {
                message: format!(
                    "rekey 全量重传有 {} 个模块失败，中断以防云端新旧 Key 混合态: {:?}",
                    push_result.failed_modules, push_result.errors
                ),
            });
        }

        // 4. 附件重传（标记已在步骤 2 清零）
        let att_push = sync_attachments_push(
            &self.db_pool,
            &self.crypto,
            adapter,
            self.progress_sender.as_ref(),
            origin,
            attachments_dir,
        )
        .await?;
        result.uploaded_attachments = att_push.uploaded;
        result.errors.extend(att_push.errors);

        // 4. 上传新 crypto/config（其他设备据此发现 Key 已换）
        let bundle = self.crypto.export_crypto_bundle()?;
        crate::sync_crypto::bundle_io::upload_crypto_bundle_with_base_path(
            raw_adapter,
            base_path,
            &bundle,
        )
        .await?;
        log::info!("[rekey] 已上传新 crypto/config 到 {{base_path}}/crypto/config");

        // F64（2026-10-01 第六轮）：清掉旧版根目录 crypto/config 残留。P2 路径
        // 迁移后新配置只写 {base_path}/crypto/config；老版本遗留的根目录配置是
        // 旧 Key 包装密文，rekey 是「旧 Key 全面失效」的唯一时点，不清理就永远
        // 残留（旧 Key 泄露场景下旧密文仍可读）。404（本就无残留）不算失败；
        // 删除失败也不阻断（残留属卫生问题，清单与分桶的覆盖才是主链路）。
        if let Some(legacy_path) =
            crate::sync_crypto::bundle_io::legacy_crypto_config_cleanup_path(base_path)
        {
            match raw_adapter.delete(legacy_path).await {
                Ok(()) => log::info!("[rekey] 已清理旧版根目录 crypto/config 残留"),
                Err(e) if crate::cloud_sync::paths::is_not_found_error(&e) => {}
                Err(e) => {
                    log::warn!("[rekey] 清理旧版根目录 crypto/config 失败（不阻断）: {e}")
                }
            }
        }

        result.duration_ms = start.elapsed().as_millis() as u64;
        self.progress_sender.send(SyncProgress::Done {
            origin,
            duration_ms: result.duration_ms,
            pushed_modules: result.pushed_modules,
            pulled_modules: 0,
            uploaded_attachments: result.uploaded_attachments,
            downloaded_attachments: 0,
        });

        log::info!(
            "[rekey] 全量重传完成：{} 模块、{} 附件、耗时 {}ms",
            result.pushed_modules,
            result.uploaded_attachments,
            result.duration_ms
        );
        // F24：rekey 不经 record_incremental_history（它不是增量轮次），但云端
        // 此刻确实持有本机全部数据与墓碑，守卫线同样该推进。
        // 附件错误只进 result.errors 不外抛，故按其判据决定是否推进。
        if result.advances_ledger() {
            advance_last_synced_at(&self.db_pool, chrono::Utc::now().timestamp_millis()).await;
        }
        Ok(result)
    }

    /// 获取互斥锁
    ///
    /// 返回 `Ok(Some(guard))` 表示获取成功，`Ok(None)` 表示已有同步在运行。
    ///
    /// 使用 `try_lock_owned()` 而非 `lock_owned().await`：
    /// - `lock_owned().await` 会**等待**锁释放，但 `SyncGuard::drop` 已将内部值
    ///   重置为 `None`，导致 `if guard.is_some()` 永远为 false，第二个请求会
    ///   等待第一个完成后再执行一次同步（形成"同步执行两次"的死循环）。
    /// - `try_lock_owned()` 在锁被持有时立即返回 `Err`，调用方据此返回 `skipped`，
    ///   避免 React.StrictMode 双重挂载导致的重复同步。
    async fn acquire_lock(&self) -> Result<Option<SyncGuard>, CloudSyncError> {
        // try_lock_owned：锁被持有时立即返回 Err，不等待
        let mut guard = match self.sync_lock.clone().try_lock_owned() {
            Ok(g) => g,
            Err(_) => return Ok(None), // 已有同步在运行，返回跳过
        };
        if guard.is_some() {
            // 理论上不会到这里（新建锁内部值为 None），防御性返回跳过
            return Ok(None);
        }
        *guard = Some(());
        // N33：新一轮开始复位取消标记。放在拿到槽位之后——若先复位再 try_lock，
        // 并发失败的那次会误清掉用户刚发给运行中同步的取消请求
        self.cancel.reset();
        Ok(Some(SyncGuard { guard }))
    }

    /// 从云端同步 Data Key（多设备同步场景）（Fix-17：原 backup_before_sync 文档已拆回其函数处）
    ///
    /// 在 pull 之前调用：下载云端 `{base_path}/crypto/config`，若 salt 与本地不一致则导入云端 Data Key。
    ///
    /// **场景**：设备 A 创建同步加密生成 Data Key A，设备 B `syncCryptoInit` 生成新的
    /// Data Key B。若不导入云端 Data Key A，设备 B pull 时用 Data Key B 解密
    /// Data Key A 加密的模块数据会失败（`decrypt failed: aead::Error`）。
    ///
    /// **P2 路径变更**：`crypto/config` 已从云端根目录迁移到 `{base_path}/crypto/config`。
    /// 必须使用**原始 adapter**（不带 `BasePathAdapter` 包装）调用此方法，
    /// 由 `bundle_io::download_and_import_crypto_bundle_with_base_path` 内部负责
    /// 路径拼接与双读回退（新路径 404 时回退到根目录旧路径，自动迁移）。
    /// 外层若再包 `BasePathAdapter` 会导致双重拼接成 `{base_path}/{base_path}/crypto/config`。
    ///
    /// **行为**：
    /// - sync_password 未缓存：跳过（未解锁场景）
    /// - 云端无 crypto/config（新/旧路径都 404）：跳过（首次同步，云端为空）
    /// - salt 一致：跳过（同一设备或已导入）
    /// - salt 不一致：导入云端 Data Key 到本地 meta 和内存
    ///
    /// **错误处理策略**：
    /// - 404（云端无 crypto/config）：视为正常（首次同步），返回 `Ok`
    /// - 密码错误（`WrongPassword`）：返回 `Err(CryptoLocked)`，**阻塞同步**。
    ///   否则继续 pull/push 会用错误的本地 Data Key 解密云端数据，产生迷惑性的
    ///   `decrypt failed: aead::Error` 错误（真正根因被掩盖）。
    /// - 适配器/网络错误：宽松处理，记录到 `result.errors`，返回 `Ok`（继续 pull 可能成功）
    /// - 其他错误（元数据损坏等）：返回 `Err`，阻塞同步
    pub async fn sync_data_key_from_cloud(
        &self,
        raw_adapter: &dyn SyncAdapter,
        base_path: &str,
        result: &mut SyncResult,
    ) -> Result<(), CloudSyncError> {
        // 先执行原同步逻辑（含 404/WrongPassword 守卫）
        self.sync_data_key_from_cloud_inner(raw_adapter, base_path, result)
            .await?;

        // 解密探针：所有正常完成路径都验证 Data Key 与云端清单匹配
        //
        // 即使本地 meta 与云端 crypto/config 一致（Ok(None) 路径），仍需探针：
        // 极端场景下云端 crypto/config 可能与云端数据用的 Key 不一致
        // （历史污染、人工修改等），探针能提前发现并快速失败，避免进入 pull
        // 流水后才报 KeyMismatch。
        if let Some(data_key) = self.crypto.get_data_key()
            && let Err(e) = probe_data_key_with_manifest(raw_adapter, base_path, &data_key).await
        {
            return Err(classify_first_sync_key_error(e, &self.state_store));
        }
        Ok(())
    }

    /// `sync_data_key_from_cloud` 的内部实现（不含探针）
    async fn sync_data_key_from_cloud_inner(
        &self,
        raw_adapter: &dyn SyncAdapter,
        base_path: &str,
        result: &mut SyncResult,
    ) -> Result<(), CloudSyncError> {
        let password = match self.get_sync_password() {
            Some(p) => p,
            None => {
                log::info!("[sync_data_key] 跳过：sync_password 未缓存");
                return Ok(());
            }
        };

        // 记录导入前的 Data Key 指纹（前 8 字节 hex），便于诊断 Data Key 是否变化
        let pre_fp = self
            .crypto
            .get_data_key()
            .map(|k| data_key_fingerprint(&k))
            .unwrap_or_else(|| "<none>".to_string());
        log::info!("[sync_data_key] 开始同步，当前 Data Key 指纹: {}", pre_fp);

        // v2 确定性密钥：本地 meta 为 v2 时，本机 Key 由密码派生，密码正确则
        // Key 必然正确。云端 crypto/config 仅用于一致性核对——不一致说明
        // 云端数据由**另一个密码**加密（或云端 config 陈旧），导入云端 bundle
        // 无意义（同密码必派生同 Key，不一致的 config 解开也只会得到异密码 Key，
        // 与本机密码矛盾）。跳过导入，交由探针判定本机 Key 能否解云端数据。
        let local_meta_is_v2 =
            crate::sync_crypto::meta_store::load_sync_crypto_meta(self.crypto.app_data_dir())
                .ok()
                .flatten()
                .is_some_and(|m| {
                    m.key_derivation.as_deref()
                        == Some(crate::sync_crypto::service::KEY_DERIVATION_V2)
                });

        if local_meta_is_v2 {
            log::info!("[sync_data_key] v2 确定性密钥：跳过云端 bundle 导入，由探针校验一致性");
            return Ok(());
        }

        match crate::sync_crypto::bundle_io::download_and_import_crypto_bundle_with_base_path(
            raw_adapter,
            base_path,
            &self.crypto,
            &password,
        )
        .await
        {
            Ok(Some(_data_key)) => {
                let post_fp = self
                    .crypto
                    .get_data_key()
                    .map(|k| data_key_fingerprint(&k))
                    .unwrap_or_else(|| "<none>".to_string());
                log::info!(
                    "[sync_data_key] 成功导入云端 Data Key，指纹变化: {} → {}",
                    pre_fp,
                    post_fp
                );
                Ok(())
            }
            Ok(None) => {
                // 双 404 时 bundle_io 返回 Ok(None)（云端无 crypto/config），
                // 「本地 meta 与云端一致」不再单独区分——该信号量无法从
                // bundle_io 传回。此处与 Err(NotFound) 分支同构：本地有
                // Data Key 且云端无模块数据时安全补传 crypto/config。
                //
                // 历史问题（M4 E2E 发现）：首台设备推模块数据但 crypto/config
                // 从未上传（本分支直通 Ok），第二台设备 KeyMismatch 被永久阻断。
                // 守卫矩阵与 Err(NotFound) 分支共享（decide_auto_upload_behavior）。
                log::info!("[sync_data_key] 云端无 crypto/config（bundle_io 双 404）");
                let local_has_key = self.crypto.get_data_key().is_some();
                if local_has_key {
                    let cloud_has_data = self.cloud_has_module_data(raw_adapter, base_path).await;
                    match decide_auto_upload_behavior(cloud_has_data, local_has_key) {
                        AutoUploadDecision::Proceed => {
                            self.auto_upload_crypto_bundle(raw_adapter, base_path).await;
                        }
                        AutoUploadDecision::Skip => {
                            log::info!("[sync_data_key] 本地无 Data Key，跳过自动补传");
                        }
                        AutoUploadDecision::Block => {
                            log::info!(
                                "[sync_data_key] 守卫触发：云端已有模块数据但缺 crypto/config，\
                                 拒绝补传本地（可能错误的）Key，返回 KeyMismatch 引导恢复流程"
                            );
                            return Err(CloudSyncError::KeyMismatch);
                        }
                    }
                }
                Ok(())
            }
            Err(e) => {
                // 云端无 crypto/config 视为「资源不存在」，不阻塞同步。
                //
                // 类型化判定（Fix-09）：适配器将 HTTP 404 与坚果云 WebDAV 的
                // 409 AncestorsNotFound 统一翻译为 `SyncError::NotFound`，
                // 经 `From<SyncError>` 映射为 `SyncCryptoError::NotFound`，
                // 此处按类型匹配，不再对错误消息做 "404"/"409" 字符串嗅探
                // （历史问题：响应体偶然含这些子串会误判为首次同步）。
                if matches!(e, crate::sync_crypto::SyncCryptoError::NotFound { .. }) {
                    log::info!("[sync_data_key] 云端无 crypto/config（404/409 AncestorsNotFound）");
                    // 守卫：自动补传本地 bundle 前必须确认云端无模块数据。
                    //
                    // 历史问题：旧逻辑只要本地有 Data Key 就自动补传，
                    // 在"云端已有 Key A 加密的模块数据但缺 crypto/config"场景下
                    // 会把本地错 Key B 永久写回云端，污染其他设备。
                    //
                    // 修复策略：
                    // - 云端无模块数据（真正首次同步）→ 安全补传本地 bundle
                    // - 云端已有模块数据 + 本地有 Data Key → 阻断，返回 KeyMismatch
                    //   引导用户走恢复流程（覆盖云端 / 采用云端）
                    // - 本地无 Data Key → 跳过（保持原行为）
                    let local_has_key = self.crypto.get_data_key().is_some();
                    let cloud_has_data = self.cloud_has_module_data(raw_adapter, base_path).await;
                    match decide_auto_upload_behavior(cloud_has_data, local_has_key) {
                        AutoUploadDecision::Proceed => {
                            self.auto_upload_crypto_bundle(raw_adapter, base_path).await;
                            return Ok(());
                        }
                        AutoUploadDecision::Skip => {
                            log::info!("[sync_data_key] 本地无 Data Key，跳过自动补传");
                            return Ok(());
                        }
                        AutoUploadDecision::Block => {
                            log::info!(
                                "[sync_data_key] 守卫触发：云端已有模块数据但缺 crypto/config，\
                                 拒绝补传本地（可能错误的）Key，返回 KeyMismatch 引导恢复流程"
                            );
                            return Err(CloudSyncError::KeyMismatch);
                        }
                    }
                }
                let msg = format!("同步 Data Key 失败: {}", e);
                log::info!("[sync_data_key] {}", msg);
                // 密码错误：本地 sync_password 解不开云端 crypto/config。
                // 常见场景：用户在另一台设备改了同步密码但云端 crypto/config
                // 未同步更新，或本地重装后输入了不同的密码。
                //
                // 容错策略：若本地已有 Data Key（unlock 成功），说明本地 sync_password
                // 与本地 meta 是匹配的，云端 crypto/config 只是陈旧数据。此时自动
                // 补传本地 crypto/config 覆盖云端陈旧配置，继续同步。
                // - 若本地 Data Key 与云端模块数据匹配：pull 成功，问题修复
                // - 若本地 Data Key 不匹配：pull 会报 decrypt failed，错误更明确
                //
                // 仅当本地无 Data Key（未 unlock）时才阻塞，返回 CryptoLocked
                // 引导用户跳转解锁页。
                if matches!(e, crate::sync_crypto::SyncCryptoError::WrongPassword) {
                    // 守卫：与 404 分支同样逻辑，WrongPassword 自动补传前必须确认
                    // 云端无模块数据。
                    //
                    // 场景：用户在另一台设备改了同步密码 → 云端 crypto/config 用新密码
                    // 包装 Key A → 移动端本地旧密码 → WrongPassword → 旧逻辑自动补传
                    // 本地 bundle（用旧密码包装的 Key B）→ 永久污染云端。
                    //
                    // 修复：云端已有模块数据 + 本地有 Data Key → Block（返回 KeyMismatch）
                    // 引导用户走恢复流程而非自动覆盖。
                    let local_has_key = self.crypto.get_data_key().is_some();
                    if !local_has_key {
                        // 本地无 Data Key（未 unlock）→ 真正需要解锁
                        return Err(CloudSyncError::CryptoLocked);
                    }
                    let cloud_has_data = self.cloud_has_module_data(raw_adapter, base_path).await;
                    match decide_auto_upload_behavior(cloud_has_data, local_has_key) {
                        AutoUploadDecision::Proceed => {
                            log::info!(
                                "[sync_data_key] WrongPassword 但本地已有 Data Key 且云端无模块数据，\
                                 自动补传本地配置覆盖云端陈旧配置"
                            );
                            self.auto_upload_crypto_bundle(raw_adapter, base_path).await;
                            return Ok(());
                        }
                        AutoUploadDecision::Skip => {
                            // 不会到达此分支（local_has_key 已检查），保留完整枚举匹配
                            return Err(CloudSyncError::CryptoLocked);
                        }
                        AutoUploadDecision::Block => {
                            log::info!(
                                "[sync_data_key] 守卫触发：WrongPassword 且云端已有模块数据，\
                                 拒绝补传本地 Key，返回 KeyMismatch 引导恢复流程"
                            );
                            return Err(CloudSyncError::KeyMismatch);
                        }
                    }
                }
                // 其他适配器/网络错误（非 404/409）：宽松处理，继续 pull（可能成功）
                if matches!(e, crate::sync_crypto::SyncCryptoError::Adapter { .. }) {
                    result.errors.push(msg);
                    return Ok(());
                }
                // 其他错误（元数据损坏等）：阻塞同步
                Err(CloudSyncError::Crypto { message: msg })
            }
        }
    }

    /// 探测云端是否已有同步数据（清单存在即视为有数据）
    ///
    /// 用于 `sync_data_key_from_cloud` 的 404/WrongPassword 容错分支决策：
    /// - 云端无数据（首次同步、云端被清空）→ 安全补传本地 bundle
    /// - 云端已有数据 → 阻断补传，避免本地错 Key 覆盖云端正确 Key
    ///
    /// **实现方式**：对 `manifest.orsync` 做一次 HEAD/存在性探测
    /// （清单是数据的唯一入口，判断它存不存在就够了）。探测错误（网络故障等）fail-closed 视为有数据，
    /// 避免云端实际有数据时覆盖 crypto/config 造成全设备 KeyMismatch 污染。
    async fn cloud_has_module_data(&self, raw_adapter: &dyn SyncAdapter, base_path: &str) -> bool {
        let path = join_base_path(base_path, paths::MANIFEST_PATH);
        match raw_adapter.exists(&path).await {
            Ok(exists) => {
                log::info!("[sync_data_key] 云端探测：{path} 存在={exists}");
                exists
            }
            Err(e) => {
                log::warn!(
                    "[sync_data_key] 云端探测 {path} 失败，fail-closed 视为有数据（阻断自动补传）: {e}"
                );
                true
            }
        }
    }

    /// 自动上传本地 crypto bundle 到云端（容错修复）
    ///
    /// 当检测到云端无 crypto/config 但本地已有 Data Key 时调用，
    /// 将本地 sync_crypto_meta.json 上传到云端 `{base_path}/crypto/config`（P2 变更）。
    ///
    /// 场景：移动端旧版 setSyncPassword 未上传 crypto/config，导致云端有
    /// 加密模块数据但无 crypto/config。此方法自动补传，修复历史数据不一致。
    ///
    /// 上传失败不阻塞同步流程（仅记录日志），因为：
    /// - 若本地 Data Key 与云端加密数据匹配：pull 会成功，下次同步可再补传
    /// - 若不匹配：pull 会返回 CryptoLocked，提示用户输入正确同步密码
    async fn auto_upload_crypto_bundle(&self, raw_adapter: &dyn SyncAdapter, base_path: &str) {
        log::info!(
            "[sync_data_key] 自动补传：本地有 Data Key，上传 crypto/config 到云端 (base_path={})",
            base_path
        );
        match self.crypto.export_crypto_bundle() {
            Ok(bundle) => match crate::sync_crypto::bundle_io::upload_crypto_bundle_with_base_path(
                raw_adapter,
                base_path,
                &bundle,
            )
            .await
            {
                Ok(_) => {
                    log::info!("[sync_data_key] 自动补传 crypto/config 成功");
                }
                Err(e) => {
                    log::info!(
                        "[sync_data_key] 自动补传 crypto/config 失败（不阻塞同步）: {}",
                        e
                    );
                }
            },
            Err(e) => {
                log::info!(
                    "[sync_data_key] 自动补传跳过：导出本地 crypto bundle 失败: {}",
                    e
                );
            }
        }
    }

    /// 同步前自动备份（功能⑤）（Fix-17：文档从 sync_data_key_from_cloud 处拆回）
    ///
    /// 宽松模式：备份失败不阻塞同步，仅记录到 `result.errors`。
    /// 仅在 `sync_password` 已缓存时执行；为 `None` 时跳过备份。
    ///
    /// 需求2：同步前备份按「本地备份开关」判定，不传 cloud_config（仅本地写入）。
    /// `local_backup_enabled` 默认 **true**（见 `BackupPrefs::default`）：每次
    /// `sync_now` / `pull_then_push` 前写一份本地安全副本；自动备份按
    /// `MAX_AUTO_BACKUPS`（10 份）轮转，避免长期使用把备份目录撑爆。
    ///
    /// 调用时机：`sync_now`/`pull_then_push` 的 `acquire_lock` 成功后、
    /// 首个 push/pull 之前。`push_only`（修改后立即同步）不调用本方法
    /// （频率高，备份开销大）。
    async fn backup_before_sync(&self, _result: &mut SyncResult) {
        // 同步密码未缓存时跳过前置备份（未解锁场景；解锁态校验由
        // export_full_sync_backup 内部 ensure_unlocked 兜底）
        if self.get_sync_password().is_none() {
            log::info!("[backup_before_sync] 跳过：sync_password 未缓存");
            return;
        }

        // 需求2：仅本地开关开启时执行（同步前备份为本地安全副本）
        match crate::api::full_sync_backup_api::get_backup_prefs(&self.app_data_dir).await {
            Ok(prefs) => {
                if !prefs.local_backup_enabled {
                    log::info!("[backup_before_sync] 跳过：本地备份开关未开启");
                    return;
                }
            }
            Err(e) => {
                log::info!("[backup_before_sync] 读取备份偏好失败，跳过: {}", e);
                return;
            }
        }

        // 同步前自动备份：origin=Auto 受备份偏好开关约束。
        // 不传 cloud_config（同步前前置备份保持本地为主，历史行为仅本地写入）。
        // 复用 self.crypto（与桌面单例共享 Arc）已解锁态缓存的同步密码，避免重建实例丢解锁态。
        let backup_result = crate::api::full_sync_backup_api::export_full_sync_backup(
            &self.db_pool,
            &self.app_data_dir,
            &self.crypto,
            crate::api::full_sync_backup_api::BackupOrigin::Auto,
            None,
            false,
        )
        .await;

        match backup_result {
            Ok(_) => log::info!("[backup_before_sync] 同步前备份成功"),
            Err(e) => {
                // P1-10：前置备份是宽松的旁路步骤，失败不能塞进 result.errors
                // （那会让整轮同步被判 failed、阻塞 last_synced_at 守卫线并弹错误态）。
                // 保留日志可观测，不转化为同步失败。
                log::warn!("[backup_before_sync] 同步前备份失败，继续同步: {e}");
            }
        }
    }

    /// 带重试的同步执行（功能⑤：业务级网络重试）
    ///
    /// 仅对网络错误（`is_network_error() == true`）与限流错误重试，
    /// 其他错误（认证/加密/数据库等）立即返回——S6（2026-09-13 探查，
    /// 基线 P1-5）：认证错误此前随网络类整体重试，密钥配错的用户每轮
    /// 白等 2/4/8s×3 共 ~14s 后必然以同一错误失败。
    /// 重试策略：最多 `max_retries` 次，间隔 2/4/8 秒指数退避。
    ///
    /// 限流场景专用退避：类型化 `RateLimited`（适配器按 429/坚果云 503
    /// 限流体构造）或历史文案兼容识别，使用 30/60/120 秒长退避，避免
    /// 加剧限流。坚果云免费账户有严格请求频率限制（~1 req/s）。
    ///
    /// 重试期间互斥锁仍持有：`SyncGuard` 在 `with_retry` 返回后才 Drop，
    /// 重试期间锁不释放，其他同步请求被跳过。
    async fn with_retry<F, Fut, T>(
        &self,
        label: &str,
        max_retries: u32,
        operation: F,
    ) -> Result<T, CloudSyncError>
    where
        F: Fn() -> Fut,
        Fut: std::future::Future<Output = Result<T, CloudSyncError>>,
    {
        let normal_delays = [2u64, 4, 8]; // 秒
        let rate_limit_delays = [30u64, 60, 120]; // 秒，限流专用长退避
        let mut last_err: Option<CloudSyncError> = None;
        for attempt in 0..=max_retries {
            match operation().await {
                Ok(v) => return Ok(v),
                Err(e) => {
                    // 可重试判据：瞬态网络错误 / 限流（后者走长退避）。
                    // 两类都明确排除：认证（凭据不会自动变对）与时钟偏差
                    // （F81：校时前重试必然同错，白等 2/4/8s×3 纯浪费）。
                    // 时钟偏差靠 `is_network_error()` 为假已能短路，这里再显式
                    // 判一次是为让意图在代码里自解释，也防住将来有人把
                    // ClockSkew 顺手并进网络类的改动。
                    // N33：取消绝不重试——用户已明确要求停止。
                    let retryable = (e.is_network_error() || e.is_rate_limited())
                        && !e.is_auth_error()
                        && !e.is_clock_skew()
                        && !e.is_cancelled();
                    if !retryable || attempt == max_retries {
                        return Err(e);
                    }
                    // 限流错误使用更长退避，避免加剧限流
                    let is_rate_limited = e.is_rate_limited();
                    let delay_secs = if is_rate_limited {
                        rate_limit_delays
                            .get(attempt as usize)
                            .copied()
                            .unwrap_or(120)
                    } else {
                        normal_delays.get(attempt as usize).copied().unwrap_or(8)
                    };
                    log::info!(
                        "[with_retry] {} 第{}次失败，{}秒后重试{}: {}",
                        label,
                        attempt + 1,
                        delay_secs,
                        if is_rate_limited {
                            "（限流退避）"
                        } else {
                            ""
                        },
                        e
                    );
                    // N33：退避期间用户可能已点取消（限流档最长 120s），
                    // 分段探测、命中即返回，不睡满
                    self.sleep_unless_cancelled(Duration::from_secs(delay_secs))
                        .await?;
                    last_err = Some(e);
                }
            }
        }
        Err(last_err.unwrap_or_else(|| CloudSyncError::Other {
            message: format!("{} 重试耗尽", label),
        }))
    }
}

/// 计算 Data Key 指纹（SHA-256 前 4 字节 hex），用于诊断日志
///
/// 安全说明：返回单向哈希的前 32 bit，**不可还原密钥**。
/// 仅供日志对比"Key 是否变化"，不用于任何安全判断。
///
/// 历史问题：旧实现返回 Data Key 前 8 字节裸 hex（64 bit 真实密钥材料），
/// 违反密钥卫生。已改为 SHA-256 哈希前缀。
pub(crate) fn data_key_fingerprint(key: &[u8]) -> String {
    let hash = crate::crypto::sha256::sha256_hex(key);
    hash[..8].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_result_skipped_has_skipped_true() {
        let r = SyncResult::skipped();
        assert!(r.skipped);
        assert_eq!(r.pushed_modules, 0);
        assert_eq!(r.pulled_modules, 0);
    }

    /// 2026-11-10：探针阶段的 KeyMismatch 按「是否首次同步」分流
    #[test]
    fn first_sync_probe_mismatch_is_classified_as_password() {
        let tmp = tempfile::TempDir::new().unwrap();
        let store = SyncStateStore::new(tmp.path());

        // 从未成功同步 → 密码错误（跳解锁页重输云端密码）
        let err = classify_first_sync_key_error(CloudSyncError::KeyMismatch, &store);
        assert_eq!(err.category_tag(), "password", "实得: {err}");
        assert!(err.to_string().contains("同步密码"));

        // 已同步过（epoch 推进）→ 保持 KeyMismatch（走恢复流程）
        let mut state = store.load().unwrap();
        state.manifest_epoch = 3;
        store.save(&state).unwrap();
        let err = classify_first_sync_key_error(CloudSyncError::KeyMismatch, &store);
        assert_eq!(err.category_tag(), "key_mismatch", "实得: {err}");

        // 非密钥错误原样透传
        let err = classify_first_sync_key_error(
            CloudSyncError::Database {
                message: "x".to_string(),
            },
            &store,
        );
        assert_eq!(err.category_tag(), "database");
    }

    // ========================================================================
    // S5（2026-09-13 探查，基线 P1-10）：is_running 探测语义
    //
    // 历史版 `lock().await + guard.is_some()` 恒返回 false（drop 已重置
    // 内部值），探测永远失效；且 lock().await 阻塞排队让调度器「忙则跳过」
    // 语义失真。修复后必须满足：空闲=false / 锁被 SyncGuard 持有=true /
    // 探测本身不等待（try_lock 立即返回）。
    // ========================================================================

    /// 空闲引擎：无同步运行 → false
    #[tokio::test]
    async fn s5_is_running_false_when_idle() {
        let engine = history_engine().await;
        assert!(!engine.is_running(), "空闲引擎应返回 false");
    }

    /// 锁被持有（同步进行中）→ true；释放后恢复 false
    ///
    /// 走生产持有路径 `acquire_lock`（SyncGuard：drop 先重置内部值再放锁），
    /// 不用裸 try_lock_owned——其 drop 不重置内部值，非生产路径。
    #[tokio::test]
    async fn s5_is_running_true_while_lock_held() {
        let engine = history_engine().await;
        {
            let guard = engine
                .acquire_lock()
                .await
                .expect("空闲引擎应成功获取锁")
                .expect("无并发持有者时不应返回跳过");
            // 持有期间：try_lock 失败 → is_running 必须为 true
            assert!(engine.is_running(), "锁被持有时应返回 true");
            drop(guard);
        }
        // SyncGuard::drop 语义：内部值重置为 None + 锁释放
        assert!(!engine.is_running(), "锁释放后应恢复 false");
    }

    // ========================================================================
    // 云端"是否有数据"的判据收敛为「清单是否存在」
    //
    // 清单是数据唯一入口，判据收敛为一次存在性探测，相关路径匹配函数与
    // 用例一并移除（P3 减熵）。
    // ========================================================================

    #[test]
    fn sync_result_default_all_zero() {
        let r = SyncResult::default();
        assert!(!r.skipped);
        assert_eq!(r.pushed_modules, 0);
        assert_eq!(r.pulled_modules, 0);
        assert_eq!(r.uploaded_attachments, 0);
        assert_eq!(r.downloaded_attachments, 0);
        assert_eq!(r.duration_ms, 0);
        assert!(r.errors.is_empty());
    }

    #[test]
    fn sync_result_serializes_to_json() {
        let r = SyncResult {
            pushed_modules: 3,
            pulled_modules: 2,
            uploaded_attachments: 5,
            downloaded_attachments: 1,
            conflicts: 2,
            duration_ms: 1234,
            skipped: false,
            errors: vec!["module x failed".to_string()],
            changed_tables: vec!["todo_tasks".to_string()],
        };
        let json = serde_json::to_string(&r).expect("序列化失败");
        let parsed: SyncResult = serde_json::from_str(&json).expect("反序列化失败");
        assert_eq!(parsed.pushed_modules, 3);
        assert_eq!(parsed.errors.len(), 1);
        assert_eq!(parsed.changed_tables, ["todo_tasks"]);
    }

    #[tokio::test]
    async fn fresh_lock_is_none() {
        // 新建的互斥锁内部值应为 None（表示无同步运行）
        let lock: Arc<Mutex<Option<()>>> = Arc::new(Mutex::new(None));
        let guard = lock.lock().await;
        assert!(guard.is_none());
    }

    #[tokio::test]
    async fn lock_owned_acquire_and_drop_cycle() {
        // 验证 lock_owned + SyncGuard Drop 重置标志的完整生命周期
        let lock: Arc<Mutex<Option<()>>> = Arc::new(Mutex::new(None));

        // 1. 首次获取：内部为 None → 设为 Some
        let mut g1 = lock.clone().lock_owned().await;
        assert!(g1.is_none());
        *g1 = Some(());

        // 2. 释放前：第二个请求阻塞等待（此处验证标志已设为 Some）
        //    模拟 SyncGuard::drop 将标志重置为 None
        *g1 = None;
        drop(g1);

        // 3. 释放后：第三个请求能再次获取且看到 None
        let g2 = lock.lock_owned().await;
        assert!(g2.is_none());
    }

    #[tokio::test]
    async fn concurrent_second_acquire_returns_none_when_running() {
        // 模拟 acquire_lock 的互斥逻辑：
        // 当标志为 Some（同步运行中）时，新请求应返回 None（跳过）
        let lock: Arc<Mutex<Option<()>>> = Arc::new(Mutex::new(None));

        // 模拟同步 A 占用锁
        {
            let mut guard = lock.clone().lock_owned().await;
            *guard = Some(());

            // 同步 B 尝试获取（此处用同步方式模拟：标志为 Some → 跳过）
            // 真实场景中 B 会阻塞等待 A 释放，然后看到 None（因 SyncGuard::drop 重置）
            // 但如果 A 仍在运行（未 drop），B 会看到 Some
            assert!(guard.is_some(), "同步运行中标志应为 Some");
        } // guard drop here，但未重置（模拟 SyncGuard 会重置）

        // 验证 SyncGuard Drop 语义：手动重置后释放
        let lock2: Arc<Mutex<Option<()>>> = Arc::new(Mutex::new(None));
        {
            let mut guard = lock2.clone().lock_owned().await;
            *guard = Some(());
            // 模拟 SyncGuard::drop
            *guard = None;
        }
        // 释放后应能再次获取且为 None
        let g = lock2.lock_owned().await;
        assert!(g.is_none());
    }

    #[tokio::test]
    async fn try_lock_owned_skips_immediately_when_held() {
        // 回归测试：验证 acquire_lock 修复后的原语行为
        //
        // 背景：acquire_lock 旧实现用 lock_owned().await 会等待锁释放，但
        // SyncGuard::drop 已重置内部值为 None，导致 if guard.is_some() 永远
        // 为 false，第二个请求会等待第一个完成后再执行一次同步（死循环）。
        //
        // 修复：改用 try_lock_owned()，锁被持有时立即返回 Err，调用方返回 skipped。
        // 本测试验证 try_lock_owned 的行为，防止未来回退到 lock_owned。
        let lock: Arc<Mutex<Option<()>>> = Arc::new(Mutex::new(None));

        // 1. 同步 A 获取锁并设置运行标志
        let mut guard_a = lock.clone().lock_owned().await;
        *guard_a = Some(());

        // 2. 同步 B 尝试获取锁：应立即返回 Err（而非等待 A 释放）
        let result_b = lock.clone().try_lock_owned();
        assert!(
            result_b.is_err(),
            "锁被持有时 try_lock_owned 应立即返回 Err，而非等待"
        );

        // 3. 同步 A 释放锁（重置运行标志 + drop）
        *guard_a = None;
        drop(guard_a);

        // 4. 同步 C 尝试获取锁：应成功
        let result_c = lock.clone().try_lock_owned();
        assert!(result_c.is_ok(), "锁释放后 try_lock_owned 应成功获取");
    }

    // ========================================================================
    // P0-B/C: decide_auto_upload_behavior 决策函数测试
    //
    // 这是 sync_data_key_from_cloud 404/WrongPassword 守卫的核心决策逻辑。
    // 历史问题：旧逻辑在云端有 Key A 加密的模块数据但缺 crypto/config 时，
    // 会自动补传本地 Key B 覆盖云端，造成永久污染。
    // 修复：通过此决策函数明确区分"安全补传"与"必须阻断"场景。
    // ========================================================================

    #[test]
    fn decide_auto_upload_proceeds_when_cloud_empty_and_local_has_key() {
        // 场景：首次同步，云端无任何 .waitsync 文件，本地已生成 Data Key
        // 期望：安全补传本地 bundle（Proceed）
        let decision = decide_auto_upload_behavior(false, true);
        assert_eq!(
            decision,
            AutoUploadDecision::Proceed,
            "云端无模块数据时，本地 Key 可安全补传"
        );
    }

    #[test]
    fn decide_auto_upload_blocks_when_cloud_has_data_and_local_has_key() {
        // 关键场景：云端已有 Key A 加密的模块数据，本地持有 Key B
        // 期望：阻断补传（Block），返回 KeyMismatch 引导恢复流程
        //
        // 历史问题：旧逻辑在此场景直接补传 Key B，永久污染云端。
        let decision = decide_auto_upload_behavior(true, true);
        assert_eq!(
            decision,
            AutoUploadDecision::Block,
            "云端已有模块数据时，必须阻断补传避免污染"
        );
    }

    #[test]
    fn decide_auto_upload_skips_when_local_has_no_key() {
        // 场景 1：本地无 Data Key + 云端无模块数据
        let decision = decide_auto_upload_behavior(false, false);
        assert_eq!(
            decision,
            AutoUploadDecision::Skip,
            "本地无 Data Key 时跳过补传"
        );

        // 场景 2：本地无 Data Key + 云端有模块数据
        let decision = decide_auto_upload_behavior(true, false);
        assert_eq!(
            decision,
            AutoUploadDecision::Skip,
            "本地无 Data Key 时跳过补传（即使云端有数据，让上层走解锁流程）"
        );
    }

    // ========================================================================
    // P0-D: join_base_path 路径拼接测试
    // ========================================================================

    #[test]
    fn join_base_path_returns_file_path_when_base_empty() {
        assert_eq!(join_base_path("", "_meta.waitsync"), "_meta.waitsync");
        assert_eq!(
            join_base_path("", "modules/movies/data.waitsync"),
            "modules/movies/data.waitsync"
        );
    }

    #[test]
    fn join_base_path_joins_with_slash_when_base_non_empty() {
        assert_eq!(
            join_base_path("wait-sync/user1", "_meta.waitsync"),
            "wait-sync/user1/_meta.waitsync"
        );
    }

    #[test]
    fn join_base_path_trims_trailing_slash_from_base() {
        // base_path 末尾的 / 必须去除，避免双斜杠
        assert_eq!(
            join_base_path("wait-sync/user1/", "_meta.waitsync"),
            "wait-sync/user1/_meta.waitsync"
        );
        assert_eq!(
            join_base_path("wait-sync/user1///", "_meta.waitsync"),
            "wait-sync/user1/_meta.waitsync"
        );
    }

    // ========================================================================
    // P0-D: probe_data_key_with_global_meta 解密探针测试
    //
    // 探针的作用：在 sync_data_key_from_cloud 所有正常完成路径返回前，
    // 用本地 Data Key 尝试解密云端 _meta.waitsync，提前发现 Key 不匹配。
    // ========================================================================

    use crate::cloud_sync::crypto_io::encrypt_payload;
    use crate::sync::error::SyncError;
    use crate::sync_adapters::traits::RemoteFile;
    use async_trait::async_trait;
    use std::collections::HashMap;
    use std::sync::Mutex as StdMutex;

    /// 探针测试用 MockAdapter
    ///
    /// 维护 path → data 映射，download 命中返回数据，未命中返回 404 Network 错误。
    /// upload/delete/list_files 等用 Mutex 记录调用，便于断言；upload 会**更新
    /// files**（写后回读校验依赖 download 看到新写入），delete 记录被删路径。
    struct ProbeMockAdapter {
        files: StdMutex<HashMap<String, Vec<u8>>>,
        upload_calls: StdMutex<Vec<(String, Vec<u8>)>>,
        delete_calls: StdMutex<Vec<String>>,
    }

    impl ProbeMockAdapter {
        fn new() -> Self {
            Self {
                files: StdMutex::new(HashMap::new()),
                upload_calls: StdMutex::new(Vec::new()),
                delete_calls: StdMutex::new(Vec::new()),
            }
        }

        fn with_file(self, path: &str, data: Vec<u8>) -> Self {
            self.files.lock().unwrap().insert(path.to_string(), data);
            self
        }

        fn deleted_paths(&self) -> Vec<String> {
            self.delete_calls.lock().unwrap().clone()
        }

        fn last_upload_to(&self, path: &str) -> Option<Vec<u8>> {
            self.upload_calls
                .lock()
                .unwrap()
                .iter()
                .rev()
                .find(|(p, _)| p == path)
                .map(|(_, d)| d.clone())
        }
    }

    #[async_trait]
    impl SyncAdapter for ProbeMockAdapter {
        async fn list_all_files(&self, _base_path: &str) -> Result<Vec<RemoteFile>, SyncError> {
            Ok(Vec::new())
        }
        async fn download(&self, path: &str) -> Result<bytes::Bytes, SyncError> {
            match self.files.lock().unwrap().get(path) {
                Some(data) => Ok(bytes::Bytes::from(data.clone())),
                None => Err(SyncError::Network {
                    message: format!("资源不存在(404): {path}"),
                    retryable: false,
                }),
            }
        }
        async fn upload(&self, path: &str, data: &[u8]) -> Result<(), SyncError> {
            self.upload_calls
                .lock()
                .unwrap()
                .push((path.to_string(), data.to_vec()));
            self.files
                .lock()
                .unwrap()
                .insert(path.to_string(), data.to_vec());
            Ok(())
        }
        async fn delete(&self, path: &str) -> Result<(), SyncError> {
            self.delete_calls.lock().unwrap().push(path.to_string());
            self.files.lock().unwrap().remove(path);
            Ok(())
        }
        async fn upload_asset(&self, _hash: &str, _data: Vec<u8>) -> Result<(), SyncError> {
            Ok(())
        }
        async fn download_asset(&self, _hash: &str) -> Result<bytes::Bytes, SyncError> {
            Err(SyncError::Network {
                message: "资源不存在(404)".to_string(),
                retryable: false,
            })
        }
        async fn asset_exists(&self, _hash: &str) -> Result<bool, SyncError> {
            Ok(false)
        }
        async fn list_assets(&self, _assets_dir: &str) -> Result<Vec<String>, SyncError> {
            Ok(Vec::new())
        }
    }

    fn test_data_key(byte: u8) -> Vec<u8> {
        vec![byte; 32]
    }

    #[tokio::test]
    async fn probe_returns_ok_when_global_meta_decrypts_successfully() {
        // 场景：云端 _meta.orsync 用 Key A 加密，本地 Data Key = Key A
        // 期望：探针返回 Ok(())（探针首探默认路径 _meta.orsync）
        let key = test_data_key(0x42);
        let encrypted_meta = encrypt_payload(b"{}", &key).unwrap();
        let adapter = ProbeMockAdapter::new().with_file("manifest.orsync", encrypted_meta);

        let result = probe_data_key_with_manifest(&adapter, "", &key).await;
        assert!(
            result.is_ok(),
            "Key 匹配时探针应返回 Ok，实际: {:?}",
            result
        );
    }

    #[tokio::test]
    async fn probe_returns_key_mismatch_when_decryption_fails() {
        // 关键场景：云端 _meta.orsync 用 Key A 加密，本地 Data Key = Key B
        // 期望：探针返回 Err(KeyMismatch)，UI 走恢复流程而非解锁页
        let cloud_key = test_data_key(0x42);
        let local_key = test_data_key(0x99);
        let encrypted_meta = encrypt_payload(b"{}", &cloud_key).unwrap();
        let adapter = ProbeMockAdapter::new().with_file("manifest.orsync", encrypted_meta);

        let result = probe_data_key_with_manifest(&adapter, "", &local_key).await;
        assert!(
            matches!(result, Err(CloudSyncError::KeyMismatch)),
            "Key 不匹配时探针应返回 KeyMismatch，实际: {:?}",
            result
        );
    }

    #[tokio::test]
    async fn probe_returns_ok_when_global_meta_404() {
        // 场景：云端无 _meta.waitsync（首次同步）
        // 期望：探针跳过，返回 Ok（不阻塞首次同步）
        let key = test_data_key(0x42);
        let adapter = ProbeMockAdapter::new(); // 无文件

        let result = probe_data_key_with_manifest(&adapter, "", &key).await;
        assert!(result.is_ok(), "云端无 global_meta 时探针应跳过返回 Ok");
    }

    #[tokio::test]
    async fn probe_uses_base_path_prefix_when_downloading() {
        // 场景：base_path 非空，_meta.orsync 应从 {base_path}/_meta.orsync 下载
        // 期望：探针用拼接后的路径下载
        let key = test_data_key(0x42);
        let encrypted_meta = encrypt_payload(b"{}", &key).unwrap();
        // 文件放在 base_path 之下
        let adapter =
            ProbeMockAdapter::new().with_file("wait-sync/user1/manifest.orsync", encrypted_meta);

        let result = probe_data_key_with_manifest(&adapter, "wait-sync/user1", &key).await;
        assert!(result.is_ok(), "base_path 非空时探针应正确拼接路径并下载");
    }

    // ========================================================================
    // FR-1: data_key_fingerprint 安全卫生测试
    //
    // 历史问题：旧实现返回 Data Key 前 8 字节的裸 hex（16 字符），
    // 即 64 bit 真实密钥材料进入日志，违反密钥卫生。
    // 修复：改为 SHA-256(key) 前 4 字节 hex（8 字符），单向不可逆。
    // ========================================================================

    #[test]
    fn fingerprint_returns_8_chars_not_16() {
        // 旧实现返回 16 字符（8 裸字节 hex），新实现应返回 8 字符（哈希前 4 字节）
        let key = [0x42u8; 32];
        let fp = data_key_fingerprint(&key);
        assert_eq!(
            fp.len(),
            8,
            "指纹应为 8 hex 字符（SHA-256 前 4 字节），而非 16（裸 8 字节）"
        );
    }

    #[test]
    fn fingerprint_is_hash_not_raw_bytes() {
        // 全零 Key：裸字节指纹会是 "0000000000000000"，哈希指纹必须不同
        let zero_key = [0u8; 32];
        let fp = data_key_fingerprint(&zero_key);
        assert_ne!(
            fp, "00000000",
            "全零 Key 的指纹不应是裸字节前缀（哪怕 4 字节也是密钥材料泄露）"
        );
        // 验证确实是 SHA-256([0;32]) 的前 4 字节
        let expected = &crate::crypto::sha256::sha256_hex(&zero_key)[..8];
        assert_eq!(fp, expected, "指纹应为 SHA-256 哈希前 4 字节");
    }

    #[test]
    fn fingerprint_stable_for_same_key() {
        let key = [0xABu8; 32];
        assert_eq!(
            data_key_fingerprint(&key),
            data_key_fingerprint(&key),
            "相同 Key 指纹必须稳定（用于日志对比 Key 是否变化）"
        );
    }

    #[test]
    fn fingerprint_differs_for_different_keys() {
        let key_a = [0x01u8; 32];
        let key_b = [0x02u8; 32];
        assert_ne!(
            data_key_fingerprint(&key_a),
            data_key_fingerprint(&key_b),
            "不同 Key 指纹应不同（否则日志无法区分）"
        );
    }

    // ========================================================================
    // v2 确定性密钥：sync_data_key_from_cloud 的 v2 分支
    //
    // 本地 meta 为 v2 时跳过云端 bundle 导入（同密码必同 Key，导入无意义），
    // 由外层探针校验本机 Key 与云端数据一致性。
    // ========================================================================

    #[test]
    fn v2_derivation_same_password_same_key_across_services() {
        // 引擎视角的核心不变量：两个不同 app_data_dir 的 SyncCryptoService，
        // 同密码 init 后内存中的 Data Key 完全一致——多设备「密码即 Key」
        let tmp_a = tempfile::TempDir::new().unwrap();
        let svc_a = crate::sync_crypto::SyncCryptoService::new(tmp_a.path());
        let key_a = svc_a.init("pw").unwrap();

        let tmp_b = tempfile::TempDir::new().unwrap();
        let svc_b = crate::sync_crypto::SyncCryptoService::new(tmp_b.path());
        let key_b = svc_b.init("pw").unwrap();

        assert_eq!(key_a, key_b);
        assert_eq!(
            data_key_fingerprint(&key_a),
            data_key_fingerprint(&key_b),
            "同密码跨设备指纹必须一致（探针/日志可观测）"
        );
    }

    #[tokio::test]
    async fn probe_passes_for_v2_cross_device_same_password() {
        // v2 多设备场景模拟：设备 A 用密码 P 加密 global_meta 上传云端，
        // 设备 B 同密码 P init → 探针必须通过（v1 下这是 KeyMismatch 高发场景）
        let tmp_a = tempfile::TempDir::new().unwrap();
        let svc_a = crate::sync_crypto::SyncCryptoService::new(tmp_a.path());
        let key_a = svc_a.init("shared").unwrap();

        let encrypted_meta = encrypt_payload(b"{}", &key_a).unwrap();
        let adapter = ProbeMockAdapter::new().with_file("manifest.orsync", encrypted_meta);

        let tmp_b = tempfile::TempDir::new().unwrap();
        let svc_b = crate::sync_crypto::SyncCryptoService::new(tmp_b.path());
        let key_b = svc_b.init("shared").unwrap();

        let result = probe_data_key_with_manifest(&adapter, "", &key_b).await;
        assert!(
            result.is_ok(),
            "v2 同密码跨设备探针必须通过（KeyMismatch 分叉态已结构性消灭），实际: {:?}",
            result
        );
    }

    #[tokio::test]
    async fn probe_still_detects_cross_password_in_v2() {
        // v2 下 KeyMismatch 仅剩一种真实成因：云端数据是**另一个密码**加密的
        //（如用户在另一台设备改用了不同密码重新初始化）
        let tmp_a = tempfile::TempDir::new().unwrap();
        let svc_a = crate::sync_crypto::SyncCryptoService::new(tmp_a.path());
        let key_a = svc_a.init("password_one").unwrap();

        let encrypted_meta = encrypt_payload(b"{}", &key_a).unwrap();
        let adapter = ProbeMockAdapter::new().with_file("manifest.orsync", encrypted_meta);

        let tmp_b = tempfile::TempDir::new().unwrap();
        let svc_b = crate::sync_crypto::SyncCryptoService::new(tmp_b.path());
        let key_b = svc_b.init("password_two").unwrap();

        let result = probe_data_key_with_manifest(&adapter, "", &key_b).await;
        assert!(
            matches!(result, Err(CloudSyncError::KeyMismatch)),
            "跨密码场景探针仍须报 KeyMismatch（引导恢复流程），实际: {:?}",
            result
        );
    }

    // ========================================================================
    // rekey_cloud_reencrypt：全量重传编排
    //
    // 关键行为：未解锁时必须拒绝且不动云端（前置分支测试）。
    // 完整链路（清 state → 全模块 push → 附件重传 → 上传 config）依赖
    // SqlitePool 与 15 模块表，由 m4 e2e 与 push_all/attachments 既有测试覆盖。
    // ========================================================================

    #[tokio::test]
    async fn rekey_requires_unlocked_key() {
        // 未解锁（内存无 Key）必须立即失败，不得动云端任何数据
        let pool = sqlx::SqlitePool::connect(":memory:").await.unwrap();
        let tmp = tempfile::TempDir::new().unwrap();
        let crypto = crate::sync_crypto::SyncCryptoService::new(tmp.path());
        let engine = SyncEngine::new_noop_progress(pool, crypto, tmp.path());

        let adapter = ProbeMockAdapter::new();
        let result = engine
            .rekey_cloud_reencrypt(
                &adapter,
                &adapter,
                "",
                SyncOrigin::Manual,
                "device-1",
                "/tmp/attachments",
            )
            .await;
        assert!(
            matches!(result, Err(CloudSyncError::CryptoLocked)),
            "未解锁时 rekey 必须拒绝执行（防误操作），实际: {:?}",
            result
        );
        // 不得有任何上传发生
        assert!(
            adapter.upload_calls.lock().unwrap().is_empty(),
            "rekey 被拒时不得产生云端写入"
        );
    }

    // ========================================================================
    // F64（2026-10-01 第六轮）：rekey 的「以本机为准」必须可达，且不留旧 Key 残留
    // ========================================================================

    /// F64 三合一：①旧 Key 清单不再阻断（以本机为准覆盖）；②manifest.prev
    /// 存本版新 Key 密文；③根目录旧版 crypto/config 被清理。
    ///
    /// 旧行为：云端非空时 rekey 在读清单一步即报 KeyMismatch，整链不可达
    ///（push 层用例 force_push_tolerates_undecryptable_manifest_and_reencrypts_prev
    /// 钉 push 语义，本用例钉 engine 编排层：bundle 上传与 legacy 清理）。
    #[tokio::test]
    async fn rekey_overwrites_old_key_cloud_and_cleans_legacy_config() {
        use crate::cloud_sync::crypto_io::{decrypt_payload, encrypt_payload};

        // 云端旧世界：旧 Key 清单 + 老版本遗留的根目录 crypto/config（旧 Key 包装密文）
        let old_key = test_data_key(0x11);
        let old_manifest = encrypt_payload(b"{}", &old_key).unwrap();
        let legacy_cfg = encrypt_payload(b"old-wrapped-bundle", &old_key).unwrap();
        let adapter = ProbeMockAdapter::new()
            .with_file(paths::MANIFEST_PATH, old_manifest)
            .with_file(
                crate::sync_crypto::bundle_io::CRYPTO_CONFIG_LEGACY_PATH,
                legacy_cfg,
            );

        // 本机：已切换/解锁到新 Key（v2 改密 / 恢复「以本机为准」后的状态）
        let pool = sqlx::SqlitePool::connect(":memory:").await.unwrap();
        sqlx::migrate!("./src/db/migrations")
            .run(&pool)
            .await
            .unwrap();
        let tmp = tempfile::TempDir::new().unwrap();
        let crypto = crate::sync_crypto::SyncCryptoService::new(tmp.path());
        crypto
            .init_with_data_key("pw", &test_data_key(0x22))
            .unwrap();
        let engine = SyncEngine::new_noop_progress(pool, crypto, tmp.path());

        let result = engine
            .rekey_cloud_reencrypt(
                &adapter,
                &adapter,
                "user1",
                SyncOrigin::Manual,
                "device-1",
                "ignored-attachments-dir",
            )
            .await;
        result.expect("rekey 必须能覆盖解不开的旧清单（以本机为准，F64）");

        // ① 新清单可用新 Key 解密
        let new_manifest_raw = adapter
            .last_upload_to(paths::MANIFEST_PATH)
            .expect("rekey 必须重写清单");
        decrypt_payload(&new_manifest_raw, &test_data_key(0x22)).expect("新清单必须是新 Key 密文");

        // ② manifest.prev 是本版新 Key 密文，不残留旧 Key 密文
        let prev_raw = adapter
            .last_upload_to(paths::MANIFEST_PREV_PATH)
            .expect("rekey 轮必须写 manifest.prev 回滚点");
        decrypt_payload(&prev_raw, &test_data_key(0x22))
            .expect("manifest.prev 必须重加密为本版密文，不得残留旧 Key 密文");

        // ③ 新配置上传到 {base_path}/crypto/config；根目录旧版被清理
        assert!(
            adapter.last_upload_to("user1/crypto/config").is_some(),
            "新 crypto/config 必须上传到 base_path 下"
        );
        assert!(
            adapter
                .deleted_paths()
                .iter()
                .any(|p| p == crate::sync_crypto::bundle_io::CRYPTO_CONFIG_LEGACY_PATH),
            "根目录旧版 crypto/config 必须被清理: {:?}",
            adapter.deleted_paths()
        );
    }

    // ========================================================================
    // record_incremental_history：增量同步历史（P1-17）
    // ========================================================================

    /// 构造带迁移内存库的引擎（历史写入直连 sync_history 表）
    async fn history_engine() -> SyncEngine {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./src/db/migrations")
            .run(&pool)
            .await
            .unwrap();
        let tmp = tempfile::TempDir::new().unwrap();
        let crypto = crate::sync_crypto::SyncCryptoService::new(tmp.path());
        SyncEngine::new_noop_progress(pool, crypto, tmp.path())
    }

    // ========================================================================
    // S6（2026-09-13 探查，基线 P1-5）：with_retry 错误分类重试
    //
    // 认证错误立即返回（重试无意义，密钥不会自动变对——历史每轮白等
    // 2/4/8s×3）；限流错误走长退避重试；网络错误正常短退避重试。
    // 测试用计数闭包验证调用次数，不实际 sleep（首错即返回的路径无等待）。
    // ========================================================================

    #[tokio::test]
    async fn s6_with_retry_returns_auth_error_immediately() {
        let engine = history_engine().await;
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let calls_c = calls.clone();
        let result: Result<(), CloudSyncError> = engine
            .with_retry("test_auth", 3, move || {
                let calls = calls_c.clone();
                async move {
                    calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    Err::<(), CloudSyncError>(CloudSyncError::Auth {
                        message: "认证失败(403): forbidden".to_string(),
                    })
                }
            })
            .await;
        assert!(result.unwrap_err().is_auth_error());
        assert_eq!(
            calls.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "认证错误必须首错即返回，不得重试"
        );
    }

    /// 限流错误必须进入重试循环（长退避 30/60/120s）。
    /// pool/crypto 构造在真实时钟下完成（paused clock 中 pool 连接获取会
    /// PoolTimedOut），with_retry 段在独立 paused runtime 中执行——
    /// tokio::time::sleep 即时推进，长退避序列不真实等待。
    #[tokio::test]
    async fn s6_with_retry_retries_rate_limited_network_error() {
        let pool = sqlx::SqlitePool::connect(":memory:").await.unwrap();
        let tmp = tempfile::TempDir::new().unwrap();
        let crypto = crate::sync_crypto::SyncCryptoService::new(tmp.path());
        let engine = SyncEngine::new_noop_progress(pool, crypto, tmp.path());

        let calls = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let calls_c = calls.clone();
        // 限流归类非 network 但必须重试（长退避路径）：首两次限流、第三次成功
        let paused = tokio::task::spawn_blocking(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .start_paused(true)
                .build()
                .unwrap();
            rt.block_on(async move {
                engine
                    .with_retry("test_rate_limit", 3, move || {
                        let calls = calls_c.clone();
                        async move {
                            let n = calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                            if n < 2 {
                                Err(CloudSyncError::RateLimited {
                                    message: "Too Many Requests".to_string(),
                                })
                            } else {
                                Ok(())
                            }
                        }
                    })
                    .await
            })
        })
        .await
        .unwrap();

        assert!(
            paused.is_ok(),
            "限流错误应被重试直至成功: {:?}",
            paused.err()
        );
        assert_eq!(
            calls.load(std::sync::atomic::Ordering::SeqCst),
            3,
            "限流错误必须进入重试循环"
        );
    }

    /// 历史起点：`ago_ms` 毫秒前（让 finished_at - started_at 可断言）
    fn started_ago(ago_ms: i64) -> i64 {
        chrono::Utc::now().timestamp_millis() - ago_ms
    }

    fn ok_result(errors: Vec<String>) -> SyncResult {
        SyncResult {
            pushed_modules: 2,
            pulled_modules: 3,
            uploaded_attachments: 1,
            downloaded_attachments: 4,
            conflicts: 5,
            duration_ms: 120,
            skipped: false,
            errors,
            changed_tables: Vec::new(),
        }
    }

    #[tokio::test]
    async fn history_records_success_with_counts() {
        let engine = history_engine().await;
        let r = Ok(ok_result(vec![]));
        record_incremental_history(&engine.db_pool, SYNC_TYPE_SYNC_NOW, started_ago(1200), &r)
            .await;

        let rows = sync_history_repo::get_recent_by_types(&engine.db_pool, &["incremental"], 10)
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        let h = &rows[0];
        assert_eq!(h.status, "success");
        assert_eq!(h.pulled_count, 7, "拉取计数 = 模块 3 + 附件 4");
        assert_eq!(h.pushed_count, 3, "推送计数 = 模块 2 + 附件 1");
        assert_eq!(h.conflict_count, 5, "S28：冲突裁决数必须落库（此前恒 0）");
        assert!(h.error_message.is_none());
        // 2026-11-11：起止时间必须可相减，否则双端历史「耗时」恒显示 0.0s
        let elapsed = h.finished_at.expect("结束时间必填") - h.started_at;
        assert!(
            elapsed >= 1200,
            "耗时必须来自真实起止时间（此前 insert/update 同传 now_ms → 恒 0），实际 {elapsed}ms"
        );
    }

    #[tokio::test]
    async fn history_records_module_errors_as_failed() {
        let engine = history_engine().await;
        let r = Ok(ok_result(vec!["todos 模块上传失败".to_string()]));
        record_incremental_history(&engine.db_pool, SYNC_TYPE_PUSH_ONLY, started_ago(0), &r).await;

        let rows = sync_history_repo::get_recent_by_types(&engine.db_pool, &["push_only"], 10)
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, "failed", "模块级有错按失败记");
        assert!(rows[0].error_message.as_ref().unwrap().contains("todos"));
    }

    #[tokio::test]
    async fn history_records_engine_error_as_failed() {
        let engine = history_engine().await;
        let r = Err::<SyncResult, _>(CloudSyncError::Adapter {
            message: "连接超时".to_string(),
        });
        record_incremental_history(
            &engine.db_pool,
            SYNC_TYPE_PULL_THEN_PUSH,
            started_ago(500),
            &r,
        )
        .await;

        let rows = sync_history_repo::get_recent_by_types(&engine.db_pool, &["pull_only"], 10)
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, "failed");
        assert!(rows[0].error_message.as_ref().unwrap().contains("连接超时"));
    }

    #[tokio::test]
    async fn history_skips_when_sync_was_skipped() {
        let engine = history_engine().await;
        let r = Ok(SyncResult::skipped());
        record_incremental_history(&engine.db_pool, SYNC_TYPE_SYNC_NOW, started_ago(0), &r).await;

        let rows = sync_history_repo::get_recent_by_types(&engine.db_pool, &["incremental"], 10)
            .await
            .unwrap();
        assert!(rows.is_empty(), "防重入跳过不是一次同步，不得记历史");
    }

    // ========================================================================
    // N33（2026-10-28）：协作式取消语义
    //
    // 取消必须「用户点了就停」：空闲时的请求不得置位（否则下一轮一开跑就
    // 自杀）；运行中置位后各检查点返回 Cancelled；历史记 cancelled 而非
    // failed（主动取消不算失败率）；账本不推进（回收站守卫线只认完整轮次）；
    // 取消不发 Error 进度帧（否则双端指示器被染成红色故障态）。
    // ========================================================================

    #[tokio::test]
    async fn n33_request_cancel_is_noop_when_idle() {
        let engine = history_engine().await;
        assert!(!engine.request_cancel(), "空闲时不应命中");
        assert!(
            !engine.cancel_token().is_cancelled(),
            "空闲时请求取消不得置位——否则下一次同步一开跑就自杀"
        );
    }

    #[tokio::test]
    async fn n33_request_cancel_sets_token_while_running() {
        let engine = history_engine().await;
        let guard = engine
            .acquire_lock()
            .await
            .unwrap()
            .expect("空闲引擎应成功获取锁");
        assert!(engine.request_cancel(), "运行中应命中");
        assert!(engine.cancel_token().is_cancelled(), "命中后令牌必须置位");
        drop(guard);
    }

    #[tokio::test]
    async fn n33_acquire_lock_resets_cancel_for_next_run() {
        let engine = history_engine().await;
        let guard = engine.acquire_lock().await.unwrap().unwrap();
        engine.request_cancel();
        drop(guard);

        let guard2 = engine.acquire_lock().await.unwrap().unwrap();
        assert!(
            !engine.cancel_token().is_cancelled(),
            "新一轮拿锁成功后必须复位取消标记"
        );
        drop(guard2);
    }

    #[tokio::test]
    async fn n33_cancelled_history_is_cancelled_and_ledger_frozen() {
        let engine = history_engine().await;
        sqlx::query(
            "INSERT INTO sync_configs (protocol, endpoint, bucket, region, path, device_id, \
             credential, is_active, last_synced_at, created_at, updated_at) \
             VALUES ('webdav', 'http://x', '', '', '', 'dev', '', 1, NULL, 1, 1)",
        )
        .execute(&engine.db_pool)
        .await
        .unwrap();

        let r = Err::<SyncResult, _>(CloudSyncError::Cancelled {
            message: "用户取消同步".to_string(),
        });
        record_incremental_history(&engine.db_pool, SYNC_TYPE_SYNC_NOW, started_ago(0), &r).await;

        let rows = sync_history_repo::get_recent_by_types(&engine.db_pool, &["incremental"], 10)
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0].status, "cancelled",
            "主动取消不是故障，历史记 cancelled 而非 failed"
        );

        let ledger: (Option<i64>,) =
            sqlx::query_as("SELECT last_synced_at FROM sync_configs WHERE is_active = 1")
                .fetch_one(&engine.db_pool)
                .await
                .unwrap();
        assert!(
            ledger.0.is_none(),
            "取消轮次不得推进 last_synced_at（回收站守卫线）"
        );
    }

    #[tokio::test]
    async fn n33_with_retry_does_not_retry_cancelled() {
        let engine = history_engine().await;
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let calls_c = calls.clone();
        let result: Result<(), CloudSyncError> = engine
            .with_retry("test_cancel", 3, move || {
                let calls = calls_c.clone();
                async move {
                    calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    Err(CloudSyncError::Cancelled {
                        message: "用户取消同步".to_string(),
                    })
                }
            })
            .await;
        assert!(result.unwrap_err().is_cancelled());
        assert_eq!(
            calls.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "取消必须首错即返回，不得进入退避重试"
        );
    }

    /// 记录发送过的进度帧（断言取消不发 Error 帧）
    struct RecordingSender {
        frames: StdMutex<Vec<SyncProgress>>,
    }

    impl RecordingSender {
        fn new() -> Self {
            Self {
                frames: StdMutex::new(Vec::new()),
            }
        }

        fn error_frames(&self) -> usize {
            self.frames
                .lock()
                .unwrap()
                .iter()
                .filter(|f| matches!(f, SyncProgress::Error { .. }))
                .count()
        }
    }

    impl ProgressSender for RecordingSender {
        fn send(&self, progress: SyncProgress) {
            self.frames.lock().unwrap().push(progress);
        }
    }

    #[tokio::test]
    async fn n33_cancel_does_not_emit_error_progress_frame() {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        let tmp = tempfile::TempDir::new().unwrap();
        let sender = std::sync::Arc::new(RecordingSender::new());
        let engine = SyncEngine::new(
            pool,
            crate::sync_crypto::SyncCryptoService::new(tmp.path()),
            tmp.path(),
            sender.clone(),
        );

        engine.emit_result_events(
            SyncOrigin::Manual,
            &Err(CloudSyncError::Cancelled {
                message: "用户取消同步".to_string(),
            }),
        );
        assert_eq!(sender.error_frames(), 0, "取消不得落 Error 帧");

        // 对照：真实故障仍必须落 Error 帧
        engine.emit_result_events(
            SyncOrigin::Manual,
            &Err(CloudSyncError::Adapter {
                message: "连接超时".to_string(),
            }),
        );
        assert_eq!(sender.error_frames(), 1, "真实故障仍必须落 Error 帧");
    }

    #[test]
    fn advances_ledger_predicate() {
        assert!(
            !SyncResult::skipped().advances_ledger(),
            "防重入跳过不是一次成功同步"
        );
        assert!(
            !ok_result(vec!["表 todo_tasks push 失败".to_string()]).advances_ledger(),
            "模块级失败（部分推送）不得推进守卫线"
        );
        assert!(ok_result(vec![]).advances_ledger(), "干净轮次才推进");
    }

    /// F24：账本回写的唯一漏斗——脏轮次不得放开回收站守卫线
    #[tokio::test]
    async fn ledger_advances_only_on_clean_rounds() {
        let engine = history_engine().await;
        async fn ledger(pool: &SqlitePool) -> Option<i64> {
            sqlx::query_as::<_, (Option<i64>,)>(
                "SELECT last_synced_at FROM sync_configs WHERE is_active = 1",
            )
            .fetch_one(pool)
            .await
            .unwrap()
            .0
        }
        sqlx::query(
            "INSERT INTO sync_configs (protocol, endpoint, bucket, region, path, device_id, \
             credential, is_active, last_synced_at, created_at, updated_at) \
             VALUES ('webdav', 'http://x', '', '', '', 'dev', '', 1, NULL, 1, 1)",
        )
        .execute(&engine.db_pool)
        .await
        .unwrap();

        record_incremental_history(
            &engine.db_pool,
            SYNC_TYPE_SYNC_NOW,
            started_ago(0),
            &Ok(ok_result(vec!["表 todo_tasks push 失败".to_string()])),
        )
        .await;
        assert!(
            ledger(&engine.db_pool).await.is_none(),
            "部分失败轮次不得推进账本"
        );

        record_incremental_history(
            &engine.db_pool,
            SYNC_TYPE_SYNC_NOW,
            started_ago(0),
            &Ok(SyncResult::skipped()),
        )
        .await;
        assert!(
            ledger(&engine.db_pool).await.is_none(),
            "skipped 轮次不得推进账本"
        );

        record_incremental_history(
            &engine.db_pool,
            SYNC_TYPE_SYNC_NOW,
            started_ago(500),
            &Err::<SyncResult, _>(CloudSyncError::Adapter {
                message: "连接超时".to_string(),
            }),
        )
        .await;
        assert!(
            ledger(&engine.db_pool).await.is_none(),
            "引擎级失败不得推进账本"
        );

        record_incremental_history(
            &engine.db_pool,
            SYNC_TYPE_SYNC_NOW,
            started_ago(0),
            &Ok(ok_result(vec![])),
        )
        .await;
        assert!(
            matches!(ledger(&engine.db_pool).await, Some(t) if t > 0),
            "干净轮次必须推进账本（否则回收站永不清理）"
        );
    }

    #[tokio::test]
    async fn history_prunes_beyond_keep_limit() {
        let engine = history_engine().await;
        // 直接灌 55 条超出保留上限 50
        for i in 0..55 {
            let id =
                sync_history_repo::insert(&engine.db_pool, SYNC_TYPE_SYNC_NOW, "success", 1000 + i)
                    .await
                    .unwrap();
            sync_history_repo::update_status(
                &engine.db_pool,
                id,
                "success",
                1000 + i,
                0,
                0,
                0,
                None,
            )
            .await
            .unwrap();
        }
        let r = Ok(ok_result(vec![]));
        record_incremental_history(&engine.db_pool, SYNC_TYPE_SYNC_NOW, started_ago(0), &r).await;

        assert_eq!(
            sync_history_repo::count_by_type(&engine.db_pool, "incremental")
                .await
                .unwrap(),
            50,
            "写入后同类型历史须裁剪到保留上限"
        );
    }
}
