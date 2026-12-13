package cn.wait.orbit.cmp.core.net

import io.ktor.client.HttpClient
import io.ktor.client.engine.cio.CIO

actual fun createHttpClient(): HttpClient = HttpClient(CIO) {
    applyOrbitHttpDefaults()
}
