package cn.wait.orbit.cmp.core.crypto

import dev.whyoleg.cryptography.BinarySize.Companion.bytes
import dev.whyoleg.cryptography.CryptographyProvider
import dev.whyoleg.cryptography.algorithms.AES
import dev.whyoleg.cryptography.algorithms.PBKDF2
import dev.whyoleg.cryptography.algorithms.SHA256
import kotlin.random.Random

/**
 * 端到端加密原语（AES-256-GCM + PBKDF2-SHA256）。
 *
 * 多平台实现由 cryptography-kotlin 提供（JDK / Apple provider）；
 * 主密码派生 600k 次（对齐仓库 PBKDF2 600k 单调不降级口径），
 * 同步口令派生 210k 次以控制移动端解锁耗时。
 */
object OrbitCrypto {
    const val MASTER_ITERATIONS = 600_000
    const val SYNC_ITERATIONS = 210_000
    private const val KEY_BYTES = 32

    private val provider get() = CryptographyProvider.Default

    fun randomBytes(size: Int): ByteArray = Random.nextBytes(size)

    fun deriveKey(password: String, salt: ByteArray, iterations: Int): ByteArray =
        provider.get(PBKDF2)
            .secretDerivation(SHA256, iterations, KEY_BYTES.bytes, salt)
            .deriveSecretToByteArrayBlocking(password.encodeToByteArray())

    /** 返回 IV || ciphertext（GCM 认证标签随密文）。 */
    fun encrypt(key: ByteArray, plaintext: ByteArray): ByteArray {
        val aesKey = provider.get(AES.GCM)
            .keyDecoder()
            .decodeFromByteArrayBlocking(AES.Key.Format.RAW, key)
        return aesKey.cipher().encryptBlocking(plaintext)
    }

    fun decrypt(key: ByteArray, ciphertext: ByteArray): ByteArray {
        val aesKey = provider.get(AES.GCM)
            .keyDecoder()
            .decodeFromByteArrayBlocking(AES.Key.Format.RAW, key)
        return aesKey.cipher().decryptBlocking(ciphertext)
    }
}
