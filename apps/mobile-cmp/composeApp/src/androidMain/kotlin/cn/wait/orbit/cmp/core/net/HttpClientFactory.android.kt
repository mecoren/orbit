package cn.wait.orbit.cmp.core.net

import io.ktor.client.HttpClient
import io.ktor.client.engine.okhttp.OkHttp
import java.security.cert.X509Certificate
import javax.net.ssl.X509TrustManager

actual fun createHttpClient(timeoutMillis: Long, insecureTls: Boolean): HttpClient = HttpClient(OkHttp) {
    applyOrbitHttpDefaults(timeoutMillis)
    if (insecureTls) {
        // 自签名证书场景：信任全部证书并跳过主机名校验（与 Flutter skip_tls_verify 同语义）。
        val trustAll = object : X509TrustManager {
            override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?) = Unit
            override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?) = Unit
            override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
        }
        engine {
            config {
                sslSocketFactory(InsecureSsl.socketFactory(trustAll), trustAll)
                hostnameVerifier { _, _ -> true }
            }
        }
    }
}

private object InsecureSsl {
    fun socketFactory(manager: X509TrustManager): javax.net.ssl.SSLSocketFactory {
        val context = javax.net.ssl.SSLContext.getInstance("TLS")
        context.init(null, arrayOf(manager), null)
        return context.socketFactory
    }
}
