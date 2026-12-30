package cn.wait.orbit.cmp.core.platform

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import cn.wait.orbit.cmp.data.AndroidAppContext
import java.security.KeyStore
import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Android 同步密码持久缓存：Android Keystore 生成 AES-256 密钥（不可导出），
 * 密码经 AES/GCM 加密后把 `iv || ciphertext` 以 Base64 存入私有 SharedPreferences。
 *
 * - 不需要生物识别/锁屏授权：与桌面「登录后钥匙串会话」同口径，冷启动即可自动恢复；
 * - Keystore 密钥失效（换机恢复备份、系统清除凭据）时解密失败，自动清条目并回退为未解锁；
 * - 使用同步 `commit()` 确保进程随后被杀也落盘。
 */
private class AndroidSyncPasswordVault : SyncPasswordVault {
    private val prefs by lazy {
        AndroidAppContext.context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
    }

    override fun save(password: String): Boolean =
        runCatching {
            val cipher =
                Cipher.getInstance(TRANSFORM).apply {
                    init(Cipher.ENCRYPT_MODE, secretKey())
                }
            val ciphertext = cipher.doFinal(password.encodeToByteArray())
            val blob = cipher.iv + ciphertext
            prefs
                .edit()
                .putString(KEY_SECRET, Base64.getEncoder().encodeToString(blob))
                .commit()
        }.getOrDefault(false)

    override fun read(): String? =
        runCatching {
            val raw = prefs.getString(KEY_SECRET, null) ?: return null
            val blob = Base64.getDecoder().decode(raw)
            if (blob.size <= IV_LEN) {
                clear()
                return null
            }
            val iv = blob.copyOfRange(0, IV_LEN)
            val ciphertext = blob.copyOfRange(IV_LEN, blob.size)
            val cipher =
                Cipher.getInstance(TRANSFORM).apply {
                    init(Cipher.DECRYPT_MODE, secretKey(), GCMParameterSpec(128, iv))
                }
            cipher.doFinal(ciphertext).decodeToString()
        }.getOrElse {
            clear()
            null
        }

    override fun clear() {
        runCatching { prefs.edit().remove(KEY_SECRET).commit() }
    }

    private fun secretKey(): SecretKey {
        val keyStore = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (keyStore.getEntry(ALIAS, null) as? KeyStore.SecretKeyEntry)?.let { return it.secretKey }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        generator.init(
            KeyGenParameterSpec
                .Builder(
                    ALIAS,
                    KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
                ).setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        return generator.generateKey()
    }

    companion object {
        private const val PREFS = "orbit_sync_session"
        private const val KEY_SECRET = "sync_password"
        private const val ALIAS = "orbit_sync_password_key"
        private const val TRANSFORM = "AES/GCM/NoPadding"
        private const val IV_LEN = 12
    }
}

actual fun createSyncPasswordVault(): SyncPasswordVault = AndroidSyncPasswordVault()
