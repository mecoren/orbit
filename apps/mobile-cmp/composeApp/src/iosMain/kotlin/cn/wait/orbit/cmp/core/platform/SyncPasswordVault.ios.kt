@file:OptIn(kotlinx.cinterop.ExperimentalForeignApi::class)

package cn.wait.orbit.cmp.core.platform

import kotlinx.cinterop.addressOf
import kotlinx.cinterop.alloc
import kotlinx.cinterop.memScoped
import kotlinx.cinterop.ptr
import kotlinx.cinterop.readBytes
import kotlinx.cinterop.reinterpret
import kotlinx.cinterop.usePinned
import platform.CoreFoundation.CFDataCreate
import platform.CoreFoundation.CFDataGetBytePtr
import platform.CoreFoundation.CFDataGetLength
import platform.CoreFoundation.CFDataRef
import platform.CoreFoundation.CFDictionaryAddValue
import platform.CoreFoundation.CFDictionaryCreateMutable
import platform.CoreFoundation.CFMutableDictionaryRef
import platform.CoreFoundation.CFStringCreateWithCString
import platform.CoreFoundation.CFTypeRefVar
import platform.CoreFoundation.kCFAllocatorDefault
import platform.CoreFoundation.kCFBooleanTrue
import platform.CoreFoundation.kCFStringEncodingUTF8
import platform.Security.SecItemAdd
import platform.Security.SecItemCopyMatching
import platform.Security.SecItemDelete
import platform.Security.errSecSuccess
import platform.Security.kSecAttrAccessible
import platform.Security.kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
import platform.Security.kSecAttrAccount
import platform.Security.kSecAttrService
import platform.Security.kSecClass
import platform.Security.kSecClassGenericPassword
import platform.Security.kSecMatchLimit
import platform.Security.kSecMatchLimitOne
import platform.Security.kSecReturnData
import platform.Security.kSecValueData

/**
 * iOS 同步密码持久缓存：Keychain 通用密码条目（ThisDeviceOnly，不参与 iCloud 同步）。
 *
 * `kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly` 与 PiggyCount 的
 * `first_unlock_this_device` 同口径：设备首次解锁后（含后台自动同步）可读，
 * 但不会随备份/钥匙串同步离开本机。
 */
private class IosSyncPasswordVault : SyncPasswordVault {
    private fun cfString(value: String) = CFStringCreateWithCString(kCFAllocatorDefault, value, kCFStringEncodingUTF8)

    private fun baseQuery(): CFMutableDictionaryRef? {
        val query = CFDictionaryCreateMutable(kCFAllocatorDefault, 4, null, null)
        CFDictionaryAddValue(query, kSecClass, kSecClassGenericPassword)
        CFDictionaryAddValue(query, kSecAttrService, cfString(SERVICE))
        CFDictionaryAddValue(query, kSecAttrAccount, cfString(ACCOUNT))
        return query
    }

    override fun save(password: String): Boolean {
        clear()
        val data = password.encodeToByteArray()
        if (data.isEmpty()) return false
        val cfData =
            data.usePinned { pinned ->
                CFDataCreate(kCFAllocatorDefault, pinned.addressOf(0).reinterpret(), data.size.toLong())
            }
        val add = baseQuery() ?: return false
        CFDictionaryAddValue(add, kSecValueData, cfData)
        CFDictionaryAddValue(add, kSecAttrAccessible, kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly)
        return SecItemAdd(add, null) == errSecSuccess
    }

    override fun read(): String? =
        memScoped {
            val query = baseQuery() ?: return null
            CFDictionaryAddValue(query, kSecReturnData, kCFBooleanTrue)
            CFDictionaryAddValue(query, kSecMatchLimit, kSecMatchLimitOne)
            val result = alloc<CFTypeRefVar>()
            if (SecItemCopyMatching(query, result.ptr) != errSecSuccess) return null
            val data = result.value as? CFDataRef ?: return null
            val length = CFDataGetLength(data).toInt()
            if (length <= 0) return null
            CFDataGetBytePtr(data)?.readBytes(length)?.decodeToString()
        }

    override fun clear() {
        val query = baseQuery() ?: return
        SecItemDelete(query)
    }

    companion object {
        private const val SERVICE = "cn.wait.orbit.cmp"
        private const val ACCOUNT = "sync_password"
    }
}

actual fun createSyncPasswordVault(): SyncPasswordVault = IosSyncPasswordVault()
