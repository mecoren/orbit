package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.ffi.OrbitCoreProbe
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Test
import java.io.File
import java.nio.file.Files
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * Rust FFI 探针（`orbit-cmp-ffi`）端到端：ping / init / create_task / get_task / list_tasks。
 *
 * 需要先把原生库路径挂到 `ORBIT_CMP_FFI_LIB`（`node scripts/build-ffi.mjs --desktop`
 * 产物在 `build/ffi/desktop/`）；未提供时跳过（CI 无 Rust 构建环境不拦停）。
 */
class OrbitCoreFfiProbeTest {

    @Test
    fun rustCoreJsonRoundTrip() {
        val lib = System.getenv("ORBIT_CMP_FFI_LIB")?.takeIf { it.isNotBlank() && File(it).isFile }
        if (lib == null) {
            println("[ffi-probe] SKIP：未设置 ORBIT_CMP_FFI_LIB（先运行 node scripts/build-ffi.mjs --desktop）")
            return
        }
        val ping = Json.parseToJsonElement(OrbitCoreProbe.ping()).jsonObject
        assertEquals("true", ping["ok"]?.jsonPrimitive?.content)
        assertEquals("orbit-cmp-ffi", ping["bridge"]?.jsonPrimitive?.content)

        val dir = Files.createTempDirectory("orbit-ffi-probe").toFile()
        try {
            val init = Json.parseToJsonElement(OrbitCoreProbe.init(dir.absolutePath)).jsonObject
            assertEquals("true", init["ok"]?.jsonPrimitive?.content, init.toString())

            val create = Json.parseToJsonElement(OrbitCoreProbe.createTask("ffi probe task")).jsonObject
            assertEquals("true", create["ok"]?.jsonPrimitive?.content, create.toString())
            val id = create["task"]!!.jsonObject["id"]!!.jsonPrimitive.content

            val got = Json.parseToJsonElement(OrbitCoreProbe.getTask(id.toLong())).jsonObject
            assertEquals("ffi probe task", got["task"]!!.jsonObject["title"]?.jsonPrimitive?.content)

            val list = Json.parseToJsonElement(OrbitCoreProbe.listTasks()).jsonObject
            val items = list["items"]?.jsonArray
            assertTrue(items != null && items.size == 1, "list_tasks 应返回 1 条：$list")
            assertEquals("ffi probe task", items[0].jsonObject["title"]?.jsonPrimitive?.content)
        } finally {
            dir.deleteRecursively()
        }
    }
}
