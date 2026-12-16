package cn.wait.orbit.cmp.core.ffi

/**
 * JNI 桥（Android 与桌面 JVM 共用同一 Rust 导出符号）。
 * 默认加载 `liborbit_cmp_ffi`；本地测试/开发可用环境变量 `ORBIT_CMP_FFI_LIB` 指向绝对路径。
 */
internal object OrbitCoreNativeJni {
    init {
        val explicit = System.getenv("ORBIT_CMP_FFI_LIB")
        if (!explicit.isNullOrBlank()) {
            System.load(explicit)
        } else {
            System.loadLibrary("orbit_cmp_ffi")
        }
    }

    @JvmStatic
    external fun nativeCall(op: String, payload: String): String
}

actual object OrbitCoreNative {
    actual fun call(op: String, payload: String): String = OrbitCoreNativeJni.nativeCall(op, payload)
}
