package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.crypto.OrbitCrypto
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertFailsWith

class CryptoTest {
    @Test
    fun pbkdf2AndAesRoundTrip() {
        val salt = OrbitCrypto.randomBytes(16)
        val key = OrbitCrypto.deriveKey("正确密码", salt, 1000)
        val plain = "循迹 Orbit 端到端加密".encodeToByteArray()
        val encrypted = OrbitCrypto.encrypt(key, plain)
        assertContentEquals(plain, OrbitCrypto.decrypt(key, encrypted))
    }

    @Test
    fun wrongPasswordCannotDecrypt() {
        val salt = OrbitCrypto.randomBytes(16)
        val key = OrbitCrypto.deriveKey("正确密码", salt, 1000)
        val wrong = OrbitCrypto.deriveKey("错误密码", salt, 1000)
        val encrypted = OrbitCrypto.encrypt(key, "secret".encodeToByteArray())
        assertFailsWith<Throwable> { OrbitCrypto.decrypt(wrong, encrypted) }
    }
}
