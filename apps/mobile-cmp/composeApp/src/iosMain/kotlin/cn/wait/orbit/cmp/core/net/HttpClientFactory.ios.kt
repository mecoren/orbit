package cn.wait.orbit.cmp.core.net

import io.ktor.client.HttpClient
import io.ktor.client.engine.darwin.Darwin

/** Darwin 引擎：超时生效；跳过 TLS 校验需 NSURLSession 服务器信任回调，当前未接（显式边界）。 */
actual fun createHttpClient(timeoutMillis: Long, insecureTls: Boolean): HttpClient = HttpClient(Darwin) {
    applyOrbitHttpDefaults(timeoutMillis)
}
