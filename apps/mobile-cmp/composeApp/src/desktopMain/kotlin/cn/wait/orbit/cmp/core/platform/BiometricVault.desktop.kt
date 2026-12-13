package cn.wait.orbit.cmp.core.platform

/** 桌面无系统生物识别闸门。 */
actual object BiometricVault {
    actual val hardwareAvailable: Boolean = false
    actual fun isEnabled(): Boolean = false
    actual fun enable(masterPassword: String): Boolean = false
    actual fun disable() = Unit
    actual fun password(): String? = null
    actual fun authenticate(onResult: (Boolean) -> Unit) = onResult(false)
}
