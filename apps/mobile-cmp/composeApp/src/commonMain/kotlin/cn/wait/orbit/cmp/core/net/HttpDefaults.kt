package cn.wait.orbit.cmp.core.net

import io.ktor.client.HttpClientConfig
import io.ktor.client.plugins.HttpTimeout

/** 各平台引擎共用的超时/非抛错配置。 */
fun HttpClientConfig<*>.applyOrbitHttpDefaults() {
    expectSuccess = false
    install(HttpTimeout) {
        requestTimeoutMillis = 20_000
        connectTimeoutMillis = 10_000
        socketTimeoutMillis = 20_000
    }
}
