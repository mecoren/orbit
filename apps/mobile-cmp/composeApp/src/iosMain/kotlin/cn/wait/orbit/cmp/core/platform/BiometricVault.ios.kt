@file:OptIn(kotlinx.cinterop.ExperimentalForeignApi::class)

package cn.wait.orbit.cmp.core.platform

import kotlinx.cinterop.*
import platform.CoreFoundation.*
import platform.Foundation.NSUserDefaults
import platform.LocalAuthentication.*
import platform.Security.*

/**
 * iOS Face ID / Touch ID 闸门 + Keychain 保存主密码（ThisDeviceOnly，不同步）。
 * authenticate 用 LAContext 生物识别；enable 要求主密码非空并写入 Keychain。
 */
actual object BiometricVault {
    private const val SERVICE = "cn.wait.orbit.cmp"
    private const val ACCOUNT = "master_password"

    private fun cfString(value: String) =
        CFStringCreateWithCString(kCFAllocatorDefault, value, kCFStringEncodingUTF8)

    private fun baseQuery(): CFMutableDictionaryRef? {
        val query = CFDictionaryCreateMutable(kCFAllocatorDefault, 4, null, null)
        CFDictionaryAddValue(query, kSecClass, kSecClassGenericPassword)
        CFDictionaryAddValue(query, kSecAttrService, cfString(SERVICE))
        CFDictionaryAddValue(query, kSecAttrAccount, cfString(ACCOUNT))
        return query
    }

    private fun context(): LAContext = LAContext()

    actual val hardwareAvailable: Boolean
        get() = context().canEvaluatePolicy(LAPolicyDeviceOwnerAuthenticationWithBiometrics, error = null)

    actual fun isEnabled(): Boolean = password() != null

    actual fun enable(masterPassword: String): Boolean {
        if (masterPassword.isBlank()) return false
        val query = baseQuery() ?: return false
        SecItemDelete(query)
        val data = masterPassword.encodeToByteArray()
        val cfData = data.usePinned { pinned ->
            CFDataCreate(kCFAllocatorDefault, pinned.addressOf(0).reinterpret(), data.size.toLong())
        }
        val add = baseQuery() ?: return false
        CFDictionaryAddValue(add, kSecValueData, cfData)
        CFDictionaryAddValue(add, kSecAttrAccessible, kSecAttrAccessibleWhenUnlockedThisDeviceOnly)
        return SecItemAdd(add, null) == errSecSuccess
    }

    actual fun disable() {
        val query = baseQuery() ?: return
        SecItemDelete(query)
    }

    actual fun password(): String? = memScoped {
        val query = baseQuery() ?: return null
        CFDictionaryAddValue(query, kSecReturnData, kCFBooleanTrue)
        CFDictionaryAddValue(query, kSecMatchLimit, kSecMatchLimitOne)
        val result = alloc<CFTypeRefVar>()
        if (SecItemCopyMatching(query, result.ptr) != errSecSuccess) return null
        val data = result.value as? CFDataRef ?: return null
        val length = CFDataGetLength(data).toInt()
        if (length == 0) return ""
        CFDataGetBytePtr(data)?.readBytes(length)?.decodeToString()
    }

    actual fun authenticate(onResult: (Boolean) -> Unit) {
        val ctx = context()
        if (!ctx.canEvaluatePolicy(LAPolicyDeviceOwnerAuthenticationWithBiometrics, error = null)) {
            onResult(false)
            return
        }
        ctx.evaluatePolicy(
            policy = LAPolicyDeviceOwnerAuthenticationWithBiometrics,
            localizedReason = "解锁循迹",
        ) { success, _ -> onResult(success) }
    }
}
