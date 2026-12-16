//! 平台钥匙串后端自检（跨平台 CEK/同步密码缓存实机验证工具）。
//!
//! 用法（在目标宿主上）：
//!   cargo run --release --example verify_keyring
//!
//! 只使用独立的 `orbit.verify-keyring` 测试条目，不触碰应用真实的
//! `orbit.sync-crypto / sync-password` 缓存；写入→读取→删除→确认已删
//! 四步全部通过才输出 `KEYRING_OK`（退出码 0）。

fn main() {
    let service = "orbit.verify-keyring";
    let account = format!("selftest-{}", std::process::id());
    let secret = "orbit-keyring-ok";
    let entry = match keyring::Entry::new(service, &account) {
        Ok(entry) => entry,
        Err(error) => fail(&format!("create entry: {error}")),
    };
    if let Err(error) = entry.set_password(secret) {
        fail(&format!("set_password: {error}"));
    }
    let read = match entry.get_password() {
        Ok(value) => value,
        Err(error) => fail(&format!("get_password: {error}")),
    };
    if read != secret {
        let _ = entry.delete_credential();
        fail("read-back value mismatch");
    }
    if let Err(error) = entry.delete_credential() {
        fail(&format!("delete_credential: {error}"));
    }
    match entry.get_password() {
        Err(keyring::Error::NoEntry) => {}
        Ok(_) => fail("entry still readable after delete"),
        Err(error) => fail(&format!("post-delete get_password: {error}")),
    }
    println!("KEYRING_OK: {service}/{account}");
}

fn fail(message: &str) -> ! {
    eprintln!("KEYRING_FAIL: {message}");
    std::process::exit(1);
}
