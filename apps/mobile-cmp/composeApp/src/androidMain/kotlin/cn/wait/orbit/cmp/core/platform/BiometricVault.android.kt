package cn.wait.orbit.cmp.core.platform

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricPrompt
import androidx.core.content.ContextCompat
import cn.wait.orbit.cmp.data.AndroidAppContext
import java.security.KeyStore
import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

actual object BiometricVault {
    private const val PREFS = "orbit_biometric"
    private const val KEY_SECRET = "secret"
    private const val ALIAS = "orbit_biometric_key"

    private fun prefs(context: Context = AndroidAppContext.context) =
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    actual val hardwareAvailable: Boolean
        get() = runCatching {
            val context = AndroidAppContext.context
            BiometricManager.from(context)
                .canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_WEAK) ==
                BiometricManager.BIOMETRIC_SUCCESS
        }.getOrDefault(false)

    actual fun isEnabled(): Boolean =
        hardwareAvailable && !prefs().getString(KEY_SECRET, null).isNullOrBlank()

    actual fun enable(masterPassword: String): Boolean = runCatching {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding").apply {
            init(Cipher.ENCRYPT_MODE, secretKey())
        }
        val ciphertext = cipher.doFinal(masterPassword.encodeToByteArray())
        val blob = cipher.iv + ciphertext
        prefs().edit()
            .putString(KEY_SECRET, Base64.getEncoder().encodeToString(blob))
            .apply()
        true
    }.getOrDefault(false)

    actual fun disable() {
        prefs().edit().remove(KEY_SECRET).apply()
        // 清密文即可；Keystore key 保留供下次开启复用。
    }

    actual fun password(): String? = runCatching {
        val blob = Base64.getDecoder().decode(prefs().getString(KEY_SECRET, null) ?: return null)
        if (blob.size <= 12) return null
        val iv = blob.copyOfRange(0, 12)
        val ciphertext = blob.copyOfRange(12, blob.size)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding").apply {
            init(Cipher.DECRYPT_MODE, secretKey(), GCMParameterSpec(128, iv))
        }
        cipher.doFinal(ciphertext).decodeToString()
    }.getOrElse {
        disable()
        null
    }

    actual fun authenticate(onResult: (Boolean) -> Unit) {
        val activity = AndroidAppContext.activity
        if (activity == null || !isEnabled()) {
            onResult(false)
            return
        }
        activity.runOnUiThread {
            val prompt = BiometricPrompt(
                activity,
                ContextCompat.getMainExecutor(activity),
                object : BiometricPrompt.AuthenticationCallback() {
                    override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                        onResult(true)
                    }

                    override fun onAuthenticationError(errorCode: Int, errString: CharSequence) {
                        onResult(false)
                    }

                    override fun onAuthenticationFailed() {
                        // 单次失败不结束会话，交给系统继续提示。
                    }
                },
            )
            val info = BiometricPrompt.PromptInfo.Builder()
                .setTitle("指纹解锁循迹")
                .setSubtitle("验证后读取本机加密数据")
                .setNegativeButtonText("使用主密码")
                .setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_WEAK)
                .build()
            prompt.authenticate(info)
        }
    }

    private fun secretKey(): SecretKey {
        val keyStore = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (keyStore.getEntry(ALIAS, null) as? KeyStore.SecretKeyEntry)?.let { return it.secretKey }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        generator.init(
            KeyGenParameterSpec.Builder(
                ALIAS,
                KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
            )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        return generator.generateKey()
    }
}
