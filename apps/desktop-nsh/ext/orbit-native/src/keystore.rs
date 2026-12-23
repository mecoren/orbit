//! 同步密码的 Windows 凭据管理器缓存（对齐 Rune/GPUI `keystore.rs`）。
//!
//! Rune/GPUI 经 `keyring` crate 把同步密码写入 Windows Credential Manager：
//! service `orbit.sync-crypto` / account `sync-password`，在 Windows 上 target
//! name 是 `sync-password.orbit.sync-crypto`（keyring-rs 默认 `{user}.{service}`）。
//! 这里用 advapi32 原始 FFI 写同一条目，三壳共用/共享同一条凭据，不新增依赖。
//!
//! 口径：解锁/设置/改密成功后写缓存（失败只告警不影响本次会话）；启动静默恢复
//! 会话；改密后的旧缓存解锁失败时清除、退化为手动输入；锁定不清缓存（下次可静默恢复）。

#[cfg(target_os = "windows")]
mod imp {
    use std::ffi::c_void;

    type Bool = i32;
    type Pcwstr = *const u16;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    #[repr(C)]
    struct CredentialW {
        flags: u32,
        cred_type: u32,
        target_name: *mut u16,
        comment: *mut u16,
        last_written: FileTime,
        credential_blob_size: u32,
        credential_blob: *mut u8,
        persist: u32,
        attribute_count: u32,
        attributes: *mut c_void,
        target_alias: *mut u16,
        user_name: *mut u16,
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn CredWriteW(credential: *const CredentialW, flags: u32) -> Bool;
        fn CredReadW(
            target: Pcwstr,
            cred_type: u32,
            flags: u32,
            credential: *mut *mut CredentialW,
        ) -> Bool;
        fn CredDeleteW(target: Pcwstr, cred_type: u32, flags: u32) -> Bool;
        fn CredFree(buffer: *mut c_void);
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLastError() -> u32;
    }

    const CRED_TYPE_GENERIC: u32 = 1;
    const CRED_PERSIST_ENTERPRISE: u32 = 3;
    const ERROR_NOT_FOUND: u32 = 1168;

    const SERVICE: &str = "orbit.sync-crypto";
    const ACCOUNT: &str = "sync-password";

    fn target_name(service: &str, account: &str) -> String {
        // keyring-rs Windows 默认 target = "{user}.{service}"（Windows 仅以 target 查找）。
        format!("{account}.{service}")
    }

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn write_secret(service: &str, account: &str, secret: &str) -> Result<(), String> {
        let mut target = wide(&target_name(service, account));
        let mut user = wide(account);
        let mut comment = wide("keyring v3.6.3");
        let mut blob = secret.as_bytes().to_vec();
        let blob_len = u32::try_from(blob.len()).map_err(|_| "凭据过长".to_string())?;
        let mut credential = CredentialW {
            flags: 0,
            cred_type: CRED_TYPE_GENERIC,
            target_name: target.as_mut_ptr(),
            comment: comment.as_mut_ptr(),
            last_written: FileTime { low: 0, high: 0 },
            credential_blob_size: blob_len,
            credential_blob: blob.as_mut_ptr(),
            persist: CRED_PERSIST_ENTERPRISE,
            attribute_count: 0,
            attributes: std::ptr::null_mut(),
            target_alias: std::ptr::null_mut(),
            user_name: user.as_mut_ptr(),
        };
        let ok = unsafe { CredWriteW(&mut credential, 0) };
        blob.fill(0);
        if ok == 0 {
            Err(format!("CredWriteW 失败（{}）", unsafe { GetLastError() }))
        } else {
            Ok(())
        }
    }

    fn read_secret(service: &str, account: &str) -> Result<Option<String>, String> {
        let target = wide(&target_name(service, account));
        let mut out: *mut CredentialW = std::ptr::null_mut();
        let ok = unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut out) };
        if ok == 0 {
            let code = unsafe { GetLastError() };
            return if code == ERROR_NOT_FOUND {
                Ok(None)
            } else {
                Err(format!("CredReadW 失败（{code}）"))
            };
        }
        if out.is_null() {
            return Ok(None);
        }
        let result = unsafe {
            let cred = &*out;
            let size = cred.credential_blob_size as usize;
            if size == 0 || cred.credential_blob.is_null() {
                Ok(String::new())
            } else {
                let bytes = std::slice::from_raw_parts(cred.credential_blob, size);
                String::from_utf8(bytes.to_vec()).map_err(|e| format!("凭据不是 UTF-8：{e}"))
            }
        };
        unsafe { CredFree(out as *mut c_void) };
        result.map(Some)
    }

    fn delete_secret(service: &str, account: &str) -> Result<(), String> {
        let target = wide(&target_name(service, account));
        let ok = unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) };
        if ok != 0 {
            return Ok(());
        }
        let code = unsafe { GetLastError() };
        if code == ERROR_NOT_FOUND {
            Ok(())
        } else {
            Err(format!("CredDeleteW 失败（{code}）"))
        }
    }

    pub fn cache_sync_password(password: &str) {
        if let Err(error) = write_secret(SERVICE, ACCOUNT, password) {
            log::warn!("[keystore] 同步密码缓存失败（不影响本次会话）: {error}");
        }
    }

    pub fn read_cached_sync_password() -> Option<String> {
        match read_secret(SERVICE, ACCOUNT) {
            Ok(Some(value)) if !value.is_empty() => Some(value),
            Ok(_) => None,
            Err(error) => {
                log::warn!("[keystore] 同步密码缓存读取失败: {error}");
                None
            }
        }
    }

    pub fn clear_cached_sync_password() {
        if let Err(error) = delete_secret(SERVICE, ACCOUNT) {
            log::warn!("[keystore] 同步密码缓存清除失败: {error}");
        }
    }

    /// 真机自检：用一个独立 target 走「写入 → 读回 → 删除 → 确认已删」全链路，
    /// 不触碰真实 `sync-password.orbit.sync-crypto` 条目。
    pub fn self_test() -> Result<(), String> {
        let service = "orbit.verify-keyring";
        let account = format!("selftest-{}", std::process::id());
        let secret = "orbit-keystore-selftest-你好";
        write_secret(service, &account, secret)?;
        let read = read_secret(service, &account)?;
        delete_secret(service, &account)?;
        let after = read_secret(service, &account)?;
        if read.as_deref() != Some(secret) {
            return Err(format!("读回不一致：{read:?}"));
        }
        if after.is_some() {
            return Err("删除后仍可读到凭据".to_string());
        }
        Ok(())
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    pub fn cache_sync_password(_password: &str) {}
    pub fn read_cached_sync_password() -> Option<String> {
        None
    }
    pub fn clear_cached_sync_password() {}
    pub fn self_test() -> Result<(), String> {
        Err("当前平台未接线系统凭据库".to_string())
    }
}

pub use imp::{
    cache_sync_password, clear_cached_sync_password, read_cached_sync_password, self_test,
};
