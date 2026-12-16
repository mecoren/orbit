package cn.wait.orbit.cmp.core.ffi

/** iOS 探针阶段：C ABI 已由 Rust 导出（orbit_cmp_ffi_call），cinterop 接线在后续阶段。 */
actual object OrbitCoreNative {
    actual fun call(op: String, payload: String): String =
        """{"ok":false,"error":"[ios_ffi_pending] orbit-cmp-ffi cinterop 尚未接入"}"""
}
