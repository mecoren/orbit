//! 同步密码的钥匙串会话缓存（对齐 GPUI `keystore.rs` / Tauri `sync_runtime`）。
//!
//! 解锁/设置同步密码成功后写入系统钥匙串（Windows Credential Manager /
//! macOS Keychain / Linux Secret Service；service `orbit.sync-crypto` /
//! account `sync-password`，三壳共用同一条目）；
//! 启动时用缓存密码静默恢复会话，自动同步与自动备份才能按计划运行。
//! 密码失效（改密后）读取/解锁失败会清缓存，退化为手动输入。

#[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
const SERVICE: &str = "orbit.sync-crypto";
#[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
const ACCOUNT: &str = "sync-password";

/// 缓存同步密码（解锁成功后调用；失败只告警，不影响本次会话）。
#[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
pub fn cache_sync_password(password: &str) {
    let entry = match keyring::Entry::new(SERVICE, ACCOUNT) {
        Ok(entry) => entry,
        Err(error) => {
            log::warn!("[keystore] 钥匙串不可用: {error}");
            return;
        }
    };
    if let Err(error) = entry.set_password(password) {
        log::warn!("[keystore] 同步密码缓存失败（不影响本次会话）: {error}");
    }
}

/// 读取缓存的同步密码（无缓存/不可用返回 None）。
#[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
pub fn read_cached_sync_password() -> Option<String> {
    let entry = keyring::Entry::new(SERVICE, ACCOUNT).ok()?;
    match entry.get_password() {
        Ok(password) => Some(password),
        Err(keyring::Error::NoEntry) => None,
        Err(error) => {
            log::warn!("[keystore] 同步密码缓存读取失败: {error}");
            None
        }
    }
}

/// 清除钥匙串缓存（忘记会话 / 改密后缓存失效时尽力而为）。
#[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
pub fn clear_cached_sync_password() {
    let Ok(entry) = keyring::Entry::new(SERVICE, ACCOUNT) else {
        return;
    };
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => {}
        Err(error) => log::warn!("[keystore] 同步密码缓存清除失败: {error}"),
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
pub fn cache_sync_password(_password: &str) {}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
pub fn read_cached_sync_password() -> Option<String> {
    None
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
pub fn clear_cached_sync_password() {}
