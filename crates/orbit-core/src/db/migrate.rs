//! migrate — 数据库加密态迁移
//!
//! 提供加密数据库 → 明文数据库的迁移能力（用于清除主密码场景）。
//! 使用 SQLCipher 的 sqlcipher_export() SQL 函数原子性导出。

use std::path::Path;

use sqlx::SqlitePool;

use crate::error::{CoreError, CoreResult};

/// 将加密数据库导出为明文数据库
///
/// 流程：
/// 1. PRAGMA wal_checkpoint(FULL) 确保 WAL 数据刷入主数据库
/// 2. ATTACH 明文临时数据库
/// 3. sqlcipher_export('plain') 导出全部表结构 + 数据
/// 4. DETACH 明文数据库
/// 5. 关闭当前 pool（调用方负责后续操作）
///
/// 调用方在调用本函数后应：
/// - 关闭当前 pool
/// - 用明文临时文件替换原数据库文件（finalize_migration）
/// - 以明文模式重新打开数据库
pub async fn migrate_to_plaintext(pool: &SqlitePool, db_path: &Path) -> CoreResult<()> {
    // 临时明文文件路径
    let tmp_path = db_path.with_extension("db.plain_tmp");

    // 若临时文件已存在则先删除（避免 ATTACH 冲突）
    if tmp_path.exists() {
        std::fs::remove_file(&tmp_path)?;
    }

    // ATTACH 是**连接级**状态：池里多次 execute 可能落到不同连接，EXPORT
    // 会报 `unknown database plain`（2026-12-05 主密码启用链路实测）。整段
    // 迁移必须在同一连接上完成。
    let mut conn = pool.acquire().await?;

    // 1. WAL checkpoint 确保数据完整
    sqlx::query("PRAGMA wal_checkpoint(FULL)")
        .execute(&mut *conn)
        .await?;

    // 2-4. ATTACH + sqlcipher_export + DETACH
    let tmp_path_str = tmp_path
        .to_str()
        .ok_or_else(|| CoreError::Other("临时文件路径包含非 UTF-8 字符".to_string()))?;

    // 路径进 SQL 字面量：单引号必须成对转义（`pool.rs` 注入 key 处已按同一
    // 口径处理）。路径来自应用数据目录，正常不含引号，但含引号时这里是语法错
    // /注入面——而这条路径服务于「清除主密码」，失败会留下半成品明文副本。
    let tmp_path_sql = tmp_path_str.replace('\'', "''");
    let attach_sql = format!("ATTACH DATABASE '{tmp_path_sql}' AS plain KEY ''");
    sqlx::query(&attach_sql).execute(&mut *conn).await?;

    // sqlcipher_export 是 SQLCipher 内置函数，导出全部表结构 + 数据到指定数据库
    let result = sqlx::query("SELECT sqlcipher_export('plain')")
        .execute(&mut *conn)
        .await;

    // 无论成功失败都尝试 DETACH
    let _ = sqlx::query("DETACH DATABASE plain")
        .execute(&mut *conn)
        .await;
    drop(conn);

    // F80（2026-10-01 第六轮）：导出失败必须清掉半成品 tmp——plain_tmp 是
    // **整库明文副本**，残留在磁盘上等于加密库旁边躺一分明文。成功路径由
    // finalize_migration rename 消费，不受影响。
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(e.into());
    }

    Ok(())
}

/// 完成迁移后的文件替换
///
/// 在 migrate_to_plaintext / migrate_to_encrypted 成功且 pool.close() 完成后调用：
/// 1. 用临时文件替换原数据库文件
/// 2. 删除旧的 -wal/-shm 文件
/// 3. 删除临时文件（已 rename 则无需删除）
pub fn finalize_migration(db_path: &Path) -> CoreResult<()> {
    let tmp_path = db_path.with_extension("db.plain_tmp");

    if !tmp_path.exists() {
        return Err(CoreError::Other(format!(
            "明文临时文件不存在: {:?}",
            tmp_path
        )));
    }

    replace_db_file(&tmp_path, db_path)
}

/// 将明文数据库导出为加密数据库（设置主密码场景）
///
/// 与 migrate_to_plaintext 对称：
/// 1. PRAGMA wal_checkpoint(FULL) 确保 WAL 数据刷入主数据库
/// 2. ATTACH 加密临时数据库（KEY = x'<hex>'，SQLCipher hex key 格式）
/// 3. sqlcipher_export('enc') 导出全部表结构 + 数据（自动加密写入）
/// 4. DETACH 加密数据库
///
/// 调用方在调用本函数后应：
/// - 关闭当前 pool
/// - 用临时文件替换原数据库文件（finalize_encrypted_migration）
/// - 以加密模式重新打开数据库（PRAGMA key = x'<hex>'）
pub async fn migrate_to_encrypted(
    pool: &SqlitePool,
    db_path: &Path,
    db_key_hex: &str,
) -> CoreResult<()> {
    let tmp_path = db_path.with_extension("db.enc_tmp");

    if tmp_path.exists() {
        std::fs::remove_file(&tmp_path)?;
    }

    // 同 migrate_to_plaintext：ATTACH 是连接级状态，整段必须固定在一个连接。
    let mut conn = pool.acquire().await?;

    // 1. WAL checkpoint 确保数据完整
    sqlx::query("PRAGMA wal_checkpoint(FULL)")
        .execute(&mut *conn)
        .await?;

    let tmp_path_str = tmp_path
        .to_str()
        .ok_or_else(|| CoreError::Other("临时文件路径包含非 UTF-8 字符".to_string()))?;

    // hex 格式 key → SQLCipher 的 x'...' 格式（key 只含 hex，路径同 plain 侧转义）
    let tmp_path_sql = tmp_path_str.replace('\'', "''");
    let attach_sql = format!("ATTACH DATABASE '{tmp_path_sql}' AS enc KEY \"x'{db_key_hex}'\"");
    sqlx::query(&attach_sql).execute(&mut *conn).await?;

    let result = sqlx::query("SELECT sqlcipher_export('enc')")
        .execute(&mut *conn)
        .await;

    let _ = sqlx::query("DETACH DATABASE enc").execute(&mut *conn).await;
    drop(conn);

    // F80：同 plain_tmp——失败清理半成品 enc_tmp（不留可被 ATTACH 冲突的旧文件）
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(e.into());
    }

    Ok(())
}

/// 完成加密迁移后的文件替换（配合 migrate_to_encrypted 使用）
pub fn finalize_encrypted_migration(db_path: &Path) -> CoreResult<()> {
    let tmp_path = db_path.with_extension("db.enc_tmp");

    if !tmp_path.exists() {
        return Err(CoreError::Other(format!(
            "加密临时文件不存在: {:?}",
            tmp_path
        )));
    }

    replace_db_file(&tmp_path, db_path)
}

/// 清扫上次迁移崩溃遗留的临时库文件（启动时在打开数据库之前调用）
///
/// `migrate_to_plaintext` 成功导出后到 `finalize_migration` 完成 rename 前，
/// 进程一旦崩溃，`*.db.plain_tmp` 就是一份**整库明文副本**长期留在磁盘上
/// （F80 只清理了导出失败路径）。正常迁移流程此时已完成 rename，故这里
/// 无条件删除两个固定后缀不会误伤进行中的迁移；enc_tmp 是半成品，一并清除。
pub fn cleanup_orphan_migration_tmp(db_path: &Path) -> CoreResult<()> {
    for suffix in ["db.plain_tmp", "db.enc_tmp"] {
        let path = db_path.with_extension(suffix);
        if path.exists() {
            std::fs::remove_file(&path)?;
            log::warn!("[db] 已清除上次迁移遗留的临时库文件: {:?}", path);
        }
    }
    Ok(())
}

/// 公共替换逻辑：移除旧 WAL/SHM 后用临时文件原子替换主库文件
fn replace_db_file(tmp_path: &Path, db_path: &Path) -> CoreResult<()> {
    // 删除旧的 -wal/-shm 文件（与旧主库配套的 WAL 不适用于新文件）
    // -wal/-shm 句柄可能比主库晚一步释放（sqlx close 返回后 Windows 仍可能
    // 短暂持有），删除同样需要重试；任何一侧失败都不能继续 rename，否则
    // 旧 WAL 会被新库误用。
    for path in [
        db_path.with_extension("db-wal"),
        db_path.with_extension("db-shm"),
    ] {
        remove_with_retry(&path, 100)?;
    }

    // Windows 上 `pool.close()` 返回后，杀毒/索引器或尚未回收的句柄仍可能
    // 短暂占用目标文件，rename 报 sharing violation（os error 32）。迁移是
    // 低频破坏性操作，重试 5s 比让用户看到「另一个程序正在使用此文件」更好；
    // 超时仍失败则原文件保持不动，调用方提示重启重试。
    let mut last_error = None;
    for _ in 0..100 {
        match std::fs::rename(tmp_path, db_path) {
            Ok(()) => return Ok(()),
            Err(error) => {
                last_error = Some(error);
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
    }
    Err(last_error
        .map(Into::into)
        .unwrap_or_else(|| CoreError::Other("数据库文件替换失败".to_string())))
}

/// 删除文件并对 Windows sharing violation 做短暂重试（50ms × attempts）。
fn remove_with_retry(path: &Path, attempts: usize) -> CoreResult<()> {
    if !path.exists() {
        return Ok(());
    }
    let mut last_error = None;
    for _ in 0..attempts {
        match std::fs::remove_file(path) {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => {
                last_error = Some(error);
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
    }
    Err(last_error
        .map(Into::into)
        .unwrap_or_else(|| CoreError::Other(format!("无法删除文件: {}", path.display()))))
}
