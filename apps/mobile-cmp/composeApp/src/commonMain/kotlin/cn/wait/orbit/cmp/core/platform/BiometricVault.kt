package cn.wait.orbit.cmp.core.platform

/**
 * 生物识别解锁端口（对齐 Flutter 的「三键 + 指纹闸门」思路）。
 *
 * Android：BiometricPrompt 闸门 + Android Keystore AES-GCM 加密保存主密码；
 * 指纹只作为 UI 闸门，密文本身由 Keystore 保护。桌面/iOS 恒不可用。
 * 关闭本机加密时必须调用 disable() 清理密文。
 */
expect object BiometricVault {
    val hardwareAvailable: Boolean
    fun isEnabled(): Boolean
    fun enable(masterPassword: String): Boolean
    fun disable()
    fun password(): String?
    fun authenticate(onResult: (Boolean) -> Unit)
}
