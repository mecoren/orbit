use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use bytes::Bytes;
use reqwest::header::{AUTHORIZATION, HeaderMap};

use crate::sync::cancel::SyncCancelToken;
use crate::sync::error::{SyncError, transport_message};
use crate::sync_adapters::http_client::HttpClient;
use crate::sync_adapters::traits::{
    RemoteAssetKind, RemoteAssetObject, RemoteFile, SyncAdapter, UploadOutcome, UploadPrecondition,
};
use crate::webdav::{WebDavFileEntry, parse_propfind_response};

/// WebDAV 同步适配器配置
pub struct WebDavConfig {
    pub server_url: String,
    pub username: String,
    pub password: String,
    /// 请求超时秒数（0 = 默认 30s）
    pub timeout_secs: u64,
    /// 跳过 TLS 证书校验（自签名证书场景，用户显式开启）
    pub skip_tls_verify: bool,
}

/// WebDAV 同步适配器
///
/// 复用现有 webdav/ 模块的 PROPFIND 解析逻辑，
/// 新增 reqwest HTTP 请求层。
///
/// 目录存在性缓存：`ensure_directory` 对每个路径只 PROPFIND 一次，
/// 后续相同路径直接跳过，避免坚果云等限流严格的服务被频繁 PROPFIND 触发 503。
pub struct WebDavAdapter {
    http: HttpClient,
    config: WebDavConfig,
    /// 已确认存在的目录路径缓存（避免重复 PROPFIND）
    ///
    /// 使用 `Mutex<DirCache>` 而非 `tokio::sync::Mutex`：
    /// 检查/插入是同步快速操作，无需跨 await 持有锁。
    /// 适配器本身通过 `Arc<WebDavAdapter>` 共享，缓存跨克隆共享同一份。
    // bounded: MAX_CACHED_DIRS=512 条 FIFO 淘汰（F81；旧实现是无界 HashSet，
    // 随「≥8MiB 附件个数」单调增长且进程生命周期内永不回收）
    dir_cache: Mutex<DirCache>,
    /// N33 协作式取消令牌（仅增量同步链路绑定；备份/GC 不绑）
    cancel: std::sync::OnceLock<Arc<SyncCancelToken>>,
}

/// 目录存在性缓存的条目上界（F81）
///
/// 稳定条目只有 base_path + 固定布局目录（`tables/{表}`、`tombstones/{表}`、
/// `assets`、`assets_parts`、`crypto` 等，约 30 条），真正会随使用增长的是
/// `assets_parts/{hash}/`——**每个 ≥8MiB 附件一条**。旧实现是无界 `HashSet`，
/// 条目数只增不减。2GB 磁盘缓存上限意味着本地同时存在的附件本就有界，
/// 512 条足够覆盖；超出后按 FIFO 淘汰最旧，代价只是下次传同一附件时多一次
/// PROPFIND（缓存是纯优化，丢了不影响正确性）。
const MAX_CACHED_DIRS: usize = 512;

/// 递归列举的深度上限（F82）
///
/// 当前云端布局最深只有 `assets_parts/{hash}/`（2 层），16 层留足了将来
/// 分年归档（`backups/{年月}/`）之类的空间。越限**报错而非截断**：截断会
/// 让用户拿到一份短列表却以为完整（与 S3 侧 F73 同理）。
const MAX_LIST_DEPTH: usize = 16;

/// 递归列举的条目数上限（F82）
///
/// 防御「对着一个畸形/超大目录树做无界遍历」。取 10 万：正常布局差着几个
/// 数量级，而它真被触发时说明云端结构已经不对，报错比静默截断更有用。
const MAX_LIST_ENTRIES: usize = 100_000;

/// 拼接「相对 base_path 的路径」两段（`rel_dir` 为空表示起点）
fn join_relative(rel_dir: &str, segment: &str) -> String {
    if rel_dir.is_empty() {
        segment.to_string()
    } else {
        format!("{rel_dir}/{segment}")
    }
}

/// 判断 Depth:1 响应里的某个条目是不是「被查目录自身」（F83）
///
/// RFC 4918 规定 Depth:1 响应**包含被查资源自身**（首条目即目录本身）。递归
/// 列举时必须排除它，否则每个目录都会把自己当子目录再 PROPFIND 一次。
///
/// 两个条件缺一不可：
/// - `idx == 0`：RFC 保证自身在首位。只按路径匹配会把「路径恰好以目标目录
///   结尾」的合法子目录误判为自身而静默丢弃（列举 `b/backups` 时误伤
///   `…/sub/backups`）；
/// - `is_collection`：自身必然是集合，借此排除同名文件的巧合。
///
/// href 侧做**百分号解码**再比对：`href` 是服务端回传的编码形式，而
/// `self_href` 来自我们自己的原始未编码 target，目录名含空格/非 ASCII 时
/// 两侧对不上（`sub dir` vs `sub%20dir`）。不解码的后果不是多查一次，
/// 而是自身条目被当成子目录排队，`visited` 因每层多出一段而失效，
/// 一路撞穿 `MAX_LIST_DEPTH` 变成硬报错。只解码一侧是安全的：目录名字面
/// 含 `%20` 时 href 是 `%2520`，解码后正好还原成字面量。
fn is_self_entry(idx: usize, is_collection: bool, href: &str, self_href: &str) -> bool {
    if idx != 0 || !is_collection {
        return false;
    }
    // P2-3：`propfind::parse_propfind_response` 已按 RFC 4918 对 href 做过一次
    // 百分号解码（decode_href），这里不得再解一次——二次解码会把目录名里的
    // 字面量 `%20` 破坏成空格。
    href.trim_end_matches('/').ends_with(self_href)
}

/// 取 PROPFIND 条目的**单段**名（basename）
///
/// `display_name` 优先，但部分实现回传的是整条路径（而非末段），直接采用
/// 会把父路径塞进 `name`——这正是 P0-1「目录条目 basename 退化为整条 URL」
/// 的病灶形态。因此无论来源是 `display_name` 还是 `href`，都统一走
/// 「剥尾斜杠 → 取最后一段」，且**取不到就返回空串**（调用方跳过该条目），
/// 绝不回退成整条 URL。
fn entry_basename(display_name: &Option<String>, href: &str) -> String {
    let raw = display_name.as_deref().unwrap_or(href);
    raw.trim_end_matches('/')
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("")
        .to_string()
}

/// 已确认存在的目录路径集合（bounded: MAX_CACHED_DIRS 条，FIFO 淘汰最旧）
///
/// 用 `VecDeque` 而非 `HashSet` 以保留插入序（FIFO 需要）；上界只有 512，
/// 线性 `contains` 的最坏代价可忽略，换来「查/插/清」三件事都不需要第二个容器。
#[derive(Debug, Default)]
struct DirCache {
    entries: std::collections::VecDeque<String>,
}

impl DirCache {
    fn contains(&self, path: &str) -> bool {
        self.entries.iter().any(|p| p == path)
    }

    /// 记录一条已确认存在的路径（已存在则不重复占用上界）
    fn insert(&mut self, path: String) {
        if self.contains(&path) {
            return;
        }
        if self.entries.len() >= MAX_CACHED_DIRS {
            self.entries.pop_front();
        }
        self.entries.push_back(path);
    }

    fn clear(&mut self) {
        self.entries.clear();
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.entries.len()
    }
}

/// head.json 明文清单结构（S4 WebDAV 分片协议）
///
/// serde 序列化为 JSON 上传；下载侧解析。字段不含任何密钥材料
/// （sha256 是密文内容的哈希）。跨密钥防混片由 sha256 天然承担：
/// 确定性加密的 nonce 派生含 data_key——不同 Data Key 加密同一附件
/// 产出不同密文 → sha256 不同 → 续传判定失败 → 清目录重传。
#[derive(serde::Serialize, serde::Deserialize)]
struct AssetPartsHead {
    /// F80（2026-10-01 第六轮）：清单头版本（当前 1）。读侧拒绝高于 1 的版本
    /// ——字段演进（如分片粒度/编码变更）时，旧客户端拿到新头会静默误解析成
    /// 「清单不匹配 → 清目录重传」，明示版本才是可诊断的失败。旧头无此字段
    /// → default 0 → 视为 v1 兼容读取。
    #[serde(default)]
    v: u8,
    total: usize,
    size: usize,
    sha256: String,
}

impl WebDavAdapter {
    pub fn new(config: WebDavConfig) -> Result<Self, SyncError> {
        // timeout_secs=0 视为未设置，回落默认 30s
        let timeout = if config.timeout_secs == 0 {
            30
        } else {
            config.timeout_secs
        };
        let http = HttpClient::new(timeout, 3, config.skip_tls_verify)?;
        Ok(Self {
            http,
            config,
            dir_cache: Mutex::new(DirCache::default()),
            cancel: std::sync::OnceLock::new(),
        })
    }

    /// N33：已取消则返回 `SyncError::Cancelled`（未绑定令牌 = 永不取消）
    fn cancel_check(&self) -> Result<(), SyncError> {
        match self.cancel.get() {
            Some(token) => token.check(),
            None => Ok(()),
        }
    }

    /// 构建 Basic Auth 头
    fn auth_headers(&self) -> HeaderMap {
        let mut headers = HeaderMap::new();
        let credentials = base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            format!("{}:{}", self.config.username, self.config.password),
        );
        headers.insert(
            AUTHORIZATION,
            format!("Basic {}", credentials).parse().unwrap(),
        );
        headers
    }

    /// 构建完整的 WebDAV URL
    ///
    /// S2（2026-09-13 探查）：server_url 无 scheme 时补 https://（与 S3
    /// build_url 的 normalize 同口径）——无 scheme URL 会让 reqwest 请求
    /// 构造直接失败且错误归类误导排障。
    ///
    /// ## 路径必须百分号编码（F61，2026-09-30 第六轮）
    ///
    /// 此前 `path` 裸拼进 URL 字符串，交给 reqwest 解析。两个后果：
    ///
    /// 1. **`#` / `?` 截断**：`base_path` 或对象名含这两个字符时，URL 在它们处
    ///    截断（`#` 之后成为 fragment，`?` 之后成为 query）→ 请求打到**另一个
    ///    路径**上，且 status 看着「正常」（读到 404 或别人的对象）；
    /// 2. **空格 / 非 ASCII 依赖 reqwest 的隐式编码**：服务端按 RFC 3986 解码，
    ///    但不同实现（坚果云、Nextcloud、自建）对未编码字符的容忍度不同。
    ///
    /// 编码走 `sync_adapters::uri_encode`（与 S3 同一实现，保留 `/` 作分隔符）。
    /// 调用方一律传**原始未编码**路径——自编码会被二次编码成 `%2520`。
    fn build_url(&self, path: &str) -> String {
        // 2026-11-10：改走 S3 同一套 `normalize_endpoint`——它先清掉输入里的
        // 不可见字符（BOM/零宽空格，粘贴自带且肉眼不可见）、再按大小写不敏感
        // 判定 scheme。此前这里用 `starts_with` 判 scheme：`␁https://host` 或
        // `HTTPS://host` 都会被当成无 scheme 输入再补一层，请求打到
        // `https://␁https//host` / `https://HTTPS://host` 这种不存在的主机上。
        let base = crate::s3::normalize_endpoint(&self.config.server_url)
            .trim_end_matches('/')
            .to_string();
        let encoded = crate::sync_adapters::uri_encode(path, false);
        if encoded.starts_with('/') {
            format!("{}{}", base, encoded)
        } else {
            format!("{}/{}", base, encoded)
        }
    }

    /// 单对象 PUT（含父目录自愈与 409 重试），入参是已归一的 `Bytes`
    ///
    /// A13：`upload`（借用）与 `upload_owned`（移交所有权）共用这一段实现——
    /// 两份拷贝的逻辑是漂移之源，这里只留一份，差异只在 `Bytes` 怎么造出来。
    /// `put_with_retry` 内部每次尝试的 `.body(body.clone())` 是引用计数自增。
    async fn put_object_bytes(&self, path: &str, body: Bytes) -> Result<(), SyncError> {
        // 先确保父目录存在,避免 409 AncestorsNotFound
        // (如 path = "sync/data/file.waitsync" → 创建 sync/data 目录)
        if let Some(parent) = path.rsplit_once('/').map(|(p, _)| p)
            && !parent.is_empty()
        {
            self.ensure_directory(parent).await?;
        }

        let url = self.build_url(path);
        let headers = self.auth_headers();
        let first = self
            .http
            .put_with_retry(&url, headers.clone(), body.clone())
            .await;

        // S29（2026-09-14 审查）：dir_cache 失效处理——云端目录被外部删除后，
        // 缓存仍认为目录存在（ensure_directory 直接跳过 MKCOL），PUT 持续 409
        // 直至进程重启。409（AncestorsNotFound，父目录缺失语义）时清空缓存、
        // 重建目录链后重试一次；其余错误原样透传。
        // F32：判定改按 `AncestorsNotFound` 变体（`from_http_status` 按状态码
        // 构造），不再嗅探消息子串——嗅探会被 F34 的响应体截断打掉。
        match first {
            Err(SyncError::AncestorsNotFound { .. }) => {
                log::info!("[webdav] PUT 409 AncestorsNotFound：清空目录缓存并重建后重试 {path}");
                if let Ok(mut cache) = self.dir_cache.lock() {
                    cache.clear();
                }
                if let Some(parent) = path.rsplit_once('/').map(|(p, _)| p)
                    && !parent.is_empty()
                {
                    self.ensure_directory(parent).await?;
                }
                let headers = self.auth_headers();
                self.http.put_with_retry(&url, headers, body).await
            }
            other => other,
        }
    }

    /// 从本地文件流式 PUT（M1 云端流式化：备份包不再整包驻留）
    ///
    /// 与 [`Self::put_object_bytes`] 的差异只有请求体来源；目录预建与 409
    /// 重试语义完全一致（409 时清 dir_cache 重建目录链再试一次）。
    async fn put_object_file(
        &self,
        path: &str,
        local_path: &std::path::Path,
        total_len: u64,
    ) -> Result<(), SyncError> {
        if let Some(parent) = path.rsplit_once('/').map(|(p, _)| p)
            && !parent.is_empty()
        {
            self.ensure_directory(parent).await?;
        }

        let url = self.build_url(path);
        let headers = self.auth_headers();
        let first = self
            .http
            .put_file_with_retry(&url, headers, local_path, total_len)
            .await;

        match first {
            Err(SyncError::AncestorsNotFound { .. }) => {
                log::info!("[webdav] PUT 409 AncestorsNotFound：清空目录缓存并重建后重试 {path}");
                if let Ok(mut cache) = self.dir_cache.lock() {
                    cache.clear();
                }
                if let Some(parent) = path.rsplit_once('/').map(|(p, _)| p)
                    && !parent.is_empty()
                {
                    self.ensure_directory(parent).await?;
                }
                let headers = self.auth_headers();
                self.http
                    .put_file_with_retry(&url, headers, local_path, total_len)
                    .await
            }
            other => other,
        }
    }

    /// 确保目录存在,逐级创建(MKCOL)
    ///
    /// `path` 为目录路径(如 `sync/data` 或 `assets`),无需尾斜杠。
    /// 逐级创建每一级目录,当某级返回 409(父目录不存在)时,
    /// 自动递归向上创建所有缺失的父目录,然后重试当前目录。
    /// PROPFIND 预检查避免递归循环(父目录已存在但 MKCOL 仍 409 的场景)。
    ///
    /// 复用已有目录:每级先 PROPFIND 预检,存在则跳过 MKCOL,
    /// 避免 WebDAV 上已有同名文件夹时仍触发新建(路径大小写/尾斜杠不一致场景)。
    ///
    /// 目录存在性缓存:已确认存在的目录路径记录在 `dir_cache` 中,
    /// 后续相同路径直接跳过,避免对坚果云等限流严格的服务频繁 PROPFIND。
    async fn ensure_directory(&self, path: &str) -> Result<(), SyncError> {
        let clean_path = path.trim_matches('/');
        if clean_path.is_empty() {
            return Ok(());
        }

        // 缓存命中：路径已确认存在，直接跳过（避免 PROPFIND 请求）
        if let Ok(cache) = self.dir_cache.lock()
            && cache.contains(clean_path)
        {
            return Ok(());
        }

        // 按层级逐级创建:sync/data → 先创建 sync,再创建 sync/data
        let parts: Vec<&str> = clean_path.split('/').filter(|s| !s.is_empty()).collect();
        let mut current = String::new();

        for part in parts {
            if current.is_empty() {
                current = part.to_string();
            } else {
                current = format!("{}/{}", current, part);
            }
            // 缓存命中：该层级已确认存在，跳过
            let cached = self
                .dir_cache
                .lock()
                .map(|c| c.contains(&current))
                .unwrap_or(false);
            if cached {
                continue;
            }
            let url = self.build_url(&current);
            // 预检:目录已存在则直接跳过,复用 WebDAV 上已有文件夹
            if self.url_exists(&url).await? {
                // 缓存：该层级已确认存在
                if let Ok(mut cache) = self.dir_cache.lock() {
                    cache.insert(current.clone());
                }
                continue;
            }
            self.mkcol_with_retry(&url, 0).await?;
            // 缓存：该层级已成功创建
            if let Ok(mut cache) = self.dir_cache.lock() {
                cache.insert(current.clone());
            }
        }

        Ok(())
    }

    /// 对指定 URL 执行 MKCOL,409 时递归向上创建父目录
    ///
    /// WebDAV RFC 4918: MKCOL 返回 409 表示父目录不存在(AncestorsNotFound)。
    /// 此方法自动解析父目录 URL 并递归创建,直到成功或到达 host 根。
    ///
    /// 防循环策略:用 PROPFIND 检查父目录是否真实存在:
    /// - 父目录不存在 → 递归创建父目录,然后重试当前目录
    /// - 父目录已存在但 MKCOL 仍 409 → 真实错误(权限/目录名无效),不重试
    ///
    /// 幂等性保障:5xx(含 503)时先用 PROPFIND 检查目录是否已存在。
    /// 部分 WebDAV 服务器在过载时对 MKCOL 返回 503,但目录可能已被创建
    /// (前一次 MKCOL 请求到达但响应丢失)。此时视为成功,避免无谓重试。
    async fn mkcol_with_retry(&self, url: &str, depth: u32) -> Result<(), SyncError> {
        // 防止异常情况下的无限递归(正常路径不会超过 10 层)
        if depth > 10 {
            return Err(SyncError::Network {
                // F67（2026-09-30 第六轮）：F34 脱敏漏挂的最后一处 arm——
                // 此处曾直接内插原始 URL，会把内嵌的 user:password 写进错误串
                // （错误串一路进日志与 UI），与同函数下方两处口径不一致。
                message: format!(
                    "MKCOL 递归创建目录深度超限(>10): {}",
                    crate::sync::error::redact_userinfo(url)
                ),
                retryable: false,
            });
        }

        let headers = self.auth_headers();
        // F81：走 `send_idempotent`（总超时 + 幂等重试）。MKCOL 可重复发：
        // 已存在回 405/301/302、本层已把它们当成功，不产生额外副作用。
        let response = match self
            .http
            .send_idempotent(
                reqwest::Method::from_bytes(b"MKCOL").unwrap(),
                url,
                headers,
                None,
            )
            .await
        {
            Ok(r) => r,
            Err(e) => {
                // 5xx 耗尽 HTTP 级重试后：保留本函数原有的幂等自愈口径
                // ——部分服务器过载时对 MKCOL 回 503，但目录可能已在前一次
                // 请求里建好（响应丢失）。探一次存在性，存在即视为成功。
                if e.is_retryable() && self.url_exists(url).await? {
                    return Ok(());
                }
                return Err(e);
            }
        };

        let status = response.status().as_u16();
        match status {
            // 201 Created: 目录创建成功
            // 405 Method Not Allowed: 目录已存在(RFC 4918 标准行为)
            // 301/302: 重定向(目录已存在)
            201 | 301 | 302 | 405 => Ok(()),
            // 409 Conflict: 按 RFC 4918 表示父目录不存在(AncestorsNotFound)
            // 用 PROPFIND 检查父目录状态以决定递归或报错,避免死循环
            409 => {
                let body = response.text().await.unwrap_or_default();

                // 先检查目标目录是否已存在(部分非标准服务器对已存在目录返回 409)
                if self.url_exists(url).await? {
                    return Ok(());
                }

                // 目标目录确实不存在,检查父目录是否存在
                match Self::parent_url(url) {
                    Some(parent_url) => {
                        let parent_exists = self.url_exists(&parent_url).await?;

                        if parent_exists {
                            // 父目录已存在但 MKCOL 仍返回 409:
                            // 非祖先缺失,而是权限/名称等问题,直接报错避免死循环
                            Err(SyncError::Config {
                                field: "endpoint/path".to_string(),
                                message: format!(
                                    "无法创建云端目录「{}」: 父目录已存在但服务器拒绝创建(409)。\
                                     可能原因:目录名含非法字符、权限不足、或服务器限制。\
                                     服务器响应: {}",
                                    crate::sync::error::redact_userinfo(url),
                                    crate::sync::error::brief(&body)
                                ),
                            })
                        } else {
                            // 父目录不存在,递归创建后再重试当前目录
                            // (Box::pin 解决 async fn 递归限制)
                            Box::pin(self.mkcol_with_retry(&parent_url, depth + 1)).await?;
                            Box::pin(self.mkcol_with_retry(url, depth + 1)).await
                        }
                    }
                    None => {
                        // 已到达 host 根仍返回 409,无法继续创建
                        Err(SyncError::Config {
                            field: "endpoint".to_string(),
                            message: format!(
                                "无法创建云端目录「{}」: 服务器返回 409 AncestorsNotFound,\
                                 且已到达根目录仍无法创建。请检查 endpoint 是否指向有效的 WebDAV 路径。\
                                 服务器响应: {}",
                                crate::sync::error::redact_userinfo(url),
                                crate::sync::error::brief(&body)
                            ),
                        })
                    }
                }
            }
            // 5xx 服务端错误:先检查目录是否已存在,存在则视为成功(幂等)
            // 场景:服务器过载时对 MKCOL 返回 503,但前一次请求可能已创建目录
            500..=599 => {
                let body = response.text().await.unwrap_or_default();
                if self.url_exists(url).await? {
                    // 目录已存在,幂等返回成功
                    Ok(())
                } else {
                    Err(SyncError::Network {
                        message: format!(
                            "MKCOL 创建目录失败: HTTP {status}: {}",
                            crate::sync::error::brief(&body)
                        ),
                        retryable: true,
                    })
                }
            }
            _ => {
                let body = response.text().await.unwrap_or_default();
                Err(SyncError::Network {
                    message: format!(
                        "MKCOL 创建目录失败: HTTP {status}: {}",
                        crate::sync::error::brief(&body)
                    ),
                    retryable: false,
                })
            }
        }
    }

    /// 检查指定 URL 的资源是否存在(PROPFIND Depth:0)
    ///
    /// 用于 MKCOL 返回 409 时区分"父目录不存在"和"目录已存在"等场景,
    /// 避免盲目递归导致死循环。
    ///
    /// F31：207 不再恒等于「存在」——按 RFC 4918，服务器对**不存在**的资源
    /// 同样回 207 + 条目级 404（Nextcloud/坚果云均如此）。历史实现在 207 上
    /// 直接返回 true，于是 MKCOL 409 时「父目录其实不存在」被误判成「目录已
    /// 存在」，跳过递归创建，后续 PUT 继续 409。现按解析后的条目判定：
    /// multistatus 里有存活条目（至少一个 2xx propstat）才算存在。
    async fn url_exists(&self, url: &str) -> Result<bool, SyncError> {
        let mut headers = self.auth_headers();
        headers.insert("Depth", "0".parse().unwrap());
        headers.insert("Content-Type", "application/xml".parse().unwrap());

        let propfind_body = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:">
  <d:prop>
    <d:resourcetype/>
  </d:prop>
</d:propfind>"#;

        let response = self
            .http
            .send_idempotent(
                reqwest::Method::from_bytes(b"PROPFIND").unwrap(),
                url,
                headers,
                Some(propfind_body.to_string().into_bytes()),
            )
            .await?;

        let status = response.status().as_u16();
        // P1-12：与 propfind_depth1/list_all_files 同口径——坚果云等对不存在
        // 路径的 PROPFIND 回 409，也属「不存在」。
        if status == 404 || status == 409 {
            return Ok(false);
        }
        if !response.status().is_success() && status != 207 {
            let body = response.text().await.unwrap_or_default();
            return Err(SyncError::from_http_status(status, &body));
        }
        let xml = response.text().await.map_err(|e| SyncError::Network {
            message: transport_message("读取 PROPFIND 验证响应", &e),
            retryable: false,
        })?;
        let entries = parse_propfind_response(&xml).map_err(|e| SyncError::Network {
            message: format!("解析 PROPFIND XML 失败: {e}"),
            retryable: false,
        })?;
        Ok(!entries.is_empty())
    }

    /// 解析 URL 的父目录 URL
    ///
    /// 如 "https://host/dav/myfolder/sync" → Some("https://host/dav/myfolder")
    /// 如 "https://host/dav" → Some("https://host")  (host 根)
    /// 如 "https://host" → None  (无法再向上,已到根)
    fn parent_url(url: &str) -> Option<String> {
        // 去掉 query 和 fragment
        let url = url.split('?').next().unwrap_or(url);
        let url = url.split('#').next().unwrap_or(url);
        // 去掉末尾斜杠
        let url = url.trim_end_matches('/');

        // 定位 "://" 分隔符
        let scheme_end = url.find("://")?;
        // "://" 之后的部分(host/path)
        let after_scheme = &url[scheme_end + 3..];

        // 在 after_scheme 中找最后一个 '/'(即 path 的最后一段分隔符)
        let last_slash = after_scheme.rfind('/')?;
        // 截取到该 '/' 为止,即为父目录 URL
        let parent = &url[..scheme_end + 3 + last_slash];
        if parent.is_empty() {
            None
        } else {
            Some(parent.to_string())
        }
    }

    // ================================================================
    // S4 WebDAV 分片协议（2026-09-14 收口）
    //
    // WebDAV 无 multipart 标准协议，自造分片布局（云端）。分片根目录与单对象
    // 同前缀（F23）：`assets_dir` 的末段 `assets` 换成 `assets_parts`，故
    // base_path 下的同步走 `{base_path}/assets_parts/…`，不会写到分享根目录外：
    //   …/assets_parts/{hash}/head.json      # 明文清单（无密钥材料）
    //   …/assets_parts/{hash}/000000.bin …  # 密文分片
    //
    // head.json 字段：total（分片数）/ size（密文字节数）/ sha256（密文
    // 整体哈希）。跨密钥防混片由 sha256 天然承担：确定性加密（6a711d6）
    // 的 nonce 派生含 data_key——不同 Data Key 加密同一附件产出不同密文
    // → sha256 不同 → 续传判定失败 → 清目录重传。无需独立的 key 指纹
    // 字段，适配器也不必持有 crypto。
    //
    // 断点续传：上传前 HEAD 探测已存在的分片，大小等于本片期望大小才跳过。
    // **跳过只在清单已证明目录同源时启用**（F59）：清单的 size/total/sha256
    // 全等于本轮密文 ⇒ 目录内是本轮同一份密文 ⇒ 大小相等即内容相等。清理过的
    // 目录（清单不匹配或缺失）内容不可信，一律覆盖重传——否则 rekey 后的陈旧
    // 分片（同明文跨 Data Key 的密文长度必然相同）会被整片跳过，写出内容与
    // 清单不自洽的「完整」对象。
    // ================================================================

    /// 分片触发阈值（密文 ≥ 8MiB）与片大小（5MiB）——与 S3 侧同口径
    const PARTS_THRESHOLD: usize = 8 * 1024 * 1024;
    const PARTS_SIZE: usize = 5 * 1024 * 1024;

    /// 分片路径：`{parts_root}/{hash}/{index:06}.bin`
    ///
    /// `parts_root` 由入站对象路径推导（`asset_parts_target`），因此生产链路
    /// 带 base_path 前缀时分片同样落在 `{base_path}/assets_parts` 内（F23）。
    fn part_bin_path(parts_root: &str, hash: &str, index: usize) -> String {
        format!("{parts_root}/{hash}/{index:06}.bin")
    }

    /// 清单路径：`{parts_root}/{hash}/head.json`
    fn parts_head_path(parts_root: &str, hash: &str) -> String {
        format!("{parts_root}/{hash}/head.json")
    }

    /// 大附件分片上传（断点续传）
    ///
    /// `asset_path` 为触发本路径的单对象路径（可能带 base_path 前缀），
    /// `parts_root` 由它推导——二者都必须透传，缺前缀即把分片写到 base_path 之外。
    ///
    /// 1. 读 head.json：已有清单且 size/sha256 全一致 → 续传；
    ///    不一致（rekey 后密文不同，或上游异常）→ **先删清单再**清分片目录，
    ///    清理失败即本轮失败（F59：清理不可靠时继续上传会产出内容不自洽的对象）
    /// 2. 逐片：**仅续传模式下** HEAD 探测跳过（Content-Length 等于本片大小）；
    ///    清理过的目录一律覆盖重传（F59）
    /// 3. 全部片就位后**最后**写 head.json——清单是「完整」信号，读侧
    ///    只在清单存在时拼装，中断留下的半成品目录不可读
    async fn upload_asset_parts(
        &self,
        hash: &str,
        parts_root: &str,
        asset_path: &str,
        encrypted: &[u8],
    ) -> Result<(), SyncError> {
        self.cancel_check()?;
        let total = encrypted.len().div_ceil(Self::PARTS_SIZE);
        let head = AssetPartsHead {
            v: 1,
            total,
            size: encrypted.len(),
            sha256: crate::crypto::sha256::sha256_hex(encrypted),
        };
        let reusable = self.prepare_parts_upload(hash, parts_root, &head).await?;

        // 逐片上传：已存在且大小一致 → 跳过（断点续传核心）
        for index in 0..total {
            // N33：每片前检查取消。未写 head.json 的半成品目录下轮
            // prepare 判定为不可续传并整体清理，无需在这里删片
            self.cancel_check()?;
            let start = index * Self::PARTS_SIZE;
            let end = std::cmp::min(start + Self::PARTS_SIZE, encrypted.len());
            let chunk = &encrypted[start..end];
            let part_path = Self::part_bin_path(parts_root, hash, index);
            // F59：跳过的前提是「目录已被清单证明与本轮密文同源」（reusable）——
            // 确定性加密下同一密文的同片字节必然一致，大小相等才是内容相等的
            // 可靠代理；清理过/新建的目录内容不可信，必须覆盖重传
            if reusable
                && let Some(existing_len) = self.remote_file_size(&part_path).await?
                && existing_len == chunk.len() as u64
            {
                continue;
            }
            // 分片 PUT：长窗口单次 PUT（120s 总超时覆盖发送阶段——客户端
            // 默认 read_timeout 不覆盖 PUT 上行，慢速上行会被中途掐断）；
            // 外层业务级 with_retry 兜底整链路重试
            if let Some(parent) = part_path.rsplit_once('/').map(|(p, _)| p) {
                self.ensure_directory(parent).await?;
            }
            let url = self.build_url(&part_path);
            let headers = self.auth_headers();
            self.http
                .put_part_once(&url, headers, chunk.to_vec())
                .await?;
        }

        self.finish_parts_upload(hash, parts_root, asset_path, &head)
            .await
    }

    /// 分片上传（**从本地文件按块读取**，M3/T1.1）
    ///
    /// 与 [`Self::upload_asset_parts`] 语义完全一致，区别只在分片来源：
    /// 这里逐片 `read_exact` 5MiB，内存峰值 = 单片大小，与附件大小无关。
    /// 清单 sha256 先按 64KiB 块流式算一遍（与 S3 的 `put_object_file` 同口径：
    /// 两遍磁盘顺序读换取流式 + 完整性背书）。
    async fn upload_asset_parts_file(
        &self,
        hash: &str,
        parts_root: &str,
        asset_path: &str,
        local_path: &std::path::Path,
        total_len: u64,
    ) -> Result<(), SyncError> {
        use tokio::io::AsyncReadExt;

        self.cancel_check()?;
        let total = total_len.div_ceil(Self::PARTS_SIZE as u64) as usize;
        let (size, sha256) = file_size_and_sha256(local_path).await?;
        let head = AssetPartsHead {
            v: 1,
            total,
            size: size as usize,
            sha256,
        };
        let reusable = self.prepare_parts_upload(hash, parts_root, &head).await?;

        let mut file = tokio::fs::File::open(local_path)
            .await
            .map_err(|e| SyncError::Network {
                message: format!("打开待上传附件失败: {e}"),
                retryable: false,
            })?;
        let mut remaining = size;
        for index in 0..total {
            // N33：每片前检查取消（读取/加密之前），避免取消后仍逐片读盘
            self.cancel_check()?;
            let expected = remaining.min(Self::PARTS_SIZE as u64) as usize;
            let mut chunk = vec![0u8; expected];
            file.read_exact(&mut chunk)
                .await
                .map_err(|e| SyncError::Network {
                    message: format!("读取待上传附件失败（第 {index} 片）: {e}"),
                    retryable: false,
                })?;
            remaining -= expected as u64;

            let part_path = Self::part_bin_path(parts_root, hash, index);
            if reusable
                && let Some(existing_len) = self.remote_file_size(&part_path).await?
                && existing_len == expected as u64
            {
                continue;
            }
            if let Some(parent) = part_path.rsplit_once('/').map(|(p, _)| p) {
                self.ensure_directory(parent).await?;
            }
            let url = self.build_url(&part_path);
            let headers = self.auth_headers();
            self.http.put_part_once(&url, headers, chunk).await?;
        }

        self.finish_parts_upload(hash, parts_root, asset_path, &head)
            .await
    }

    /// 清单检查 + 不匹配时清目录；返回是否可续传
    async fn prepare_parts_upload(
        &self,
        hash: &str,
        parts_root: &str,
        head: &AssetPartsHead,
    ) -> Result<bool, SyncError> {
        let head_path = Self::parts_head_path(parts_root, hash);
        // F82：记下云端旧清单声明的片数，供清理时确定删除上界。
        // 读不出/读失败时为 None——此时只能按本轮片数清理（见 `delete_parts_dir`）。
        let mut existing_total: Option<usize> = None;
        let reusable = match self.download(&head_path).await {
            Ok(bytes) => {
                let existing: serde_json::Result<AssetPartsHead> = serde_json::from_slice(&bytes);
                if let Ok(h) = &existing {
                    existing_total = Some(h.total);
                }
                if existing.is_ok_and(|h| {
                    h.size == head.size && h.total == head.total && h.sha256 == head.sha256
                }) {
                    log::info!(
                        "[webdav parts] 续传模式：{hash} 已有匹配清单（{} 片）",
                        head.total
                    );
                    true
                } else {
                    log::info!("[webdav parts] 清单不匹配（rekey 或密文变化），清目录重传 {hash}");
                    false
                }
            }
            Err(e) if e.is_not_found() => false,
            Err(e) => return Err(e),
        };
        if !reusable {
            // F59：清单不匹配 ⇒ 目录内容不可信，必须清干净才能继续——清理失败
            // 直接上抛（外层重试），不再「尽力而为」。旧实现把失败仅记日志，随后
            // 逐片按 size 跳过 stale 分片，最终写出声明本轮密文的 head.json、目录里
            // 却是旧密文 → 读侧拼装 sha256 校验失败（retryable=false）→ 对象永久
            // 不可读，每轮重试都被同一判据拒掉
            //
            // F82：上界取「云端旧片数」与「本轮片数」的较大者——只按本轮片数删会
            // 漏掉旧轮次多出来的尾片，只按旧片数删则在本轮更大时漏删。旧清单读不
            // 出来时退回本轮片数（此前的 10000 魔数已随该退化路径一并移除）。
            let cleanup_bound = existing_total.unwrap_or(0).max(head.total);
            self.delete_parts_dir(hash, parts_root, cleanup_bound)
                .await?;
        }
        Ok(reusable)
    }

    /// 全部片就位后写清单 + 删除旧单对象（rekey 对账）
    async fn finish_parts_upload(
        &self,
        hash: &str,
        parts_root: &str,
        asset_path: &str,
        head: &AssetPartsHead,
    ) -> Result<(), SyncError> {
        let head_path = Self::parts_head_path(parts_root, hash);
        let head_json = serde_json::to_vec(head).map_err(|e| SyncError::Network {
            message: format!("序列化分片清单失败: {e}"),
            retryable: false,
        })?;
        self.upload(&head_path, &head_json).await?;

        // 删除旧单对象（rekey 对账）：分片就位后清掉同名单对象——
        // 读侧优先命中单对象，残留旧 Key 密文会导致他端解密失败。
        // 404（本就无旧对象，大附件首传走分片）忽略；其余失败透传
        // （留旧对象 = 他端解密报错，不如本轮失败重试）
        if let Err(e) = self.delete(asset_path).await
            && !e.is_not_found()
        {
            return Err(e);
        }
        Ok(())
    }

    /// 轻量存在性探测（HEAD），**只看状态码，不看 `Content-Length`**
    ///
    /// F57（2026-09-30 第六轮）：`exists` 此前直接复用 `remote_file_size`，
    /// 而后者在缺 `Content-Length` 时返回 `None`（部分实现对 HEAD 不回该头，
    /// 或用 `Transfer-Encoding: chunked`）→ 存在的对象被判「不存在」。后果不是
    /// 报错而是**静默走错分支**：附件差集每轮空跑重传、S7 空列表防御的首传三分叉
    /// 探测误放行、pull 的活跃引用判定失真。
    async fn remote_exists(&self, path: &str) -> Result<bool, SyncError> {
        let url = self.build_url(path);
        let headers = self.auth_headers();
        // F81：HEAD 幂等纯读，走 `send_idempotent` 拿总超时 + 瞬断重试
        let response = self
            .http
            .send_idempotent(reqwest::Method::HEAD, &url, headers, None)
            .await?;
        SyncError::classify_head_status(response.status().as_u16())
    }

    /// 探测远端文件大小（HEAD）
    ///
    /// `Ok(None)` 有两种成因，调用方必须自己判断能否接受：**对象不存在**，或
    /// **对象存在但服务端未回 `Content-Length`**。判存在请用 `remote_exists`。
    async fn remote_file_size(&self, path: &str) -> Result<Option<u64>, SyncError> {
        let url = self.build_url(path);
        let headers = self.auth_headers();
        let response = self
            .http
            .send_idempotent(reqwest::Method::HEAD, &url, headers, None)
            .await?;
        match SyncError::classify_head_status(response.status().as_u16())? {
            true => Ok(response
                .headers()
                .get(reqwest::header::CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok())),
            false => Ok(None),
        }
    }

    /// 单个对象的 GET（不含分片回退）
    ///
    /// F32：坚果云在父目录不存在时对 GET 返回 409 AncestorsNotFound，
    /// `from_http_status` 现按状态码产出 `AncestorsNotFound` 变体、
    /// `is_not_found()` 已含该变体——调用方（`download` 的分片回退、
    /// 清单探测）按类型判定即可，不再需要在此按消息子串改写为 NotFound。
    async fn download_object(&self, path: &str) -> Result<Bytes, SyncError> {
        let url = self.build_url(path);
        let headers = self.auth_headers();
        self.http.get_with_retry(&url, headers).await
    }

    /// 分片拼装下载：读 head.json → 逐片下载 → 拼接 + 大小/sha256 校验
    async fn download_asset_parts(&self, hash: &str, parts_root: &str) -> Result<Bytes, SyncError> {
        self.cancel_check()?;
        let head_path = Self::parts_head_path(parts_root, hash);
        let head_bytes = self.download(&head_path).await?;
        let head: AssetPartsHead =
            serde_json::from_slice(&head_bytes).map_err(|e| SyncError::Network {
                message: format!("解析分片清单失败: {e}"),
                retryable: false,
            })?;
        // F80：版本门禁——新版本头的字段语义可能已变，静默续拼装=内容损坏
        if head.v > 1 {
            return Err(SyncError::Network {
                message: format!(
                    "分片清单版本 {} 高于本客户端支持的上限 1，请升级应用后重试",
                    head.v
                ),
                retryable: false,
            });
        }
        // 不用 with_capacity(head.size)：head.json 是明文清单，size 由服务端
        // 提供，预分配会把「篡改一个数字」放大成本地分配风暴；拼装后与
        // head.size 不符本来就会被下面的校验拒掉
        let mut assembled = Vec::new();
        for index in 0..head.total {
            // N33：每片前检查取消，避免取消后仍把剩余分片全下完
            self.cancel_check()?;
            let part_path = Self::part_bin_path(parts_root, hash, index);
            // A13：分片下载返回 `Bytes`，拼装是分片协议固有的一次复制
            // （拼装结果与分片大小同量级，而单对象路径已无复制）
            let part = self.download(&part_path).await?;
            assembled.extend_from_slice(&part);
        }
        // 校验：清单声明的大小与整体 sha256 必须匹配（防分片目录被
        // 外部篡改/混入异源分片）
        if assembled.len() != head.size {
            return Err(SyncError::Network {
                message: format!(
                    "分片拼装大小不符：期望 {} 实际 {}（{hash}）",
                    head.size,
                    assembled.len()
                ),
                retryable: false,
            });
        }
        let actual = crate::crypto::sha256::sha256_hex(&assembled);
        if actual != head.sha256 {
            return Err(SyncError::Network {
                message: format!("分片拼装 sha256 校验失败（{hash}），疑似分片损坏或被篡改"),
                retryable: false,
            });
        }
        Ok(Bytes::from(assembled))
    }

    /// 分片拼装下载到文件（逐片 append，峰值 = 单片大小）
    ///
    /// 与 `download_asset_parts` 同语义（清单版本门禁 + 大小/sha256 校验），
    /// 只是不把整包拼进内存：每片流式写入同一目标文件，最后按 64KiB 块
    /// 重算整文件 sha256 校验。失败时删除目标，避免半截文件被当成缓存。
    async fn download_asset_parts_to_file(
        &self,
        hash: &str,
        parts_root: &str,
        target: &std::path::Path,
    ) -> Result<u64, SyncError> {
        self.cancel_check()?;
        let head_path = Self::parts_head_path(parts_root, hash);
        let head_bytes = self.download(&head_path).await?;
        let head: AssetPartsHead =
            serde_json::from_slice(&head_bytes).map_err(|e| SyncError::Network {
                message: format!("解析分片清单失败: {e}"),
                retryable: false,
            })?;
        if head.v > 1 {
            return Err(SyncError::Network {
                message: format!(
                    "分片清单版本 {} 高于本客户端支持的上限 1，请升级应用后重试",
                    head.v
                ),
                retryable: false,
            });
        }

        // 先清空目标（append 语义依赖起点为 0）
        if let Err(e) = tokio::fs::write(target, b"").await {
            return Err(SyncError::Network {
                message: format!("创建下载目标文件失败: {e}"),
                retryable: false,
            });
        }
        for index in 0..head.total {
            // N33：每片前检查取消；命中即删除半截目标文件（否则会被当成缓存）
            if let Err(e) = self.cancel_check() {
                let _ = tokio::fs::remove_file(target).await;
                return Err(e);
            }
            let part_path = Self::part_bin_path(parts_root, hash, index);
            let url = self.build_url(&part_path);
            let headers = self.auth_headers();
            if let Err(e) = self
                .http
                .get_to_file_with_retry(&url, headers, target, true)
                .await
            {
                let _ = tokio::fs::remove_file(target).await;
                return Err(e);
            }
        }

        match file_size_and_sha256(target).await {
            Ok((size, actual)) => {
                if size as usize != head.size {
                    let _ = tokio::fs::remove_file(target).await;
                    return Err(SyncError::Network {
                        message: format!(
                            "分片拼装大小不符：期望 {} 实际 {}（{hash}）",
                            head.size, size
                        ),
                        retryable: false,
                    });
                }
                if actual != head.sha256 {
                    let _ = tokio::fs::remove_file(target).await;
                    return Err(SyncError::Network {
                        message: format!(
                            "分片拼装 sha256 校验失败（{hash}），疑似分片损坏或被篡改"
                        ),
                        retryable: false,
                    });
                }
                Ok(size)
            }
            Err(e) => {
                let _ = tokio::fs::remove_file(target).await;
                Err(e)
            }
        }
    }

    /// 删除分片目录——**先删清单，再由分片尽力而为**
    ///
    /// F59（2026-09-30 第六轮）：原实现「逐片 DELETE 后删清单、失败仅记日志」让清理
    /// 变成不可靠操作，而调用方（`upload_asset_parts` 的清单不匹配分支）依赖「清理后
    /// 目录内容不再被当成同源」这一前提。现在把顺序倒过来并分级上报：
    ///
    /// 1. **先删 head.json**（读侧只在清单存在时拼装）——清单消失即目录立刻不可读，
    ///    残留分片退化成无害孤儿；删除失败（非 404）返回 `Err` 由外层重试。顺序
    ///    不可颠倒：先删片后删清单时，任一片删除失败都会让「不匹配的清单 + 陈旧
    ///    分片」组合继续存活，读侧持续走到拼装 sha256 校验失败。
    /// 2. 分片按**已知片数**删除（F82），不再「首个 404 即停 + 10000 上限」。
    ///    旧写法有两个洞：(a) 编号出现空洞（`000002` 先被外部删掉）时会在
    ///    `000002` 提前收工，`000003..` 永久残留——它们无清单不可读，但一直
    ///    占着网盘空间，且下轮覆盖重传也不会清掉；(b) `0..10_000` 是个与
    ///    业务无关的魔数：真要触顶得是 50GB 附件（单文件上限 50MB ⇒ 10 片），
    ///    可它同时**掩盖**了「片数未知」这件事——未知时我们并不知道该删几个。
    ///    现在由调用方把「云端旧清单声明的片数」与「本轮片数」的较大者传进来，
    ///    循环上界因此有了来源，10_000 魔数得以删除。
    ///    失败仍仅记日志：孤儿分片无清单不可读，也不参与 `list_assets` 差集
    ///    （不会被拉回），且清单已删 ⇒ 下一轮必走覆盖重传。
    async fn delete_parts_dir(
        &self,
        hash: &str,
        parts_root: &str,
        max_parts: usize,
    ) -> Result<(), SyncError> {
        if let Err(e) = self.delete(&Self::parts_head_path(parts_root, hash)).await
            && !e.is_not_found()
        {
            log::warn!("[webdav parts] 删除分片清单失败（清理未完成，本轮判失败）: {e}");
            return Err(e);
        }
        for index in 0..max_parts {
            let part_path = Self::part_bin_path(parts_root, hash, index);
            match self.delete(&part_path).await {
                Ok(()) => {}
                // 404 只跳过、不再 break：编号有洞时要继续往后删（见上）
                Err(e) if e.is_not_found() => {}
                Err(e) => {
                    log::info!("[webdav parts] 删除分片失败（继续）: {e}");
                }
            }
        }
        Ok(())
    }

    /// 列出 `{parts_root}/` 下的一级子目录名（即分片附件的 hash 集合）
    ///
    /// 一次 Depth:1 PROPFIND 取目录条目（404/409 视为空目录）
    ///
    /// `list_assets` 与 `list_assets_with_meta` 共用：两处都要「列一层、
    /// 拿 size/mtime/etag」，此前各写一份请求/状态码/解析样板。分片根目录
    /// 不存在（从未上传过大附件）是常态，不能当错误上报。
    async fn propfind_depth1(&self, dir_path: &str) -> Result<Vec<WebDavFileEntry>, SyncError> {
        let url = self.build_url(&format!("{dir_path}/"));
        let mut headers = self.auth_headers();
        headers.insert("Depth", "1".parse().unwrap());
        headers.insert("Content-Type", "application/xml".parse().unwrap());
        let propfind_body = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:">
  <d:prop>
    <d:resourcetype/>
    <d:getcontentlength/>
    <d:getlastmodified/>
    <d:getetag/>
  </d:prop>
</d:propfind>"#;
        let response = self
            .http
            .send_idempotent(
                reqwest::Method::from_bytes(b"PROPFIND").unwrap_or(reqwest::Method::GET),
                &url,
                headers,
                Some(propfind_body.to_string().into_bytes()),
            )
            .await?;
        let status = response.status().as_u16();
        // 404/409：目录不存在（首次使用或从未分片上传），空目录语义
        if status == 404 || status == 409 {
            return Ok(Vec::new());
        }
        if !response.status().is_success() && status != 207 {
            let body = response.text().await.unwrap_or_default();
            return Err(SyncError::from_http_status(status, &body));
        }
        let xml = response.text().await.map_err(|e| SyncError::Network {
            message: transport_message("读取 PROPFIND 响应", &e),
            retryable: false,
        })?;
        parse_propfind_response(&xml).map_err(|e| SyncError::Network {
            message: format!("解析 PROPFIND XML 失败: {e}"),
            retryable: false,
        })
    }

    /// 专用 PROPFIND：`list_all_files` 过滤目录条目（is_collection），
    /// 拿不到 {hash}/ 子目录。目录不存在（从未有分片附件）返回空。
    async fn list_parts_hashes(&self, parts_root: &str) -> Result<Vec<String>, SyncError> {
        let url = self.build_url(&format!("{parts_root}/"));
        let mut headers = self.auth_headers();
        headers.insert("Depth", "1".parse().unwrap());
        headers.insert("Content-Type", "application/xml".parse().unwrap());
        let propfind_body = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:">
  <d:prop>
    <d:resourcetype/>
  </d:prop>
</d:propfind>"#;
        let response = self
            .http
            .send_idempotent(
                reqwest::Method::from_bytes(b"PROPFIND").unwrap_or(reqwest::Method::GET),
                &url,
                headers,
                Some(propfind_body.to_string().into_bytes()),
            )
            .await?;
        let status = response.status().as_u16();
        if status == 404 || status == 409 {
            return Ok(Vec::new());
        }
        if !response.status().is_success() && status != 207 {
            let body = response.text().await.unwrap_or_default();
            return Err(SyncError::from_http_status(status, &body));
        }
        let xml = response.text().await.map_err(|e| SyncError::Network {
            message: transport_message("读取 PROPFIND 响应", &e),
            retryable: false,
        })?;
        let entries = parse_propfind_response(&xml).map_err(|e| SyncError::Network {
            message: format!("解析 PROPFIND XML 失败: {e}"),
            retryable: false,
        })?;
        // 只取目录条目（{hash}/ 子目录）；assets_parts/ 自身（首条目，
        // href 与请求 URL 同路径）也会出现——用「目录且非根」过滤
        Ok(entries
            .into_iter()
            .filter(|e| e.is_collection && !e.href.is_empty())
            .map(|e| entry_basename(&e.display_name, &e.href))
            .filter(|name| !name.is_empty() && name != "assets_parts")
            .collect())
    }
}

#[async_trait]
impl SyncAdapter for WebDavAdapter {
    fn attach_cancel(&self, token: Arc<SyncCancelToken>) {
        // 每次同步都会构造新适配器，绑一次即可；忽略重复绑定
        let _ = self.cancel.set(token);
    }

    fn is_cancelled(&self) -> bool {
        self.cancel
            .get()
            .map(|token| token.is_cancelled())
            .unwrap_or(false)
    }
    /// 列举 `base_path` 下的文件，**递归**（F82）
    ///
    /// ## 为什么改成递归（F32 收口）
    ///
    /// 本方法此前是 `Depth:1` 单层，且 `name` 取 basename。它与 S3 侧
    /// （`ListObjectsV2 prefix=…` 递归、`name` = 相对路径）在**两个维度上**
    /// 都不等价：WebDAV 漏掉二级及更深的目录，同名文件还会互相覆盖。
    /// 当年之所以能相安无事，只是因为云端布局恰好是「base_path 下一层」；
    /// 一旦引入嵌套（例如 `backups/{年月}/xxx.orfullsync`），WebDAV 侧会
    /// **静默漏项**——调用方拿到的是一份看起来正常的短列表，没有任何报错。
    ///
    /// 现按 S3 的契约对齐：`name` = 相对 `base_path` 的路径（可含 `/`），
    /// 子目录逐层下探。
    ///
    /// ## 逐层下探而非 `Depth: infinity`（F82）
    ///
    /// RFC 4918 允许 `Depth: infinity`，但**主流服务端出于防滥用/防 DoS
    /// 默认禁用**（Nextcloud 即如此），发了多半回 403 或被网关改写。逐层
    /// `Depth:1` + 广度优先是唯一在两端都稳的做法，代价是每个子目录一次
    /// PROPFIND——对当前布局（`backups/` 下全是平铺文件，无子目录）请求数
    /// 与改前**完全相同**。
    ///
    /// ## 空 `base_path` 仍是单层探测（F82 契约）
    ///
    /// 双壳连接测试传空串。对着网盘**分享根**做递归 = 遍历用户整个云盘，
    /// 既是分钟级请求也会在限流服务端（坚果云约 1 req/s）直接触发 503 风暴。
    /// 故空 prefix 保留单层；这条边界同时写进了 trait 契约。
    ///
    /// ## 广度优先 + 环防护
    ///
    /// 服务端若返回指向祖先的条目（畸形 href / 符号链接），朴素递归会
    /// 无限下探。`visited` 集合按**已请求的相对路径**去重，天然挡住环。
    /// 另有深度与条目数两道硬上限，越限**报错而非截断**——与 S3 侧 F73
    /// 「`IsTruncated=true` 却无游标 → 拒绝返回不完整列表」同一口径：
    /// 宁可让用户看到「云端结构异常」，也不要一份短列表冒充完整结果。
    async fn list_all_files(&self, base_path: &str) -> Result<Vec<RemoteFile>, SyncError> {
        self.cancel_check()?;
        let mut headers = self.auth_headers();
        headers.insert("Depth", "1".parse().unwrap());
        headers.insert("Content-Type", "application/xml".parse().unwrap());

        // 请求 resourcetype 以识别目录条目（RFC 4918 标准）：目录若不被过滤，
        // 其尾斜杠 href 会使 basename 提取退化为整条 URL 混入文件列表，
        // 污染 cloud_has_module_data 探测与附件 diff（见 07 排查报告 P0-1）。
        // F26：getetag 一并申请——不申请则服务端不回，列举侧永远拿不到并发令牌。
        let propfind_body = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:">
  <d:prop>
    <d:resourcetype/>
    <d:getcontentlength/>
    <d:getlastmodified/>
    <d:getetag/>
  </d:prop>
</d:propfind>"#;

        // 空 base_path = 连通性探测（双壳连接测试），**不下探**（见方法文档）。
        // 这一条是安全边界而非性能优化：空 prefix 的目标目录是网盘分享根，
        // 对它递归 = 遍历用户整个云盘，在限流服务端上必然把请求打成风暴。
        // F83：初版递归实现漏了这个闸门，会从分享根一路下探。
        let recurse = !base_path.trim().is_empty();

        // 递归广度优先：`pending` 存「相对 base_path 的待查目录」（空串 = 起点）
        let mut pending: std::collections::VecDeque<String> =
            std::collections::VecDeque::from([String::new()]);
        let mut visited: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut files: Vec<RemoteFile> = Vec::new();

        while let Some(rel_dir) = pending.pop_front() {
            if !visited.insert(rel_dir.clone()) {
                continue;
            }
            if rel_dir.matches('/').count() + usize::from(!rel_dir.is_empty()) > MAX_LIST_DEPTH {
                return Err(SyncError::Network {
                    message: format!(
                        "WebDAV 列举深度超过 {} 层（目录 {rel_dir}）：云端目录结构异常，\
                         已中止以免无限下探",
                        MAX_LIST_DEPTH
                    ),
                    retryable: false,
                });
            }
            if files.len() >= MAX_LIST_ENTRIES {
                return Err(SyncError::Network {
                    message: format!(
                        "WebDAV 列举条目数超过 {}（目录 {rel_dir}）：拒绝返回不完整列表，\
                         请检查云端目录结构",
                        MAX_LIST_ENTRIES
                    ),
                    retryable: false,
                });
            }

            // 请求路径 = base_path + 相对目录（与 `build_url` 的拼接口径一致）
            let target = if rel_dir.is_empty() {
                base_path.to_string()
            } else {
                format!("{}/{}", base_path.trim_end_matches('/'), rel_dir)
            };
            let url = self.build_url(&target);
            // F83：本目录自身在响应里的判定锚点。RFC 4918 的 Depth:1 响应
            // **包含被查资源自身**（首条目即目录本身），初版递归实现没排除它，
            // 于是每个目录都会把自己当成子目录再查一次（一次注定 404 的
            // PROPFIND），深度越大浪费越多——对 1 req/s 的服务是实打实的代价。
            // 锚点带前导 `/`：`/dav/xbackup` 不会误判成 `/…/backup` 的自身条目。
            let self_href = format!("/{}", target.trim_matches('/').trim_end_matches('/'));

            let response = self
                .http
                .send_idempotent(
                    reqwest::Method::from_bytes(b"PROPFIND").unwrap_or(reqwest::Method::GET),
                    &url,
                    headers.clone(),
                    Some(propfind_body.to_string().into_bytes()),
                )
                .await?;

            let status = response.status().as_u16();
            // 404: 目录不存在,视为空目录(首次同步时目录尚未创建)
            // 409: WebDAV 语义同「这条路径现在不在」（坚果云对不存在路径回 409）
            if status == 404 || status == 409 {
                continue;
            }
            // S11（2026-09-13 探查，基线 P1-1）：非 2xx 错误走统一状态码框架
            // from_http_status——此前手写 Network{retryable:false} 让 5xx 不可
            // 重试（与统一框架相反）、body 丢弃（限流标识不可识别）、401/403
            // 被归为 Network 误导排障方向。
            if !response.status().is_success() && status != 207 {
                let body = response.text().await.unwrap_or_default();
                return Err(SyncError::from_http_status(status, &body));
            }

            let xml = response.text().await.map_err(|e| SyncError::Network {
                message: transport_message("读取 PROPFIND 响应", &e),
                retryable: false,
            })?;

            let entries = parse_propfind_response(&xml).map_err(|e| SyncError::Network {
                message: format!("解析 PROPFIND XML 失败: {e}"),
                retryable: false,
            })?;

            for (idx, e) in entries.into_iter().enumerate() {
                // 空 href 条目无处定位，跳过（原实现的 filter 语义）
                if e.href.is_empty() {
                    continue;
                }
                // P2-3：parse_propfind_response 已统一解码一次 href，这里直接复用，
                // 不再二次解码（字面 `%20` 目录会被二次解码破坏）。
                let href_decoded = e.href.clone();
                // 目录自身条目既不是文件也不该再下探（判定含解码，收敛在函数内）
                if is_self_entry(idx, e.is_collection, &e.href, &self_href) {
                    continue;
                }
                // 取单段名：display_name 可能是服务端回传的**整条路径**
                // （部分实现如此），先剥尾斜杠再取最后一段；缺失时从 href 取。
                // 这一步是 P0-1 的原始病灶（目录条目 basename 退化为整条 URL）。
                // href 传解码后的值：否则「从 href 取名」拿到 `sub%20dir`，
                // 拼 URL 时再编码一次变 `sub%2520dir`，请求打到不存在的路径。
                let segment = entry_basename(&e.display_name, &href_decoded);
                if segment.is_empty() {
                    continue;
                }
                if e.is_collection {
                    // 空 prefix 不下探（F83：分享根递归 = 遍历用户整个云盘）
                    if recurse {
                        pending.push_back(join_relative(&rel_dir, &segment));
                    }
                } else {
                    files.push(RemoteFile {
                        name: join_relative(&rel_dir, &segment),
                        size: e.content_length.unwrap_or(0) as u64,
                        last_modified: e
                            .last_modified
                            .as_deref()
                            .and_then(|s| chrono::DateTime::parse_from_rfc2822(s).ok())
                            .map(|dt| dt.timestamp())
                            .unwrap_or(0),
                        etag: e.etag,
                    });
                }
            }
        }

        Ok(files)
    }

    /// 下载：单对象 404 且路径是附件对象 → 回退分片拼装（S4 + F23）
    ///
    /// 回退必须挂在**路径级** `download` 上：生产链路全经 `BasePathAdapter`，
    /// 它只调 `inner.download(join(asset_path))`，挂在 `download_asset` 里的
    /// 两段回退在真机上不可达（大附件读侧必 404）。
    async fn download(&self, path: &str) -> Result<Bytes, SyncError> {
        match self.download_object(path).await {
            Ok(data) => Ok(data),
            Err(e) if e.is_not_found() => match asset_parts_target(path) {
                Some((hash, parts_root)) => self.download_asset_parts(&hash, &parts_root).await,
                None => Err(e),
            },
            Err(e) => Err(e),
        }
    }

    async fn upload(&self, path: &str, data: &[u8]) -> Result<(), SyncError> {
        self.cancel_check()?;
        // S4：大密文走分片协议（assets_parts/{hash}/ 布局），小数据单 PUT。
        // 分派点在 upload 层而非 upload_asset：BasePathAdapter 的
        // upload_asset 直接转发 inner.upload，分派若只在 upload_asset
        // 会被包装器绕过。模块数据（几百 KB 级）不会触阈值，路径不含
        // assets/{hash}.orsync 形态的常规上传零变化
        //
        // F23：判定改按「上一段目录名 == assets」（`asset_parts_target`），
        // 旧判定 `path.starts_with("assets/")` 在生产链路恒 false——所有路径
        // 都被包装器拼上了 base_path 前缀，S4 分片协议自落地起从未执行过，
        // 大附件静默退化成单 PUT（慢速上行必超时）。同时 parts_root 随路径
        // 推导，分片与单对象同处 {base_path} 命名空间内。
        if data.len() >= Self::PARTS_THRESHOLD
            && let Some((hash, parts_root)) = asset_parts_target(path)
        {
            return self
                .upload_asset_parts(&hash, &parts_root, path, data)
                .await;
        }
        // 借用入参只能复制一次以换成 `Bytes`（换来的是重试不再整包复制）
        self.put_object_bytes(path, Bytes::from(data.to_vec()))
            .await
    }

    /// A13：所有权移交版本——`Bytes::from(Vec)` 对独占 `Vec` 是**零拷贝**
    /// （不再有 `to_vec()` 那次整包复制），分派口径与 `upload` 完全一致。
    async fn upload_owned(&self, path: &str, data: Vec<u8>) -> Result<(), SyncError> {
        self.cancel_check()?;
        if data.len() >= Self::PARTS_THRESHOLD
            && let Some((hash, parts_root)) = asset_parts_target(path)
        {
            return self
                .upload_asset_parts(&hash, &parts_root, path, &data)
                .await;
        }
        self.put_object_bytes(path, Bytes::from(data)).await
    }

    /// 大对象按文件流式上传（M1 备份 / M3 附件）
    ///
    /// - 目标是附件对象且 ≥ PARTS_THRESHOLD：走分片协议（片段从文件按块读，
    ///   峰值 = 单片 5MiB），保留断点续传与慢速上行能力；
    /// - 其余（备份包等）：单请求流式 PUT。
    async fn upload_file(
        &self,
        path: &str,
        local_path: &std::path::Path,
        total_len: u64,
    ) -> Result<(), SyncError> {
        self.cancel_check()?;
        if total_len >= Self::PARTS_THRESHOLD as u64
            && let Some((hash, parts_root)) = asset_parts_target(path)
        {
            return self
                .upload_asset_parts_file(&hash, &parts_root, path, local_path, total_len)
                .await;
        }
        self.put_object_file(path, local_path, total_len).await
    }

    /// 上传附件（文件级流式，M3/T1.1）
    ///
    /// 裸适配器路径（未经 `BasePathAdapter` 包装的测试/内部调用）也必须走
    /// 文件通道，否则 trait 默认实现会把加密容器整包读回来。分片根目录由
    /// `asset_parts_target` 从 `assets/{hash}.orsync` 推导，与整包路径一致。
    async fn upload_asset_file(
        &self,
        hash: &str,
        local_path: &std::path::Path,
        total_len: u64,
    ) -> Result<(), SyncError> {
        self.cancel_check()?;
        let path = crate::cloud_sync::paths::asset_path(hash);
        if total_len >= Self::PARTS_THRESHOLD as u64
            && let Some((h, parts_root)) = asset_parts_target(&path)
        {
            return self
                .upload_asset_parts_file(&h, &parts_root, &path, local_path, total_len)
                .await;
        }
        self.put_object_file(&path, local_path, total_len).await
    }

    /// 下载附件到文件（文件级流式 + 分片拼装回退，M3/T1.1）
    async fn download_asset_to_file(
        &self,
        hash: &str,
        target: &std::path::Path,
    ) -> Result<u64, SyncError> {
        let path = crate::cloud_sync::paths::asset_path(hash);
        self.download_to_file(&path, target).await
    }

    /// 路径级流式下载到文件（M3：附件不再整包进内存）
    ///
    /// 单对象 404 且路径是附件对象 → 回退分片拼装（逐片 append 到同一文件）。
    async fn download_to_file(
        &self,
        path: &str,
        target: &std::path::Path,
    ) -> Result<u64, SyncError> {
        self.cancel_check()?;
        let url = self.build_url(path);
        let headers = self.auth_headers();
        match self
            .http
            .get_to_file_with_retry(&url, headers, target, false)
            .await
        {
            Ok(n) => Ok(n),
            Err(e) if e.is_not_found() => match asset_parts_target(path) {
                Some((hash, parts_root)) => {
                    self.download_asset_parts_to_file(&hash, &parts_root, target)
                        .await
                }
                None => Err(e),
            },
            Err(e) => Err(e),
        }
    }

    async fn delete(&self, path: &str) -> Result<(), SyncError> {
        self.cancel_check()?;
        let url = self.build_url(path);
        let headers = self.auth_headers();

        // F81：DELETE 幂等（删不存在的对象回 404，`check_delete_status` 已把
        // 404 当成功），可安全走 `send_idempotent` 拿到总超时 + 瞬断重试。
        let response = self
            .http
            .send_idempotent(reqwest::Method::DELETE, &url, headers, None)
            .await?;

        // Fix-03：校验状态码，403/500 等失败不得静默成功
        SyncError::check_delete_status(response.status().as_u16())
    }

    // F75（2026-10-01 第六轮）：upload_asset / download_asset / asset_exists
    // 不在此覆盖——与 S3 侧逐字相同的「拼 assets/{hash}.orsync + 委托
    // upload/download/exists」已收口为 trait 默认实现（见 traits.rs），
    // 这里不再保留生产不可达的重复实现。分片形态回退（F23/S4）仍由本适配器
    // 的 upload/download/exists 按路径形态承担，不受影响。

    async fn list_assets(&self, assets_dir: &str) -> Result<Vec<String>, SyncError> {
        self.cancel_check()?;
        // 404 = 目录不存在（首次使用时 assets 尚未创建），视为空列表。
        // 但不得提前 return：大附件只落在 assets_parts/ 下，此时 assets/ 恒 404，
        // 提前返回会让下面的分片并集永远跑不到——push 侧 S7 空列表防御误报
        // 「疑似列举异常」并跳过上传，pull 侧则永远不下载已存在的大附件（F23 补充）。
        // 请求/状态码/解析样板收口在 `propfind_depth1`（404/409 已归一为空目录）。
        let entries = self.propfind_depth1(assets_dir).await?;

        // 提取 hash：跳过目录本身（is_collection），从 display_name 或 href 提取文件名。
        // href 先剥尾斜杠（目录条目防御：rsplit 对尾斜杠取到空串）。
        // 默认文件名为 {hash}.orsync，需剥离同步后缀以保持接口契约。
        // 遗留 {hash}.waitsync / 裸 {hash} 同口径剥离。去重后返回。
        let mut hashes: Vec<String> = entries
            .into_iter()
            .filter(|e| !e.is_collection)
            .map(|e| entry_basename(&e.display_name, &e.href))
            .filter(|s| !s.is_empty())
            .map(|name| crate::cloud_sync::paths::strip_sync_extension(&name).to_string())
            .collect();

        // S4：并集分片目录（{parts_root}/{hash}/ 一级子目录名即 hash）——
        // 分片附件不在 assets/ 下，不并集会被 push 差集判缺失（每轮空跑
        // 重传）与 pull 活跃引用过滤漏拉，GC 也永远看不见它们（云端孤儿
        // 永不清理）。parts_root 与 assets_dir 同前缀（F23）。
        // list_all_files 过滤目录条目（is_collection），这里用专用 PROPFIND 取目录条目名
        // F80（2026-10-01 第六轮）：不再逐条 `contains` 去重（Vec 探测 O(n)，
        // 并集整体 O(n²)，万级附件卡顿）——函数尾部本就有 sort + dedup，
        // 直接 extend 后统一去重即可（O(n log n)）。
        let parts = self
            .list_parts_hashes(&parts_root_for_assets_dir(assets_dir))
            .await?;
        hashes.extend(parts);

        // S30：dedup 只去相邻重复，先排序保证同名（多后缀并存）全去
        hashes.sort();
        hashes.dedup();
        Ok(hashes)
    }

    /// 列附件对象及其元数据（云端孤儿清理，docs/15）
    ///
    /// 与 `list_assets` 的两点不同：
    /// 1. **带 mtime**：孤儿清理的年龄窗口必须用服务端时间；`list_assets` 只回名字。
    /// 2. **整包与分片归并成一行**：同一 hash 两种形态并存时只清理一次。
    ///
    /// 只有两次 Depth:1 PROPFIND（`assets/` + `assets_parts/`）——**绝不能**改走
    /// 递归列举：分片目录是「每个附件一个子目录」，递归等于 N 次 PROPFIND，
    /// 在限流服务端上直接打成请求风暴。
    ///
    /// 分片形态的体积不可得（WebDAV 目录条目不回 getcontentlength），记 0；
    /// 调用方展示体积时用本地账本估算。目录 mtime ≈ 最近一次分片写入，做窗口
    /// 判定足够（偏保守）。
    async fn list_assets_with_meta(
        &self,
        assets_dir: &str,
    ) -> Result<Vec<RemoteAssetObject>, SyncError> {
        use crate::cloud_sync::paths::strip_sync_extension;

        self.cancel_check()?;
        fn rfc2822_to_unix(raw: Option<&str>) -> i64 {
            raw.and_then(|s| chrono::DateTime::parse_from_rfc2822(s).ok())
                .map(|dt| dt.timestamp())
                .unwrap_or(0)
        }

        fn decoded_name(e: &WebDavFileEntry) -> String {
            // parse_propfind_response 已解码 href，直接取 basename（不再二次解码）
            entry_basename(&e.display_name, &e.href)
        }

        let mut merged: std::collections::BTreeMap<String, RemoteAssetObject> =
            std::collections::BTreeMap::new();

        // 1) 整包对象：`assets/` 一层文件条目（体积与 mtime 都拿得到）
        for e in self.propfind_depth1(assets_dir).await? {
            if e.is_collection || e.href.is_empty() {
                continue;
            }
            let hash = strip_sync_extension(&decoded_name(&e)).to_string();
            // 非 sha256 形态（目录标记/遗留垃圾对象）不参与清理判据
            if !crate::crypto::sha256::is_sha256_hex(&hash) {
                continue;
            }
            merged.insert(
                hash.clone(),
                RemoteAssetObject {
                    hash,
                    cipher_bytes: e.content_length.unwrap_or(0).max(0) as u64,
                    last_modified: rfc2822_to_unix(e.last_modified.as_deref()),
                    kind: RemoteAssetKind::Whole,
                },
            );
        }

        // 2) 分片目录：`assets_parts/` 一层**目录**条目（名字即 hash）
        let parts_root = parts_root_for_assets_dir(assets_dir);
        let self_href = format!("/{}", parts_root.trim_matches('/').trim_end_matches('/'));
        for (idx, e) in self
            .propfind_depth1(&parts_root)
            .await?
            .into_iter()
            .enumerate()
        {
            if e.href.is_empty() || !e.is_collection {
                continue;
            }
            // Depth:1 响应首条目是被查目录自身（RFC 4918）
            if is_self_entry(idx, true, &e.href, &self_href) {
                continue;
            }
            let hash = decoded_name(&e);
            if !crate::crypto::sha256::is_sha256_hex(&hash) {
                continue;
            }
            let mtime = rfc2822_to_unix(e.last_modified.as_deref());
            merged
                .entry(hash.clone())
                .and_modify(|o| {
                    o.kind = RemoteAssetKind::Both;
                    o.last_modified = o.last_modified.max(mtime);
                })
                .or_insert(RemoteAssetObject {
                    hash,
                    cipher_bytes: 0,
                    last_modified: mtime,
                    kind: RemoteAssetKind::Chunked,
                });
        }

        Ok(merged.into_values().collect())
    }

    // ========================================================================
    // 轻量探测 / 并发令牌 / 条件写
    // ========================================================================

    /// HEAD 存在性探测（不再为判断存在而下载整个对象）
    ///
    /// 附件对象还要探分片清单：大附件只有 `assets_parts/{hash}/head.json`，
    /// 单对象恒 404。漏这一腿即「大附件被判定不存在」——push 差集每轮空跑
    /// 重传、S7 空列表防御的首传三分叉探测误放行、pull 的活跃引用判定失真。
    ///
    /// F57（2026-09-30 第六轮）：判据由「拿得到 `Content-Length`」改为
    /// **「HEAD 返回 2xx」**（走 `remote_exists`）——部分实现对 HEAD 不回
    /// `Content-Length`，旧判据会把存在的对象整片判成不存在。
    async fn exists(&self, path: &str) -> Result<bool, SyncError> {
        if self.remote_exists(path).await? {
            return Ok(true);
        }
        match asset_parts_target(path) {
            Some((hash, parts_root)) => {
                self.remote_exists(&Self::parts_head_path(&parts_root, &hash))
                    .await
            }
            None => Ok(false),
        }
    }

    /// 读取对象与并发令牌（WebDAV 回 ETag；不提供的服务端返回 None）
    async fn download_with_token(
        &self,
        path: &str,
    ) -> Result<Option<(Bytes, Option<String>)>, SyncError> {
        self.cancel_check()?;
        let url = self.build_url(path);
        let headers = self.auth_headers();
        match self.http.get_with_token(&url, headers).await {
            Ok((bytes, token)) => Ok(Some((bytes, token))),
            // 404 与坚果云 409（父目录缺失，语义等同「这条路径没有对象」）
            // 都归「不存在」：F32 起由 `is_not_found()` 按变体判定
            Err(e) if e.is_not_found() => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// 条件 PUT（WebDAV 用 If-Match / If-None-Match: *）
    ///
    /// 部分实现忽略条件头并返回 2xx——调用方以「写后回读校验」兜底
    /// （见 `cloud_sync::push` 的清单 CAS）。
    ///
    /// ## 先补齐父目录（F56，2026-10-01 第六轮）
    ///
    /// 此前本方法**不做** `ensure_directory`，而普通 `upload` 做。于是只要
    /// 父目录链不存在，条件写就必然失败且**错误成因被掩盖**：
    ///
    /// 1. 服务端回 409（RFC 4918 AncestorsNotFound）；
    /// 2. `put_conditional` 把「带前置条件的 409」折成 `Ok(false)`（那是为
    ///    兼容「用 409 表示 If-Match 失败」的少数实现而设的分支）；
    /// 3. 调用方（清单 CAS）据此判定「并发冲突」→ 重读清单 → 再重试；
    /// 4. 目录依旧不存在 → 再 409 → 重试耗尽后报**「并发冲突重试 N 次仍未
    ///    成功」**，而真实成因是目录缺失（可自愈），清单永不落盘。
    ///
    /// 触发面（不止首次推送）：云端目录被外部删除、用户在网盘控制台清空过
    /// 目录、只跑清单 CAS 而未先写过模块数据的路径（pull 前探测、rekey 强制
    /// 重推）。补齐父目录后 409 在本链路上只剩「CAS 失败」一种含义。
    async fn upload_conditional(
        &self,
        path: &str,
        data: &[u8],
        precondition: UploadPrecondition,
    ) -> Result<UploadOutcome, SyncError> {
        self.cancel_check()?;
        // 与 `upload` 同口径：先确保父目录存在，避免 409 AncestorsNotFound
        if let Some(parent) = path.rsplit_once('/').map(|(p, _)| p)
            && !parent.is_empty()
        {
            self.ensure_directory(parent).await?;
        }

        let url = self.build_url(path);
        let headers = self.auth_headers();
        let (if_match, if_none_star) = match &precondition {
            UploadPrecondition::None => (None, false),
            UploadPrecondition::Absent => (None, true),
            UploadPrecondition::Match(token) => (Some(token.as_str()), false),
        };
        let ok = self
            .http
            .put_conditional(
                &url,
                headers,
                Bytes::from(data.to_vec()),
                if_match,
                if_none_star,
            )
            .await?;
        Ok(if ok {
            UploadOutcome::Ok
        } else {
            UploadOutcome::PreconditionFailed
        })
    }
}

/// 由附件目录推导分片根目录：末段 `assets` → `assets_parts`
///
/// 入站目录形如 `assets` / `{base_path}/assets`，产出 `assets_parts` /
/// `{base_path}/assets_parts`（F23：前缀必须随路径一起走，否则分片落到
/// 分享根目录之外，列举侧看不见 → 每轮重传 + 云端孤儿永不清理）。
fn parts_root_for_assets_dir(assets_dir: &str) -> String {
    assets_dir.strip_suffix("/assets").map_or_else(
        || "assets_parts".to_string(),
        |head| format!("{head}/assets_parts"),
    )
}

/// 流式计算文件大小与 sha256（分片清单背书 / 拼装校验用）
///
/// 64KiB 块，峰值与文件大小无关。用于「先算清单哈希、再按片重读上传」的
/// 两遍顺序读——顺序读 50MB 的成本远低于整包驻留，且上传途中不与加密路径
/// 抢内存。
async fn file_size_and_sha256(path: &std::path::Path) -> Result<(u64, String), SyncError> {
    use sha2::Digest;
    use tokio::io::AsyncReadExt;

    let mut file = tokio::fs::File::open(path)
        .await
        .map_err(|e| SyncError::Network {
            message: format!("打开文件读取 sha256 失败: {e}"),
            retryable: false,
        })?;
    let mut hasher = sha2::Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut size: u64 = 0;
    loop {
        let n = file.read(&mut buf).await.map_err(|e| SyncError::Network {
            message: format!("读取文件计算 sha256 失败: {e}"),
            retryable: false,
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        size += n as u64;
    }
    let hex = hasher
        .finalize()
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect();
    Ok((size, hex))
}

/// 从对象路径识别「附件对象」，返回 (裸 hash, 该附件的分片根目录)
///
/// 附件对象 = 父目录名为 `assets` 的路径，识别 `assets/{hash}.orsync`（默认）
/// 与 `assets/{hash}.waitsync` / `assets/{hash}`（遗留），base_path 前缀任意深度
/// 皆可（`{base}/assets/{hash}.orsync`）。其余路径（模块数据、分片自身、
/// crypto/config 等）返回 None——S4 分片分派只对附件大对象生效，模块数据零变化。
fn asset_parts_target(path: &str) -> Option<(String, String)> {
    let (dir, name) = path.rsplit_once('/')?;
    if dir.rsplit('/').next()? != "assets" {
        return None;
    }
    let hash = crate::cloud_sync::paths::strip_sync_extension(name);
    if hash.is_empty() {
        return None;
    }
    Some((hash.to_string(), parts_root_for_assets_dir(dir)))
}

#[cfg(test)]
mod tests {
    use super::*;

    // ========================================================================
    // parent_url：MKCOL 409 递归建目录的父路径解析（纯函数）
    // ========================================================================

    #[test]
    fn parent_url_strips_last_segment() {
        assert_eq!(
            WebDavAdapter::parent_url("https://host/dav/myfolder/sync"),
            Some("https://host/dav/myfolder".to_string())
        );
    }

    #[test]
    fn parent_url_root_level_returns_host() {
        // 只剩一级路径 → 父目录是 host 根
        assert_eq!(
            WebDavAdapter::parent_url("https://host/dav"),
            Some("https://host".to_string())
        );
    }

    #[test]
    fn parent_url_host_only_returns_none() {
        // 已到 host 根，无法再向上
        assert_eq!(WebDavAdapter::parent_url("https://host"), None);
    }

    #[test]
    fn parent_url_ignores_query_and_fragment() {
        assert_eq!(
            WebDavAdapter::parent_url("https://host/a/b?x=1#frag"),
            Some("https://host/a".to_string())
        );
    }

    #[test]
    fn parent_url_trims_trailing_slash_first() {
        // 尾斜杠先剥再取父级，不得取到空段
        assert_eq!(
            WebDavAdapter::parent_url("https://host/a/b/"),
            Some("https://host/a".to_string())
        );
    }

    // ========================================================================
    // F61（2026-09-30 第六轮）：build_url 必须对路径做百分号编码
    //
    // 编码口径与 S3 共用同一实现（`sync_adapters::uri_encode`），此处验证接线。
    // ========================================================================

    fn adapter_for(server_url: &str) -> WebDavAdapter {
        WebDavAdapter::new(WebDavConfig {
            server_url: server_url.to_string(),
            username: "u".to_string(),
            password: "p".to_string(),
            timeout_secs: 30,
            skip_tls_verify: false,
        })
        .expect("构造 WebDAV 适配器")
    }

    /// `#` / `?` 必须编码：否则 URL 在此截断成 fragment / query，请求会打到
    /// **另一个路径**上，且状态码看着正常（读到 404 或别人的对象）。
    #[test]
    fn build_url_encodes_fragment_and_query_chars() {
        let a = adapter_for("https://dav.example.com/dav");
        assert_eq!(
            a.build_url("sync/user#1/a?b.orsync"),
            "https://dav.example.com/dav/sync/user%231/a%3Fb.orsync"
        );
    }

    /// 空格、`+` 与非 ASCII 一并编码（不同 WebDAV 实现对未编码字符的容忍度不同）
    #[test]
    fn build_url_encodes_space_plus_and_cjk() {
        let a = adapter_for("https://dav.example.com/dav");
        assert_eq!(
            a.build_url("wait sync/a+b/清单.orsync"),
            "https://dav.example.com/dav/wait%20sync/a%2Bb/%E6%B8%85%E5%8D%95.orsync"
        );
    }

    /// 反向：安全字符、`/` 与尾斜杠必须原样通过（paths 模块生成的路径不得被改动）
    #[test]
    fn build_url_leaves_safe_paths_untouched() {
        let a = adapter_for("https://dav.example.com/dav/");
        assert_eq!(
            a.build_url("assets_parts/0abc-def/"),
            "https://dav.example.com/dav/assets_parts/0abc-def/"
        );
        assert_eq!(
            a.build_url("modules/todo/data.orsync"),
            "https://dav.example.com/dav/modules/todo/data.orsync"
        );
    }

    /// S2 口径不得回退：无 scheme 输入补 https://、尾斜杠不产生 `//`
    #[test]
    fn build_url_scheme_and_slash_normalization_unchanged() {
        let a = adapter_for("dav.example.com/dav");
        assert_eq!(
            a.build_url("manifest.orsync"),
            "https://dav.example.com/dav/manifest.orsync"
        );
        // 前导 `/` 只补一个分隔符，不吞掉 server_url 的路径部分
        let a = adapter_for("https://dav.example.com/dav");
        assert_eq!(
            a.build_url("/leading"),
            "https://dav.example.com/dav/leading"
        );
    }

    /// 2026-11-10：粘贴自带的不可见前缀（BOM / 零宽空格）与大写 scheme
    /// 都不得让 base 被再补一层 `https://`——否则请求打到不存在的主机上
    #[test]
    fn build_url_ignores_invisible_prefix_and_scheme_case() {
        let a = adapter_for("\u{feff}https://dav.example.com/dav");
        assert_eq!(
            a.build_url("manifest.orsync"),
            "https://dav.example.com/dav/manifest.orsync"
        );

        let a = adapter_for("HTTPS://dav.example.com/dav/");
        assert_eq!(
            a.build_url("manifest.orsync"),
            "https://dav.example.com/dav/manifest.orsync"
        );
    }

    // ========================================================================
    // S29：dir_cache 失效——PUT 409 AncestorsNotFound 时清缓存重建
    //
    // 端到端验证需真实 WebDAV 服务器（m4 集成测试职责，本机无环境为已知
    // 边界）；此处覆盖其依赖的父路径解析纯函数，重试编排逻辑由 m4 与
    // 既有 upload 路径回归。
    // ========================================================================

    // ========================================================================
    // F59（2026-09-30 第六轮）：分片目录清理的可靠性
    //
    // 为什么落在这里而不是 `tests/sync_fault_matrix.rs` 的集成级用例：附件 push
    // 会**先查云端已有附件**（`list_assets` 能看见分片目录，F23）→「云端预置
    // stale 分片目录」的场景被判成「云端已存在」而跳过上传，根本走不到清理
    // 路径（实测两个集成用例都因之假绿）。这里用最小内存 WebDAV 直接驱动
    // `upload_asset_parts`，绕开上层差集判定。
    // ========================================================================

    /// 最小内存 WebDAV：只实现分片协议用到的动词
    ///
    /// - PROPFIND 恒 404（目录「不存在」）→ `ensure_directory` 走 MKCOL(201)
    ///   （405 会让 `url_exists` 返回 Err，故必须回 404）
    /// - 对象存在性只按内存表判定；HEAD 回正确的 `Content-Length` 且**无体**
    /// - `fail_delete_ending` 命中后缀的 DELETE 回 500（F59 故障注入点）
    /// - `dirs` 记录 MKCOL 创建过的目录；**路径以 `/strict/` 开头时** PUT 要求
    ///   父目录已在 `dirs` 里，否则回 409 AncestorsNotFound（F56 故障注入点，
    ///   与 `/nolength/` 同一套路径前缀注入手法，不影响其余用例）
    struct FakeDav {
        base_url: String,
        objects: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, Vec<u8>>>>,
        fail_delete_suffix: std::sync::Arc<std::sync::Mutex<Option<String>>>,
        dirs: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
        /// 已收到的 DELETE 路径（F82：钉住「清理不得发散式试探删除」）
        deletes: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    }

    impl FakeDav {
        fn spawn() -> Self {
            use std::collections::{HashMap, HashSet};
            use std::sync::{Arc, Mutex};

            let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("绑定空闲端口");
            let port = listener.local_addr().unwrap().port();
            let objects: Arc<Mutex<HashMap<String, Vec<u8>>>> =
                Arc::new(Mutex::new(HashMap::new()));
            let fail = Arc::new(Mutex::new(None::<String>));
            let dirs: Arc<Mutex<HashSet<String>>> = Arc::new(Mutex::new(HashSet::new()));
            let deletes: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
            let (objs, fl, dr, dl) = (objects.clone(), fail.clone(), dirs.clone(), deletes.clone());
            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let (objs, fl, dr, dl) = (objs.clone(), fl.clone(), dr.clone(), dl.clone());
                    std::thread::spawn(move || {
                        let _ = serve_webdav(stream, objs, fl, dr, dl);
                    });
                }
            });
            Self {
                base_url: format!("http://127.0.0.1:{port}"),
                objects,
                fail_delete_suffix: fail,
                dirs,
                deletes,
            }
        }

        /// 以「服务端既有对象」身份预置（模拟 rekey 后残留的陈旧清单/分片）
        fn seed(&self, path: &str, bytes: &[u8]) {
            self.objects
                .lock()
                .unwrap()
                .insert(path.to_string(), bytes.to_vec());
        }

        fn get(&self, path: &str) -> Option<Vec<u8>> {
            self.objects.lock().unwrap().get(path).cloned()
        }

        /// MKCOL 实际建过的目录（F56 断言用：父目录链必须真实补齐）
        fn created_dirs(&self) -> Vec<String> {
            let mut dirs: Vec<String> = self.dirs.lock().unwrap().iter().cloned().collect();
            dirs.sort();
            dirs
        }

        /// 命中该后缀的 DELETE 一律回 500
        fn fail_delete_ending(&self, suffix: &str) {
            *self.fail_delete_suffix.lock().unwrap() = Some(suffix.to_string());
        }

        /// 已收到的 DELETE 路径（F82 断言用）
        fn delete_paths(&self) -> Vec<String> {
            self.deletes.lock().unwrap().clone()
        }
    }

    // ========================================================================
    // F81：目录存在性缓存必须有界
    //
    // 旧实现是无界 `HashSet`：条目数随「≥8MiB 附件个数」单调增长
    //（`assets_parts/{hash}/` 每附件一条）且进程生命周期内永不回收。
    // 缓存本身是纯优化，淘汰最旧条目只多一次 PROPFIND，故直接给上界。
    // ========================================================================

    #[test]
    fn dir_cache_is_bounded_and_evicts_oldest_first() {
        let mut cache = DirCache::default();
        for i in 0..MAX_CACHED_DIRS {
            cache.insert(format!("assets_parts/{i}/"));
        }
        assert_eq!(cache.len(), MAX_CACHED_DIRS);
        assert!(
            cache.contains("assets_parts/0/"),
            "刚插入的条目必须在（上限是上界不是预分配）"
        );

        // 超一条：淘汰最旧，保留最新
        cache.insert("assets_parts/overflow/".to_string());
        assert_eq!(cache.len(), MAX_CACHED_DIRS, "上界不得被突破");
        assert!(
            !cache.contains("assets_parts/0/"),
            "最旧条目必须被 FIFO 淘汰"
        );
        assert!(
            cache.contains("assets_parts/overflow/"),
            "新条目必须留在缓存里"
        );
    }

    /// 重复插入不得占位：同一路径每轮 push 都会重复确认存在，
    /// 不能把上界耗在重复项上，否则有效容量被稀释到接近 0。
    #[test]
    fn dir_cache_dedups_repeated_inserts() {
        let mut cache = DirCache::default();
        for _ in 0..1000 {
            cache.insert("base/assets".to_string());
        }
        assert_eq!(cache.len(), 1, "重复插入必须原位去重");
    }

    /// clear 是 S29「409 后重建目录链」的正确性依赖：清空后必须真的重新探测
    #[test]
    fn dir_cache_clear_drops_everything() {
        let mut cache = DirCache::default();
        cache.insert("base/assets".to_string());
        cache.clear();
        assert_eq!(cache.len(), 0);
        assert!(!cache.contains("base/assets"));
    }

    // ========================================================================
    // F82：递归列举 —— 两协议语义对齐（name = 相对路径）
    // ========================================================================

    /// basename 必须**归一到单段**：display_name 可能是整条路径
    ///
    /// 旧实现直接采用 `display_name`，部分服务端回传的是完整路径，
    /// 于是 `name` 里带上了父目录前缀 —— 调用方拼路径时重复前缀
    /// （P0-1 同族病灶）。这里锁死「无论如何都取末段」。
    #[test]
    fn entry_basename_always_yields_single_segment() {
        // display_name 已是末段
        assert_eq!(
            entry_basename(
                &Some("file.orfullsync".to_string()),
                "/dav/x/file.orfullsync"
            ),
            "file.orfullsync"
        );
        // display_name 是整条路径 → 必须取末段
        assert_eq!(
            entry_basename(&Some("/dav/wait-home/backups/f.orfullsync".to_string()), ""),
            "f.orfullsync"
        );
        // 无 display_name → 从 href 取末段
        assert_eq!(
            entry_basename(&None, "/dav/wait-home/backups/f.orfullsync"),
            "f.orfullsync"
        );
        // 目录条目 href 带尾斜杠 → 不得取到空串（否则整条目被跳过）
        assert_eq!(entry_basename(&None, "/dav/wait-home/backups/"), "backups");
    }

    /// PROPFIND 响应里的 href 已被 `parse_propfind_response` 解码一次；
    /// 后续取 basename 不得再次解码（字面 `%20` 目录名会被破坏成空格）
    #[test]
    fn parse_propfind_then_basename_does_not_double_decode() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<d:multistatus xmlns:d="DAV:">
  <d:response>
    <d:href>/dav/a%2520b/</d:href>
    <d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop></d:propstat>
  </d:response>
  <d:response>
    <d:href>/dav/a%2520b/file%2520name.orfullsync</d:href>
    <d:propstat><d:prop><d:resourcetype/></d:prop></d:propstat>
  </d:response>
</d:multistatus>"#;
        let entries = parse_propfind_response(xml).expect("解析应成功");
        assert_eq!(entries[0].href, "/dav/a%20b/", "解析层只解码一次");
        assert_eq!(
            entry_basename(&entries[0].display_name, &entries[0].href),
            "a%20b",
            "字面 %20 目录名不得被二次解码成空格"
        );
        assert_eq!(
            entry_basename(&entries[1].display_name, &entries[1].href),
            "file%20name.orfullsync"
        );
    }

    /// 构造一次性脚本化 PROPFIND 服务：按请求目标路径返回 (状态码, 响应体)
    fn spawn_webdav_script(
        responder: impl Fn(&str) -> (u16, String) + Send + Sync + 'static,
    ) -> String {
        use std::io::{BufRead, BufReader, Read, Write};
        let responder = std::sync::Arc::new(responder);
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("绑定空闲端口");
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let responder = responder.clone();
                std::thread::spawn(move || {
                    let Ok(read_half) = stream.try_clone() else {
                        return;
                    };
                    let mut reader = BufReader::new(read_half);
                    let mut stream = stream;
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 {
                        return;
                    }
                    let target = line.split_whitespace().nth(1).unwrap_or("/").to_string();
                    let mut body_len = 0usize;
                    loop {
                        let mut h = String::new();
                        if reader.read_line(&mut h).unwrap_or(0) == 0 {
                            return;
                        }
                        if h.trim().is_empty() {
                            break;
                        }
                        if let Some((k, v)) = h.split_once(':')
                            && k.trim().eq_ignore_ascii_case("content-length")
                        {
                            body_len = v.trim().parse().unwrap_or(0);
                        }
                    }
                    if body_len > 0 {
                        let mut body = vec![0u8; body_len];
                        let _ = reader.read_exact(&mut body);
                    }
                    let path = target
                        .strip_prefix("http://")
                        .and_then(|rest| rest.find('/').map(|i| rest[i..].to_string()))
                        .unwrap_or(target);
                    let (status, body) = responder(&path);
                    let resp = format!(
                        "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(resp.as_bytes());
                    let _ = stream.flush();
                });
            }
        });
        format!("http://127.0.0.1:{port}")
    }

    /// P1-12：PROPFIND 404 与 409 均归一为「不存在/空目录」（坚果云对缺失父路径回 409）
    #[tokio::test]
    async fn propfind_409_is_treated_as_absent_in_exists_and_list_assets() {
        let endpoint = spawn_webdav_script(|_path| (409, String::new()));
        let adapter = adapter_for(&endpoint);
        assert!(
            !adapter.exists("b/sync/not-there.orsync").await.unwrap(),
            "PROPFIND 409 必须归一为不存在"
        );
        assert!(
            adapter
                .list_assets("b/sync/assets")
                .await
                .unwrap()
                .is_empty(),
            "assets/ 与 assets_parts/ 均 409 时必须返回空列表而非报错"
        );
    }

    /// P0-1 同族：list_assets 的 display_name 若是整条路径，必须归一成单段 hash
    #[tokio::test]
    async fn list_assets_normalizes_full_path_display_name_and_409_parts() {
        let hash = "d".repeat(64);
        let endpoint = {
            let hash = hash.clone();
            spawn_webdav_script(move |path| {
                if path.contains("assets_parts") {
                    return (409, String::new());
                }
                let xml = format!(
                    r#"<?xml version="1.0" encoding="utf-8"?>
<d:multistatus xmlns:d="DAV:">
  <d:response>
    <d:href>/dav/b/sync/assets/</d:href>
    <d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop></d:propstat>
  </d:response>
  <d:response>
    <d:href>/dav/b/sync/assets/{hash}.orsync</d:href>
    <d:displayname>/dav/b/sync/assets/{hash}.orsync</d:displayname>
    <d:propstat><d:prop><d:resourcetype/></d:prop></d:propstat>
  </d:response>
</d:multistatus>"#
                );
                (207, xml)
            })
        };
        let hashes = adapter_for(&endpoint)
            .list_assets("b/sync/assets")
            .await
            .expect("列举应成功");
        assert_eq!(
            hashes,
            vec![hash],
            "display_name 是整条路径时必须取末段并剥离 .orsync，且 assets_parts 409 归空"
        );
    }

    /// 自身条目必须被排除，且**百分号编码的 href 也必须认得出**（F83）
    ///
    /// 后半条是这轮自查抓到的真 bug：`href` 由服务端编码回传、`self_href`
    /// 由我们本地未编码拼出，目录名含空格或非 ASCII 时两者对不上。后果不是
    /// 「多查一次」——自身条目会被当成子目录排队，而 `visited` 每层多出一段
    /// 就失效，一路撞穿 `MAX_LIST_DEPTH` 变成整轮硬报错。
    #[test]
    fn self_entry_is_detected_including_percent_encoded_href() {
        // 基本形态：首位 + 集合 + 路径一致
        assert!(
            is_self_entry(0, true, "/dav/x/backups/", "/x/backups"),
            "首位集合条目就是自身"
        );
        // 尾斜杠差异必须被吸收
        assert!(
            is_self_entry(0, true, "/dav/x/backups", "/x/backups"),
            "尾斜杠差异不得影响判定"
        );
        // 服务端带 URL 前缀（server_url 含路径段）仍要认得出
        assert!(
            is_self_entry(0, true, "/dav/wait-home/x/backups/", "/x/backups"),
            "服务端前缀不得影响判定（ends_with 语义）"
        );
        // 编码 href：目录名含空格
        assert!(
            is_self_entry(0, true, "/dav/x/sub dir/", "/x/sub dir"),
            "href 编码、self_href 未编码时必须仍判为自身"
        );
        // 编码 href：非 ASCII
        assert!(
            is_self_entry(0, true, "/dav/x/身份/", "/x/身份"),
            "非 ASCII 目录名的编码 href 必须判为自身"
        );
        // 只解码一侧的安全性：目录名字面含 `%20` → href 是 `%2520`
        assert!(
            is_self_entry(0, true, "/dav/x/a%20b/", "/x/a%20b"),
            "字面 `%20` 目录名必须解码回字面量而不是空格"
        );
    }

    /// 排除自身**不得**误伤合法子目录——这正是只按后缀匹配的病灶（F83）
    #[test]
    fn self_entry_check_does_not_drop_legitimate_children() {
        // 列举 `backups` 时，`…/sub/backups` 是合法子目录，必须保留
        assert!(
            !is_self_entry(0, true, "/dav/x/sub/backups/", "/x/backups"),
            "路径恰好以目标目录结尾的子目录不得被误判为自身"
        );
        // 非首位即便路径相同也不是自身（RFC 保证自身在首位）
        assert!(
            !is_self_entry(1, true, "/dav/x/backups/", "/x/backups"),
            "非首位不得判为自身"
        );
        // 文件条目即便在首位、路径相同也不是自身
        assert!(
            !is_self_entry(0, false, "/dav/x/backups", "/x/backups"),
            "文件不得判为自身"
        );
        // 不同名的普通子目录
        assert!(!is_self_entry(0, true, "/dav/x/2026-09/", "/x/backups"));
    }

    #[test]
    fn join_relative_handles_root_and_nested() {
        assert_eq!(join_relative("", "a.orsync"), "a.orsync");
        assert_eq!(
            join_relative("2026-09", "a.orfullsync"),
            "2026-09/a.orfullsync"
        );
        assert_eq!(join_relative("a/b", "c.bin"), "a/b/c.bin");
    }

    /// 单测用的内存 WebDAV：PROPFIND 按对象键反推目录树（支持嵌套），
    /// 其余动词与 `FakeDav` 同构。用于验证递归列举真的能下探。
    struct TreeDav {
        base_url: String,
    }

    impl TreeDav {
        fn spawn() -> Self {
            // 预置一棵两层树：backups/{顶层文件, 2026-09/{子文件}}
            Self::spawn_with(std::collections::HashMap::from([
                ("/b/backups/top.orfullsync".to_string(), b"top".to_vec()),
                (
                    "/b/backups/2026-09/nested.orfullsync".to_string(),
                    b"nested".to_vec(),
                ),
            ]))
        }

        /// 自定义对象树（`assets` 元数据用例需要 sha256 形态的键）
        fn spawn_with(seed: std::collections::HashMap<String, Vec<u8>>) -> Self {
            use std::io::{BufRead, BufReader, Read, Write};
            use std::sync::{Arc, Mutex};

            let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("绑定空闲端口");
            let port = listener.local_addr().unwrap().port();
            let objects: Arc<Mutex<std::collections::HashMap<String, Vec<u8>>>> =
                Arc::new(Mutex::new(seed));
            let objs = objects.clone();
            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let objs = objs.clone();
                    std::thread::spawn(move || {
                        let Ok(read_half) = stream.try_clone() else {
                            return;
                        };
                        let mut reader = BufReader::new(read_half);
                        let mut stream = stream;
                        loop {
                            let mut line = String::new();
                            match reader.read_line(&mut line) {
                                Ok(0) | Err(_) => return,
                                Ok(_) => {}
                            }
                            if line.trim().is_empty() {
                                continue;
                            }
                            let target = line.split_whitespace().nth(1).unwrap_or("/").to_string();
                            let mut body_len = 0usize;
                            loop {
                                let mut h = String::new();
                                match reader.read_line(&mut h) {
                                    Ok(0) | Err(_) => return,
                                    Ok(_) => {}
                                }
                                if h.trim().is_empty() {
                                    break;
                                }
                                if let Some((k, v)) = h.split_once(':')
                                    && k.trim().eq_ignore_ascii_case("content-length")
                                {
                                    body_len = v.trim().parse().unwrap_or(0);
                                }
                            }
                            if body_len > 0 {
                                let mut body = vec![0u8; body_len];
                                if reader.read_exact(&mut body).is_err() {
                                    return;
                                }
                            }
                            let path = target
                                .strip_prefix("http://")
                                .map(|rest| match rest.find('/') {
                                    Some(i) => rest[i..].to_string(),
                                    None => "/".to_string(),
                                })
                                .unwrap_or(target);
                            // 任意路径都按对象键反推目录（不预设根），这样空 prefix（连到 `/`）
                            // 与嵌套 prefix 两种形态都能被同一夹具覆盖
                            let reply = tree_propfind(&objs, &path);
                            let head = format!(
                                "HTTP/1.1 {} X\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n",
                                reply.0,
                                reply.1.len()
                            );
                            if stream.write_all(head.as_bytes()).is_err()
                                || stream.write_all(&reply.1).is_err()
                                || stream.flush().is_err()
                            {
                                return;
                            }
                        }
                    });
                }
            });
            Self {
                base_url: format!("http://127.0.0.1:{port}"),
            }
        }
    }

    /// 按对象键反推目录的一级子项（PROPFIND Depth:1 语义）
    fn tree_propfind(
        objects: &std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, Vec<u8>>>>,
        dir: &str,
    ) -> (u16, Vec<u8>) {
        use std::fmt::Write as _;
        let dir = dir.trim_end_matches('/');
        let objs = objects.lock().unwrap();
        let prefix = format!("{dir}/");
        let mut children: Vec<(String, bool)> = Vec::new();
        for key in objs.keys() {
            let Some(rest) = key.strip_prefix(&prefix) else {
                continue;
            };
            match rest.split_once('/') {
                Some((sub, _)) => {
                    let name = format!("{prefix}{sub}");
                    if !children.iter().any(|(h, _)| *h == name) {
                        children.push((name, true));
                    }
                }
                None => children.push((key.clone(), false)),
            }
        }
        if children.is_empty() && !objs.contains_key(dir) {
            return (404, Vec::new());
        }
        children.sort();
        let mut xml = String::from("<?xml version=\"1.0\"?><d:multistatus xmlns:d=\"DAV:\">");
        for (href, is_dir) in children {
            let _ = write!(
                xml,
                "<d:response><d:href>{href}</d:href><d:propstat><d:prop><d:resourcetype>{}</d:resourcetype><d:getcontentlength>7</d:getcontentlength><d:getlastmodified>Wed, 01 Jan 2025 00:00:00 GMT</d:getlastmodified></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>",
                if is_dir { "<d:collection/>" } else { "" }
            );
        }
        xml.push_str("</d:multistatus>");
        (207, xml.into_bytes())
    }

    /// F82：二级及更深的目录必须被列举到，且 `name` 是**相对 base_path 的路径**
    ///
    /// 这是本项修复的核心断言：旧实现 `Depth:1` 只回顶层，`nested.orfullsync`
    /// 根本不出现在结果里——而调用方拿到的仍是一份「看起来正常」的列表，
    /// 没有任何报错提示漏了东西。
    #[tokio::test]
    async fn list_all_files_recurses_into_subdirectories() {
        let dav = TreeDav::spawn();
        let adapter = adapter_for(&dav.base_url);

        let files = adapter
            .list_all_files("b/backups")
            .await
            .expect("递归列举必须成功");

        let mut names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
        names.sort();
        assert_eq!(
            names,
            vec!["2026-09/nested.orfullsync", "top.orfullsync"],
            "二级目录内容必须出现，且 name 为相对 base_path 的路径（与 S3 同口径）"
        );
    }

    /// F83：空 prefix（连接测试形态）**绝不可递归下探**——安全边界，不是性能优化
    ///
    /// 初版递归实现漏了这个闸门：对着**网盘分享根**一路下探 = 遍历用户整个云盘。
    /// 在坚果云这类约 1 req/s 限流的服务上，连接测试会直接变成一次请求风暴。
    ///
    /// 夹具里第一层只有目录 `/b`（没有顶层文件），文件都在 `b/backups/…` 之下：
    /// 于是两种行为的输出截然不同——闸门生效时**一条文件都列不出**（只看第一层），
    /// 闸门失效时会把整棵树走完、拿到 2 个文件。断言取「空」，反向即失效。
    #[tokio::test]
    async fn empty_prefix_never_descends_below_first_level() {
        let dav = TreeDav::spawn();
        let adapter = adapter_for(&dav.base_url);
        let files = adapter
            .list_all_files("")
            .await
            .expect("空 prefix 列举不得报错");
        assert!(
            files.is_empty(),
            "空 prefix 只能看到第一层（本夹具第一层只有目录、无文件）；\
             实际列出了 {:?} —— 说明递归闸门失效，会对着分享根遍历整个云盘",
            files.iter().map(|f| &f.name).collect::<Vec<_>>()
        );
    }

    /// 对照面：目录不存在仍返回空列表（不得把「没有」误报成错误）
    #[tokio::test]
    async fn list_all_files_missing_directory_is_empty_not_error() {
        let dav = TreeDav::spawn();
        let adapter = adapter_for(&dav.base_url);
        assert!(
            adapter
                .list_all_files("b/not-there")
                .await
                .expect("目录不存在不是错误")
                .is_empty()
        );
    }

    /// 云端孤儿清理的元数据列举：整包/分片归并、sha256 过滤、mtime 透出
    ///
    /// docs/15：清理判据靠它两件事——形态（删哪种布局）与 mtime（年龄窗口）。
    #[tokio::test]
    async fn list_assets_with_meta_merges_whole_and_parts() {
        let whole = "a".repeat(64);
        let chunked = "b".repeat(64);
        let both = "c".repeat(64);
        let dav = TreeDav::spawn_with(std::collections::HashMap::from([
            (format!("/b/sync/assets/{whole}.orsync"), b"whole".to_vec()),
            (format!("/b/sync/assets/{both}.orsync"), b"whole".to_vec()),
            // 非 sha256 键（目录标记/遗留垃圾）不得进入清理清单
            (
                "/b/sync/assets/not-a-hash.orsync".to_string(),
                b"x".to_vec(),
            ),
            (
                format!("/b/sync/assets_parts/{chunked}/head.json"),
                b"{}".to_vec(),
            ),
            (
                format!("/b/sync/assets_parts/{chunked}/000000.bin"),
                b"p".to_vec(),
            ),
            (
                format!("/b/sync/assets_parts/{both}/head.json"),
                b"{}".to_vec(),
            ),
        ]));

        let objects = adapter_for(&dav.base_url)
            .list_assets_with_meta("b/sync/assets")
            .await
            .expect("列举必须成功");

        let by_hash: std::collections::HashMap<&str, &RemoteAssetObject> =
            objects.iter().map(|o| (o.hash.as_str(), o)).collect();
        assert_eq!(
            by_hash.len(),
            3,
            "非 sha256 键必须被过滤，实际: {:?}",
            objects.iter().map(|o| &o.hash).collect::<Vec<_>>()
        );
        assert_eq!(by_hash[whole.as_str()].kind, RemoteAssetKind::Whole);
        assert_eq!(by_hash[whole.as_str()].cipher_bytes, 7);
        assert!(
            by_hash[whole.as_str()].last_modified > 0,
            "整包对象必须透出服务端 mtime（年龄窗口判据）"
        );
        assert_eq!(by_hash[chunked.as_str()].kind, RemoteAssetKind::Chunked);
        assert_eq!(
            by_hash[both.as_str()].kind,
            RemoteAssetKind::Both,
            "同一 hash 两种形态并存时归并为 Both（删除时两处都要清）"
        );
    }

    /// 单连接请求循环（HTTP/1.1 keep-alive：reqwest 连接池会复用连接）
    fn serve_webdav(
        mut stream: std::net::TcpStream,
        objects: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, Vec<u8>>>>,
        fail_delete_suffix: std::sync::Arc<std::sync::Mutex<Option<String>>>,
        dirs: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
        deletes: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    ) -> std::io::Result<()> {
        use std::io::{BufRead, BufReader, Read, Write};

        let mut reader = BufReader::new(stream.try_clone()?);
        loop {
            let mut request_line = String::new();
            if reader.read_line(&mut request_line)? == 0 {
                return Ok(());
            }
            if request_line.trim().is_empty() {
                continue;
            }
            let mut it = request_line.split_whitespace();
            let (Some(method), Some(target)) = (it.next(), it.next()) else {
                return Ok(());
            };
            let (method, target) = (method.to_string(), target.to_string());
            let mut body_len = 0usize;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line)? == 0 {
                    break;
                }
                let trimmed = line.trim_end();
                if trimmed.is_empty() {
                    break;
                }
                if let Some((k, v)) = trimmed.split_once(':')
                    && k.trim().eq_ignore_ascii_case("content-length")
                {
                    body_len = v.trim().parse().unwrap_or(0);
                }
            }
            let mut body = vec![0u8; body_len];
            if body_len > 0 && reader.read_exact(&mut body).is_err() {
                return Ok(());
            }
            // absolute-form（本机常驻系统代理时 reqwest 的请求行形态）归一为路径
            let path = target
                .strip_prefix("http://")
                .or_else(|| target.strip_prefix("https://"))
                .map(|rest| match rest.find('/') {
                    Some(i) => rest[i..].to_string(),
                    None => "/".to_string(),
                })
                .unwrap_or(target);

            // (状态码, 响应体, HEAD 专用声明长度)
            let (status, payload, head_len) = match method.as_str() {
                "PROPFIND" => (404, Vec::new(), None),
                "MKCOL" => {
                    dirs.lock()
                        .unwrap()
                        .insert(path.trim_end_matches('/').to_string());
                    (201, Vec::new(), None)
                }
                "PUT" => {
                    // `/strict/` 前缀：模拟「父目录不存在即 409 AncestorsNotFound」的
                    // 标准 WebDAV（RFC 4918）。其余路径保持宽松（PUT 恒 200），
                    // 以免改动 F59 分片用例的既有前提。
                    let parent = path.rsplit_once('/').map(|(p, _)| p).unwrap_or("/");
                    let missing_parent =
                        path.starts_with("/strict/") && !dirs.lock().unwrap().contains(parent);
                    if missing_parent {
                        (409, Vec::new(), None)
                    } else {
                        objects.lock().unwrap().insert(path.clone(), body);
                        (200, Vec::new(), None)
                    }
                }
                "GET" => match objects.lock().unwrap().get(&path) {
                    Some(b) => (200, b.clone(), None),
                    None => (404, Vec::new(), None),
                },
                "HEAD" => match objects.lock().unwrap().get(&path).map(|b| b.len()) {
                    // `/nolength/` 前缀：模拟部分实现「HEAD 不回 Content-Length」的形态
                    // （F57 用例），`usize::MAX` 是「不写该头」的哨兵
                    Some(_) if path.starts_with("/nolength/") => {
                        (200, Vec::new(), Some(usize::MAX))
                    }
                    Some(n) => (200, Vec::new(), Some(n)),
                    None => (404, Vec::new(), Some(0)),
                },
                "DELETE" => {
                    // F82：记录每次 DELETE，供断言「清理不得发散式试探删除」
                    deletes.lock().unwrap().push(path.clone());
                    let injected = fail_delete_suffix
                        .lock()
                        .unwrap()
                        .as_deref()
                        .is_some_and(|s| path.ends_with(s));
                    if injected {
                        (500, b"delete failed".to_vec(), None)
                    } else if objects.lock().unwrap().remove(&path).is_some() {
                        (204, Vec::new(), None)
                    } else {
                        (404, Vec::new(), None)
                    }
                }
                _ => (405, Vec::new(), None),
            };
            let declared = head_len.unwrap_or(payload.len());
            let mut head = format!("HTTP/1.1 {status} X\r\n");
            if declared != usize::MAX {
                head.push_str(&format!("Content-Length: {declared}\r\n"));
            }
            head.push_str("Connection: keep-alive\r\n\r\n");
            stream.write_all(head.as_bytes())?;
            if head_len.is_none() {
                stream.write_all(&payload)?;
            }
            stream.flush()?;
        }
    }

    // ========================================================================
    // F56（2026-10-01 第六轮）：条件写必须与普通写一样先补齐父目录
    // ========================================================================

    /// F56：父目录链不存在时，条件写必须自愈而不是报「并发冲突」
    ///
    /// 旧行为：`upload_conditional` 不做 `ensure_directory` → 服务端 409
    /// AncestorsNotFound → `put_conditional` 把「带前置条件的 409」折成
    /// `Ok(false)` → 本方法返回 `PreconditionFailed` → 调用方（清单 CAS）判
    /// 「并发冲突」并重试，目录依旧不在 → 重试耗尽后报「并发冲突重试 N 次仍
    /// 未成功」，而真实成因是目录缺失（可自愈），**清单永不落盘**。
    ///
    /// 这里用 FakeDav 的 `/strict/` 前缀模拟标准 WebDAV（父目录不存在即 409）。
    /// 因 FakeDav 的 PROPFIND 恒 404，`ensure_directory` 会逐级 MKCOL 建链。
    #[tokio::test]
    async fn conditional_write_creates_missing_parent_directory() {
        let dav = FakeDav::spawn();
        let adapter = adapter_for(&dav.base_url);
        let payload = b"encrypted-manifest".to_vec();

        let outcome = adapter
            .upload_conditional(
                "strict/fresh/manifest.json",
                &payload,
                UploadPrecondition::Absent,
            )
            .await
            .expect("条件写不得因父目录缺失而失败");

        assert_eq!(
            outcome,
            UploadOutcome::Ok,
            "父目录缺失不属并发冲突——不得报 PreconditionFailed（那会让调用方\
             反复重读重试，最终以「并发冲突」掩盖真实成因）"
        );
        assert_eq!(
            dav.get("/strict/fresh/manifest.json"),
            Some(payload),
            "补齐父目录后条件写必须真正落到云端"
        );
        assert_eq!(
            dav.created_dirs(),
            vec!["/strict".to_string(), "/strict/fresh".to_string()],
            "父目录链必须逐级 MKCOL 真实补齐"
        );
    }

    /// F59：清单删除失败 ⇒ 清理未完成 ⇒ 必须上抛，且**不得写入新清单**
    ///
    /// 旧行为：失败仅记日志，随后照常逐片上传并写新 head.json——目录里是旧密文、
    /// 清单却声明本轮密文，读侧拼装 sha256 校验永久失败（`retryable: false`，每轮
    /// 重试都被同一判据拒掉）。
    #[tokio::test]
    async fn stale_manifest_delete_failure_aborts_upload() {
        let dav = FakeDav::spawn();
        let adapter = adapter_for(&dav.base_url);
        let head_path = "/assets_parts/abc123/head.json";
        let stale_head: &[u8] = br#"{"total":2,"size":1,"sha256":"stale-not-this-round"}"#;
        dav.seed(head_path, stale_head);
        dav.seed(
            "/assets_parts/abc123/000000.bin",
            &vec![0xAAu8; 5 * 1024 * 1024],
        );
        dav.fail_delete_ending("/head.json");

        let encrypted = vec![0x5Au8; 9 * 1024 * 1024];
        adapter
            .upload_asset_parts("abc123", "assets_parts", "assets/abc123.orsync", &encrypted)
            .await
            .expect_err("清单删除失败必须上抛，不得静默继续");

        assert_eq!(
            dav.get(head_path).as_deref(),
            Some(stale_head),
            "清理未完成时不得写入新清单（否则产出内容与清单不自洽的「完整」对象）"
        );
    }

    /// F59：清单不匹配 ⇒ 目录内容不可信，陈旧分片必须**覆盖重传**（不得按 size 跳过）
    ///
    /// 此处只让「删分片」失败：清单被删掉（目录从此不可读）、陈旧首片留下。旧实现
    /// 逐片按 `Content-Length` 跳过（同明文跨 Data Key 的密文长度必然相同，5MiB 首片
    /// 尺寸恒等），于是写出「清单声明本轮密文、首片还是旧密文」的对象。
    #[tokio::test]
    async fn stale_parts_are_overwritten_when_manifest_mismatch() {
        let dav = FakeDav::spawn();
        let adapter = adapter_for(&dav.base_url);
        let head_path = "/assets_parts/abc123/head.json";
        let first_part = "/assets_parts/abc123/000000.bin";
        dav.seed(
            head_path,
            br#"{"total":2,"size":1,"sha256":"stale-not-this-round"}"#,
        );
        dav.seed(first_part, &vec![0xAAu8; 5 * 1024 * 1024]);
        dav.fail_delete_ending(".bin");

        let encrypted: Vec<u8> = (0..9 * 1024 * 1024).map(|i| (i % 251) as u8).collect();
        adapter
            .upload_asset_parts("abc123", "assets_parts", "assets/abc123.orsync", &encrypted)
            .await
            .expect("清单已删、目录不可读 ⇒ 清理视为完成，应能上传");

        assert_eq!(
            dav.get(first_part),
            Some(encrypted[..5 * 1024 * 1024].to_vec()),
            "陈旧首片必须被覆盖重传，而不是按 size 跳过"
        );
        let head: AssetPartsHead =
            serde_json::from_slice(&dav.get(head_path).expect("清单已写入")).expect("清单可解析");
        assert_eq!(head.size, encrypted.len());
        assert_eq!(head.sha256, crate::crypto::sha256::sha256_hex(&encrypted));
    }

    /// F82（回归钉子）：清理不得发散式地试探删除
    ///
    /// 旧实现 `for index in 0..10_000 { … Err(is_not_found) => break }` 的
    /// `break` **从未生效**——`WebDavAdapter::delete` 走
    /// `SyncError::check_delete_status`，它把 404 当幂等成功转成 `Ok(())`，
    /// 于是「首个 404 即停」的分支永远走不到。结果是：一次清单不匹配的清理
    /// 会**真的发出约 10,000 次 DELETE**（3 片的目录 → 3 次成功 + 9,997 次 404）。
    ///
    /// 在坚果云这类约 1 req/s 限流的服务上，一次 rekey 触发的附件重传会把同步
    /// 挂住数小时，且全程持有引擎的同步互斥锁（后续入口一律 `skipped`）。
    ///
    /// 现在上界来自「云端旧清单片数 vs 本轮片数」，请求数与实际片数同阶。
    #[tokio::test]
    async fn stale_parts_cleanup_does_not_fire_thousands_of_deletes() {
        let dav = FakeDav::spawn();
        let adapter = adapter_for(&dav.base_url);
        // 云端旧清单声明 3 片，但只留下「编号有洞」的一片
        dav.seed(
            "/assets_parts/abc/head.json",
            br#"{"total":3,"size":1,"sha256":"stale-not-this-round"}"#,
        );
        dav.seed("/assets_parts/abc/000002.bin", b"stale");
        // 本轮只有 1 片（清理上界 = max(3, 1) = 3）
        let encrypted = vec![0x5Au8; 1024];

        adapter
            .upload_asset_parts("abc", "assets_parts", "assets/abc.orsync", &encrypted)
            .await
            .expect("清理后应能上传");

        let deletes = dav.delete_paths();
        // 上界 = head.json 1 + 旧片数上界 3 + 尾部单对象 1（步骤 4 的 rekey 对账）
        assert!(
            deletes.len() <= 5,
            "清理只应发出「清单 1 + 旧片数 3 + 尾部单对象 1」量级的 DELETE，实发 {} 次: {deletes:?}",
            deletes.len()
        );
        assert!(
            dav.get("/assets_parts/abc/000002.bin").is_none(),
            "编号有洞时也必须把 000002 删掉（旧实现会在 000000 的 404 处收工并留下它）"
        );
    }

    /// F57：HEAD 2xx 但不回 `Content-Length` ⇒ 仍算「存在」
    ///
    /// 旧实现复用 `remote_file_size`，缺该头时返回 `None` → **存在的对象被判「不存在」**。
    /// 后果不是报错而是静默走错分支：附件差集每轮空跑重传、S7 首传三分叉探测误放行、
    /// pull 的活跃引用判定失真。这里用 `/nolength/` 前缀让假服务省略该头。
    #[tokio::test]
    async fn head_without_content_length_still_counts_as_existing() {
        let dav = FakeDav::spawn();
        let adapter = adapter_for(&dav.base_url);
        dav.seed("/nolength/abc.orsync", b"payload");

        assert!(
            adapter
                .exists("nolength/abc.orsync")
                .await
                .expect("HEAD 探测"),
            "HEAD 2xx 即存在，与是否回 Content-Length 无关"
        );
        // 对照：大小语义如实反映「服务端没给长度」——所以它不能被当作存在性判据
        assert_eq!(
            adapter
                .remote_file_size("/nolength/abc.orsync")
                .await
                .expect("HEAD 探测"),
            None
        );
    }
}

// ====================================================================
// S4 WebDAV 分片协议纯函数（2026-09-14）
//
// 端到端分片上传/拼装需真实 WebDAV 服务器（m4 集成测试职责，本机
// 无环境为已知边界）；此处覆盖分派判定的全部路径形态与清单结构。
// ====================================================================

/// 测试辅助：只要 hash 分量（分片根目录另有专项用例）
#[cfg(test)]
fn hash_of(path: &str) -> Option<String> {
    asset_parts_target(path).map(|(h, _)| h)
}

/// 测试辅助：只要分片根目录分量
#[cfg(test)]
fn parts_root_of(path: &str) -> Option<String> {
    asset_parts_target(path).map(|(_, root)| root)
}

#[test]
fn asset_parts_target_new_naming() {
    assert_eq!(hash_of("assets/abc123.orsync").as_deref(), Some("abc123"));
    assert_eq!(
        parts_root_of("assets/abc123.orsync").as_deref(),
        Some("assets_parts"),
        "无前缀形态（根目录部署）的分片根目录仍是 assets_parts"
    );
}

/// F23 核心回归：base_path 前缀形态必须识别，且 parts_root 同带前缀
///
/// 旧判定 `path.starts_with("assets/")` 对本形态返回 None → 生产链路大附件
/// 分片协议从未执行。此用例把「前缀深度无关」与「分片不得写到 base_path
/// 之外」两件事一起钉住。
#[test]
fn asset_parts_target_accepts_base_path_prefixed_form() {
    assert_eq!(hash_of("wait/assets/abc.orsync").as_deref(), Some("abc"));
    assert_eq!(
        parts_root_of("wait/assets/abc.orsync").as_deref(),
        Some("wait/assets_parts"),
        "分片必须落在 base_path/assets_parts 之内"
    );
    // 多级前缀同理
    assert_eq!(
        parts_root_of("a/b/c/assets/abc.orsync").as_deref(),
        Some("a/b/c/assets_parts")
    );
}

#[test]
fn asset_parts_target_bare_naming_and_legacy_suffix() {
    // 裸文件名（无后缀）原样作为 hash 解析
    assert_eq!(hash_of("assets/abc123").as_deref(), Some("abc123"));
    // 遗留后缀不再是同步载荷：原样保留，避免与同 hash 的新对象混淆
    assert_eq!(
        hash_of("assets/abc123.waitsync").as_deref(),
        Some("abc123.waitsync")
    );
}

#[test]
fn asset_parts_target_rejects_non_asset() {
    // 模块数据路径（同名文件在 modules/ 下）不得误判为附件
    assert!(hash_of("modules/todos/data.orsync").is_none());
    assert!(hash_of("modules/todos/data.waitsync").is_none());
    assert!(hash_of("crypto/config").is_none());
    assert!(hash_of("_meta.orsync").is_none());
    assert!(hash_of("_meta.waitsync").is_none());
    // 分片自身路径（父目录是 {hash}）不得再触发分片分派——否则
    // download/exists 的回退会在拼装内部自我递归
    assert!(hash_of("wait/assets_parts/abc/head.json").is_none());
    assert!(hash_of("assets_parts/abc/000000.bin").is_none());
    // assets 必须是**目录段**，不是文件名的一部分
    assert!(hash_of("assets_dir.orsync").is_none());
    assert!(hash_of("wait/assetsx/abc.orsync").is_none());
}

#[test]
fn asset_parts_target_rejects_empty_hash() {
    assert!(hash_of("assets/.orsync").is_none());
}

#[test]
fn parts_root_for_assets_dir_replaces_last_segment() {
    assert_eq!(parts_root_for_assets_dir("assets"), "assets_parts");
    assert_eq!(
        parts_root_for_assets_dir("wait-sync/user1/assets"),
        "wait-sync/user1/assets_parts"
    );
}

#[test]
fn part_paths_are_derived_correctly() {
    assert_eq!(
        WebDavAdapter::part_bin_path("assets_parts", "abc", 0),
        "assets_parts/abc/000000.bin"
    );
    assert_eq!(
        WebDavAdapter::part_bin_path("wait/assets_parts", "abc", 42),
        "wait/assets_parts/abc/000042.bin"
    );
    assert_eq!(
        WebDavAdapter::parts_head_path("wait/assets_parts", "abc"),
        "wait/assets_parts/abc/head.json"
    );
}

#[test]
fn parts_head_serializes_to_plain_json() {
    let head = AssetPartsHead {
        v: 1,
        total: 3,
        size: 12_000_000,
        sha256: "deadbeef".to_string(),
    };
    let json = serde_json::to_string(&head).unwrap();
    let parsed: AssetPartsHead = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.total, 3);
    assert_eq!(parsed.size, 12_000_000);
    assert_eq!(parsed.sha256, "deadbeef");
    // 明文字段可断言：清单不含任何密钥材料
    assert!(json.contains("deadbeef"));
    assert!(!json.contains("key"));
    // F80：版本字段随 JSON 落盘
    assert!(json.contains("\"v\":1"), "版本字段必须序列化: {json}");
}

/// F80：旧版清单头（无 v 字段）兼容读取为 v0（≤1 放行）
#[test]
fn parts_head_legacy_without_version_field_parses() {
    let parsed: AssetPartsHead =
        serde_json::from_str(r#"{"total":3,"size":12000000,"sha256":"deadbeef"}"#)
            .expect("旧头必须可解析（serde default）");
    assert_eq!(parsed.v, 0);
}

/// 分片数学：8MiB 阈值 = 1×5MiB + 3MiB 尾片；12MiB = 2×5MiB + 2MiB
#[test]
fn parts_chunking_math() {
    let ps = WebDavAdapter::PARTS_SIZE;
    for (total_bytes, expect_parts) in [
        (WebDavAdapter::PARTS_THRESHOLD, 2), // 8MiB → 5+3
        (ps, 1),                             // 恰一片
        (ps + 1, 2),                         // 片+1 字节 → 尾片 1 字节
        (ps * 2, 2),                         // 恰两片
    ] {
        assert_eq!(
            total_bytes.div_ceil(ps),
            expect_parts,
            "{total_bytes} 字节应分 {expect_parts} 片"
        );
    }
}
