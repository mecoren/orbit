//! P1-16 回归：备份偏好「加密存储缺失/不可用 → 明文降级」语义
//!
//! 独立集成测试二进制：`config_enc` 全局存储是进程级 `OnceLock`，
//! 放在单元测试里会污染同进程其它用例。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use orbit_core::config_enc::{
    CekProvider, ConfigEncError, ConfigEncResult, EncryptedConfigStorage, set_global_storage,
};
use orbit_core::full_sync_backup::{BackupPrefs, load_prefs, prefs_path, save_prefs};

struct ToggleCek {
    fail_io: AtomicBool,
}

impl CekProvider for ToggleCek {
    fn get_or_create(&self) -> ConfigEncResult<[u8; 32]> {
        if self.fail_io.load(Ordering::SeqCst) {
            Err(ConfigEncError::Io(std::io::Error::other(
                "模拟非 CEK 的磁盘错误",
            )))
        } else {
            Err(ConfigEncError::CekUnavailable(
                "测试：OS 安全存储不可用".into(),
            ))
        }
    }

    fn is_available(&self) -> bool {
        false
    }
}

#[test]
fn prefs_fall_back_to_plaintext_only_when_cek_unavailable() {
    let tmp = tempfile::TempDir::new().unwrap();
    let app_dir = tmp.path();

    // 已存在的明文偏好（升级前写入 / 移动端 CEK 不可用时写入）
    let plain_prefs = BackupPrefs {
        keep_latest: true,
        cloud_backup_enabled: false,
        local_backup_enabled: false,
        ..Default::default()
    };
    std::fs::write(
        prefs_path(app_dir),
        serde_json::to_string_pretty(&plain_prefs).unwrap(),
    )
    .unwrap();

    let cek = Arc::new(ToggleCek {
        fail_io: AtomicBool::new(false),
    });
    set_global_storage(EncryptedConfigStorage::new(
        cek.clone(),
        app_dir.to_path_buf(),
    ))
    .ok()
    .expect("本测试二进制内首次注册全局加密存储");

    // 1) .enc 不存在 → 必须继续读明文 .json，而不是直接返回默认值清掉用户配置
    let loaded = load_prefs(app_dir).expect("加密存储无文件时应降级读取明文");
    assert_eq!(
        loaded, plain_prefs,
        "加密文件缺失不得把已有明文偏好重置为默认值"
    );

    // 2) 非 CEK 不可用的加密错误（IO）→ 必须上抛，不得静默降级写明文
    cek.fail_io.store(true, Ordering::SeqCst);
    let next_prefs = BackupPrefs {
        keep_latest: false,
        cloud_backup_enabled: true,
        local_backup_enabled: true,
        ..Default::default()
    };
    let err = save_prefs(app_dir, &next_prefs).expect_err("IO 类加密错误必须上抛，不能静默写明文");
    assert!(
        err.to_string().contains("模拟非 CEK") || err.to_string().contains("IO"),
        "错误信息应保留原 IO 成因: {err}"
    );
    let on_disk: BackupPrefs =
        serde_json::from_str(&std::fs::read_to_string(prefs_path(app_dir)).unwrap()).unwrap();
    assert_eq!(on_disk, plain_prefs, "失败的保存不得改写明文文件");

    // 3) 仅 CEK 不可用 → 降级写明文且原子落盘，随后可读回新值
    //    写入尚未存在的新目录，避开当前沙箱对「删除/替换已存在文件」的限制。
    cek.fail_io.store(false, Ordering::SeqCst);
    let fresh_app_dir = app_dir.join("fresh-plain");
    std::fs::create_dir_all(&fresh_app_dir).unwrap();
    save_prefs(&fresh_app_dir, &next_prefs).expect("CEK 不可用应降级明文保存");
    let reloaded = load_prefs(&fresh_app_dir).expect("应读回明文降级保存的新偏好");
    assert_eq!(reloaded, next_prefs);
}
