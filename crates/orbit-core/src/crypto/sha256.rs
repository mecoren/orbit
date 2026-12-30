use sha2::{Digest, Sha256};

/// SHA-256 哈希，返回 32 字节原始摘要
///
/// 密码学用途（如 AES-GCM nonce 派生）必须取原始字节：hex 字符串的前 12
/// 个字符只有 16^12 = 48-bit 有效熵，取原始摘要前 12 字节才是 96-bit。
pub fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let digest = hasher.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

/// SHA-256 哈希，返回 hex 字符串
///
/// 与 `s3::signing::sha256_hex` 实现一致，
/// 提供通用密码学入口（不绑定 S3 语义）。
pub fn sha256_hex(data: &[u8]) -> String {
    sha256_bytes(data)
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect()
}

/// 常数时间字符串比较（长度不等时按较长串比较，避免提前返回泄露前缀信息）
///
/// 用于内容寻址校验（`sha256(明文) == 对象键`）：正常路径下两边恒等，
/// 但校验失败的场景可能面对被篡改的输入，比较过程不应成为可观测旁路。
pub fn constant_time_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let max = a.len().max(b.len());
    // P2-13：长度比较必须保留完整位宽，按 u8 截断会在长度差为 256 的倍数时误判相等
    let mut diff: usize = a.len() ^ b.len();
    for i in 0..max {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        diff |= (x ^ y) as usize;
    }
    diff == 0
}

/// 校验是否为合法 sha256 hex 摘要（64 位小写十六进制）
///
/// 附件内容寻址链路的入口纵深防御：hash 会直接作为本地文件名
/// （`{attachments_dir}/{hash}`）与云端对象键使用，格式非法意味着
/// 内容寻址假设被破坏或输入被篡改（路径分隔符、超长、非 hex 等形态）。
/// 内容正确性仍由下载侧 `sha256(decrypted) == hash` 背书校验兜底，
/// 本函数负责在使用 hash 前先拦格式（N51，2026-10-12）。
pub fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 原始摘要与 hex 编码必须同源（RFC 6234 向量），避免两套哈希实现漂移
    #[test]
    fn sha256_bytes_match_hex_encoding() {
        let raw = sha256_bytes(b"abc");
        assert_eq!(raw.len(), 32);
        assert_eq!(
            raw.iter().map(|b| format!("{b:02x}")).collect::<String>(),
            sha256_hex(b"abc")
        );
        assert_eq!(raw[0], 0xba);
        assert_eq!(raw[31], 0xad);
    }

    #[test]
    fn sha256_empty_string() {
        // RFC 6234 test vector
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn sha256_abc() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn is_sha256_hex_accepts_canonical_digest() {
        assert!(is_sha256_hex(&sha256_hex(b"abc")));
    }

    #[test]
    fn is_sha256_hex_rejects_malformed() {
        let digest = sha256_hex(b"abc");
        // 大写 hex 不合法（sha256_hex 只产小写）
        assert!(!is_sha256_hex(&digest.to_uppercase()));
        // 长度不足 / 超长
        assert!(!is_sha256_hex(&digest[..63]));
        assert!(!is_sha256_hex(&format!("{}0", digest)));
        // 非 hex 字符
        assert!(!is_sha256_hex(&digest.replace('a', "g")));
        // 路径分隔符注入等 N51 关心的形态
        assert!(!is_sha256_hex("../../etc/passwd"));
        assert!(!is_sha256_hex(""));
    }
}
