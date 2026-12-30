//! sync_crypto_meta.json 文件持久化
//!
//! 参考 `db::lifecycle` 的 `master_auth.json` 模式。
//! 文件布局：
//! ```text
//! {app_data_dir}/
//! ├── wait_home.db
//! ├── master_auth.json      ← 主密码认证元数据
//! └── sync_crypto_meta.json ← 同步密码加密元数据（本模块）
//! ```

use std::path::{Path, PathBuf};

use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use serde::{Deserialize, Serialize};

use crate::error::CoreResult;

/// 同步加密元数据
///
/// 序列化为 JSON 持久化到 `sync_crypto_meta.json`（位于 app_data_dir）。
/// 所有字段以 Base64 存储，避免二进制数据在 JSON 中的转义问题。
///
/// 与 `MasterAuthMeta` 的区别：不存储验证哈希（sync password 通过 AES-GCM
/// tag 验证失败来判定密码错误，无需额外哈希）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SyncCryptoMeta {
    /// PBKDF2 salt（Base64）
    pub salt: String,
    /// AES-256-GCM 加密的 Data Key（Base64，ciphertext || tag）
    pub encrypted_data_key: String,
    /// 加密 Data Key 用的 nonce（Base64）
    pub data_key_nonce: String,
    /// PBKDF2 迭代次数
    pub iterations: u32,
    /// 密钥派生方案版本（v2 确定性派生标记）
    ///
    /// - 缺省（None）= v1：Data Key 随机生成，用同步密码派生的 master_key 包装存储
    /// - Some("v2") = v2：Data Key 由同步密码确定性派生（同密码跨设备同 Key），
    ///   encrypted_data_key 仍为密码包装（作为 unlock 验证子），但真实 Key 以
    ///   派生结果为准
    ///
    /// 未知值按 v1 处理（向后兼容：未来 v3 发布时旧版本不会误读）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_derivation: Option<String>,
}

impl SyncCryptoMeta {
    /// 解码 salt 为原始字节
    pub fn decode_salt(&self) -> Result<Vec<u8>, base64::DecodeError> {
        BASE64.decode(&self.salt)
    }

    /// 解码 encrypted_data_key 为原始字节
    pub fn decode_encrypted_data_key(&self) -> Result<Vec<u8>, base64::DecodeError> {
        BASE64.decode(&self.encrypted_data_key)
    }

    /// 解码 nonce 为原始字节
    pub fn decode_nonce(&self) -> Result<Vec<u8>, base64::DecodeError> {
        BASE64.decode(&self.data_key_nonce)
    }
}

/// 同步加密元数据文件名
const META_FILE_NAME: &str = "sync_crypto_meta.json";

/// 返回同步加密元数据文件路径
pub fn sync_crypto_meta_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join(META_FILE_NAME)
}

/// 判断同步密码是否已设置（sync_crypto_meta.json 是否存在）
pub fn has_sync_crypto(app_data_dir: &Path) -> bool {
    sync_crypto_meta_path(app_data_dir).exists()
}

/// 从文件加载同步加密元数据
///
/// 文件不存在返回 `Ok(None)`（表示未设置同步密码）。
/// 文件存在但损坏：复制留证（`*.corrupt-{ts}`）并保留原文件，再返回明确错误——
/// **绝不**返回 `Ok(None)` 或挪走原文件（否则上层会误判"未设置密码"并允许重新 init，
/// 生成全新 Data Key 导致云端旧数据全部不可解密）。
pub fn load_sync_crypto_meta(app_data_dir: &Path) -> CoreResult<Option<SyncCryptoMeta>> {
    let path = sync_crypto_meta_path(app_data_dir);
    if !path.exists() {
        return Ok(None);
    }
    let content = std::fs::read_to_string(&path)?;
    match serde_json::from_str::<SyncCryptoMeta>(&content) {
        Ok(meta) => Ok(Some(meta)),
        Err(e) => {
            // P1-4：损坏留证用**复制**而非改名——原文件存在性是
            // `has_sync_password()` 的状态输入，改名会让「损坏」被读成
            // 「未设置密码」从而允许 init 生成新 Key 覆盖，旧云端数据永久不可解。
            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let evidence = PathBuf::from(format!("{}.corrupt-{}", path.display(), ts));
            if let Err(copy_err) = std::fs::copy(&path, &evidence) {
                log::error!("[meta_store] 损坏证据复制失败: {copy_err}");
            }
            log::error!(
                "[meta_store] sync_crypto_meta.json 损坏（证据副本 {:?}，原文件保留以防误初始化），\
                 请勿重新初始化同步密码（会导致云端数据无法解密）：{}",
                evidence,
                e
            );
            Err(crate::error::CoreError::Other(format!(
                "sync_crypto_meta.json 损坏（已留证 {:?}）：{}",
                evidence, e
            )))
        }
    }
}

/// 持久化同步加密元数据到文件（原子写，Fix-04）
pub fn save_sync_crypto_meta(app_data_dir: &Path, meta: &SyncCryptoMeta) -> CoreResult<()> {
    let path = sync_crypto_meta_path(app_data_dir);
    let content = serde_json::to_string_pretty(meta)?;
    crate::fs_util::write_atomic(&path, content.as_bytes())?;
    Ok(())
}

/// 清除同步加密元数据（用于重置同步配置）
///
/// 删除 `sync_crypto_meta.json` 文件。若文件不存在则无操作。
pub fn clear_sync_crypto_meta(app_data_dir: &Path) -> CoreResult<()> {
    let path = sync_crypto_meta_path(app_data_dir);
    if path.exists() {
        std::fs::remove_file(&path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn meta_path_is_in_app_data_dir() {
        let dir = Path::new("/tmp/test_app");
        assert_eq!(
            sync_crypto_meta_path(dir),
            Path::new("/tmp/test_app/sync_crypto_meta.json")
        );
    }

    #[test]
    fn has_sync_crypto_returns_false_when_no_file() {
        let tmp = TempDir::new().unwrap();
        assert!(!has_sync_crypto(tmp.path()));
    }

    #[test]
    fn save_load_clear_roundtrip() {
        let tmp = TempDir::new().unwrap();
        let dir = tmp.path();

        // 初始无元数据
        assert!(!has_sync_crypto(dir));
        assert!(load_sync_crypto_meta(dir).unwrap().is_none());

        // 构造并保存（v1 历史格式：无 key_derivation 字段）
        let meta = SyncCryptoMeta {
            salt: "dGVzdA==".to_string(),
            encrypted_data_key: "ZW5jcnlwdGVk".to_string(),
            data_key_nonce: "bm9uY2U=".to_string(),
            iterations: 200_000,
            key_derivation: None,
        };
        save_sync_crypto_meta(dir, &meta).unwrap();
        assert!(has_sync_crypto(dir));

        // 加载并验证
        let loaded = load_sync_crypto_meta(dir).unwrap().unwrap();
        assert_eq!(loaded.salt, meta.salt);
        assert_eq!(loaded.encrypted_data_key, meta.encrypted_data_key);
        assert_eq!(loaded.data_key_nonce, meta.data_key_nonce);
        assert_eq!(loaded.iterations, meta.iterations);

        // 清除
        clear_sync_crypto_meta(dir).unwrap();
        assert!(!has_sync_crypto(dir));
        assert!(load_sync_crypto_meta(dir).unwrap().is_none());
    }

    #[test]
    fn v2_meta_serialization_omits_none_field() {
        // v1 meta 序列化不含 key_derivation 字段（skip_serializing_if），
        // 保证新版本写的 v1 格式与历史文件字节级兼容
        let meta = SyncCryptoMeta {
            salt: "dGVzdA==".to_string(),
            encrypted_data_key: "ZW5jcnlwdGVk".to_string(),
            data_key_nonce: "bm9uY2U=".to_string(),
            iterations: 600_000,
            key_derivation: None,
        };
        let json = serde_json::to_string(&meta).unwrap();
        assert!(!json.contains("key_derivation"));
    }

    #[test]
    fn clear_sync_crypto_meta_is_idempotent() {
        let tmp = TempDir::new().unwrap();
        clear_sync_crypto_meta(tmp.path()).unwrap();
    }

    #[test]
    fn v1_meta_without_key_derivation_field_parses_as_v1() {
        // v1 存量文件没有 key_derivation 字段，反序列化必须成功且视为 v1
        let tmp = TempDir::new().unwrap();
        let v1_json = r#"{
            "salt": "dGVzdA==",
            "encrypted_data_key": "ZW5jcnlwdGVk",
            "data_key_nonce": "bm9uY2U=",
            "iterations": 200000
        }"#;
        std::fs::write(sync_crypto_meta_path(tmp.path()), v1_json).unwrap();

        let meta = load_sync_crypto_meta(tmp.path()).unwrap().unwrap();
        assert_eq!(meta.key_derivation, None, "v1 存量 meta 必须解析为 None");
        assert_eq!(meta.iterations, 200_000);
    }

    #[test]
    fn corrupt_meta_is_copied_not_moved_so_reinit_stays_blocked() {
        // P1-4：损坏不得改名挪走原文件——否则 has_sync_crypto 变 false 允许重新 init
        let tmp = TempDir::new().unwrap();
        std::fs::write(sync_crypto_meta_path(tmp.path()), "{ not valid json").unwrap();
        let err = load_sync_crypto_meta(tmp.path()).unwrap_err();
        assert!(err.to_string().contains("损坏"));
        assert!(
            has_sync_crypto(tmp.path()),
            "原文件必须保留，has_sync_password 仍为 true 以阻止误初始化"
        );
        let has_evidence = std::fs::read_dir(tmp.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| e.file_name().to_string_lossy().contains(".corrupt-"));
        assert!(has_evidence, "仍需生成损坏证据副本");
    }

    #[test]
    fn v2_meta_roundtrip_preserves_key_derivation() {
        let tmp = TempDir::new().unwrap();
        let meta = SyncCryptoMeta {
            salt: "dGVzdA==".to_string(),
            encrypted_data_key: "ZW5jcnlwdGVk".to_string(),
            data_key_nonce: "bm9uY2U=".to_string(),
            iterations: 600_000,
            key_derivation: Some("v2".to_string()),
        };
        save_sync_crypto_meta(tmp.path(), &meta).unwrap();

        let loaded = load_sync_crypto_meta(tmp.path()).unwrap().unwrap();
        assert_eq!(loaded.key_derivation.as_deref(), Some("v2"));
    }
}
