package cn.wait.orbit.cmp.core.platform

actual object DigestPlatform {
    actual fun schedule(enabled: Boolean, hour: Int, minute: Int, body: String) = Unit
}
