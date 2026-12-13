package cn.wait.orbit.cmp.core.net

import io.ktor.client.HttpClient
import io.ktor.client.engine.okhttp.OkHttp

actual fun createHttpClient(): HttpClient = HttpClient(OkHttp) {
    applyOrbitHttpDefaults()
}
