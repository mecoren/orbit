//! pull — 清单驱动的差量下载与合并
//!
//! ## 流程
//! 1. 读远端清单；不存在说明云端尚未有数据 → 直接返回（首次同步前置）
//! 2. `epoch` 与本地账本一致 → 无任何远端变更，跳过（零分桶流量）
//! 3. 逐表：比对「远端桶指纹」与本地账本快照，**只下载变化的桶**；
//!    墓碑分桶同理；随后按表合并（LWW + 复活裁决）
//! 4. 用远端清单刷新本地账本快照（epoch + 桶索引）
//!
//! ## 为什么串行
//! 合并是 SQLite 写事务（单连接池写串行），下载并发只会把压力推给
//! 后续写锁等待；且 WebDAV（坚果云约 1 req/s）对并发请求敏感。差量后
//! 单轮待下载分桶数已从「全库」降到「变化桶」，串行开销可接受。
//!
//! ## 错误隔离
//! 单表失败只记入 `failed_modules`（push 侧据此跳过该表，防止本地旧快照
//! 覆盖云端新数据），不影响其他表。

use sqlx::SqlitePool;

use crate::cloud_sync::chunk::ChunkPayload;
use crate::cloud_sync::crypto_io::{decrypt_bucket_payload, decrypt_payload};
use crate::cloud_sync::db_loader::now_ms;
use crate::cloud_sync::error::CloudSyncError;
use crate::cloud_sync::meta::{Manifest, TombstoneBucketPayload, TombstoneEntry};
use crate::cloud_sync::paths;
use crate::cloud_sync::progress::{ProgressBuilder, ProgressSender, SyncOrigin};
use crate::cloud_sync::state::{SyncState, SyncStateStore};
use crate::db::sync_registry::SYNCABLE_TABLES;
use crate::sync_adapters::traits::SyncAdapter;
use crate::sync_crypto::SyncCryptoService;

/// Pull 执行结果
#[derive(Debug, Clone, Default)]
pub struct PullResult {
    /// 实际拉取的模块数（有桶被下载即 1，保持 UI 计数语义）
    pub pulled_modules: u32,
    /// 跳过的模块数（远端无变更 / epoch 未变）
    pub skipped_modules: u32,
    /// 冲突裁决数合计
    pub conflicts: u64,
    /// 留档的冲突败方副本数合计
    pub copied_conflicts: u64,
    /// 收集的错误（不阻塞整体流程）
    pub errors: Vec<String>,
    /// 本轮 Pull 失败的表名（push 侧据此跳过，防陈旧覆盖）
    pub failed_modules: Vec<String>,
    /// 下载的数据分桶数
    pub downloaded_chunks: u32,
    /// 跳过的数据分桶数（指纹未变）
    pub skipped_chunks: u32,
    /// 下载的墓碑分桶数
    pub downloaded_tombstones: u32,
    /// 真正被合并写入的表集合（F42）
    ///
    /// 「下载了分桶」与「本地数据变了」不是一回事：桶内容可能合并后全 skip。
    /// 前端据本字段按表精确失效缓存（`lib/db-invalidation.ts` 映射），
    /// 替代此前 `pulled_modules == 0 就整轮不刷新`的粗判据——顺带修掉
    /// 「只拉附件、模块计数为 0」那一轮界面不刷新的问题。
    pub changed_tables: Vec<String>,
}

/// 执行差量 Pull
pub async fn pull_all(
    db_pool: &SqlitePool,
    crypto: &SyncCryptoService,
    state_store: &SyncStateStore,
    adapter: &dyn SyncAdapter,
    progress_sender: &dyn ProgressSender,
    origin: SyncOrigin,
) -> Result<PullResult, CloudSyncError> {
    let mut state = match state_store.load() {
        Ok(s) => s,
        Err(e) => {
            log::warn!("[pull] 本地账本不可用，将完整比对远端分桶: {e}");
            SyncState::default()
        }
    };
    let data_key = crypto.get_data_key().ok_or(CloudSyncError::CryptoLocked)?;

    // 1. 读远端清单
    let manifest = match adapter.download_with_token(paths::MANIFEST_PATH).await? {
        None => {
            log::info!("[pull] 云端无清单（首次同步/云端为空），跳过拉取");
            let mut next = state.clone();
            next.last_synced_at = now_ms();
            // F52：本机已成功读取清单（此处为空），登记 pull 位置供水位线使用
            next.last_pulled_at = next.last_synced_at;
            next.last_synced_clock_ms = crate::db::clock::next_ms();
            next.manifest_epoch = 0;
            next.remote_tables.clear();
            next.remote_tombstones.clear();
            state_store.save(&next)?;
            return Ok(PullResult {
                skipped_modules: 1,
                ..Default::default()
            });
        }
        Some((bytes, _)) => {
            let plain = match decrypt_payload(&bytes, &data_key) {
                Ok(p) => p,
                Err(e) if e.is_key_mismatch_error() && crate::cloud_sync::never_synced(&state) => {
                    // 本机**从未成功同步过**就解不开云端清单：这不是「密码对但 Key
                    // 轮换」的 KeyMismatch，而是「新设备第一次填错了同步密码」。
                    // 继续按 key_mismatch 引导会让用户去走「以本机为准覆盖云端」的
                    // 恢复流程（会删云端的正确数据）；这里改判为密码错误，UI 跳解锁页
                    // 重输云端密码即可。
                    return Err(crate::cloud_sync::first_sync_password_error());
                }
                Err(e) => return Err(e),
            };
            let m: Manifest = serde_json::from_slice(&plain)?;
            m.check_layout_version()?;
            m
        }
    };

    // 2. epoch 快速跳过
    if manifest.epoch > 0 && manifest.epoch == state.manifest_epoch {
        log::info!("[pull] 清单 epoch 未变（{}），跳过", manifest.epoch);
        state.last_synced_at = now_ms();
        // F52：epoch 未变说明清单内容与本机快照一致，本机确实「看过」它
        state.last_pulled_at = state.last_synced_at;
        state.last_synced_clock_ms = crate::db::clock::next_ms();
        state_store.save(&state)?;
        return Ok(PullResult {
            skipped_modules: 1,
            ..Default::default()
        });
    }

    let builder = ProgressBuilder::new(progress_sender, origin);
    // 表集合 = 有数据分桶的表 ∪ 有墓碑分桶的表，按依赖序遍历（F47）
    let mut table_names: std::collections::BTreeSet<&String> = manifest.tables.keys().collect();
    table_names.extend(manifest.tombstones.keys());
    let tables = tables_in_dependency_order(table_names.into_iter());
    // 本机没有账本快照（`sync_state.json` 缺失/被清）时，下面的逐桶比对命中不了
    // `state.remote_chunk_fp` 缓存，所有分桶都要下载+解密+合并——与 push 侧同一
    // 判据口径，UI 据此提示「本次会慢」。epoch 未变的那条早退已在上面 return，
    // 走到这里一定是要真比对的轮次。
    builder.starting(tables.len() as u32, crate::cloud_sync::never_synced(&state));

    let mut result = PullResult::default();
    let mut changed_records_total = 0u64;

    for (idx, table) in tables.iter().enumerate() {
        let table: &str = table;
        // F36：模块名与显示名按表定位，不再硬编码单模块文案
        let module = crate::cloud_sync::modules::module_for_table(table);
        builder.pulling(
            module.name,
            module.display_name,
            idx as u32 + 1,
            tables.len() as u32,
        );

        match pull_single_table(
            db_pool,
            &data_key,
            adapter,
            &state,
            &manifest,
            table,
            state.last_synced_clock_ms,
        )
        .await
        {
            Ok(outcome) => {
                result.downloaded_chunks += outcome.downloaded_chunks;
                result.skipped_chunks += outcome.skipped_chunks;
                result.downloaded_tombstones += outcome.downloaded_tombstones;
                result.conflicts += outcome.merge.conflicts;
                result.copied_conflicts += outcome.merge.copied;
                changed_records_total +=
                    outcome.merge.inserted + outcome.merge.updated + outcome.merge.deleted;
                // F86：行级失败必须一并登记 failed_modules。
                //
                // merge 的行级失败（单条 UPDATE 失败、冲突副本留档失败）只进
                // `merge.errors` 而**不**返回 Err，于是此前它既进了 errors、
                // 又没进 failed_modules。而 failed_modules 正是 push 侧
                // 「跳过本表、防陈旧快照覆盖云端」的判据（P0-6）。
                //
                // 后果链：某条远端更新的 UPDATE 失败 → 该行在本地仍是旧版本
                // → 但该表不在 failed_modules → push 照常执行 → 该行所在桶的
                // 指纹与云端不同 → 整桶上传 → **云端新版本被旧行覆盖**。
                // 也就是说，行级失败反而比整表失败更危险：整表失败至少会被
                // push 挡住并下轮重试。
                //
                // 第二条后果（本行修复前同样存在，且更隐蔽）：函数末尾
                // 「按 failed_modules 回滚 remote_tables 桶指纹、且 epoch 不推进」
                // 这套强制重试机制**只对 failed_modules 生效**。行级失败不登记
                // → 桶指纹被 update_from_manifest 记成已消费 → 下轮
                // `remote_chunk_fp == chunk.fp` 命中跳过 → **那批坏记录永远
                // 不会被重新拉取**，静默空洞且无任何重试。
                let row_level_failed = !outcome.merge.errors.is_empty();
                result.errors.extend(outcome.merge.errors);
                if row_level_failed {
                    log::warn!(
                        "[pull] 表 {table} 存在行级合并失败（{}/{} 行已合并），\
                         登记 failed_modules 以阻止本轮 push 用陈旧行覆盖云端",
                        outcome.merge.inserted + outcome.merge.updated,
                        outcome.merge.inserted + outcome.merge.updated + outcome.merge.skipped
                    );
                    result.failed_modules.push(table.to_string());
                }
                if outcome.downloaded_chunks > 0 || outcome.downloaded_tombstones > 0 {
                    result.pulled_modules = 1;
                }
                // F42：真正写入的表才回报（桶下载了但合并全 skip 不算变更）
                if outcome.merge.inserted + outcome.merge.updated + outcome.merge.deleted > 0 {
                    result.changed_tables.push(table.to_string());
                }
                let module = crate::cloud_sync::modules::module_for_table(table);
                builder.merging(
                    module.name,
                    module.display_name,
                    outcome.merge.inserted,
                    outcome.merge.updated,
                    outcome.merge.deleted,
                );
            }
            Err(e) => {
                // N33：用户取消不可被表级隔离吞成普通失败——立即向上传播，
                // 由引擎记为 cancelled 并保留账本不推进。
                if e.is_cancelled() {
                    return Err(e);
                }
                log::info!("[pull] 表 {table} 拉取失败（隔离不中断）: {e}");
                result.errors.push(format!("表 {table} 拉取失败: {e}"));
                result.failed_modules.push(table.to_string());
            }
        }
    }

    if changed_records_total > 0 {
        builder.local_data_applied(changed_records_total);
    }

    // F5 拼音索引：合并是裸 SQL 直写、不经 generic_repo 钩子，索引需对账。
    // 只置脏不在此处对账——对账是 6 次全表扫描（50k 行 ≈316ms），放在同步线程
    // 里会拖慢每轮 pull；置脏后由下一次拼音查询入口按需对账（docs/07 #104）。
    if result
        .changed_tables
        .iter()
        .any(|t| crate::db::search_pinyin::is_indexed_table(t))
        && let Err(e) = crate::db::search_pinyin::mark_dirty(db_pool).await
    {
        log::warn!("[pull] 拼音索引置脏失败（下次查询将缺少本轮合并行）: {e}");
    }

    // 3. 刷新整体快照；失败表回滚桶指纹到最后一次成功状态（强制下轮重试）。
    //    存在失败表时 epoch 不推进——否则下轮在「epoch 未变」快速跳过处
    //    整轮早退，失败表要等他端改写清单才有机会重试。
    let mut next = state.clone();
    next.last_synced_at = now_ms();
    // P1-1：存在失败表时该表并未真正看到/应用远端墓碑，不得推进 pull 位置
    // （否则下一次 push 上报的 last_pulled_at 会抬高墓碑水位线，让其他设备
    // 提前 GC 掉本机未消费的墓碑，旧行随后复活）。
    let clean_pull = result.failed_modules.is_empty();
    if clean_pull {
        // F52：本轮成功 pull（含失败表回滚）→ 登记 pull 位置；水位线只认这个字段，
        // `push_only` 不推进它，故「只推不拉」的设备不会让未见的墓碑被回收
        next.last_pulled_at = next.last_synced_at;
    } else {
        next.last_pulled_at = state.last_pulled_at;
    }
    next.update_from_manifest(&manifest);
    if !clean_pull {
        next.manifest_epoch = state.manifest_epoch;
    }
    // 逻辑时钟基线推进到「本轮同步结束时刻」，下一轮据此判定记录是否被本地改过；
    // 失败轮次不推进基线（否则失败表的并发编辑会被误判成非并发，冲突副本丢失）。
    next.last_synced_clock_ms = if clean_pull {
        crate::db::clock::next_ms()
    } else {
        state.last_synced_clock_ms
    };
    crate::db::clock::persist(db_pool)
        .await
        .map_err(|e| CloudSyncError::Database {
            message: format!("逻辑时钟落盘失败: {e}"),
        })?;
    // 失败表回滚快照到最后一次成功状态（强制下轮重试）
    for table in &result.failed_modules {
        if let Some(prev) = state.remote_tables.get(table) {
            next.remote_tables.insert(table.clone(), prev.clone());
        } else {
            next.remote_tables.remove(table);
        }
        if let Some(prev) = state.remote_tombstones.get(table) {
            next.remote_tombstones.insert(table.clone(), prev.clone());
        } else {
            next.remote_tombstones.remove(table);
        }
    }
    state_store.save(&next)?;

    Ok(result)
}

/// 表遍历顺序：`SYNCABLE_TABLES` 声明序即父表先于子表（F47）
///
/// 子行的整数外键要靠**本轮已落库**的父行 uuid 解析，字典序会让
/// `todo_task_attachments`/`todo_subtasks` 抢在 `todo_tasks` 之前到达
/// （`_` < `s`），解析必失败。未登记的表排在最后（单表处另有白名单校验会拒），
/// 同位次保持入参顺序——`sort_by_key` 是稳定排序。
fn tables_in_dependency_order<'a>(names: impl Iterator<Item = &'a String>) -> Vec<&'a String> {
    let mut v: Vec<&'a String> = names.collect();
    let rank = |t: &str| {
        crate::db::sync_registry::SYNCABLE_TABLES
            .iter()
            .position(|s| *s == t)
            .unwrap_or(crate::db::sync_registry::SYNCABLE_TABLES.len())
    };
    v.sort_by_key(|t| rank(t));
    v
}

/// 单表拉取结果
struct TablePullOutcome {
    merge: crate::cloud_sync::merge::MergeResult,
    downloaded_chunks: u32,
    skipped_chunks: u32,
    downloaded_tombstones: u32,
}

/// 单表差量下载与合并
async fn pull_single_table(
    db_pool: &SqlitePool,
    data_key: &[u8],
    adapter: &dyn SyncAdapter,
    state: &SyncState,
    manifest: &Manifest,
    table: &str,
    baseline_ms: i64,
) -> Result<TablePullOutcome, CloudSyncError> {
    if !SYNCABLE_TABLES.contains(&table) {
        return Err(CloudSyncError::UnknownModule(format!(
            "远端清单包含非白名单表 `{table}`，疑似数据被篡改或版本不兼容"
        )));
    }

    let mut items: Vec<serde_json::Value> = Vec::new();
    let mut downloaded_chunks = 0u32;
    let mut skipped_chunks = 0u32;

    if let Some(index) = manifest.table(table) {
        for (bucket, chunk_ref) in &index.chunks {
            if state.remote_chunk_fp(table, *bucket) == Some(chunk_ref.fp.as_str()) {
                skipped_chunks += 1;
                continue;
            }
            let path = paths::table_bucket_path(table, *bucket, manifest.generation);
            let bytes = adapter.download(&path).await?;
            let plain = decrypt_bucket_payload(&bytes, data_key, &path)?;
            let payload: ChunkPayload = serde_json::from_slice(&plain)?;
            if payload.table != table || payload.bucket != *bucket {
                return Err(CloudSyncError::Merge {
                    message: format!(
                        "分桶内容与路径不一致（路径 {table}/{bucket}，载荷 {}/{}）",
                        payload.table, payload.bucket
                    ),
                });
            }
            items.extend(payload.items);
            downloaded_chunks += 1;
        }
    }

    let mut tombstones: Vec<TombstoneEntry> = Vec::new();
    let mut downloaded_tombstones = 0u32;
    if let Some(index) = manifest.tombstone_index(table) {
        for (bucket, entry) in &index.buckets {
            if state.remote_tombstone_fp(table, bucket) == Some(entry.fp.as_str()) {
                continue;
            }
            let path = paths::tombstone_bucket_path(table, bucket, manifest.generation);
            let bytes = adapter.download(&path).await?;
            let plain = decrypt_bucket_payload(&bytes, data_key, &path)?;
            let payload: TombstoneBucketPayload = serde_json::from_slice(&plain)?;
            if payload.table != table || payload.bucket != *bucket {
                return Err(CloudSyncError::Merge {
                    message: format!("墓碑分桶内容与路径不一致（路径 {table}/{bucket}）"),
                });
            }
            tombstones.extend(payload.tombstones);
            downloaded_tombstones += 1;
        }
    }

    let merge = crate::cloud_sync::merge::merge_table_items(
        db_pool,
        table,
        &items,
        &tombstones,
        baseline_ms,
    )
    .await?;

    Ok(TablePullOutcome {
        merge,
        downloaded_chunks,
        skipped_chunks,
        downloaded_tombstones,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud_sync::chunk::{ChunkPayload, split_table_items};
    use crate::cloud_sync::crypto_io::encrypt_payload;
    use crate::cloud_sync::meta::{ChunkRef, TableIndex};
    use crate::cloud_sync::progress::NoopProgressSender;
    use crate::sync::error::SyncError;
    use async_trait::async_trait;
    use std::collections::HashMap;
    use std::sync::Mutex;

    struct MemAdapter {
        files: Mutex<HashMap<String, Vec<u8>>>,
        downloads: Mutex<Vec<String>>,
    }

    impl MemAdapter {
        fn new() -> Self {
            Self {
                files: Mutex::new(HashMap::new()),
                downloads: Mutex::new(Vec::new()),
            }
        }
        fn put(&self, path: &str, data: Vec<u8>) {
            self.files.lock().unwrap().insert(path.to_string(), data);
        }
    }

    #[async_trait]
    impl SyncAdapter for MemAdapter {
        async fn download(&self, path: &str) -> Result<bytes::Bytes, SyncError> {
            self.downloads.lock().unwrap().push(path.to_string());
            self.files
                .lock()
                .unwrap()
                .get(path)
                .cloned()
                .map(bytes::Bytes::from)
                .ok_or_else(|| SyncError::NotFound {
                    message: path.to_string(),
                })
        }
        async fn upload(&self, path: &str, data: &[u8]) -> Result<(), SyncError> {
            self.put(path, data.to_vec());
            Ok(())
        }
        async fn delete(&self, _: &str) -> Result<(), SyncError> {
            Ok(())
        }
        async fn upload_asset(&self, _: &str, _: Vec<u8>) -> Result<(), SyncError> {
            Ok(())
        }
        async fn download_asset(&self, _: &str) -> Result<bytes::Bytes, SyncError> {
            Err(SyncError::NotFound {
                message: "无".to_string(),
            })
        }
        async fn asset_exists(&self, _: &str) -> Result<bool, SyncError> {
            Ok(false)
        }
        async fn download_with_token(
            &self,
            path: &str,
        ) -> Result<Option<(bytes::Bytes, Option<String>)>, SyncError> {
            // 读清单不记入 downloads（避免"零下载"断言被清单读取干扰）
            Ok(self
                .files
                .lock()
                .unwrap()
                .get(path)
                .cloned()
                .map(|b| (bytes::Bytes::from(b), None)))
        }
        async fn list_assets(&self, _assets_dir: &str) -> Result<Vec<String>, SyncError> {
            Ok(Vec::new())
        }
    }

    const KEY: [u8; 32] = [9u8; 32];

    async fn env() -> (
        SqlitePool,
        SyncCryptoService,
        SyncStateStore,
        tempfile::TempDir,
    ) {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./src/db/migrations")
            .run(&pool)
            .await
            .unwrap();
        let tmp = tempfile::TempDir::new().unwrap();
        let crypto = SyncCryptoService::new(tmp.path());
        crypto.init_with_data_key("pw", &KEY).unwrap();
        let store = SyncStateStore::new(tmp.path());
        (pool, crypto, store, tmp)
    }

    /// 构造「远端含一行 todo_projects」的云端环境
    fn seed_remote(adapter: &MemAdapter, uuid: &str, title: &str, updated_at: i64) -> Manifest {
        let mut manifest = Manifest::empty("dev-2");
        manifest.epoch = 3;

        let items = vec![serde_json::json!({
            "uuid": uuid, "title": title, "is_deleted": 0, "deleted_at": 0,
            "updated_at": updated_at, "version": 1
        })];
        let chunks = split_table_items("todo_projects", items);
        let mut index = TableIndex::default();
        for chunk in &chunks {
            let bytes = chunk.to_payload_bytes().unwrap();
            adapter.put(
                &paths::table_bucket_path("todo_projects", chunk.bucket, 0),
                encrypt_payload(&bytes, &KEY).unwrap(),
            );
            index.chunks.insert(
                chunk.bucket,
                ChunkRef {
                    fp: chunk.fingerprint().unwrap(),
                    count: chunk.items.len() as u64,
                    size: bytes.len() as u64,
                },
            );
        }
        manifest.tables.insert("todo_projects".to_string(), index);

        let payload = encrypt_payload(&serde_json::to_vec(&manifest).unwrap(), &KEY).unwrap();
        adapter.put(paths::MANIFEST_PATH, payload);
        manifest
    }

    /// 代次命名空间：清单 generation > 0 时 pull 必须从 `gen/{g}/tables/...` 取桶
    #[tokio::test]
    async fn pull_reads_buckets_from_manifest_generation_namespace() {
        let (pool, crypto, store, _tmp) = env().await;
        let adapter = MemAdapter::new();
        let mut manifest = Manifest::empty("dev-2");
        manifest.epoch = 4;
        manifest.generation = 4242;
        let items = vec![serde_json::json!({
            "uuid": "remote-gen", "title": "新代次标题", "is_deleted": 0, "deleted_at": 0,
            "updated_at": 100, "version": 1
        })];
        let chunks = split_table_items("todo_projects", items);
        let mut index = TableIndex::default();
        for chunk in &chunks {
            let bytes = chunk.to_payload_bytes().unwrap();
            let gen_path = paths::table_bucket_path("todo_projects", chunk.bucket, 4242);
            assert!(gen_path.starts_with("gen/4242/"));
            adapter.put(&gen_path, encrypt_payload(&bytes, &KEY).unwrap());
            index.chunks.insert(
                chunk.bucket,
                ChunkRef {
                    fp: chunk.fingerprint().unwrap(),
                    count: chunk.items.len() as u64,
                    size: bytes.len() as u64,
                },
            );
        }
        manifest.tables.insert("todo_projects".to_string(), index);
        adapter.put(
            paths::MANIFEST_PATH,
            encrypt_payload(&serde_json::to_vec(&manifest).unwrap(), &KEY).unwrap(),
        );

        let result = pull_all(
            &pool,
            &crypto,
            &store,
            &adapter,
            &NoopProgressSender,
            SyncOrigin::Manual,
        )
        .await
        .unwrap();
        assert!(result.downloaded_chunks >= 1);
        let (title,): (String,) =
            sqlx::query_as("SELECT title FROM todo_projects WHERE uuid='remote-gen'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(title, "新代次标题");
        assert!(
            adapter
                .downloads
                .lock()
                .unwrap()
                .iter()
                .all(|p| !p.starts_with("tables/") && !p.starts_with("tombstones/")),
            "新代次 pull 不得回退读遗留布局路径: {:?}",
            adapter.downloads.lock().unwrap()
        );
    }

    #[tokio::test]
    async fn first_pull_downloads_and_merges() {
        let (pool, crypto, store, _tmp) = env().await;
        let adapter = MemAdapter::new();
        seed_remote(&adapter, "remote-1", "来自他端", 100);

        let result = pull_all(
            &pool,
            &crypto,
            &store,
            &adapter,
            &NoopProgressSender,
            SyncOrigin::Manual,
        )
        .await
        .unwrap();

        assert!(result.downloaded_chunks >= 1);
        let (title,): (String,) =
            sqlx::query_as("SELECT title FROM todo_projects WHERE uuid='remote-1'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(title, "来自他端");

        // 账本已记录远端快照
        let state = store.load().unwrap();
        assert_eq!(state.manifest_epoch, 3);
        assert!(
            state.remote_chunk_fp("todo_projects", 0).is_some() || !state.remote_tables.is_empty()
        );
    }

    /// F42：changed_tables 只回报真正被合并写入的表（无变化轮次为空）
    ///
    /// 前端按此集合精确失效缓存（桌面 `useSyncInvalidation` / 移动端
    /// `invalidateAfterSyncCaches`），替代 `pulled_modules == 0 就整轮不刷`
    /// 的粗判据——那会漏掉「只拉附件」与「桶下载了但合并全 skip」两类轮次。
    #[tokio::test]
    async fn changed_tables_reports_only_written_tables() {
        let (pool, crypto, store, _tmp) = env().await;
        let adapter = MemAdapter::new();
        seed_remote(&adapter, "remote-1", "来自他端", 100);

        let first = pull_all(
            &pool,
            &crypto,
            &store,
            &adapter,
            &NoopProgressSender,
            SyncOrigin::Manual,
        )
        .await
        .unwrap();
        assert_eq!(
            first.changed_tables,
            vec!["todo_projects".to_string()],
            "首次拉取必须回报真正写入的表"
        );

        // epoch 未变 → 快速跳过：没有任何表被写入
        let second = pull_all(
            &pool,
            &crypto,
            &store,
            &adapter,
            &NoopProgressSender,
            SyncOrigin::Manual,
        )
        .await
        .unwrap();
        assert!(
            second.changed_tables.is_empty(),
            "无变化轮次不得回报表变更: {:?}",
            second.changed_tables
        );
    }

    #[tokio::test]
    async fn second_pull_with_same_epoch_downloads_nothing() {
        let (pool, crypto, store, _tmp) = env().await;
        let adapter = MemAdapter::new();
        seed_remote(&adapter, "remote-1", "A", 100);

        pull_all(
            &pool,
            &crypto,
            &store,
            &adapter,
            &NoopProgressSender,
            SyncOrigin::Manual,
        )
        .await
        .unwrap();

        adapter.downloads.lock().unwrap().clear();
        let result = pull_all(
            &pool,
            &crypto,
            &store,
            &adapter,
            &NoopProgressSender,
            SyncOrigin::Manual,
        )
        .await
        .unwrap();

        assert_eq!(result.skipped_modules, 1, "epoch 未变必须跳过");
        assert!(
            adapter.downloads.lock().unwrap().is_empty(),
            "epoch 未变不得产生任何下载"
        );
    }

    #[tokio::test]
    async fn failed_table_keeps_epoch_and_retries_next_round() {
        // 表下载失败时必须记录 failed_modules 且 epoch 不推进——否则下一轮
        // 在「epoch 未变」快速跳过处整轮早退，失败表要等他端改写清单才重试
        let (pool, crypto, store, _tmp) = env().await;
        let adapter = MemAdapter::new();
        let manifest = seed_remote(&adapter, "remote-1", "A", 100);

        // 制造下载失败：清单在、桶对象没了（NotFound）
        adapter
            .files
            .lock()
            .unwrap()
            .retain(|p, _| *p == paths::MANIFEST_PATH);
        let result = pull_all(
            &pool,
            &crypto,
            &store,
            &adapter,
            &NoopProgressSender,
            SyncOrigin::Manual,
        )
        .await
        .unwrap();
        assert_eq!(
            result.failed_modules,
            vec!["todo_projects".to_string()],
            "桶下载失败必须登记 failed_modules"
        );
        let state = store.load().unwrap();
        assert_eq!(
            state.manifest_epoch, 0,
            "有失败表时 epoch 不得推进（清单实际为 {}）",
            manifest.epoch
        );
        assert_eq!(
            state.last_pulled_at, 0,
            "有失败表时 last_pulled_at 不得推进（否则抬高墓碑水位线）"
        );
        assert_eq!(
            state.last_synced_clock_ms, 0,
            "有失败表时冲突基线时钟不得推进"
        );

        // 恢复云端内容后，下一轮不得被快速跳过，必须真正重试该表
        seed_remote(&adapter, "remote-1", "A", 100);
        let retry = pull_all(
            &pool,
            &crypto,
            &store,
            &adapter,
            &NoopProgressSender,
            SyncOrigin::Manual,
        )
        .await
        .unwrap();
        assert!(
            retry.downloaded_chunks >= 1 && retry.failed_modules.is_empty(),
            "下一轮必须重试并成功: {:?}",
            retry
        );
        assert_eq!(store.load().unwrap().manifest_epoch, manifest.epoch);
    }

    #[tokio::test]
    async fn epoch_change_but_same_bucket_fp_downloads_nothing() {
        let (pool, crypto, store, _tmp) = env().await;
        let adapter = MemAdapter::new();
        let mut manifest = seed_remote(&adapter, "remote-1", "A", 100);

        pull_all(
            &pool,
            &crypto,
            &store,
            &adapter,
            &NoopProgressSender,
            SyncOrigin::Manual,
        )
        .await
        .unwrap();

        // 他端只推进了 epoch（例如上传了别的表），本项目桶未变
        manifest.epoch = 5;
        let payload = encrypt_payload(&serde_json::to_vec(&manifest).unwrap(), &KEY).unwrap();
        adapter.put(paths::MANIFEST_PATH, payload);

        adapter.downloads.lock().unwrap().clear();
        let result = pull_all(
            &pool,
            &crypto,
            &store,
            &adapter,
            &NoopProgressSender,
            SyncOrigin::Manual,
        )
        .await
        .unwrap();

        assert_eq!(result.downloaded_chunks, 0, "桶指纹未变不得下载");
        assert!(result.skipped_chunks >= 1);
    }

    #[tokio::test]
    async fn missing_manifest_is_noop() {
        let (pool, crypto, store, _tmp) = env().await;
        let adapter = MemAdapter::new();

        let result = pull_all(
            &pool,
            &crypto,
            &store,
            &adapter,
            &NoopProgressSender,
            SyncOrigin::Manual,
        )
        .await
        .unwrap();
        assert_eq!(result.pulled_modules, 0);
        assert_eq!(result.skipped_modules, 1);
    }

    /// 2026-11-10：**从未成功同步过**的新设备解不开清单 → 判为密码错误
    ///
    /// 测试场景「移动2 输错同步密码」必须报 wrong_password 语义。旧实现一律返回
    /// KeyMismatch（跳恢复页、引导「以本机为准覆盖云端」），会把云端正确数据删掉。
    #[tokio::test]
    async fn first_sync_with_wrong_password_reports_password_category() {
        let (pool, crypto, store, _tmp) = env().await;
        let adapter = MemAdapter::new();
        let manifest = Manifest::empty("dev-2");
        // 用另一把 Key 加密清单，模拟「本机密码派生的 Key ≠ 云端 Key」
        adapter.put(
            paths::MANIFEST_PATH,
            encrypt_payload(&serde_json::to_vec(&manifest).unwrap(), &[7u8; 32]).unwrap(),
        );

        let err = pull_all(
            &pool,
            &crypto,
            &store,
            &adapter,
            &NoopProgressSender,
            SyncOrigin::Manual,
        )
        .await
        .unwrap_err();
        assert_eq!(
            err.category_tag(),
            "password",
            "新设备首次同步错密必须归 password（跳解锁页），实得: {err}"
        );
        assert!(!err.is_key_mismatch_error());
        assert!(err.to_string().contains("同步密码"));
    }

    /// 已同步过的设备解不开清单 → 仍是 KeyMismatch（走恢复页）
    ///
    /// 这类场景是「云端被别的设备 rekey / 本机数据过期」，重输密码无效。
    #[tokio::test]
    async fn previously_synced_device_keeps_key_mismatch_category() {
        let (pool, crypto, store, _tmp) = env().await;
        let mut state = store.load().unwrap();
        state.manifest_epoch = 5;
        state.last_pulled_at = 1;
        store.save(&state).unwrap();

        let adapter = MemAdapter::new();
        let mut manifest = Manifest::empty("dev-2");
        manifest.epoch = 6;
        adapter.put(
            paths::MANIFEST_PATH,
            encrypt_payload(&serde_json::to_vec(&manifest).unwrap(), &[7u8; 32]).unwrap(),
        );

        let err = pull_all(
            &pool,
            &crypto,
            &store,
            &adapter,
            &NoopProgressSender,
            SyncOrigin::Manual,
        )
        .await
        .unwrap_err();
        assert_eq!(err.category_tag(), "key_mismatch", "实得: {err}");
    }

    #[tokio::test]
    async fn tombstone_bucket_propagates_delete() {
        let (pool, crypto, store, _tmp) = env().await;
        // 本地先有一行
        sqlx::query(
            "INSERT INTO todo_projects (uuid, title, is_deleted, deleted_at, created_at, updated_at, version)
             VALUES ('victim','V',0,0,1,50,1)",
        )
        .execute(&pool)
        .await
        .unwrap();

        let adapter = MemAdapter::new();
        let mut manifest = Manifest::empty("dev-2");
        manifest.epoch = 7;
        // 远端墓碑：删除时间 100 > 本地更新时间 50 → 删除胜出
        let tombstones = vec![TombstoneEntry::new("victim".to_string(), 100)];
        let bucket = crate::cloud_sync::db_loader::local_month_key(100);
        let payload = TombstoneBucketPayload {
            table: "todo_projects".to_string(),
            bucket: bucket.clone(),
            tombstones: tombstones.clone(),
        };
        let bytes = serde_json::to_vec(&payload).unwrap();
        adapter.put(
            &paths::tombstone_bucket_path("todo_projects", &bucket, 0),
            encrypt_payload(&bytes, &KEY).unwrap(),
        );
        let fp = crate::cloud_sync::compute_fingerprint(
            &tombstones
                .iter()
                .map(|t| serde_json::json!({"uuid": t.uuid, "deleted_at": t.deleted_at}))
                .collect::<Vec<_>>(),
        )
        .unwrap();
        manifest.tombstones.insert(
            "todo_projects".to_string(),
            crate::cloud_sync::meta::TombstoneIndex {
                buckets: std::collections::BTreeMap::from([(
                    bucket.clone(),
                    crate::cloud_sync::meta::TombstoneBucketRef {
                        fp,
                        count: 1,
                        max_deleted_at: 100,
                    },
                )]),
            },
        );
        let mbytes = encrypt_payload(&serde_json::to_vec(&manifest).unwrap(), &KEY).unwrap();
        adapter.put(paths::MANIFEST_PATH, mbytes);

        pull_all(
            &pool,
            &crypto,
            &store,
            &adapter,
            &NoopProgressSender,
            SyncOrigin::Manual,
        )
        .await
        .unwrap();

        let (is_deleted, deleted_at): (i64, i64) =
            sqlx::query_as("SELECT is_deleted, deleted_at FROM todo_projects WHERE uuid='victim'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(is_deleted, 1, "远端墓碑必须传播为本地软删");
        assert_eq!(deleted_at, 100, "删除时间必须保留原始值");
    }

    /// **P0 回归（2026-11-10）**：空库首次全量 pull 必须把带整行快照的墓碑物化
    ///
    /// 端到端测试实测：源端 799 条软删任务只以墓碑传播，空库 pull 后对端整行缺失
    /// （行数 40,000 vs 39,201、回收站 799 vs 0）。修复后 pull 用墓碑载荷建软删行。
    #[tokio::test]
    async fn tombstone_bucket_materializes_row_on_empty_db() {
        let (pool, crypto, store, _tmp) = env().await;
        let adapter = MemAdapter::new();

        let mut manifest = Manifest::empty("dev-2");
        manifest.epoch = 9;
        let payload = serde_json::json!({
            "uuid": "deleted-on-a", "title": "A 端已删项目", "hex_color": "#EF4444",
            "sort_order": 7, "is_archived": 0, "is_deleted": 1,
            "deleted_at": 170, "created_at": 10, "updated_at": 170, "version": 3
        });
        let tombstones = vec![TombstoneEntry::with_payload(
            "deleted-on-a".to_string(),
            170,
            payload,
        )];
        let bucket = crate::cloud_sync::db_loader::local_month_key(170);
        let body = TombstoneBucketPayload {
            table: "todo_projects".to_string(),
            bucket: bucket.clone(),
            tombstones: tombstones.clone(),
        };
        adapter.put(
            &paths::tombstone_bucket_path("todo_projects", &bucket, 0),
            encrypt_payload(&serde_json::to_vec(&body).unwrap(), &KEY).unwrap(),
        );
        let fp = crate::cloud_sync::compute_fingerprint(
            &tombstones
                .iter()
                .map(|t| serde_json::json!({"uuid": t.uuid, "deleted_at": t.deleted_at}))
                .collect::<Vec<_>>(),
        )
        .unwrap();
        manifest.tombstones.insert(
            "todo_projects".to_string(),
            crate::cloud_sync::meta::TombstoneIndex {
                buckets: std::collections::BTreeMap::from([(
                    bucket,
                    crate::cloud_sync::meta::TombstoneBucketRef {
                        fp,
                        count: 1,
                        max_deleted_at: 170,
                    },
                )]),
            },
        );
        adapter.put(
            paths::MANIFEST_PATH,
            encrypt_payload(&serde_json::to_vec(&manifest).unwrap(), &KEY).unwrap(),
        );

        let result = pull_all(
            &pool,
            &crypto,
            &store,
            &adapter,
            &NoopProgressSender,
            SyncOrigin::Manual,
        )
        .await
        .unwrap();

        assert_eq!(result.downloaded_tombstones, 1);
        assert!(
            result.changed_tables.contains(&"todo_projects".to_string()),
            "物化墓碑行必须回报表变更: {:?}",
            result.changed_tables
        );
        let (is_deleted, deleted_at, title): (i64, i64, String) = sqlx::query_as(
            "SELECT is_deleted, deleted_at, title FROM todo_projects WHERE uuid='deleted-on-a'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(is_deleted, 1, "空库必须得到软删行而不是整行缺失");
        assert_eq!(deleted_at, 170);
        assert_eq!(title, "A 端已删项目", "墓碑载荷字段要原样落地");
    }

    /// F86：行级合并失败必须同时登记 `failed_modules`
    ///
    /// merge 的行级失败（记录不是 JSON 对象 / 缺 uuid / 单条 UPDATE 失败 /
    /// 冲突副本留档失败）只进 `merge.errors` 而**不**返回 Err。旧缺口就在
    /// 这里：它既进了 errors，又没进 `failed_modules`——而后者同时守着两条
    /// 防线：
    ///
    /// 1. push 侧「跳过本表、防陈旧快照覆盖云端」（P0-6）：远端更新的 UPDATE
    ///    失败 → 该行本地仍是旧版本 → 该表不在 failed_modules → push 照常跑
    ///    → 整桶上传 → 云端新版本被旧行覆盖；
    /// 2. pull 侧「回滚桶指纹 + epoch 不推进」强制重试：行级失败不登记 →
    ///    桶指纹被记成已消费 → 下轮 `remote_chunk_fp == chunk.fp` 命中跳过
    ///    → 那批坏记录永远不会被重新拉取（静默空洞，无重试）。
    ///
    /// 用「非 JSON 对象记录」做注入点：merge 记一行 error 并跳过该行，
    /// 但整表仍返回 Ok——正是旧缺口能藏身的形态。
    #[tokio::test]
    async fn row_level_merge_failure_marks_table_as_failed() {
        use std::collections::BTreeMap;

        let (pool, crypto, store, _tmp) = env().await;
        let adapter = MemAdapter::new();

        // 远端分桶塞一条「不是 JSON 对象」的记录
        let mut manifest = Manifest::empty("dev-2");
        manifest.epoch = 3;
        let payload = ChunkPayload {
            table: "todo_projects".to_string(),
            bucket: 0,
            items: vec![serde_json::json!("not-an-object")],
        };
        let bytes = serde_json::to_vec(&payload).unwrap();
        adapter.put(
            &paths::table_bucket_path("todo_projects", 0, 0),
            encrypt_payload(&bytes, &KEY).unwrap(),
        );
        manifest.tables.insert(
            "todo_projects".to_string(),
            TableIndex {
                chunks: BTreeMap::from([(
                    0,
                    ChunkRef {
                        fp: "fp-bad-row".to_string(),
                        count: 1,
                        size: bytes.len() as u64,
                    },
                )]),
            },
        );
        let mbytes = encrypt_payload(&serde_json::to_vec(&manifest).unwrap(), &KEY).unwrap();
        adapter.put(paths::MANIFEST_PATH, mbytes);

        let result = pull_all(
            &pool,
            &crypto,
            &store,
            &adapter,
            &NoopProgressSender,
            SyncOrigin::Manual,
        )
        .await
        .unwrap();

        assert!(
            !result.errors.is_empty(),
            "行级失败必须留在 errors 里可观测: {:?}",
            result.errors
        );
        assert!(
            result.failed_modules.contains(&"todo_projects".to_string()),
            "行级失败必须同时登记 failed_modules，否则 push 会拿未更新的陈旧行覆盖云端；\
             实得 failed_modules={:?}",
            result.failed_modules
        );
    }

    /// F47：pull 的表遍历必须是「父先子后」，否则子行外键无父可解析
    #[test]
    fn table_traversal_is_parent_before_child() {
        // 输入刻意用字典序（BTreeSet 的实际产出），并预置一条未登记表
        let dict: std::collections::BTreeSet<String> = [
            "todo_task_attachments",
            "todo_tasks",
            "todo_subtasks",
            "todo_projects",
            "unregistered_table",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        assert!(
            dict.iter()
                .position(|t| t == "todo_task_attachments")
                .unwrap()
                < dict.iter().position(|t| t == "todo_tasks").unwrap(),
            "夹具须复现「字典序把附件表排在任务表之前」这一前提"
        );
        let ordered = tables_in_dependency_order(dict.iter());
        assert_eq!(
            ordered,
            vec![
                "todo_projects",
                "todo_tasks",
                "todo_subtasks",
                "todo_task_attachments",
                "unregistered_table",
            ],
            "依赖序：注册表声明顺序优先，未登记表殿后"
        );
    }
}
