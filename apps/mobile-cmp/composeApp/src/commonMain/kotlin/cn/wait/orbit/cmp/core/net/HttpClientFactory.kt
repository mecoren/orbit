package cn.wait.orbit.cmp.core.net

import io.ktor.client.HttpClient

/**
 * 平台 HTTP 客户端（Android=OkHttp / Desktop=CIO / iOS=Darwin）。
 *
 * @param timeoutMillis 单请求总超时（同步设置「请求超时」）
 * @param insecureTls 跳过 TLS 证书校验（自签名场景；iOS Darwin 暂未接）
 */
expect fun createHttpClient(timeoutMillis: Long = 20_000, insecureTls: Boolean = false): HttpClient
