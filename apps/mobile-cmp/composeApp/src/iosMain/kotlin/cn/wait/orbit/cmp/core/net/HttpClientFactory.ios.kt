package cn.wait.orbit.cmp.core.net

import io.ktor.client.HttpClient
import io.ktor.client.engine.darwin.Darwin

actual fun createHttpClient(): HttpClient = HttpClient(Darwin) {
    applyOrbitHttpDefaults()
}
