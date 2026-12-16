package cn.wait.orbit.cmp.core.ffi

import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/**
 * Compose Multiplatform FFI 端口：与 Rust `orbit-cmp-ffi` 的 JSON 接口对接。
 *
 * - Android / 桌面 JVM：JNI 调用 `orbit_cmp_ffi`（同一导出符号）；
 * - iOS：staticlib C ABI（`orbit_cmp_ffi_call`）经 cinterop 接入（探针阶段先显式返回错误）。
 */
expect object OrbitCoreNative {
    fun call(op: String, payload: String): String
}

/**
 * 探针门面：验证 Rust 读取/写入 + JSON 回传最小闭环。
 *
 * 所有方法返回 Rust 侧 JSON 字符串；调用方用 `kotlinx.serialization` 解析。
 */
object OrbitCoreProbe {
    fun ping(): String = OrbitCoreNative.call("ping", "{}")

    fun init(baseDir: String): String =
        OrbitCoreNative.call("init", buildJsonObject { put("base_dir", baseDir) }.toString())

    fun createTask(title: String): String =
        OrbitCoreNative.call("create_task", buildJsonObject { put("title", title) }.toString())

    fun getTask(id: Long): String =
        OrbitCoreNative.call("get_task", buildJsonObject { put("id", id) }.toString())

    fun listTasks(page: Int = 1, pageSize: Int = 20): String =
        OrbitCoreNative.call(
            "list_tasks",
            buildJsonObject {
                put("page", page)
                put("page_size", pageSize)
            }.toString(),
        )
}
