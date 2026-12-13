package cn.wait.orbit.cmp.core.crypto

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlin.io.encoding.Base64
import kotlin.io.encoding.ExperimentalEncodingApi

/**
 * 加密存储信封（区分明文 JSON）：
 * `ORBIT_ENC_V1:{"v":1,"salt":"<b64>","iterations":600000,"payload":"<b64 AES-GCM>"}`
 */
object EncryptedPayload {
    const val PREFIX = "ORBIT_ENC_V1:"

    @Serializable
    data class Envelope(
        val v: Int = 1,
        val salt: String,
        val iterations: Int,
        val payload: String,
    )

    private val json = Json { ignoreUnknownKeys = true }

    fun isEncrypted(raw: String?): Boolean = raw?.startsWith(PREFIX) == true

    fun decode(raw: String): Envelope = json.decodeFromString(Envelope.serializer(), raw.removePrefix(PREFIX))

    fun encode(salt: ByteArray, iterations: Int, ciphertext: ByteArray): String {
        val envelope = Envelope(
            salt = salt.b64(),
            iterations = iterations,
            payload = ciphertext.b64(),
        )
        return PREFIX + json.encodeToString(Envelope.serializer(), envelope)
    }
}

@OptIn(ExperimentalEncodingApi::class)
fun ByteArray.b64(): String = Base64.encode(this)

@OptIn(ExperimentalEncodingApi::class)
fun String.unb64(): ByteArray = Base64.decode(this)
