package cn.wait.orbit.cmp.core.crypto

import dev.whyoleg.cryptography.BinarySize.Companion.bytes
import dev.whyoleg.cryptography.CryptographyProvider
import dev.whyoleg.cryptography.DelicateCryptographyApi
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

    /** 同步口令固定域盐（云端单文件与全量备份共用；不可再改，否则旧密文全废）。 */
    val SYNC_SALT = "orbit-sync-v1".encodeToByteArray()

    private val provider get() = CryptographyProvider.Default

    fun randomBytes(size: Int): ByteArray = Random.nextBytes(size)

    fun deriveKey(password: String, salt: ByteArray, iterations: Int): ByteArray =
        provider.get(PBKDF2)
            .secretDerivation(SHA256, iterations, KEY_BYTES.bytes, salt)
            .deriveSecretToByteArrayBlocking(password.encodeToByteArray())

    /** 同步口令 → 数据密钥（云端同步与 `.orfullsync` 同口径）。 */
    fun syncKey(password: String): ByteArray =
        deriveKey(password, SYNC_SALT, SYNC_ITERATIONS)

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

    /**
     * 显式 IV + AAD 的 AES-256-GCM 加密（返回 ciphertext || tag）。
     *
     * 用于对齐 Rust core 的 OFS2 v2 备份帧：nonce 由帧序号异或派生、AAD 绑定
     * magic + 帧序号，防重排/截断/拼接；无 AAD 的 [encrypt] 仍服务 CMP 旧信封。
     */
    @OptIn(DelicateCryptographyApi::class)
    fun encryptAad(key: ByteArray, plaintext: ByteArray, nonce: ByteArray, aad: ByteArray): ByteArray {
        val aesKey = provider.get(AES.GCM)
            .keyDecoder()
            .decodeFromByteArrayBlocking(AES.Key.Format.RAW, key)
        return aesKey.cipher().encryptWithIvBlocking(nonce, plaintext, aad)
    }

    @OptIn(DelicateCryptographyApi::class)
    fun decryptAad(key: ByteArray, ciphertext: ByteArray, nonce: ByteArray, aad: ByteArray): ByteArray {
        val aesKey = provider.get(AES.GCM)
            .keyDecoder()
            .decodeFromByteArrayBlocking(AES.Key.Format.RAW, key)
        return aesKey.cipher().decryptWithIvBlocking(nonce, ciphertext, aad)
    }

    /** 同步口令校验器：只在设置/解锁时跑一次，用于「口令是否正确」比对。 */
    fun sha256(data: ByteArray): ByteArray =
        provider.get(SHA256).hasher().hashBlocking(data)
}
