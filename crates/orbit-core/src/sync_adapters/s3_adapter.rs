use std::sync::Arc;

use async_trait::async_trait;
use bytes::Bytes;
use reqwest::header::HeaderMap;

use crate::s3::{
    build_url, format_amz_date, format_date_stamp, get_signature_key, hmac_sha256, infer_service,
    parse_list_objects_xml, sha256_hex,
};
use crate::sync::cancel::SyncCancelToken;
use crate::sync::error::{SyncError, redact_userinfo, transport_message};
use crate::sync_adapters::http_client::HttpClient;
use crate::sync_adapters::traits::{
    RemoteAssetKind, RemoteAssetObject, RemoteFile, SyncAdapter, UploadOutcome, UploadPrecondition,
};

/// S3 同步适配器配置
pub struct S3Config {
    pub endpoint: String,
    pub bucket: String,
    pub region: String,
    pub access_key: String,
    pub secret_key: String,
    pub use_path_style: bool,
    /// 请求超时秒数（0 = 默认 30s）
    pub timeout_secs: u64,
    /// 跳过 TLS 证书校验（自签名证书场景，用户显式开启）
    pub skip_tls_verify: bool,
    /// F80（2026-10-01 第六轮）：STS 会话令牌（空 = 不使用；非空时纳入 SigV4
    /// 签名与请求头——canonical/signed headers 与实际头三处同步，缺一即
    /// SignatureDoesNotMatch）
    pub session_token: String,
}

/// S3 同步适配器
///
/// 复用现有 s3/ 模块的签名和解析逻辑，
/// 新增 reqwest HTTP 请求层。
pub struct S3Adapter {
    http: HttpClient,
    config: S3Config,
    /// N33 协作式取消令牌（仅增量同步链路绑定；备份/GC 不绑）
    cancel: std::sync::OnceLock<Arc<SyncCancelToken>>,
}

/// HEAD 响应分类：HEAD 无 body，时钟偏差/限流只能读服务商错误头
/// （`x-amz-error-code` / `x-oss-ec`）再回退到状态码分类。
fn classify_head_response(response: &reqwest::Response) -> Result<bool, SyncError> {
    let status = response.status().as_u16();
    let err_code = response
        .headers()
        .get("x-oss-ec")
        .or_else(|| response.headers().get("x-amz-error-code"))
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let lower = err_code.to_ascii_lowercase();
    if matches!(status, 401 | 403)
        && (lower.contains("requesttimetooskewed") || lower.contains("requestexpired"))
    {
        return Err(SyncError::ClockSkew {
            message: format!(
                "服务器时间校验未通过({status})：本机时钟与服务器相差过大，请校准系统时间后重试"
            ),
        });
    }
    if (status == 503 || status == 429)
        && (lower.contains("blockedtemporarily") || lower.contains("slowdown"))
    {
        return Err(SyncError::RateLimited {
            message: format!("HEAD 探测被限流（HTTP {status}）"),
        });
    }
    SyncError::classify_head_status(status)
}

impl S3Adapter {
    /// 当前是否已被请求取消（未绑定令牌 = 永不取消）
    fn cancel_check(&self) -> Result<(), SyncError> {
        match self.cancel.get() {
            Some(token) => token.check(),
            None => Ok(()),
        }
    }

    /// 单对象 PUT（签名 + 重试），入参是已归一的 `Bytes`（A13）
    ///
    /// `upload`（借用）与 `upload_owned`（移交所有权）共用这一段，
    /// 差异只在 `Bytes` 怎么造出来；PUT 的签名用载荷 sha256，与是否零拷贝无关。
    async fn put_object_bytes(&self, path: &str, body: Bytes) -> Result<(), SyncError> {
        let url = self.build_object_url(path);
        let payload_hash = sha256_hex(&body);
        let headers = self.sign_request("PUT", &url, &payload_hash)?;
        self.http.put_with_retry(&url, headers, body).await
    }

    /// 从本地文件流式 PUT（M1 云端流式化）
    ///
    /// SigV4 要求请求头带 `x-amz-content-sha256`（载荷哈希），而流式上传
    /// 无法在签名时拿到哈希。两种正解：
    /// - `UNSIGNED-PAYLOAD`：签名里用该字面量，服务端不校验载荷哈希。
    ///   实现简单，但**放弃了对载荷的完整性背书**；
    /// - **先流式算一遍哈希、再流式上传**：两遍磁盘顺序读，内存恒定，
    ///   且保留 SigV4 的载荷校验。
    ///
    /// 这里选后者：备份包是「丢了就无法恢复」的数据，完整性背书不能省；
    /// 代价只是一次顺序读（备份场景本就是磁盘密集，可接受）。
    /// 哈希用 64KiB 块流式计算，峰值与文件大小无关。
    async fn put_object_file(
        &self,
        path: &str,
        local_path: &std::path::Path,
        total_len: u64,
    ) -> Result<(), SyncError> {
        use sha2::{Digest, Sha256};

        let mut file = tokio::fs::File::open(local_path)
            .await
            .map_err(|e| SyncError::Network {
                message: format!("打开待上传文件失败: {e}"),
                retryable: false,
            })?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            use tokio::io::AsyncReadExt;
            let n = file.read(&mut buf).await.map_err(|e| SyncError::Network {
                message: format!("读取待上传文件失败: {e}"),
                retryable: false,
            })?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        let payload_hash = format!("{:x}", hasher.finalize());

        let url = self.build_object_url(path);
        let headers = self.sign_request("PUT", &url, &payload_hash)?;
        self.http
            .put_file_with_retry(&url, headers, local_path, total_len)
            .await
    }

    pub fn new(config: S3Config) -> Result<Self, SyncError> {
        let timeout = if config.timeout_secs == 0 {
            30
        } else {
            config.timeout_secs
        };
        let http = HttpClient::new(timeout, 3, config.skip_tls_verify)?;
        Ok(Self {
            http,
            config,
            cancel: std::sync::OnceLock::new(),
        })
    }

    /// 构建 S3 对象 URL
    fn build_object_url(&self, path: &str) -> String {
        build_url(
            &self.config.endpoint,
            &self.config.bucket,
            path,
            self.config.use_path_style,
            &[],
        )
    }

    /// 构建带查询参数的 S3 对象 URL（multipart 协议的 uploadId 等需要）
    fn build_object_url_with_query(&self, path: &str, query: &[(String, String)]) -> String {
        build_url(
            &self.config.endpoint,
            &self.config.bucket,
            path,
            self.config.use_path_style,
            query,
        )
    }

    /// 构建 SigV4 签名头
    ///
    /// 从完整请求 URL 解析 host / canonical_uri / canonical_querystring，
    /// 天然兼容 virtual-hosted-style 与 path-style（与移动端 `_signS3Request` 行为一致），
    /// 避免硬编码 URL 风格导致阿里云 OSS 等仅支持 virtual-hosted-style 的服务签名不匹配。
    ///
    /// 签名 service 名按 endpoint 推断（P0-4）：阿里云 OSS 的 V4 credential scope
    /// 要求 `{date}/{region}/oss/aws4_request`，硬编码 "s3" 会导致 OSS 全部请求 403。
    fn sign_request(
        &self,
        method: &str,
        url: &str,
        payload_hash: &str,
    ) -> Result<HeaderMap, SyncError> {
        let now = chrono::Utc::now();
        let amz_date = format_amz_date(&now);
        let date_stamp = format_date_stamp(&now);

        // 从完整 URL 解析 host（含端口）、canonical_uri 与 canonical_querystring
        let parsed = url::Url::parse(url).map_err(|e| SyncError::Auth {
            message: format!("无效请求 URL: {e}"),
        })?;
        let host = match parsed.port() {
            Some(p) => format!("{}:{}", parsed.host_str().unwrap_or(""), p),
            None => parsed.host_str().unwrap_or("").to_string(),
        };
        let canonical_uri = if parsed.path().is_empty() {
            "/".to_string()
        } else {
            parsed.path().to_string()
        };
        let canonical_querystring = parsed.query().unwrap_or("");

        // F80：STS 临时凭据场景 security token 必须参与签名——canonical
        // headers、signed_headers（严格字母序）与实际请求头三处同步，缺一处
        // 服务端一律 SignatureDoesNotMatch
        let has_token = !self.config.session_token.is_empty();
        let (canonical_headers, signed_headers) = if has_token {
            (
                format!(
                    "host:{}
x-amz-content-sha256:{}
x-amz-date:{}
x-amz-security-token:{}
",
                    host, payload_hash, amz_date, self.config.session_token
                ),
                "host;x-amz-content-sha256;x-amz-date;x-amz-security-token",
            )
        } else {
            (
                format!(
                    "host:{}
x-amz-content-sha256:{}
x-amz-date:{}
",
                    host, payload_hash, amz_date
                ),
                "host;x-amz-content-sha256;x-amz-date",
            )
        };

        let canonical_request = format!(
            "{}\n{}\n{}\n{}\n{}\n{}",
            method,
            canonical_uri,
            canonical_querystring,
            canonical_headers,
            signed_headers,
            payload_hash
        );

        // credential scope 的 service 按域名推断：OSS 用 "oss"，其余用 "s3"（P0-4）
        let service = infer_service(&self.config.endpoint);
        let string_to_sign = format!(
            "AWS4-HMAC-SHA256\n{}\n{}/{}/{}/aws4_request\n{}",
            amz_date,
            date_stamp,
            self.config.region,
            service,
            sha256_hex(canonical_request.as_bytes())
        );

        let signing_key = get_signature_key(
            &self.config.secret_key,
            &date_stamp,
            &self.config.region,
            &service,
        );
        let signature = hmac_sha256(&signing_key, string_to_sign.as_bytes());
        let signature_hex = signature
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect::<String>();

        let mut headers = HeaderMap::new();
        headers.insert(
            "x-amz-date",
            amz_date.parse().map_err(|_| SyncError::Auth {
                message: "无效日期头".to_string(),
            })?,
        );
        headers.insert(
            "x-amz-content-sha256",
            payload_hash.parse().map_err(|_| SyncError::Auth {
                message: "无效内容哈希头".to_string(),
            })?,
        );
        headers.insert(
            "Authorization",
            format!(
                "AWS4-HMAC-SHA256 Credential={}/{}/{}/{}/aws4_request, SignedHeaders={}, Signature={}",
                self.config.access_key, date_stamp, self.config.region, service, signed_headers,
                signature_hex
            )
            .parse()
            .map_err(|_| SyncError::Auth {
                message: "无效授权头".to_string(),
            })?,
        );

        // F80：有会话令牌时随请求头发送（签名已覆盖）
        if has_token {
            headers.insert(
                "x-amz-security-token",
                self.config
                    .session_token
                    .parse()
                    .map_err(|_| SyncError::Auth {
                        message: "无效会话令牌头".to_string(),
                    })?,
            );
        }

        Ok(headers)
    }

    /// 分页列举指定 prefix 下的全部对象条目（P0-3 + F27）
    ///
    /// ListObjectsV2 单页默认最多 1000 条；循环携带 `continuation-token`
    /// 直到响应无 `NextContinuationToken`，避免大桶静默截断
    /// （pull 拉不到第 1001 个附件、push 误判云端缺文件全量重传）。
    /// 防御上限 1000 页（100 万对象）防异常服务器死循环。
    async fn list_all_entries_paginated(
        &self,
        prefix: &str,
    ) -> Result<Vec<crate::s3::ListEntry>, SyncError> {
        // prefix 统一带尾斜杠（P0-10）：S3 prefix 是字符串前缀匹配，
        // `wait` 会同时命中 `wait2/...`、`waitfoo/...` 造成跨目录污染；
        // 解析端剥离按 `{prefix}/`，两端必须同口径
        let prefix_with_slash = if prefix.is_empty() || prefix.ends_with('/') {
            prefix.to_string()
        } else {
            format!("{}/", prefix)
        };

        let mut entries: Vec<crate::s3::ListEntry> = Vec::new();
        let mut continuation_token: Option<String> = None;
        for _ in 0..1000 {
            let mut query: Vec<(String, String)> = vec![
                ("list-type".to_string(), "2".to_string()),
                ("prefix".to_string(), prefix_with_slash.clone()),
            ];
            if let Some(token) = &continuation_token {
                query.push(("continuation-token".to_string(), token.clone()));
            }
            let list_url = build_url(
                &self.config.endpoint,
                &self.config.bucket,
                "",
                self.config.use_path_style,
                &query,
            );
            let headers = self.sign_request("GET", &list_url, &sha256_hex(b""))?;
            let response_bytes = self.http.get_with_retry(&list_url, headers).await?;
            let xml = String::from_utf8_lossy(&response_bytes).to_string();

            let page = parse_list_objects_xml(&xml, &prefix_with_slash).map_err(|e| {
                SyncError::Network {
                    message: format!("解析 ListObjects XML 失败: {e}"),
                    retryable: false,
                }
            })?;
            entries.extend(page.entries);
            match page.next_token {
                Some(token) => continuation_token = Some(token),
                None => return Ok(entries),
            }
        }
        Err(SyncError::Network {
            message: "ListObjectsV2 分页超过 1000 页仍未结束，中止以防异常服务器死循环".to_string(),
            retryable: false,
        })
    }

    /// 只取 ListObjectsV2 的**第一页**（F82：连通性探测用）
    ///
    /// 与 [`Self::list_all_entries_paginated`] 的区别仅在「不翻页」：调用方是
    /// 只想知道「端点通不通、概有多少」的双壳连接测试，翻完整个桶是纯粹的
    /// 往返浪费（1 万对象 = 10 次请求）。`truncated` 一并透出，让调用方能
    /// 如实告知「计数已截断」而不是谎称全量。
    async fn list_first_page(&self, prefix: &str) -> Result<crate::s3::ListPage, SyncError> {
        let prefix_with_slash = if prefix.is_empty() || prefix.ends_with('/') {
            prefix.to_string()
        } else {
            format!("{}/", prefix)
        };
        let query: Vec<(String, String)> = vec![
            ("list-type".to_string(), "2".to_string()),
            ("prefix".to_string(), prefix_with_slash.clone()),
        ];
        let list_url = build_url(
            &self.config.endpoint,
            &self.config.bucket,
            "",
            self.config.use_path_style,
            &query,
        );
        let headers = self.sign_request("GET", &list_url, &sha256_hex(b""))?;
        let response_bytes = self.http.get_with_retry(&list_url, headers).await?;
        let xml = String::from_utf8_lossy(&response_bytes).to_string();
        parse_list_objects_xml(&xml, &prefix_with_slash).map_err(|e| SyncError::Network {
            message: format!("解析 ListObjects XML 失败: {e}"),
            retryable: false,
        })
    }

    // ====================================================================
    // S4 multipart 分片上传（2026-09-14 收口）
    //
    // 大附件（≥ 8MiB）走 S3 原生 multipart 协议：CreateMultipartUpload
    // → 逐片 UploadPart（5MiB/片）→ CompleteMultipartUpload。分片在服务端
    // 拼装，Complete 后对象落在原路径——云端布局与单 PUT 产物完全一致，
    // 读者（download_asset）无感知。
    //
    // 收益：
    // - 失败重传单位从整文件降到单片（断网中断后续传本会话内从片边界继续，
    //   跨会话重试因确定性加密（6a711d6）密文不变，S3 侧未见 Abort 前会话
    //   的 uploadId 不可续，走新会话全量分片——但仍只花网络时间不花整文件
    //   重传的放大倍数）
    // - 慢速上行：每片一个独立 HTTP 请求 + put_part_once 的 120s 窗口，
    //   5MiB 片在 350kbps 下限链路约 2 分钟可完成；单 PUT 的 30s 窗口
    //   在 1.4Mbps 以下必超时
    // ====================================================================

    /// multipart 触发阈值：密文 ≥ 8MiB 走分片（小于此值单 PUT 更快，
    /// multipart 的 Create/Complete 两次额外请求在小对象上是纯开销）
    const MULTIPART_THRESHOLD: usize = 8 * 1024 * 1024;

    /// 分片大小：5MiB（S3 UploadPart 的最小允许片大小，除最后一片外）
    const MULTIPART_PART_SIZE: usize = 5 * 1024 * 1024;

    /// 分片级重试次数（独立于 HTTP 级与业务级重试——分片小、失败重传
    /// 代价低，可承受比整文件更高的重试密度）
    const PART_MAX_RETRIES: u32 = 3;

    /// 大对象 multipart 分片上传
    ///
    /// 流程：POST `?uploads`（Create）→ PUT `?uploadId=…&partNumber=N`
    /// 逐片 → POST `?uploadId=…`（Complete，body 为全部 PartNumber/ETag）。
    /// 任一步失败尝试 Abort（尽力而为，失败仅记日志——未 Abort 的分片由
    /// S3 生命周期规则/存储桶清理策略兜底，不影响数据正确性）。
    async fn multipart_upload(&self, path: &str, data: &[u8]) -> Result<(), SyncError> {
        // N33：预取消时连 Create 都不发，避免凭空多出一个待清理的 uploadId
        self.cancel_check()?;
        let upload_id = self.create_multipart_upload(path).await?;

        // 2. 逐片 UploadPart（分片级重试：失败重传单片而非整文件）
        let mut part_etags: Vec<String> = Vec::new();
        for (idx, chunk) in data.chunks(Self::MULTIPART_PART_SIZE).enumerate() {
            let part_number = idx + 1;
            // N33：每片前检查取消——最坏等待 = 单片请求返回（约 5MiB）
            if let Err(e) = self.cancel_check() {
                self.abort_multipart(path, &upload_id).await;
                return Err(e);
            }
            match self
                .upload_part_with_retry(&upload_id, path, part_number, chunk)
                .await
            {
                Ok(etag) => part_etags.push(etag),
                // F28：任一片失败必须 Abort。已上传的前若干片不会随请求失败
                // 自动消失，未拼装的孤儿分片长期占桶计费——原注释把清理推给
                // 「桶生命周期规则」，而自建 MinIO/NAS 默认没有这条规则。
                Err(e) => {
                    self.abort_multipart(path, &upload_id).await;
                    return Err(e);
                }
            }
        }

        self.complete_multipart_upload(path, &upload_id, &part_etags)
            .await
    }

    /// 大对象 multipart 分片上传（**从本地文件按块读取**，M3/T1.1）
    ///
    /// 与 [`Self::multipart_upload`] 的协议行为完全一致，区别只在分片来源：
    /// 逐片 `read_exact` 5MiB，内存峰值 = 单片大小，与对象大小无关。
    /// 附带收益：备份包 >8MiB 的单 PUT 整包读取也走这里，一并消掉。
    async fn multipart_upload_file(
        &self,
        path: &str,
        local_path: &std::path::Path,
    ) -> Result<(), SyncError> {
        use tokio::io::AsyncReadExt;

        // P2：预取消检查放在 Create 之前，避免凭空多出一个 multipart 会话
        self.cancel_check()?;
        let mut file = tokio::fs::File::open(local_path)
            .await
            .map_err(|e| SyncError::Network {
                message: format!("打开待上传文件失败: {e}"),
                retryable: false,
            })?;
        let upload_id = self.create_multipart_upload(path).await?;

        let mut part_etags: Vec<String> = Vec::new();
        let mut part_number = 1usize;
        let mut buf = vec![0u8; Self::MULTIPART_PART_SIZE];
        loop {
            // 顺序填满一片（除末片外必须正好 5MiB，S3 的最小片长约束）
            let mut filled = 0usize;
            while filled < buf.len() {
                let n = match file.read(&mut buf[filled..]).await {
                    Ok(n) => n,
                    Err(e) => {
                        // 读文件失败同样必须 Abort，否则已上传分片成为永久孤儿
                        self.abort_multipart(path, &upload_id).await;
                        return Err(SyncError::Network {
                            message: format!("读取待上传文件失败（第 {part_number} 片）: {e}"),
                            retryable: false,
                        });
                    }
                };
                if n == 0 {
                    break;
                }
                filled += n;
            }
            if filled == 0 {
                break;
            }
            // N33：每片前检查取消；命中即 Abort 本次 multipart 会话
            if let Err(e) = self.cancel_check() {
                self.abort_multipart(path, &upload_id).await;
                return Err(e);
            }
            match self
                .upload_part_with_retry(&upload_id, path, part_number, &buf[..filled])
                .await
            {
                Ok(etag) => part_etags.push(etag),
                Err(e) => {
                    self.abort_multipart(path, &upload_id).await;
                    return Err(e);
                }
            }
            part_number += 1;
            if filled < buf.len() {
                break;
            }
        }

        self.complete_multipart_upload(path, &upload_id, &part_etags)
            .await
    }

    /// CreateMultipartUpload（POST `{path}?uploads`）
    ///
    /// F81：补总超时。注意**不可**套 `send_idempotent` 的重试——重发
    /// Create 会多出一个 uploadId，前一个成为永不清理的孤儿分片
    /// （正是 F28 要 Abort 清理的那类东西）。单次发 + 超时是正解：
    /// 失败时连分片都还没传，不存在清理负担。
    async fn create_multipart_upload(&self, path: &str) -> Result<String, SyncError> {
        let create_url =
            self.build_object_url_with_query(path, &[("uploads".to_string(), String::new())]);
        let headers = self.sign_request("POST", &create_url, &sha256_hex(b""))?;
        let response = self
            .http
            .inner()
            .post(&create_url)
            .headers(headers)
            .timeout(self.http.control_timeout())
            .send()
            .await
            .map_err(|e| SyncError::Network {
                message: transport_message("CreateMultipartUpload 请求", &e),
                retryable: true,
            })?;
        let status = response.status().as_u16();
        if !crate::sync::error::is_success_status(status) {
            let body = response.text().await.unwrap_or_default();
            return Err(SyncError::from_http_status(status, &body));
        }
        let create_xml = response.text().await.map_err(|e| SyncError::Network {
            message: transport_message("读取 CreateMultipartUpload 响应", &e),
            retryable: false,
        })?;
        parse_upload_id(&create_xml).ok_or_else(|| SyncError::Network {
            message: format!(
                "CreateMultipartUpload 响应缺少 UploadId: {}",
                truncate_xml(&create_xml)
            ),
            retryable: false,
        })
    }

    /// CompleteMultipartUpload（POST `{path}?uploadId=…`，body 为分片清单）
    ///
    /// F81：补总超时。不走 `send_idempotent`：Complete 的重发虽被 S3 定义为
    /// 幂等，但由业务级 with_retry 重走整个 multipart 流程更简单也更安全
    ///（避免「重发成功但对象已拼装」与 Abort 时序纠缠）。
    async fn complete_multipart_upload(
        &self,
        path: &str,
        upload_id: &str,
        part_etags: &[String],
    ) -> Result<(), SyncError> {
        let complete_url = self
            .build_object_url_with_query(path, &[("uploadId".to_string(), upload_id.to_string())]);
        let body_bytes = complete_multipart_body(part_etags).into_bytes();
        let payload_hash = sha256_hex(&body_bytes);
        let headers = self.sign_request("POST", &complete_url, &payload_hash)?;
        let response = self
            .http
            .inner()
            .post(&complete_url)
            .headers(headers)
            .body(body_bytes)
            .timeout(self.http.control_timeout())
            .send()
            .await
            .map_err(|e| SyncError::Network {
                message: transport_message("CompleteMultipartUpload 请求", &e),
                retryable: true,
            })?;
        let status = response.status().as_u16();
        if !crate::sync::error::is_success_status(status) {
            // Complete 偶发 500 但对象实际已拼装完成（响应丢失场景），
            // 错误 body 常含实际错误信息；不重试（重发 Complete 幂等，
            // 但 body 已消费），直接报错由业务级 with_retry 重走全流程
            let resp_body = response.text().await.unwrap_or_default();
            // Abort 尽力而为
            self.abort_multipart(path, upload_id).await;
            return Err(SyncError::from_http_status(status, &resp_body));
        }
        // P1-7：S3 协议允许 Complete 在 HTTP 200 响应体内返回 <Error>（头已发出
        // 后内部失败，如 InternalError/SlowDown）。只判状态码会把「未拼装完成」
        // 当上传成功，调用方随后标记已上传导致云端对象缺失/半截。
        let resp_body = response.text().await.unwrap_or_default();
        if resp_body.contains("<Error") || resp_body.contains(":Error>") {
            self.abort_multipart(path, upload_id).await;
            return Err(SyncError::from_http_status(500, &resp_body));
        }
        Ok(())
    }

    /// 单片上传（带分片级重试：可重试错误最多 3 次，1/2/4s 退避）
    ///
    /// 返回该片的 ETag（Complete 阶段清单需要）。每次重试是全新的
    /// HTTP 请求（put_part_once 无 HTTP 级重试），不叠加放大。
    async fn upload_part_with_retry(
        &self,
        upload_id: &str,
        path: &str,
        part_number: usize,
        chunk: &[u8],
    ) -> Result<String, SyncError> {
        let mut last_err: Option<SyncError> = None;
        for attempt in 0..=Self::PART_MAX_RETRIES {
            let url = self.build_object_url_with_query(
                path,
                &[
                    ("partNumber".to_string(), part_number.to_string()),
                    ("uploadId".to_string(), upload_id.to_string()),
                ],
            );
            let payload_hash = sha256_hex(chunk);
            let headers = self.sign_request("PUT", &url, &payload_hash)?;
            match self.http.put_part_once(&url, headers, chunk.to_vec()).await {
                Ok(Some(etag)) => return Ok(etag),
                Ok(None) => {
                    // ETag 缺失按错误处理：Complete 清单缺 ETag 会被 S3 拒绝，
                    // 早失败比 Complete 时失败重试代价低
                    return Err(SyncError::Network {
                        message: format!(
                            "分片 {part_number} 上传成功但响应缺少 ETag 头，无法构造 Complete 清单"
                        ),
                        retryable: false,
                    });
                }
                Err(e) => {
                    let retryable = e.is_retryable() && !e.is_rate_limited();
                    if !retryable || attempt == Self::PART_MAX_RETRIES {
                        return Err(e);
                    }
                    last_err = Some(e);
                }
            }
            let delay = std::time::Duration::from_secs(2u64.pow(attempt));
            tokio::time::sleep(delay).await;
        }
        Err(last_err.unwrap_or_else(|| SyncError::Network {
            message: "分片上传未知错误".to_string(),
            retryable: false,
        }))
    }

    /// AbortMultipartUpload（尽力而为：失败仅日志，不影响主错误）
    async fn abort_multipart(&self, path: &str, upload_id: &str) {
        let url = self
            .build_object_url_with_query(path, &[("uploadId".to_string(), upload_id.to_string())]);
        let headers = match self.sign_request("DELETE", &url, &sha256_hex(b"")) {
            Ok(h) => h,
            Err(e) => {
                log::info!("[s3 multipart] Abort 签名失败（忽略）: {e}");
                return;
            }
        };
        match self
            .http
            .send_idempotent(reqwest::Method::DELETE, &url, headers, None)
            .await
        {
            Ok(r) if r.status().is_success() => {}
            other => {
                let desc = match other {
                    Ok(r) => format!("HTTP {}", r.status()),
                    Err(e) => e.to_string(),
                };
                log::info!(
                    "[s3 multipart] Abort 未成功（忽略，未清理分片由存储桶策略兜底）: {desc}"
                );
            }
        }
    }

    /// 是否阿里云 OSS 方言（与 SigV4 credential scope 的 service 判定同源）
    fn is_oss(&self) -> bool {
        infer_service(&self.config.endpoint) == "oss"
    }

    /// HEAD 读取 ETag，归一化后与 `download_with_token` 的并发令牌同源
    async fn head_etag(&self, url: &str) -> Result<Option<String>, SyncError> {
        let headers = self.sign_request("HEAD", url, &sha256_hex(b""))?;
        let response = self
            .http
            .send_idempotent(reqwest::Method::HEAD, url, headers, None)
            .await?;
        if !classify_head_response(&response)? {
            return Ok(None);
        }
        Ok(response
            .headers()
            .get(reqwest::header::ETAG)
            .and_then(|v| v.to_str().ok())
            .and_then(crate::sync_adapters::traits::normalize_etag))
    }

    /// OSS 方言的条件写（2026-11-10 真机实测后的替代路径）
    ///
    /// 阿里云 OSS 对 PUT 携带 `If-Match` / `If-None-Match: *` 一律返回
    /// `400 NotImplemented`，清单 CAS 写完不成，整轮 push 三次重试后必失败；
    /// 而 GET/LIST 不受影响，所以「测试连接」全绿也代表不了写路径可用。
    ///
    /// - `Absent`：`x-oss-forbid-overwrite: true`，由服务端**原子**判存在；
    ///   已存在回 `409 FileAlreadyExists`，折成 `PreconditionFailed`。
    ///   该头无需进 SigV4（实测加签/不加签均 200），故直接追加到已签名头上。
    /// - `Match(token)`：先 HEAD 读 ETag 与令牌比对，不符直接判前置条件失败；
    ///   相符则普通 PUT。OSS 无原子 ETag 条件写，HEAD→PUT 之间存在竞态窗口，
    ///   由 `cloud_sync::push` 的 `verify_manifest_write` 写后回读 + CAS 重试
    ///   兜底——与 `traits.rs` 里「服务端忽略条件头」的既有兜底同一口径。
    /// - `None`：普通 PUT。
    async fn upload_conditional_oss(
        &self,
        path: &str,
        data: &[u8],
        precondition: UploadPrecondition,
    ) -> Result<UploadOutcome, SyncError> {
        let url = self.build_object_url(path);
        if let UploadPrecondition::Match(token) = &precondition
            && self.head_etag(&url).await?.as_deref() != Some(token.as_str())
        {
            return Ok(UploadOutcome::PreconditionFailed);
        }

        let payload_hash = sha256_hex(data);
        let mut headers = self.sign_request("PUT", &url, &payload_hash)?;
        if matches!(precondition, UploadPrecondition::Absent) {
            headers.insert(
                "x-oss-forbid-overwrite",
                reqwest::header::HeaderValue::from_static("true"),
            );
        }
        let response = self
            .http
            .send_idempotent(reqwest::Method::PUT, &url, headers, Some(data.to_vec()))
            .await?;
        let status = response.status().as_u16();
        if matches!(status, 409 | 412) {
            return Ok(UploadOutcome::PreconditionFailed);
        }
        if !crate::sync::error::is_success_status(status) {
            let body = response.text().await.unwrap_or_default();
            return Err(SyncError::from_http_status(status, &body));
        }
        Ok(UploadOutcome::Ok)
    }
}

#[async_trait]
impl SyncAdapter for S3Adapter {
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

    async fn list_all_files(&self, base_path: &str) -> Result<Vec<RemoteFile>, SyncError> {
        self.cancel_check()?;
        // 分页列举（P0-3）：>1000 对象不再静默截断
        //
        // F82：空 prefix 是**连通性探测**（双壳连接测试的唯一调用形态），不是
        // 列举。此前它在 S3 侧会递归扫完整个桶并按 1000/页翻页——1 万对象的
        // 桶要 10 次往返才数得完，而调用方只想显示一个数字。非空 prefix
        // （云端备份目录）仍必须翻完所有页，否则备份列表会静默少文件。
        let listed = if base_path.trim().is_empty() {
            let page = self.list_first_page(base_path).await?;
            if page.truncated {
                log::info!(
                    "[s3] 连接测试列举命中 1000/页上限，显示的是首屏计数（非全量）: \
                     endpoint={}",
                    // endpoint 可能被用户写成 `user:pass@host`，日志脱敏红线
                    // 与 sync_history 同口径（F34）
                    redact_userinfo(&self.config.endpoint)
                );
            }
            page.entries
        } else {
            self.list_all_entries_paginated(base_path).await?
        };

        // 将列举条目转为 RemoteFile（不过滤后缀，调用方自行过滤）
        // size/last_modified 直取响应字段（F27）——此前恒 0 让云端备份列表的
        // 「最新在前」排序退化成 key 字典序（文件名内嵌日期 → 实为最旧在前）。
        // etag 同步透出（F26）：列举与条件写共用同一份令牌口径
        let files: Vec<RemoteFile> = listed
            .into_iter()
            .map(|e| RemoteFile {
                name: e.key,
                size: e.size,
                last_modified: e.last_modified,
                etag: e.etag,
            })
            .collect();

        Ok(files)
    }

    async fn download(&self, path: &str) -> Result<Bytes, SyncError> {
        self.cancel_check()?;
        let url = self.build_object_url(path);
        let headers = self.sign_request("GET", &url, &sha256_hex(b""))?;
        self.http.get_with_retry(&url, headers).await
    }

    async fn upload(&self, path: &str, data: &[u8]) -> Result<(), SyncError> {
        self.cancel_check()?;
        // S4：大对象走 multipart 分片（服务端拼装，产物与单 PUT 一致）；
        // 小对象保持单 PUT（Create/Complete 两次额外请求在小对象上是纯开销）
        if data.len() >= Self::MULTIPART_THRESHOLD {
            return self.multipart_upload(path, data).await;
        }
        // 借用入参只能复制一次以换成 `Bytes`（换来的是重试不再整包复制）
        self.put_object_bytes(path, Bytes::from(data.to_vec()))
            .await
    }

    /// A13：所有权移交版本——`Bytes::from(Vec)` 对独占 `Vec` 是**零拷贝**
    async fn upload_owned(&self, path: &str, data: Vec<u8>) -> Result<(), SyncError> {
        self.cancel_check()?;
        if data.len() >= Self::MULTIPART_THRESHOLD {
            return self.multipart_upload(path, &data).await;
        }
        self.put_object_bytes(path, Bytes::from(data)).await
    }

    /// 大对象按文件上传（M1 备份 / M3 附件）
    ///
    /// ≥ MULTIPART_THRESHOLD 走**文件分片**（逐片 5MiB 读盘，峰值=单片）；
    /// 小对象单 PUT 流式。两分支都不再把整文件读入内存。
    async fn upload_file(
        &self,
        path: &str,
        local_path: &std::path::Path,
        total_len: u64,
    ) -> Result<(), SyncError> {
        self.cancel_check()?;
        if total_len >= Self::MULTIPART_THRESHOLD as u64 {
            return self.multipart_upload_file(path, local_path).await;
        }
        self.put_object_file(path, local_path, total_len).await
    }

    /// 上传附件（文件级流式，M3/T1.1）
    ///
    /// 裸适配器路径（未经 `BasePathAdapter` 包装）也必须走文件通道，
    /// 否则 trait 默认实现会把加密容器整包读回来。
    async fn upload_asset_file(
        &self,
        hash: &str,
        local_path: &std::path::Path,
        total_len: u64,
    ) -> Result<(), SyncError> {
        self.cancel_check()?;
        let path = crate::cloud_sync::paths::asset_path(hash);
        if total_len >= Self::MULTIPART_THRESHOLD as u64 {
            return self.multipart_upload_file(&path, local_path).await;
        }
        self.put_object_file(&path, local_path, total_len).await
    }

    /// 下载附件到文件（文件级流式，M3/T1.1）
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
    /// S3 的 GET 无分片协议，单请求流式写盘即可；峰值 = 响应块大小。
    async fn download_to_file(
        &self,
        path: &str,
        target: &std::path::Path,
    ) -> Result<u64, SyncError> {
        self.cancel_check()?;
        let url = self.build_object_url(path);
        let headers = self.sign_request("GET", &url, &sha256_hex(b""))?;
        self.http
            .get_to_file_with_retry(&url, headers, target, false)
            .await
    }

    async fn delete(&self, path: &str) -> Result<(), SyncError> {
        self.cancel_check()?;
        // S3 DELETE 请求
        let url = self.build_object_url(path);
        let headers = self.sign_request("DELETE", &url, &sha256_hex(b""))?;

        // F81：DELETE 幂等（删不存在的 key 回 404，`check_delete_status` 已把
        // 404 当成功），可安全走 `send_idempotent` 拿总超时 + 重试。
        // S12 的「传输层失败可重试」口径由此落到 HTTP 级（3 次短退避），
        // 业务级 with_retry 仍在其上兜底长退避。
        let response = self
            .http
            .send_idempotent(reqwest::Method::DELETE, &url, headers, None)
            .await?;

        // Fix-03：校验状态码，403/500 等失败不得静默成功
        SyncError::check_delete_status(response.status().as_u16())
    }

    // F75（2026-10-01 第六轮）：upload_asset / download_asset / asset_exists
    // 不在此覆盖——与 WebDAV 侧逐字相同的「拼 assets/{hash}.orsync + 委托
    // upload/download/exists」已收口为 trait 默认实现（见 traits.rs），
    // 这里不再保留生产不可达的重复实现。

    async fn list_assets(&self, assets_dir: &str) -> Result<Vec<String>, SyncError> {
        self.cancel_check()?;
        // 分页列举（P0-3）：附件超过 1000 个不再静默截断
        // keys 已由 parse_list_objects_xml 剥掉 `{assets_dir}/` 前缀（P0-10 口径），
        // 与 WebDAV 侧的 basename 同域，故 assets_dir 带不带 base_path 都只需剥后缀。
        let listed = self.list_all_entries_paginated(assets_dir).await?;

        // 新版本文件名为 {hash}.orsync，需剥离同步后缀以保持接口契约。
        // 遗留 {hash}.waitsync / 裸 {hash} 同口径剥离。控制台「新建文件夹」留下的
        // 0 字节目录标记（剥前缀后为空串）不得混进 hash 集合。去重后返回。
        let mut hashes: Vec<String> = listed
            .into_iter()
            .map(|e| crate::cloud_sync::paths::strip_sync_extension(&e.key).to_string())
            .filter(|h| !h.is_empty())
            .collect();
        // S30：dedup 只去相邻重复，先排序保证同名（多后缀并存）全去
        hashes.sort();
        hashes.dedup();
        Ok(hashes)
    }

    /// 列附件对象及其元数据（云端孤儿清理，docs/15）
    ///
    /// S3 侧附件走原生 multipart，最终仍是单对象 key，故主路径只有「整包」；
    /// `assets_parts/` 的聚合适配「同一桶曾被 WebDAV 分片协议写过」的兼容形态。
    /// 一个前缀一次分页列举即完成，不需要逐 hash 请求。
    async fn list_assets_with_meta(
        &self,
        assets_dir: &str,
    ) -> Result<Vec<RemoteAssetObject>, SyncError> {
        use crate::cloud_sync::paths::strip_sync_extension;

        self.cancel_check()?;
        let mut merged: std::collections::BTreeMap<String, RemoteAssetObject> =
            std::collections::BTreeMap::new();

        // 1) 整包对象：Size/LastModified 直取列举响应（F27 口径）
        for e in self.list_all_entries_paginated(assets_dir).await? {
            let hash = strip_sync_extension(&e.key).to_string();
            // 非 sha256 形态（目录标记/遗留垃圾对象）不参与清理判据
            if !crate::crypto::sha256::is_sha256_hex(&hash) {
                continue;
            }
            merged.insert(
                hash.clone(),
                RemoteAssetObject {
                    hash,
                    cipher_bytes: e.size,
                    last_modified: e.last_modified,
                    kind: RemoteAssetKind::Whole,
                },
            );
        }

        // 2) 兼容分片目录：key 形如 `{hash}/head.json` / `{hash}/000000.bin`
        let parts_root = assets_dir.strip_suffix("/assets").map_or_else(
            || "assets_parts".to_string(),
            |head| format!("{head}/assets_parts"),
        );
        for e in self.list_all_entries_paginated(&parts_root).await? {
            let mut segments = e.key.split('/');
            let hash = segments.next().unwrap_or("");
            let Some(file) = segments.next() else {
                continue;
            };
            // 只接受两层：{hash}/{head.json|*.bin}
            if segments.next().is_some() {
                continue;
            }
            if file != "head.json" && !file.ends_with(".bin") {
                continue;
            }
            if !crate::crypto::sha256::is_sha256_hex(hash) {
                continue;
            }
            let hash = hash.to_string();
            // P2-2：同一分片附件有多个 key（head.json + N 个 .bin），不能每条
            // 都把 kind 改成 Both——只有当整包对象已存在时才合并为 Both；
            // head.json 是明文清单，不计入密文体积。
            let is_head = file == "head.json";
            merged
                .entry(hash.clone())
                .and_modify(|o| {
                    if o.kind == RemoteAssetKind::Whole {
                        o.kind = RemoteAssetKind::Both;
                    }
                    o.last_modified = o.last_modified.max(e.last_modified);
                    if !is_head {
                        o.cipher_bytes = o.cipher_bytes.saturating_add(e.size);
                    }
                })
                .or_insert(RemoteAssetObject {
                    hash,
                    cipher_bytes: if is_head { 0 } else { e.size },
                    last_modified: e.last_modified,
                    kind: RemoteAssetKind::Chunked,
                });
        }

        Ok(merged.into_values().collect())
    }

    // ========================================================================
    // 轻量探测 / 并发令牌 / 条件写
    // ========================================================================

    /// HEAD 存在性探测（不再为判断存在而下载整个对象）
    async fn exists(&self, path: &str) -> Result<bool, SyncError> {
        let url = self.build_object_url(path);
        let headers = self.sign_request("HEAD", &url, &sha256_hex(b""))?;
        let response = self
            .http
            .send_idempotent(reqwest::Method::HEAD, &url, headers, None)
            .await?;
        classify_head_response(&response)
    }

    /// 读取对象与并发令牌（S3 回 ETag）
    async fn download_with_token(
        &self,
        path: &str,
    ) -> Result<Option<(Bytes, Option<String>)>, SyncError> {
        self.cancel_check()?;
        let url = self.build_object_url(path);
        let headers = self.sign_request("GET", &url, &sha256_hex(b""))?;
        match self.http.get_with_token(&url, headers).await {
            Ok((bytes, token)) => Ok(Some((bytes, token))),
            Err(e) if e.is_not_found() => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// 条件 PUT：清单是小对象（不会触达 multipart 分派阈值）
    ///
    /// AWS S3 / MinIO 等标准实现用 `If-Match` / `If-None-Match: *` 做服务端
    /// 原子 CAS；**阿里云 OSS 不支持这两个头**（实测 400 NotImplemented），
    /// 走 [`S3Adapter::upload_conditional_oss`] 的方言分支。
    async fn upload_conditional(
        &self,
        path: &str,
        data: &[u8],
        precondition: UploadPrecondition,
    ) -> Result<UploadOutcome, SyncError> {
        self.cancel_check()?;
        if self.is_oss() {
            return self.upload_conditional_oss(path, data, precondition).await;
        }
        let url = self.build_object_url(path);
        let payload_hash = sha256_hex(data);
        let headers = self.sign_request("PUT", &url, &payload_hash)?;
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

// ============================================================================
// multipart 协议辅助（纯函数，供单测）
// ============================================================================

/// 从 CreateMultipartUpload 响应 XML 提取 UploadId
///
/// 响应形如 `<UploadId>…</UploadId>`；简单标签提取足够（无嵌套/转义语义），
/// 不引完整 XML 解析器。
pub(crate) fn parse_upload_id(xml: &str) -> Option<String> {
    let start = xml.find("<UploadId>")? + "<UploadId>".len();
    let end = xml[start..].find("</UploadId>")? + start;
    let id = &xml[start..end];
    if id.is_empty() {
        None
    } else {
        Some(id.to_string())
    }
}

/// 截断 XML 用于错误日志（防大响应刷屏）
///
/// 按**字符**取前 200：字节索引切片（`&xml[..200]`）会在中文网关错误页
/// 等多字节 UTF-8 边界上 panic——截断发生在错误处理路径，panic 会把
/// 一次可重试的同步失败升级为壳层崩溃。
pub(crate) fn truncate_xml(xml: &str) -> String {
    let count = xml.chars().count();
    if count <= 200 {
        xml.to_string()
    } else {
        format!("{}…", xml.chars().take(200).collect::<String>())
    }
}

/// 构造 CompleteMultipartUpload 请求体（F29）
///
/// ETag 是**服务端回传**的串，过去用 `format!` 直拼：兼容实现（部分自建网关）
/// 返回含 `&` / `<` 的 ETag 会让整份清单变成 MalformedXML——分片全白传，
/// 且错误只在 Complete 阶段暴露，重试代价是整文件。
///
/// 入参必须是 UploadPart 响应头的**原文**（含双引号，见 `put_part_once`，F72）：
/// 协议要求清单里的 Part ETag 与 UploadPart 的回传值逐字节一致，本函数只做
/// XML 转义，不做任何引号增删。
pub(crate) fn complete_multipart_body(part_etags: &[String]) -> String {
    let mut body = String::from("<CompleteMultipartUpload>\n");
    for (i, etag) in part_etags.iter().enumerate() {
        body.push_str(&format!(
            "  <Part><PartNumber>{}</PartNumber><ETag>{}</ETag></Part>\n",
            i + 1,
            xml_escape(etag)
        ));
    }
    body.push_str("</CompleteMultipartUpload>");
    body
}

/// XML 文本节点转义：`&` 必须最先替换，否则会把后插的实体二次转义
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod multipart_tests {
    use super::*;

    #[test]
    fn parse_upload_id_extracts_value() {
        let xml = r#"<?xml version="1.0"?>
<InitiateMultipartUploadResult>
  <Bucket>wait</Bucket>
  <Key>assets/abc.orsync</Key>
  <UploadId>VXBsb2FkIElEIGZvciA2ly+xx</UploadId>
</InitiateMultipartUploadResult>"#;
        assert_eq!(
            parse_upload_id(xml).as_deref(),
            Some("VXBsb2FkIElEIGZvciA2ly+xx")
        );
    }

    #[test]
    fn parse_upload_id_missing_returns_none() {
        assert!(parse_upload_id("<Error><Code>x</Code></Error>").is_none());
        assert!(
            parse_upload_id("<UploadId></UploadId>").is_none(),
            "空值视为缺失"
        );
    }

    #[test]
    fn truncate_keeps_short_and_cuts_long() {
        assert_eq!(truncate_xml("short"), "short");
        let long = "x".repeat(300);
        let cut = truncate_xml(&long);
        // 字符数：200 个 x + 1 个省略号 = 201（String::len 是字节数，
        // … 占 3 字节，len() = 203）
        assert_eq!(cut.chars().count(), 201);
        assert_eq!(cut.len(), 203);
    }

    /// 多字节响应（中文网关错误页）不得在字节边界 panic
    #[test]
    fn truncate_xml_multibyte_does_not_panic() {
        let long = "服务器内部错误".repeat(100); // 700 字符
        let cut = truncate_xml(&long);
        assert_eq!(cut.chars().count(), 201);
        assert!(cut.ends_with('…'));
    }

    /// multipart 分片纯计算：8MiB 阈值 = 1 个完整 5MiB 片 + 3MiB 尾片
    #[test]
    fn multipart_chunking_math() {
        let total = S3Adapter::MULTIPART_THRESHOLD;
        let full = total / S3Adapter::MULTIPART_PART_SIZE;
        let rem = total % S3Adapter::MULTIPART_PART_SIZE;
        assert_eq!(full, 1, "8MiB 阈值含 1 个完整 5MiB 片");
        assert!(rem > 0 && rem < S3Adapter::MULTIPART_PART_SIZE, "尾片 3MiB");
    }

    /// F29：服务端 ETag 进 Complete 清单必须 XML 转义，且 `&` 先替换
    #[test]
    fn complete_body_escapes_server_etag() {
        let etags = vec!["abc".to_string(), "d&e<f>g".to_string()];
        let body = complete_multipart_body(&etags);
        assert!(body.contains("<Part><PartNumber>1</PartNumber><ETag>abc</ETag></Part>"));
        assert!(
            body.contains("<ETag>d&amp;e&lt;f&gt;g</ETag>"),
            "实际输出: {body}"
        );
        // 转义顺序错（`&` 最后替换）会把已生成的实体再转一次
        assert_eq!(xml_escape("&lt;"), "&amp;lt;");
        assert_eq!(
            complete_multipart_body(&[]).lines().count(),
            2,
            "空清单仍是合法对"
        );
    }

    /// F72：Part ETag 要原样落进清单（含服务端双引号），只转义、不增删引号
    ///
    /// 与 `put_part_once` 的「原样回传」是一条链的两端：任一端做了归一化，
    /// 清单里的 ETag 就与 UploadPart 的回传值不等，严格校验的服务端会以
    /// `InvalidPart` 拒绝整份清单（分片已全传完，重试代价是整文件）。
    #[test]
    fn complete_body_preserves_part_etag_quotes() {
        let etags = vec![
            "\"d41d8cd98f00b204e9800998ecf8427e\"".to_string(),
            "\"abc123\"".to_string(),
        ];
        let body = complete_multipart_body(&etags);
        assert!(
            body.contains(
                "<Part><PartNumber>1</PartNumber>\
                 <ETag>\"d41d8cd98f00b204e9800998ecf8427e\"</ETag></Part>"
            ),
            "引号必须原样保留，实际输出: {body}"
        );
        assert!(body.contains("<ETag>\"abc123\"</ETag>"), "实际输出: {body}");
        // 双引号不是 XML 特殊字符，不应被转义成 &quot;
        assert!(!body.contains("&quot;"), "实际输出: {body}");
    }

    // ========================================================================
    // F80（2026-10-01 第六轮）：STS 会话令牌必须参与签名与请求头
    // ========================================================================

    /// 有令牌：canonical/signed headers 与实际请求头三处都要有 security token
    #[test]
    fn session_token_is_signed_and_sent() {
        let cfg = S3Config {
            endpoint: "https://s3.amazonaws.com".to_string(),
            bucket: "b".to_string(),
            region: "us-east-1".to_string(),
            access_key: "ak".to_string(),
            secret_key: "sk".to_string(),
            use_path_style: false,
            timeout_secs: 0,
            skip_tls_verify: false,
            session_token: "STS-TOKEN-XYZ".to_string(),
        };
        let adapter = S3Adapter::new(cfg).unwrap();
        let headers = adapter
            .sign_request("GET", "https://b.s3.amazonaws.com/x", &sha256_hex(b""))
            .unwrap();
        let token = headers
            .get("x-amz-security-token")
            .expect("有会话令牌时必须随请求头发送");
        assert_eq!(token, "STS-TOKEN-XYZ");
    }

    /// 无令牌：不得发送空的 security token 头（部分严格服务端会拒）
    #[test]
    fn no_session_token_sends_no_header() {
        let cfg = S3Config {
            endpoint: "https://s3.amazonaws.com".to_string(),
            bucket: "b".to_string(),
            region: "us-east-1".to_string(),
            access_key: "ak".to_string(),
            secret_key: "sk".to_string(),
            use_path_style: false,
            timeout_secs: 0,
            skip_tls_verify: false,
            session_token: String::new(),
        };
        let adapter = S3Adapter::new(cfg).unwrap();
        let headers = adapter
            .sign_request("GET", "https://b.s3.amazonaws.com/x", &sha256_hex(b""))
            .unwrap();
        assert!(headers.get("x-amz-security-token").is_none());
    }
}

/// OSS 条件写方言回归（2026-11-10 真机 400 NotImplemented 的复活防线）
#[cfg(test)]
mod oss_conditional_tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    fn local_cfg(endpoint: &str) -> S3Config {
        S3Config {
            endpoint: endpoint.to_string(),
            bucket: "b".to_string(),
            region: "oss-cn-shenzhen".to_string(),
            access_key: "ak".to_string(),
            secret_key: "sk".to_string(),
            use_path_style: true,
            timeout_secs: 5,
            skip_tls_verify: false,
            session_token: String::new(),
        }
    }

    /// 一次性本地服务：收集前 `n` 个请求的报文头，统一回 200 + ETag
    async fn serve(n: usize) -> (String, tokio::task::JoinHandle<Vec<String>>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            let mut reqs = Vec::new();
            for _ in 0..n {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut buf = vec![0u8; 16 * 1024];
                let len = sock.read(&mut buf).await.unwrap();
                reqs.push(String::from_utf8_lossy(&buf[..len]).to_string());
                let resp = "HTTP/1.1 200 OK\r\nETag: \"ETAG-1\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                sock.write_all(resp.as_bytes()).await.unwrap();
                sock.shutdown().await.ok();
            }
            reqs
        });
        (format!("http://{addr}"), handle)
    }

    #[test]
    fn oss_dialect_follows_signing_service_detection() {
        let oss = S3Adapter::new(local_cfg("https://oss-cn-shenzhen.aliyuncs.com/")).unwrap();
        assert!(oss.is_oss());
        let aws = S3Adapter::new(local_cfg("https://s3.us-west-2.amazonaws.com")).unwrap();
        assert!(!aws.is_oss());
        let minio = S3Adapter::new(local_cfg("https://minio.example.com")).unwrap();
        assert!(!minio.is_oss());
    }

    /// Absent：必须走 x-oss-forbid-overwrite，绝不能再带 If-None-Match（OSS 会 400）
    #[tokio::test]
    async fn oss_absent_uses_forbid_overwrite_without_if_headers() {
        let (endpoint, server) = serve(1).await;
        let adapter = S3Adapter::new(local_cfg(&endpoint)).unwrap();
        let outcome = adapter
            .upload_conditional_oss("manifest.orsync", b"x", UploadPrecondition::Absent)
            .await
            .unwrap();
        let req = &server.await.unwrap()[0];
        assert_eq!(outcome, UploadOutcome::Ok);
        assert!(req.starts_with("PUT "), "实际请求: {req}");
        assert!(
            req.to_ascii_lowercase()
                .contains("x-oss-forbid-overwrite: true")
        );
        assert!(!req.to_ascii_lowercase().contains("if-none-match"));
        assert!(!req.to_ascii_lowercase().contains("if-match"));
    }

    /// 409 FileAlreadyExists 必须折成 PreconditionFailed，而不是报错
    #[tokio::test]
    async fn oss_absent_409_is_precondition_failed() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 16 * 1024];
            let _ = sock.read(&mut buf).await.unwrap();
            sock.write_all(
                b"HTTP/1.1 409 Conflict\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .await
            .unwrap();
        });
        let adapter = S3Adapter::new(local_cfg(&format!("http://{addr}"))).unwrap();
        let outcome = adapter
            .upload_conditional_oss("manifest.orsync", b"x", UploadPrecondition::Absent)
            .await
            .unwrap();
        assert_eq!(outcome, UploadOutcome::PreconditionFailed);
        handle.await.unwrap();
    }

    /// Match：HEAD 比对令牌，令牌不符时不得发出 PUT
    #[tokio::test]
    async fn oss_match_stale_token_skips_put() {
        let (endpoint, server) = serve(1).await;
        let adapter = S3Adapter::new(local_cfg(&endpoint)).unwrap();
        let outcome = adapter
            .upload_conditional_oss(
                "manifest.orsync",
                b"x",
                UploadPrecondition::Match("STALE".to_string()),
            )
            .await
            .unwrap();
        let reqs = server.await.unwrap();
        assert_eq!(outcome, UploadOutcome::PreconditionFailed);
        assert_eq!(reqs.len(), 1);
        assert!(reqs[0].starts_with("HEAD "), "只应有一发 HEAD: {reqs:?}");
    }

    /// Match：令牌相符时普通 PUT，且不带 OSS 会拒的 If-Match
    #[tokio::test]
    async fn oss_match_valid_token_puts_without_if_match() {
        let (endpoint, server) = serve(2).await;
        let adapter = S3Adapter::new(local_cfg(&endpoint)).unwrap();
        let outcome = adapter
            .upload_conditional_oss(
                "manifest.orsync",
                b"x",
                UploadPrecondition::Match("ETAG-1".to_string()),
            )
            .await
            .unwrap();
        let reqs = server.await.unwrap();
        assert_eq!(outcome, UploadOutcome::Ok);
        assert_eq!(reqs.len(), 2);
        assert!(reqs[0].starts_with("HEAD "));
        assert!(reqs[1].starts_with("PUT "));
        assert!(!reqs[1].to_ascii_lowercase().contains("if-match"));
    }
}

/// CompleteMultipartUpload 返回 HTTP 200 但响应体是 `<Error>` 的协议回归
#[cfg(test)]
mod complete_body_error_tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    fn local_cfg(endpoint: &str) -> S3Config {
        S3Config {
            endpoint: endpoint.to_string(),
            bucket: "b".to_string(),
            region: "us-east-1".to_string(),
            access_key: "ak".to_string(),
            secret_key: "sk".to_string(),
            use_path_style: true,
            timeout_secs: 5,
            skip_tls_verify: false,
            session_token: String::new(),
        }
    }

    async fn read_request(sock: &mut tokio::net::TcpStream) -> String {
        let mut data = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            let n = tokio::time::timeout(std::time::Duration::from_secs(5), sock.read(&mut buf))
                .await
                .unwrap_or(Ok(0))
                .unwrap_or(0);
            if n == 0 {
                break;
            }
            data.extend_from_slice(&buf[..n]);
            if let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&data[..pos]).to_string();
                let content_len = head
                    .lines()
                    .find_map(|l| {
                        let (k, v) = l.split_once(':')?;
                        k.trim()
                            .eq_ignore_ascii_case("content-length")
                            .then(|| v.trim().parse::<usize>().ok())
                            .flatten()
                    })
                    .unwrap_or(0);
                if data.len() >= pos + 4 + content_len {
                    break;
                }
            }
        }
        String::from_utf8_lossy(&data).to_string()
    }

    #[tokio::test]
    async fn complete_http_200_error_body_is_treated_as_failure_and_aborts() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let mut reqs = Vec::new();
            for round in 0..2 {
                let accept =
                    tokio::time::timeout(std::time::Duration::from_secs(5), listener.accept())
                        .await;
                let Ok(Ok((mut sock, _))) = accept else {
                    break;
                };
                reqs.push(read_request(&mut sock).await);
                if round == 0 {
                    let body = "<Error><Code>InternalError</Code>\
                                <Message>We encountered an internal error</Message></Error>";
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    sock.write_all(resp.as_bytes()).await.unwrap();
                } else {
                    sock.write_all(
                        b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    )
                    .await
                    .unwrap();
                }
                let _ = sock.shutdown().await;
            }
            reqs
        });

        let adapter = S3Adapter::new(local_cfg(&format!("http://{addr}"))).unwrap();
        let err = adapter
            .complete_multipart_upload("assets/x.orsync", "UP-1", &["\"etag\"".to_string()])
            .await
            .expect_err("HTTP 200 但响应体为 <Error> 时不得当上传成功");
        assert!(
            err.to_string().contains("InternalError") || err.to_string().contains("internal error"),
            "错误信息应透出响应体错误: {err}"
        );
        let reqs = server.await.unwrap();
        assert_eq!(reqs.len(), 2, "Complete 失败后必须发 Abort: {reqs:?}");
        assert!(
            reqs[1].starts_with("DELETE "),
            "第二次请求应为 Abort: {:?}",
            reqs[1]
        );
    }
}
