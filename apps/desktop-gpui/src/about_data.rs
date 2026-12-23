//! 关于页静态数据：开源许可与开源组件。
//!
//! 与 `crates/orbit-core/src/models/oss_components` 的分工：
//! - core 清单是双端共用目录（npm / Rust / Flutter），服务 Tauri 与移动壳；
//! - 本文件只列 **GPUI 桌面壳自己的直接依赖**，关于页「开源组件」按真实壳层
//!   展示，避免把 React / Tauri / Flutter 条目伪装成 GPUI 的组件。
//!
//! 版本取 `apps/desktop-gpui/Cargo.toml` 的约束档（与入口清单一致），
//! 许可证与主页来自各 crate 的 `Cargo.toml`。新增依赖时同步补一行。

pub struct LicenseRow {
    pub name: &'static str,
    pub license: &'static str,
    pub homepage: &'static str,
}

pub struct ComponentRow {
    pub name: &'static str,
    pub version: &'static str,
    pub license: &'static str,
    pub description: &'static str,
}

/// 关于页渲染引擎版本标签：与 `Cargo.toml` 的锁版同步（升级 gpui-kit /
/// gpui 时一并改，pure_logic `engine_label_matches_manifest` 守护）。
pub const ENGINE_LABEL: &str = "GPUI 0.3.0 · GPUI Kit 1.1.0";

/// 关于页「技术栈」一行。
pub const TECH_STACK_LABEL: &str = "Rust · GPUI 0.3.0 · GPUI Kit 1.1.0";

/// 产品整体依赖的开源许可（关于 → 开源许可）。
pub const LICENSES: &[LicenseRow] = &[
    LicenseRow {
        name: "GPUI",
        license: "Apache-2.0",
        homepage: "https://github.com/zed-industries/gpui",
    },
    LicenseRow {
        name: "GPUI Kit",
        license: "Apache-2.0",
        homepage: "https://github.com/longbridge/gpui-kit",
    },
    LicenseRow {
        name: "Rust",
        license: "MIT / Apache-2.0",
        homepage: "https://www.rust-lang.org",
    },
    LicenseRow {
        name: "SQLCipher",
        license: "BSD-3-Clause",
        homepage: "https://www.zetetic.net/sqlcipher",
    },
    LicenseRow {
        name: "SQLite",
        license: "Public Domain",
        homepage: "https://www.sqlite.org",
    },
    LicenseRow {
        name: "Tokio",
        license: "MIT",
        homepage: "https://tokio.rs",
    },
    LicenseRow {
        name: "Serde",
        license: "MIT / Apache-2.0",
        homepage: "https://serde.rs",
    },
    LicenseRow {
        name: "SQLx",
        license: "MIT / Apache-2.0",
        homepage: "https://github.com/launchbadge/sqlx",
    },
    LicenseRow {
        name: "Chrono",
        license: "MIT / Apache-2.0",
        homepage: "https://github.com/chronotope/chrono",
    },
    LicenseRow {
        name: "Reqwest",
        license: "MIT / Apache-2.0",
        homepage: "https://github.com/seanmonstar/reqwest",
    },
    LicenseRow {
        name: "Lucide Icons",
        license: "ISC",
        homepage: "https://lucide.dev",
    },
];

/// GPUI 壳的 Rust 直接依赖（关于 → 开源组件）。
pub const COMPONENTS: &[ComponentRow] = &[
    ComponentRow {
        name: "gpui-kit",
        version: "1.1.0",
        license: "Apache-2.0",
        description: "HyperOS 风格组件库：窗口根、输入、菜单、虚拟列表。",
    },
    ComponentRow {
        name: "gpui",
        version: "0.3.0",
        license: "Apache-2.0",
        description: "GPUI 原生渲染与窗口（Zed 官方独立发布）。",
    },
    ComponentRow {
        name: "orbit-core",
        // 版本随壳版本单一来源在编译期注入，避免发版后关于页仍显示旧版本。
        version: env!("CARGO_PKG_VERSION"),
        license: "MIT",
        description: "业务核心：任务、项目、标签、同步、备份与统计。",
    },
    ComponentRow {
        name: "sqlx",
        version: "0.8",
        license: "MIT / Apache-2.0",
        description: "SQLite 异步连接池与查询。",
    },
    ComponentRow {
        name: "tokio",
        version: "1",
        license: "MIT",
        description: "异步运行时：写库、同步与后台调度。",
    },
    ComponentRow {
        name: "chrono",
        version: "0.4",
        license: "MIT / Apache-2.0",
        description: "本地时区日期换算与日历分桶。",
    },
    ComponentRow {
        name: "serde / serde_json",
        version: "1",
        license: "MIT / Apache-2.0",
        description: "偏好、同步配置与模板载荷的序列化。",
    },
    ComponentRow {
        name: "reqwest",
        version: "0.12",
        license: "MIT / Apache-2.0",
        description: "WebDAV / S3 / OSS 与更新清单的 HTTPS 客户端。",
    },
    ComponentRow {
        name: "rfd",
        version: "0.18",
        license: "MIT",
        description: "原生文件选择与另存为对话框。",
    },
    ComponentRow {
        name: "tray-icon",
        version: "0.19",
        license: "MIT / Apache-2.0",
        description: "系统托盘图标与菜单。",
    },
    ComponentRow {
        name: "notify-rust",
        version: "4.19",
        license: "MIT / Apache-2.0",
        description: "系统通知与提醒操作按钮。",
    },
    ComponentRow {
        name: "keyring",
        version: "3",
        license: "MIT / Apache-2.0",
        description: "同步密码持久会话（Windows 凭据库 / Keychain / Secret Service）。",
    },
    ComponentRow {
        name: "raw-window-handle",
        version: "0.6",
        license: "MIT / Apache-2.0",
        description: "读取原生窗口句柄，支持收进托盘与窗口置顶。",
    },
    ComponentRow {
        name: "windows",
        version: "0.61",
        license: "MIT / Apache-2.0",
        description: "Windows 通知身份（AUMID）与系统设置 WinRT API。",
    },
    ComponentRow {
        name: "global-hotkey",
        version: "0.8",
        license: "MIT / Apache-2.0",
        description: "非 Windows 平台全局热键 Alt+Shift+O。",
    },
    ComponentRow {
        name: "winresource",
        version: "0.1",
        license: "MIT",
        description: "构建期把品牌 .ico 嵌入 Windows 可执行文件。",
    },
    ComponentRow {
        name: "minisign-verify",
        version: "0.2",
        license: "MIT",
        description: "更新包签名校验。",
    },
    ComponentRow {
        name: "image",
        version: "0.25",
        license: "MIT / Apache-2.0",
        description: "品牌图与托盘图标的 PNG 解码。",
    },
    ComponentRow {
        name: "base64",
        version: "0.22",
        license: "MIT / Apache-2.0",
        description: "附件与密钥包的编码。",
    },
    ComponentRow {
        name: "anyhow",
        version: "1",
        license: "MIT / Apache-2.0",
        description: "应用装配层的错误上下文。",
    },
    ComponentRow {
        name: "semver",
        version: "1",
        license: "MIT / Apache-2.0",
        description: "更新版本比较。",
    },
    ComponentRow {
        name: "dirs",
        version: "6",
        license: "MIT / Apache-2.0",
        description: "数据目录解析。",
    },
    ComponentRow {
        name: "env_logger / log",
        version: "0.11 / 0.4",
        license: "MIT / Apache-2.0",
        description: "诊断日志。",
    },
    ComponentRow {
        name: "windows-sys",
        version: "0.61",
        license: "MIT / Apache-2.0",
        description: "Windows 原生 API：热键、自启、单实例与通知身份。",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_lists_are_non_empty_and_complete() {
        assert!(LICENSES.len() >= 10);
        assert!(COMPONENTS.len() >= 15);
        for row in LICENSES {
            assert!(!row.name.is_empty());
            assert!(!row.license.is_empty());
            assert!(row.homepage.starts_with("https://"));
        }
        for row in COMPONENTS {
            assert!(!row.name.is_empty());
            assert!(!row.version.is_empty());
            assert!(!row.description.is_empty());
        }
    }
}

/// 组件主页（关于 → 开源组件「打开主页」；按组件名匹配，未知返回 None）。
pub fn component_homepage(name: &str) -> Option<&'static str> {
    Some(match name {
        "gpui-kit" => "https://github.com/longbridge/gpui-kit",
        "gpui" => "https://github.com/zed-industries/gpui",
        "orbit-core" => "https://github.com/mecoren/orbit",
        "sqlx" => "https://github.com/launchbadge/sqlx",
        "tokio" => "https://tokio.rs",
        "chrono" => "https://github.com/chronotope/chrono",
        "serde / serde_json" => "https://serde.rs",
        "reqwest" => "https://github.com/seanmonstar/reqwest",
        "rfd" => "https://github.com/PolyMeilex/rfd",
        "tray-icon" => "https://github.com/tauri-apps/tray-icon",
        "notify-rust" => "https://github.com/hoodie/notify-rust",
        "keyring" => "https://github.com/hwchen/keyring-rs",
        "raw-window-handle" => "https://github.com/rust-windowing/raw-window-handle",
        "windows" => "https://github.com/microsoft/windows-rs",
        "global-hotkey" => "https://github.com/tauri-apps/global-hotkey",
        "winresource" => "https://github.com/BryceBSmith/winresource",
        "minisign-verify" => "https://github.com/jedisct1/rust-minisign-verify",
        "image" => "https://github.com/image-rs/image",
        "base64" => "https://github.com/marshallpierce/rust-base64",
        "anyhow" => "https://github.com/dtolnay/anyhow",
        "semver" => "https://github.com/dtolnay/semver",
        "dirs" => "https://github.com/dirs-dev/dirs-rs",
        "env_logger / log" => "https://github.com/rust-cli/env_logger",
        "windows-sys" => "https://github.com/microsoft/windows-rs",
        _ => return None,
    })
}
