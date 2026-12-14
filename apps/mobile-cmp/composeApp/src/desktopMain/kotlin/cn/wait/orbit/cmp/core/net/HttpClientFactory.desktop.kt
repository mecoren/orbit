package cn.wait.orbit.cmp.core.net

import io.ktor.client.HttpClient
import io.ktor.client.engine.cio.CIO
import java.security.cert.X509Certificate
import javax.net.ssl.X509TrustManager

actual fun createHttpClient(timeoutMillis: Long, insecureTls: Boolean): HttpClient = HttpClient(CIO) {
    applyOrbitHttpDefaults(timeoutMillis)
    if (insecureTls) {
        engine {
            https {
                trustManager = object : X509TrustManager {
                    override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?) = Unit
                    override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?) = Unit
                    override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
                }
            }
        }
    }
}
