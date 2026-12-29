//! 桌面端更新检查 + 下载 + 安装（与 Tauri 壳 tauri-plugin-updater 同源清单）。
//!
//! - 清单 = GitHub Releases 的 `latest-gpui.json`（GPUI 独立更新通道；构建期可用
//!   `ORBIT_GPUI_UPDATE_MANIFEST` 覆盖为 `latest.json`，便于与 Tauri 通道做 A/B）；
//! - 平台键先试 `windows-x86_64-nsis`，回落到 `windows-x86_64`；
//! - 下载后按 minisign 公钥验签（公钥与 `tauri.conf.json` 的
//!   `plugins.updater.pubkey` 同一把；版本号同时校验 trusted comment）；
//! - 安装：把签名覆盖的字节写临时文件，NSIS 以 `/UPDATE` 启动后退出本进程
//!   （与 tauri-plugin-updater 的 Windows 安装路径同语义）。

use std::collections::HashMap;
use std::time::Duration;

use base64::Engine as _;
use serde::Deserialize;

const RELEASE_BASE: &str = "https://github.com/mecoren/orbit/releases/latest/download";
const DEFAULT_MANIFEST: &str = "latest-gpui.json";

/// 更新清单 URL。GPUI 走独立清单，发版链不需要为了 GPUI 改写 Tauri 的
/// `latest.json`；需要回退到 Tauri 通道时在构建期设置
/// `ORBIT_GPUI_UPDATE_MANIFEST=latest.json` 即可。
fn manifest_url() -> String {
    let file = option_env!("ORBIT_GPUI_UPDATE_MANIFEST").unwrap_or(DEFAULT_MANIFEST);
    format!("{RELEASE_BASE}/{file}")
}
/// 与 `apps/desktop-tauri/src-tauri/tauri.conf.json#plugins.updater.pubkey` 同值
/// （发布签名密钥单一真相源在 CI Secrets；这里只放公钥）。
pub const UPDATE_PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEU2OEQyQ0JCOEUyREEzNTkKUldSWm95Mk91eXlONWovS2tld08wYlhWdzZjeXErTFRQT2hSVk5vNEMxRG5MUjZpd0ZTM1BsaE0K";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone)]
pub struct DesktopUpdate {
    pub version: String,
    pub notes: Option<String>,
    pub url: String,
    pub signature: String,
}

#[derive(Deserialize)]
struct Manifest {
    version: String,
    notes: Option<String>,
    #[serde(default)]
    platforms: HashMap<String, Platform>,
}

#[derive(Deserialize)]
struct Platform {
    url: String,
    signature: String,
}

fn platform_keys() -> &'static [&'static str] {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        &["windows-x86_64-nsis", "windows-x86_64"]
    }
    #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
    {
        &["windows-aarch64", "windows-aarch64-nsis"]
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        &["darwin-aarch64-app", "darwin-aarch64"]
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        &["darwin-x86_64-app", "darwin-x86_64"]
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        &["linux-x86_64-appimage", "linux-x86_64"]
    }
    #[cfg(not(any(
        all(target_os = "windows", target_arch = "x86_64"),
        all(target_os = "windows", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "x86_64"),
    )))]
    {
        &[]
    }
}

/// 拉取清单并判断是否有新版本（无新版本时 Ok(None)）。
pub async fn check_available() -> Result<Option<DesktopUpdate>, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("orbit-update-check")
        .build()
        .map_err(|error| format!("初始化网络客户端失败：{error}"))?;
    let response = client
        .get(manifest_url())
        .send()
        .await
        .map_err(|error| format!("请求更新清单失败：{error}"))?;
    if !response.status().is_success() {
        return Err(format!("更新清单返回 HTTP {}", response.status()));
    }
    let manifest: Manifest = response
        .json()
        .await
        .map_err(|error| format!("解析更新清单失败：{error}"))?;

    if !is_newer(&manifest.version, CURRENT_VERSION) {
        return Ok(None);
    }
    let platform = platform_keys()
        .iter()
        .find_map(|key| manifest.platforms.get(*key))
        .ok_or_else(|| format!("清单缺少当前平台产物（{}）", platform_keys().join("/")))?;
    Ok(Some(DesktopUpdate {
        version: manifest.version.trim().trim_start_matches('v').to_string(),
        notes: manifest.notes,
        url: platform.url.clone(),
        signature: platform.signature.clone(),
    }))
}

/// 下载更新包并验签（返回签名覆盖的原始字节）。
pub async fn download_and_verify(update: &DesktopUpdate) -> Result<Vec<u8>, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(600))
        .user_agent("orbit-updater")
        .build()
        .map_err(|error| format!("初始化网络客户端失败：{error}"))?;
    let response = client
        .get(&update.url)
        .send()
        .await
        .map_err(|error| format!("下载更新包失败：{error}"))?;
    if !response.status().is_success() {
        return Err(format!("下载更新包返回 HTTP {}", response.status()));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|error| format!("读取更新包失败：{error}"))?;
    verify_signature(&bytes, &update.signature, UPDATE_PUBKEY, &update.version)?;
    Ok(bytes.to_vec())
}

/// 校验 minisign 签名；trusted comment 带 `version:` 时要求与清单版本一致。
fn verify_signature(
    data: &[u8],
    signature_base64: &str,
    pubkey_base64: &str,
    announced_version: &str,
) -> Result<(), String> {
    let decode = |encoded: &str| -> Result<String, String> {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .map_err(|error| format!("签名 base64 解码失败：{error}"))?;
        String::from_utf8(bytes).map_err(|_| "签名内容不是 UTF-8".to_string())
    };
    let public_key = minisign_verify::PublicKey::decode(&decode(pubkey_base64)?)
        .map_err(|error| format!("公钥解析失败：{error}"))?;
    let signature = minisign_verify::Signature::decode(&decode(signature_base64)?)
        .map_err(|error| format!("签名解析失败：{error}"))?;
    public_key
        .verify(data, &signature, true)
        .map_err(|error| format!("更新包签名校验失败：{error}"))?;

    if let Some(signed) = signature
        .trusted_comment()
        .split('\t')
        .find_map(|field| field.strip_prefix("version:"))
    {
        let signed = signed.trim().trim_start_matches('v');
        if !versions_equivalent(signed, announced_version) {
            return Err(format!(
                "签名版本（{signed}）与清单版本（{announced_version}）不一致"
            ));
        }
    }
    Ok(())
}

/// 安装更新并退出；调用方随后退出进程。
pub fn install_and_exit(bytes: &[u8], version: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        install_windows(bytes, version)
    }
    #[cfg(target_os = "macos")]
    {
        install_macos(bytes, version)
    }
    #[cfg(target_os = "linux")]
    {
        install_linux(bytes, version)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        let _ = (bytes, version);
        Err("当前平台暂不支持自动安装更新".to_string())
    }
}

#[cfg(target_os = "windows")]
fn install_windows(bytes: &[u8], version: &str) -> Result<(), String> {
    use std::io::Write as _;

    let path = std::env::temp_dir().join(format!("Orbit_{version}_x64-setup.exe"));
    let mut file = std::fs::File::create(&path)
        .map_err(|error| format!("写入更新包失败（{}）：{error}", path.display()))?;
    file.write_all(bytes)
        .map_err(|error| format!("写入更新包失败（{}）：{error}", path.display()))?;
    drop(file);

    // Tauri NSIS 更新模板识别的自定义参数：保留用户数据并静默升级。
    std::process::Command::new(&path)
        .arg("/UPDATE")
        .spawn()
        .map_err(|error| format!("启动安装程序失败：{error}"))?;
    Ok(())
}

/// macOS：下载物为 `.app.tar.gz`，解包后替换当前 `.app` 并 `open -n` 新实例。
#[cfg(target_os = "macos")]
fn install_macos(bytes: &[u8], version: &str) -> Result<(), String> {
    let work = std::env::temp_dir().join(format!("orbit-update-{version}"));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|error| format!("创建更新临时目录失败：{error}"))?;
    let archive = work.join("Orbit.app.tar.gz");
    std::fs::write(&archive, bytes)
        .map_err(|error| format!("写入更新包失败（{}）：{error}", archive.display()))?;

    let status = std::process::Command::new("tar")
        .arg("-xzf")
        .arg(&archive)
        .arg("-C")
        .arg(&work)
        .status()
        .map_err(|error| format!("解包更新失败：{error}"))?;
    if !status.success() {
        return Err(format!("解包更新失败：tar 退出码 {:?}", status.code()));
    }
    let new_app = std::fs::read_dir(&work)
        .map_err(|error| format!("读取解包目录失败：{error}"))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| {
            path.extension()
                .is_some_and(|ext| ext.to_string_lossy() == "app")
        })
        .ok_or_else(|| "更新包内未找到 .app".to_string())?;

    let current =
        std::env::current_exe().map_err(|error| format!("定位当前可执行文件失败：{error}"))?;
    let bundle = current
        .ancestors()
        .find(|path| {
            path.extension()
                .is_some_and(|ext| ext.to_string_lossy() == "app")
        })
        .ok_or_else(|| "当前进程不在 .app 包内，无法自动更新".to_string())?
        .to_path_buf();
    let backup = bundle.with_extension("app.old");
    let _ = std::fs::remove_dir_all(&backup);
    std::fs::rename(&bundle, &backup).map_err(|error| format!("移出旧版本失败：{error}"))?;
    if let Err(error) = std::fs::rename(&new_app, &bundle) {
        let _ = std::fs::rename(&backup, &bundle);
        return Err(format!("替换新版本失败：{error}"));
    }
    // 新实例拉起成功后才删备份；拉起失败（open 非 0/无法执行）立即回滚，
    // 避免旧版本已被删、新版本又起不来的双失状态。
    let launched = std::process::Command::new("open")
        .arg("-n")
        .arg(&bundle)
        .status();
    match launched {
        Ok(status) if status.success() => {
            let _ = std::fs::remove_dir_all(&backup);
            Ok(())
        }
        Ok(status) => {
            let _ = std::fs::remove_dir_all(&bundle);
            let _ = std::fs::rename(&backup, &bundle);
            Err(format!("启动新版本失败：open 退出码 {:?}", status.code()))
        }
        Err(error) => {
            let _ = std::fs::remove_dir_all(&bundle);
            let _ = std::fs::rename(&backup, &bundle);
            Err(format!("启动新版本失败：{error}"))
        }
    }
}

/// Linux：仅 AppImage 支持自替换；写入同目录临时文件后原子 rename，再拉起新实例。
#[cfg(target_os = "linux")]
fn install_linux(bytes: &[u8], version: &str) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt as _;

    let target = std::env::var("APPIMAGE")
        .map_err(|_| "当前 Linux 安装不是 AppImage，无法自动更新".to_string())?;
    let target = std::path::PathBuf::from(target);
    let tmp = target.with_extension(format!("{version}.new"));
    let backup = target.with_extension("old");
    std::fs::write(&tmp, bytes)
        .map_err(|error| format!("写入更新包失败（{}）：{error}", tmp.display()))?;
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))
        .map_err(|error| format!("设置更新包权限失败：{error}"))?;
    // 先移出旧文件再落位：替换/拉起任一步失败都能回滚到旧版本。
    let _ = std::fs::remove_file(&backup);
    std::fs::rename(&target, &backup).map_err(|error| format!("移出旧版本失败：{error}"))?;
    if let Err(error) = std::fs::rename(&tmp, &target) {
        let _ = std::fs::rename(&backup, &target);
        return Err(format!("替换 AppImage 失败：{error}"));
    }
    match std::process::Command::new(&target).arg("--hidden").spawn() {
        Ok(_) => {
            let _ = std::fs::remove_file(&backup);
            Ok(())
        }
        Err(error) => {
            let _ = std::fs::remove_file(&target);
            let _ = std::fs::rename(&backup, &target);
            Err(format!("启动新版本失败：{error}"))
        }
    }
}

/// 重启当前进程：先起一个 2s 后拉起同 exe 的助手，再退出自身。
///
/// 主密码启用/清除后旧连接池已关闭，页面只剩只读快照；用户点「立即重启」
/// 即可重新进入解锁页（与 Tauri relaunch 同语义）。延迟 2s 让单实例互斥量/
/// 托盘先释放，避免新进程被判成「已有实例」而退出。
pub fn relaunch_app() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let exe = exe.display().to_string();
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", &format!("timeout /t 2 >nul & start \"\" \"{exe}\"")])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("sh")
            .args(["-c", &format!("sleep 2; open \"{exe}\"")])
            .spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("sh")
            .args(["-c", &format!("sleep 2; \"{exe}\" &")])
            .spawn();
    }
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    let normalize = |value: &str| value.trim().trim_start_matches('v').to_string();
    match (
        semver::Version::parse(&normalize(candidate)),
        semver::Version::parse(&normalize(current)),
    ) {
        (Ok(candidate), Ok(current)) => candidate > current,
        _ => normalize(candidate) != normalize(current),
    }
}

pub fn versions_equivalent(left: &str, right: &str) -> bool {
    let normalize = |value: &str| value.trim().trim_start_matches('v').to_string();
    match (
        semver::Version::parse(&normalize(left)),
        semver::Version::parse(&normalize(right)),
    ) {
        (Ok(left), Ok(right)) => left == right,
        _ => normalize(left) == normalize(right),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_version_detection() {
        assert!(is_newer("0.1.5", "0.1.4"));
        assert!(is_newer("v0.2.0", "0.1.9"));
        assert!(!is_newer("0.1.4", "0.1.4"));
        assert!(!is_newer("0.1.3", "0.1.4"));
        assert!(versions_equivalent("v1.2.3", "1.2.3"));
    }

    #[test]
    fn platform_keys_cover_current_target() {
        assert!(!platform_keys().is_empty());
    }

    #[test]
    fn manifest_defaults_to_gpui_channel() {
        assert!(manifest_url().ends_with("/latest-gpui.json"));
    }
}
