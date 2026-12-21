package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.CoreBackupCodec
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.core.time.number
import kotlinx.datetime.TimeZone
import kotlinx.datetime.toLocalDateTime
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlin.time.Clock
import kotlin.time.Instant

private class TimestampStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/** 毫秒完成时刻：ICS COMPLETED / OFS2 / CSV 14 列往返保留精确秒（对齐 Flutter/core 毫秒口径）。 */
class TimestampPrecisionTest {

    private fun icsUtc(epochMillis: Long): String {
        val dt = Instant.fromEpochMilliseconds(epochMillis).toLocalDateTime(TimeZone.UTC)
        return "${dt.year.toString().padStart(4, '0')}${dt.month.number.toString().padStart(2, '0')}" +
            "${dt.day.toString().padStart(2, '0')}T${dt.hour.toString().padStart(2, '0')}" +
            "${dt.minute.toString().padStart(2, '0')}${dt.second.toString().padStart(2, '0')}Z"
    }

    @Test
    fun doneAtMsSurvivesIcsOfs2AndCsvRoundTrip() {
        val repo = OrbitRepository(TimestampStorage())
        val task = Task(id = 1, uuid = "ts-task", title = "时刻精度任务", createdAt = 20_000, updatedAt = 20_000)
        repo.restore(OrbitData(tasks = listOf(task), nextId = 2))

        val before = Clock.System.now().toEpochMilliseconds()
        repo.toggleDone(1)
        val after = Clock.System.now().toEpochMilliseconds()
        val done = repo.task(1)!!.doneAtMs
        assertTrue(done != null && done in before..after, "doneAtMs=$done 应在 [$before,$after]")

        val ics = repo.exportIcs()
        assertTrue(ics.contains("COMPLETED:${icsUtc(done!!)}"), "ICS 应输出精确完成时刻")

        val bytes =
            CoreBackupCodec.export(
                data = repo.snapshotForExport(),
                password = "fixture-pass-123",
                deviceId = "ts-device",
                createdAtMs = 1_800_000_000_000L,
                salt = ByteArray(16) { (it + 1).toByte() },
                nonceBase = ByteArray(12) { (it + 21).toByte() },
                includeExtension = false,
            )
        val read = CoreBackupCodec.read(bytes, "fixture-pass-123")
        val row = read.tables.getValue("todo_tasks").first()
        assertEquals(done.toString(), row["done_at"]?.jsonPrimitive?.content, "OFS2 done_at 应保留毫秒原值")

        val csv = repo.exportCsv(includeDeleted = false)
        val restored = OrbitRepository(TimestampStorage())
        assertTrue(restored.importCsv(csv) >= 1)
        val imported = restored.tasks.firstOrNull { it.uuid == "ts-task" || it.title == "时刻精度任务" }
        assertTrue(imported != null, "CSV 导入应恢复任务")
        assertEquals(done, imported.doneAtMs, "CSV done_at 应保留毫秒原值")
    }
}
