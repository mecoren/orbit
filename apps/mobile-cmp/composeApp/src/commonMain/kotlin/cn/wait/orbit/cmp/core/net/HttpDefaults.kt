package cn.wait.orbit.cmp.core.net

import io.ktor.client.HttpClientConfig
import io.ktor.client.plugins.HttpTimeout

/** 各平台引擎共用的超时/非抛错配置。 */
fun HttpClientConfig<*>.applyOrbitHttpDefaults(timeoutMillis: Long = 20_000) {
    expectSuccess = false
    install(HttpTimeout) {
        requestTimeoutMillis = timeoutMillis
        connectTimeoutMillis = minOf(timeoutMillis, 10_000)
        socketTimeoutMillis = timeoutMillis
    }
}
