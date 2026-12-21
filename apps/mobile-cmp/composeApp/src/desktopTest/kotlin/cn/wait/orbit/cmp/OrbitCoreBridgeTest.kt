package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.ffi.OrbitCoreBridge
import cn.wait.orbit.cmp.data.TaskBridgeMapper
import kotlinx.datetime.TimeZone
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import org.junit.Test
import java.io.File
import java.nio.file.Files
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * Rust 核心业务桥（`orbit-cmp-ffi`）端到端：覆盖 todo 全量 ops + 备份 v2 往返。
 *
 * 需要先把原生库路径挂到 `ORBIT_CMP_FFI_LIB`（`node scripts/build-ffi.mjs --desktop`）；
 * 未提供时跳过（CI 无 Rust 构建环境不拦停；本机/发版构建验证时显式挂载）。
 */
class OrbitCoreBridgeTest {

    private fun parse(raw: String): JsonObject {
        val obj = Json.parseToJsonElement(raw).jsonObject
        assertEquals("true", obj["ok"]?.jsonPrimitive?.content, raw)
        return obj
    }

    @Test
    fun rustCoreTodoDomainAndBackupRoundTrip() {
        val lib = System.getenv("ORBIT_CMP_FFI_LIB")?.takeIf { it.isNotBlank() && File(it).isFile }
        if (lib == null) {
            println("[ffi-bridge] SKIP：未设置 ORBIT_CMP_FFI_LIB（先运行 node scripts/build-ffi.mjs --desktop）")
            return
        }
        val dir = Files.createTempDirectory("orbit-ffi-bridge").toFile()
        val restoreDir = Files.createTempDirectory("orbit-ffi-bridge-restore").toFile()
        try {
            assertEquals("orbit-cmp-ffi", parse(OrbitCoreBridge.ping())["bridge"]?.jsonPrimitive?.content)
            parse(OrbitCoreBridge.init(dir.absolutePath))

            val projectId =
                parse(OrbitCoreBridge.createProject("核心项目", "#123456"))["project"]!!
                    .jsonObject["id"]!!.jsonPrimitive.content.toLong()
            val labelId =
                parse(OrbitCoreBridge.createLabel("标签A", "#EF4444"))["label"]!!
                    .jsonObject["id"]!!.jsonPrimitive.content.toLong()
            val dueMs = 1_800_000_000_000L
            val task =
                parse(
                    OrbitCoreBridge.createTask(
                        title = "FFI 任务",
                        projectId = projectId,
                        priority = 3,
                        dueDateMs = dueMs,
                    ),
                )["task"]!!.jsonObject
            val taskId = task["id"]!!.jsonPrimitive.content.toLong()
            val otherId =
                parse(OrbitCoreBridge.createTask("关联任务"))["task"]!!
                    .jsonObject["id"]!!.jsonPrimitive.content.toLong()

            parse(OrbitCoreBridge.createTaskLabel(taskId, labelId))
            val subtaskId =
                parse(OrbitCoreBridge.createSubtask(taskId, "子任务一"))["subtask"]!!
                    .jsonObject["id"]!!.jsonPrimitive.content.toLong()
            parse(OrbitCoreBridge.toggleSubtaskDone(subtaskId, true))
            parse(OrbitCoreBridge.createComment(taskId, "评论一"))
            parse(OrbitCoreBridge.createReminder(taskId, dueMs, isConstant = true, intervalMs = 600_000L))
            parse(OrbitCoreBridge.createRelation(taskId, otherId))

            val updated =
                parse(
                    OrbitCoreBridge.updateTask(
                        taskId,
                        buildJsonObject {
                            put("title", "FFI 任务（已改）")
                            put("priority", 4)
                        },
                    ),
                )["task"]!!.jsonObject
            assertEquals("FFI 任务（已改）", updated["title"]?.jsonPrimitive?.content)
            assertEquals("4", updated["priority"]?.jsonPrimitive?.content)

            val detail = parse(OrbitCoreBridge.taskDetail(taskId))["detail"]!!.jsonObject
            assertEquals(1, detail["subtasks"]?.jsonArray?.size)
            assertEquals("1", detail["subtasks"]?.jsonArray?.firstOrNull()?.jsonObject?.get("done")?.jsonPrimitive?.content)
            assertEquals(1, detail["labels"]?.jsonArray?.size)
            assertEquals(1, detail["comments"]?.jsonArray?.size)
            assertEquals(1, detail["reminders"]?.jsonArray?.size)
            assertEquals(1, detail["relations"]?.jsonArray?.size)
            assertEquals(100.0, detail["percent_done"]?.jsonPrimitive?.content?.toDouble())

            // 核心 DTO → CMP 本地模型适配层仍可消费（ADR 0014 种子层不回归）。
            val mapped = TaskBridgeMapper.fromFlutterDto(updated, TimeZone.UTC)
            assertEquals("FFI 任务（已改）", mapped.title)
            assertEquals(4, mapped.priority)

            val page =
                parse(
                    OrbitCoreBridge.listTasksPage(
                        buildJsonObject {
                            put("sort_key", "due")
                            put("sort_dir", "asc")
                        },
                        limit = 10,
                    ),
                )["page"]!!.jsonObject
            assertEquals(2, page["items"]?.jsonArray?.size)
            val search = parse(OrbitCoreBridge.search("FFI 任务"))["result"]!!.jsonObject
            assertEquals(1, search["tasks"]?.jsonArray?.size)

            val backup = File(dir, "roundtrip.orfullsync")
            val exported = parse(OrbitCoreBridge.exportBackupV2(backup.absolutePath, "fixture-pass-123", "ffi-test-device"))
            assertTrue(exported["file_size"]!!.jsonPrimitive.content.toLong() > 0)
            assertEquals("2", exported["table_counts"]!!.jsonObject["todo_tasks"]?.jsonPrimitive?.content)
            val peek = parse(OrbitCoreBridge.peekBackupV2(backup.absolutePath, "fixture-pass-123"))
            assertEquals("ffi-test-device", peek["manifest"]!!.jsonObject["device_id"]?.jsonPrimitive?.content)

            parse(OrbitCoreBridge.init(restoreDir.absolutePath))
            val imported = parse(OrbitCoreBridge.importBackupV2(backup.absolutePath, "fixture-pass-123"))
            assertTrue(imported["import"]!!.jsonObject["success_count"]!!.jsonPrimitive.content.toLong() >= 2)
            val tasks =
                parse(
                    OrbitCoreBridge.raw("list_tasks", buildJsonObject { put("page", 1); put("page_size", 20) }.toString()),
                )["items"]!!.jsonArray
            assertEquals(2, tasks.size)
            assertTrue(tasks.any { it.jsonObject["title"]?.jsonPrimitive?.content == "FFI 任务（已改）" })
        } finally {
            dir.deleteRecursively()
            restoreDir.deleteRecursively()
        }
    }
}
