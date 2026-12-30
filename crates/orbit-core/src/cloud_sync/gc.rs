//! gc — 墓碑水位线回收与孤儿分桶清理
//!
//! ## 为什么需要回收
//! 删除语义靠墓碑传播：一条记录删除后，只要还有设备没看到该墓碑，它就不能
//! 被丢弃（否则该设备会把删除当"本地有、远端无"而复活记录）。墓碑因此不能
//! 无限期保留，也不能随意删除——需要一个**安全水位线**。
//!
//! ## 水位线口径
//! [`Manifest::tombstone_watermark`] = 所有登记设备检查点
//! （`last_synced_at`）的最小值，且**设备数 < 2 时返回 0（不回收）**。
//! 早于该时刻删除的墓碑，可以确定已被全部设备同步过，删除不会导致复活。
//!
//! ## 顺序约束（重要）
//! 必须先「上传剔除过期条目的新清单」，再「删除云端墓碑对象」：
//! 反过来会出现「对象已删但清单仍引用」→ 其他设备 pull 时 404 失败。
//! 中途失败只会留下孤儿对象（无清单引用，不影响正确性），由下一轮回收。
//!
//! ## 孤儿分桶
//! 数据分桶对象不随行删除而消失（push 只增不删索引条目）。孤儿对象不参与
//! 清单索引 → 不会被 pull 读到，仅占存储。回收判据（T1.3）：
//!
//! 1. 云端存在 `tables/{table}/{bucket}.orsync`，但当前清单的该表索引里没有
//!    这个桶（清单是唯一真相源，无引用即不可达）；
//! 2. 对象 mtime 早于 `min_age_secs`（默认 24h）——防删其他设备刚上传、清单
//!    尚未落定的新桶；
//! 3. `last_modified <= 0`（服务端不提供时间）一律跳过：宁可漏收，不误删。
//!
//! 顺序约束同墓碑回收：必须在清单落定之后执行。扫描是只读的，删除复用
//! [`delete_orphan_chunks`]，单个失败只记 `errors` 不中断。

use crate::cloud_sync::chunk::TABLE_BUCKET_COUNT;
use crate::cloud_sync::error::CloudSyncError;
use crate::cloud_sync::meta::Manifest;
use crate::cloud_sync::paths;
use crate::sync_adapters::traits::SyncAdapter;

/// 回收结果
#[derive(Debug, Clone, Default)]
pub struct GcResult {
    /// 本机水箱线（0 = 未满足回收条件，未做任何删除）
    pub watermark: i64,
    /// 从清单剔除并尝试删除的墓碑分桶数
    pub deleted_buckets: u32,
    /// 删除失败的对象（已从清单剔除，留孤儿的可容忍失败）
    pub errors: Vec<String>,
}

/// 剔除清单中早于水位线的墓碑分桶（纯函数 + 就地修改）
///
/// 返回被剔除的 `(表名, 桶键)` 列表；水位线为 0（设备数不足）时不改动清单。
/// **只修改内存中的清单**，不影响云端对象——调用方须在上传新清单成功后再调用
/// [`delete_expired_buckets`] 删除对象。
///
/// `already_known` 传**本轮 push 之前**的远端清单（F52）：只有当某个墓碑分桶
/// 在上一版清单里就已经存在时，才允许被水位线剔除。本轮刚新建/刚上传的墓碑
/// 在任何设备上都还没有机会被 pull 到——若不豁免，一台离线较久的设备刚推上来
/// 的旧墓碑会在同一轮被剔除并删对象，对端永久看不到这次删除而复活记录。
pub fn prune_expired_tombstones(
    manifest: &mut Manifest,
    already_known: &Manifest,
) -> Vec<(String, String)> {
    let watermark = manifest.tombstone_watermark();
    if watermark <= 0 {
        return Vec::new();
    }
    let watermark_month = crate::cloud_sync::db_loader::local_month_key(watermark);
    let expired = collect_expired_from_original(manifest, already_known, &watermark_month);
    for (table, bucket) in &expired {
        if let Some(index) = manifest.tombstones.get_mut(table) {
            index.buckets.remove(bucket);
        }
    }
    expired
}

/// 收集水位线之前的墓碑分桶（在 prune 之前调用语义更清晰）
///
/// 两条判据同时满足才可回收：① 桶键月份早于水位线月份；② 该桶在上一版清单里
/// 已存在（本轮新建的豁免，见 [`prune_expired_tombstones`]）。
fn collect_expired_from_original(
    manifest: &Manifest,
    already_known: &Manifest,
    watermark_month: &str,
) -> Vec<(String, String)> {
    manifest
        .tombstones
        .iter()
        .flat_map(|(table, index)| {
            let known = already_known.tombstone_index(table);
            index
                .buckets
                .keys()
                .filter(|b| {
                    b.as_str() < watermark_month
                        && known.is_some_and(|k| k.buckets.contains_key(b.as_str()))
                })
                .map(|b| (table.clone(), b.clone()))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// 删除云端墓碑分桶对象（尽力而为：单个失败只记 errors，不中断）
///
/// 调用时机：**新清单上传成功之后**（见模块级顺序约束）。
/// `generation` 是这些墓碑桶所属代次（与上传它们的清单一致）。
pub async fn delete_expired_buckets(
    adapter: &dyn SyncAdapter,
    buckets: &[(String, String)],
    generation: u64,
) -> GcResult {
    let mut result = GcResult::default();
    for (table, bucket) in buckets {
        let path = paths::tombstone_bucket_path(table, bucket, generation);
        match adapter.delete(&path).await {
            Ok(()) => result.deleted_buckets += 1,
            Err(e) if e.is_not_found() => result.deleted_buckets += 1,
            Err(e) => result.errors.push(format!("删除 {path} 失败: {e}")),
        }
    }
    result
}

/// 删除已从清单剔除的数据分桶对象（N39 空桶收口；尽力而为，口径同上）
///
/// 与墓碑回收同一模式、同一顺序约束：调用时机必须是**新清单上传成功之后**——
/// 此时清单已不再引用这些桶，删除对象不会有设备读到「清单引用但对象不存在」。
/// 剔除判据在 `push::bucket_fully_deleted_locally`（逐行核对，不是行数比对）。
pub async fn delete_orphan_chunks(
    adapter: &dyn SyncAdapter,
    chunks: &[(String, u32)],
    generation: u64,
) -> GcResult {
    let mut result = GcResult::default();
    for (table, bucket) in chunks {
        let path = paths::table_bucket_path(table, *bucket, generation);
        match adapter.delete(&path).await {
            Ok(()) => result.deleted_buckets += 1,
            Err(e) if e.is_not_found() => result.deleted_buckets += 1,
            Err(e) => result.errors.push(format!("删除 {path} 失败: {e}")),
        }
    }
    result
}

/// 从列举条目名解析桶号（兼容 WebDAV 的 basename 与 S3 的完整 key）
fn parse_bucket_name(name: &str) -> Option<u32> {
    let base = name.rsplit('/').next().unwrap_or(name);
    base.strip_suffix(".orsync")?.parse::<u32>().ok()
}

/// 扫描云端孤儿数据分桶（只读，不删除）
///
/// 遍历每张可同步表在当前代次下的目录，返回「清单无引用 + 对象足够旧」
/// 的 `(表名, 桶号)`。`now_secs` 由调用方传入（便于测试固定时钟）。
pub async fn scan_orphan_chunks(
    adapter: &dyn SyncAdapter,
    manifest: &Manifest,
    min_age_secs: i64,
    now_secs: i64,
) -> Result<Vec<(String, u32)>, CloudSyncError> {
    let mut orphans = Vec::new();
    for table in crate::db::sync_registry::SYNCABLE_TABLES {
        let prefix = match paths::generation_prefix(manifest.generation) {
            Some(prefix) => format!("{prefix}/{}/{table}", paths::TABLES_DIR),
            None => format!("{}/{table}", paths::TABLES_DIR),
        };
        let listed = match adapter.list_all_files(&prefix).await {
            Ok(files) => files,
            // 表目录不存在 = 该表从未上传过，没有孤儿
            Err(e) if e.is_not_found() => continue,
            Err(e) => {
                return Err(CloudSyncError::Adapter {
                    message: format!("列举 {prefix} 失败: {e}"),
                });
            }
        };
        let referenced = manifest.tables.get(*table).map(|idx| &idx.chunks);
        for file in listed {
            let Some(bucket) = parse_bucket_name(&file.name) else {
                continue;
            };
            if bucket >= TABLE_BUCKET_COUNT {
                continue;
            }
            if referenced.is_some_and(|chunks| chunks.contains_key(&bucket)) {
                continue;
            }
            // 时间不可信（服务端未回 mtime）或对象太新：留给下一轮
            if file.last_modified <= 0 || now_secs.saturating_sub(file.last_modified) < min_age_secs
            {
                continue;
            }
            orphans.push((table.to_string(), bucket));
        }
    }
    Ok(orphans)
}

/// 扫描并删除孤儿分桶（调用方须在清单落定后执行）
///
/// `min_age_secs` 建议 24h；返回的 `deleted_buckets` 是删除成功（含原本不存在）
/// 的对象数，`errors` 是失败明细。
pub async fn collect_and_delete_orphan_chunks(
    adapter: &dyn SyncAdapter,
    manifest: &Manifest,
    min_age_secs: i64,
) -> Result<GcResult, CloudSyncError> {
    let now = chrono::Utc::now().timestamp();
    let orphans = scan_orphan_chunks(adapter, manifest, min_age_secs, now).await?;
    Ok(delete_orphan_chunks(adapter, &orphans, manifest.generation).await)
}

/// 列出 rekey 开始前已存在的旧代次/遗留布局对象路径（只列路径，不读内容）
///
/// 用于「新代次清单 CAS 切换成功后再清理旧代次」：快照必须在写新代次**之前**
/// 采集，这样并发另一台的 rekey 在快照之后新建的代次不会被本机误删。
/// 列举失败只记日志并跳过对应前缀——清理是卫生收尾，不得阻断 rekey。
pub async fn collect_rekey_old_object_paths(
    adapter: &dyn SyncAdapter,
    keep_generation: u64,
) -> Vec<String> {
    let keep_prefix = paths::generation_prefix(keep_generation)
        .map(|prefix| format!("{prefix}/"))
        .unwrap_or_default();
    let mut paths = Vec::new();
    for prefix in [
        paths::GENERATIONS_DIR,
        paths::TABLES_DIR,
        paths::TOMBSTONES_DIR,
    ] {
        let listed = match adapter.list_all_files(prefix).await {
            Ok(files) => files,
            Err(e) if e.is_not_found() => continue,
            Err(e) => {
                log::warn!("[rekey] 列举旧对象前缀 {prefix} 失败（跳过该前缀清理）: {e}");
                continue;
            }
        };
        for file in listed {
            if !file.name.ends_with(paths::SYNC_EXTENSION) {
                continue;
            }
            let full = format!("{prefix}/{}", file.name);
            if prefix == paths::GENERATIONS_DIR && full.starts_with(&keep_prefix) {
                continue;
            }
            paths.push(full);
        }
    }
    paths.sort();
    paths.dedup();
    paths
}

/// 删除 rekey 切换清单后遗留的旧代次对象（尽力而为，单对象失败只记 errors）
pub async fn delete_rekey_old_objects(adapter: &dyn SyncAdapter, paths: &[String]) -> GcResult {
    let mut result = GcResult::default();
    for path in paths {
        match adapter.delete(path).await {
            Ok(()) => result.deleted_buckets += 1,
            Err(e) if e.is_not_found() => result.deleted_buckets += 1,
            Err(e) => result
                .errors
                .push(format!("删除旧代次对象 {path} 失败: {e}")),
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud_sync::meta::{TombstoneBucketRef, TombstoneIndex};
    use std::collections::BTreeMap;

    fn manifest_with_tombstones(buckets: &[&str], devices: &[(&str, i64)]) -> Manifest {
        let mut m = Manifest::empty("dev-1");
        for (id, ts) in devices {
            m.touch_device(id, *ts, *ts);
        }
        m.tombstones.insert(
            "todo_tasks".to_string(),
            TombstoneIndex {
                buckets: buckets
                    .iter()
                    .map(|b| {
                        (
                            b.to_string(),
                            TombstoneBucketRef {
                                fp: format!("fp-{b}"),
                                count: 1,
                                max_deleted_at: 0,
                            },
                        )
                    })
                    .collect::<BTreeMap<_, _>>(),
            },
        );
        m
    }

    #[test]
    fn no_prune_when_single_device() {
        let mut m =
            manifest_with_tombstones(&["2020-01", "2026-09"], &[("dev-1", 1_700_000_000_000)]);
        let known = m.clone();
        let expired = prune_expired_tombstones(&mut m, &known);
        assert!(expired.is_empty(), "单设备不得回收墓碑");
        assert_eq!(m.tombstones["todo_tasks"].buckets.len(), 2);
    }

    #[test]
    fn prune_removes_buckets_before_watermark_month() {
        // 设备水位线 = 2026-06（最小值），则 2026-05 及更早可回收
        let mut m = manifest_with_tombstones(
            &["2020-01", "2026-05", "2026-06", "2026-09"],
            &[("dev-1", 1_800_000_000_000), ("dev-2", 1_750_000_000_000)],
        );
        let watermark = m.tombstone_watermark();
        let expected_month = crate::cloud_sync::db_loader::local_month_key(watermark);
        // 这些桶在上一版清单里就已存在（正常多轮演进形态）
        let known = m.clone();

        let expired = prune_expired_tombstones(&mut m, &known);
        assert!(!expired.is_empty(), "水位线前应有可回收分桶");
        assert!(
            expired
                .iter()
                .all(|(_, b)| b.as_str() < expected_month.as_str())
        );
        assert!(
            m.tombstones["todo_tasks"]
                .buckets
                .keys()
                .all(|b| b.as_str() >= expected_month.as_str())
        );
    }

    #[test]
    fn same_month_bucket_is_not_pruned() {
        // 同月墓碑保守不删（水位线为月初无法区分月内先后）
        let ts = 1_789_473_600_000i64; // 2026-09
        let month = crate::cloud_sync::db_loader::local_month_key(ts);
        let mut m = manifest_with_tombstones(&[month.as_str()], &[("d1", ts), ("d2", ts)]);
        let known = m.clone();
        let expired = prune_expired_tombstones(&mut m, &known);
        assert!(expired.is_empty(), "同月分桶必须保留");
    }

    /// F52：本轮**新建/新上传**的墓碑分桶不得当轮回收
    ///
    /// 场景：一台离线一个多月的设备刚把「上个月的删除」推上来，若当轮就按水位线
    /// 剔除并删对象，其他设备永远看不到这次删除 → 复活。
    #[test]
    fn bucket_added_this_round_is_not_pruned() {
        let mut m = manifest_with_tombstones(
            &["2026-01"],
            &[("d1", 1_800_000_000_000), ("d2", 1_800_000_000_000)],
        );
        // 上一版清单里没有该表任何墓碑桶（= 本轮新增）
        let mut known = Manifest::empty("d1");
        known.touch_device("d1", 1_800_000_000_000, 1_800_000_000_000);
        known.touch_device("d2", 1_800_000_000_000, 1_800_000_000_000);

        assert!(prune_expired_tombstones(&mut m, &known).is_empty());
        assert!(
            m.tombstones["todo_tasks"].buckets.contains_key("2026-01"),
            "本轮新增的墓碑桶必须保留，等下轮水位线判定"
        );

        // 下一轮（已在上一版清单里）才允许回收
        let known = m.clone();
        let expired = prune_expired_tombstones(&mut m, &known);
        assert_eq!(
            expired,
            vec![("todo_tasks".to_string(), "2026-01".to_string())]
        );
        assert!(m.tombstones["todo_tasks"].buckets.is_empty());
    }
}
