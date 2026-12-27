package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.epochDayOfMillis
import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.CoreBackupCodec
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SearchIndex
import cn.wait.orbit.cmp.data.TaskBridgeMapper
import cn.wait.orbit.cmp.data.collectWeeklyReview
import cn.wait.orbit.cmp.data.model.Label
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.SyncConflict
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private class UpdatedAtStorage(
    initial: String = Json.encodeToString(OrbitData.serializer(), OrbitData()),
) : OrbitStorage {
    private var text: String = initial
    override fun read(): String = text
    override fun write(text: String) {
        this.text = text
    }
}

/**
 * 第四十三轮：`updatedAt` 毫秒语义对齐（Flutter/core 毫秒时间戳）。
 *
 * 覆盖同日毫秒 LWW 裁决、旧日粒度数据迁移、周回顾本地日界边界、搜索同日内毫秒排序、
 * OFS2/CSV 往返与 Flutter DTO 映射。
 */
class Round43UpdatedAtMsTest {
    private val today = todayLocal().epochDay()
    private val dayMs = epochDayStartMillis(today)

    @Test
    fun sameDayMillisecondLwwPrefersNewerLocalEditAndRecordsExactStamps() {
        val repo = OrbitRepository(UpdatedAtStorage())
        val id = repo.createTask(TaskDraft(title = "原始标题"))
        val uuid = repo.task(id)!!.uuid
        val localMs = dayMs + 5_000L
        val remoteMs = dayMs + 2_000L
        repo.restore(
            repo.data.copy(
                tasks = repo.data.tasks.map { if (it.id == id) it.copy(updatedAt = localMs) else it },
            ),
        )
        val remote = repo.data.copy(
            tasks = repo.data.tasks.map { it.copy(title = "远端旧编辑", updatedAt = remoteMs) },
        )
        val conflicts = repo.mergeFromRemote(remote, baselineMs = dayMs - 1L)
        assertEquals("原始标题", repo.task(id)?.title, "同日内本地毫秒戳更新应胜出（旧日粒度口径会误判远端胜出）")
        assertEquals(localMs, repo.task(id)?.updatedAt)
        assertEquals(1, conflicts, "双方都在 baseline 后修改且毫秒戳不同应留档真并发")
        val conflict = repo.listConflicts("unresolved", 10).single()
        assertEquals(uuid, conflict.recordUuid)
        assertEquals(remoteMs, conflict.loserUpdatedAt)
        assertEquals(localMs, conflict.winnerUpdatedAt)
    }

    @Test
    fun legacyDayGranularitySnapshotMigratesToLocalDayStartMillis() {
        val legacyDay = today - 3
        val legacy =
            OrbitData(
                tasks =
                    listOf(
                        Task(
                            id = 1,
                            uuid = "legacy-1",
                            title = "旧数据",
                            createdAt = legacyDay,
                            updatedAt = legacyDay.toLong(),
                            deletedAt = null,
                        ),
                    ),
                projects = listOf(Project(1, "p-1", "旧项目", updatedAt = legacyDay.toLong())),
                labels = listOf(Label(1, "旧标签", "#123456", uuid = "l-1", updatedAt = legacyDay.toLong())),
                syncConflicts =
                    listOf(
                        SyncConflict(
                            id = 1,
                            tableName = "task",
                            recordUuid = "legacy-1",
                            recordTitle = "旧数据",
                            decision = "lww",
                            loserSide = "remote",
                            winnerSide = "local",
                            loserPayload = "{}",
                            winnerPayload = "{}",
                            loserUpdatedAt = legacyDay.toLong(),
                            winnerUpdatedAt = (legacyDay + 1).toLong(),
                            createdAt = 1L,
                        ),
                    ),
                nextId = 10,
            )
        val repo = OrbitRepository(UpdatedAtStorage(Json.encodeToString(OrbitData.serializer(), legacy)))
        val expected = epochDayStartMillis(legacyDay)
        assertEquals(expected, repo.task(1)?.updatedAt)
        assertEquals(expected, repo.projects.single().updatedAt)
        assertEquals(expected, repo.labels.single().updatedAt)
        assertEquals(expected, repo.data.syncConflicts.single().loserUpdatedAt)
        assertEquals(epochDayStartMillis(legacyDay + 1), repo.data.syncConflicts.single().winnerUpdatedAt)

        // 迁移幂等：已是毫秒的更新时间保持不变。
        val once = repo.exportJson()
        val reloaded = OrbitRepository(UpdatedAtStorage(once))
        assertEquals(expected, reloaded.task(1)?.updatedAt)
    }

    @Test
    fun weeklyReviewStalledBoundaryUsesLocalDayOfMillisecondStamp() {
        fun task(id: Long, stamp: Long) =
            Task(
                id = id,
                uuid = "w-$id",
                title = "w$id",
                createdAt = today - 30,
                updatedAt = stamp,
            )
        val buckets =
            collectWeeklyReview(
                listOf(
                    task(1, epochDayStartMillis(today - 7)), // 恰 7 天前 → 停滞
                    task(2, epochDayStartMillis(today - 6) + 3_600_000L), // 6 天前深夜 → 不停滞
                    task(3, epochDayStartMillis(today - 7) + 86_399_999L), // 7 天前最后一毫秒 → 停滞
                ),
                today,
            )
        assertEquals(listOf(1L, 3L), buckets.stalled.map { it.id })
    }

    @Test
    fun searchOrdersSameLocalDayByMillisecondStampAndIncrementalMatchesRebuild() {
        val base = dayMs + 10_000L
        val tasks =
            (1L..6L).map { id ->
                Task(
                    id = id,
                    uuid = "s-$id",
                    title = "Alpha $id",
                    createdAt = today,
                    updatedAt = base + id * 1_000L,
                )
            }
        val built = SearchIndex.build(tasks)
        fun order(index: SearchIndex, list: List<Task>): List<Long> {
            val out = ArrayList<Long>()
            index.forEachTaskInOrder(list) { _, task ->
                out += task.id
                true
            }
            return out
        }
        assertEquals(listOf(6L, 5L, 4L, 3L, 2L, 1L), order(built, tasks))

        // 同日内单任务更新到最新毫秒：桶内移动后与全量排序一致。
        val changed =
            tasks.toMutableList().also { list ->
                list[2] = list[2].copy(updatedAt = base + 99_000L)
            }
        val updated = built.withUpdates(tasks, changed, mapOf(3L to changed[2]), updatedAtChanged = true)
        val expected =
            changed
                .sortedWith(compareByDescending<Task> { it.updatedAt }.thenBy { it.id })
                .map { it.id }
        assertEquals(expected, order(updated!!, changed))

        // 多任务同时改 updatedAt：回退全量重建桶，结果仍与全量排序一致。
        val multi =
            changed.toMutableList().also { list ->
                list[0] = list[0].copy(updatedAt = base + 120_000L)
                list[5] = list[5].copy(updatedAt = base + 110_000L)
            }
        val multiUpdated =
            updated.withUpdates(
                changed,
                multi,
                mapOf(1L to multi[0], 6L to multi[5]),
                updatedAtChanged = true,
            )
        val expectedMulti =
            multi
                .sortedWith(compareByDescending<Task> { it.updatedAt }.thenBy { it.id })
                .map { it.id }
        assertEquals(expectedMulti, order(multiUpdated!!, multi))
        assertTrue(epochDayOfMillis(multi.first().updatedAt) == today)
    }

    @Test
    fun ofs2AndCsvKeepMillisecondUpdatedAtAndFlutterDtoMapperPassesThrough() {
        val stamp = dayMs + 12_345L
        val repo = OrbitRepository(UpdatedAtStorage())
        val id = repo.createTask(TaskDraft(title = "毫秒任务"))
        repo.restore(
            repo.data.copy(
                tasks = repo.data.tasks.map { if (it.id == id) it.copy(updatedAt = stamp) else it },
            ),
        )
        val bytes =
            CoreBackupCodec.export(
                data = repo.snapshotForExport(),
                password = "fixture-pass-43",
                deviceId = "r43-device",
                createdAtMs = 1_800_000_000_000L,
                salt = ByteArray(16) { (it + 1).toByte() },
                nonceBase = ByteArray(12) { (it + 31).toByte() },
                includeExtension = false,
            )
        val read = CoreBackupCodec.read(bytes, "fixture-pass-43")
        val row = read.tables.getValue("todo_tasks").single()
        assertEquals(stamp.toString(), row["updated_at"]?.jsonPrimitive?.content, "OFS2 updated_at 应写毫秒原值")
        val restored = CoreBackupCodec.toOrbitData(read, repo.data)
        assertEquals(stamp, restored.tasks.single().updatedAt, "OFS2 读回 updated_at 应保留毫秒")

        val csv = repo.exportCsv(includeDeleted = false)
        val header = csv.trimStart('\uFEFF').lineSequence().first()
        val updatedIdx = header.split(',').indexOf("updated_at")
        assertTrue(updatedIdx >= 0)
        val rowCells = csv.trimStart('\uFEFF').trim().lines()[1].split(',')
        assertEquals(stamp.toString(), rowCells[updatedIdx], "CSV updated_at 应写毫秒原值")

        val dto =
            JsonObject(
                mapOf(
                    "id" to JsonPrimitive(7L),
                    "uuid" to JsonPrimitive("dto-7"),
                    "title" to JsonPrimitive("DTO"),
                    "status" to JsonPrimitive("pending"),
                    "created_at" to JsonPrimitive(dayMs),
                    "updated_at" to JsonPrimitive(1_800_000_000_123L),
                ),
            )
        val mapped = TaskBridgeMapper.fromFlutterDto(dto)
        assertEquals(1_800_000_000_123L, mapped.updatedAt, "Flutter DTO updated_at 毫秒原样透传")
    }

    @Test
    fun mergeFromRemoteNormalizesLegacyRemoteUpdatedAt() {
        val repo = OrbitRepository(UpdatedAtStorage())
        val id = repo.createTask(TaskDraft(title = "本机新"))
        val legacyRemoteDay = today - 1
        val remote =
            OrbitData(
                tasks =
                    listOf(
                        Task(id = 99, uuid = repo.task(id)!!.uuid, title = "旧设备", createdAt = legacyRemoteDay, updatedAt = legacyRemoteDay.toLong()),
                        Task(id = 100, uuid = "legacy-remote", title = "远端旧任务", createdAt = legacyRemoteDay, updatedAt = legacyRemoteDay.toLong()),
                    ),
                nextId = 101,
            )
        repo.mergeFromRemote(remote)
        assertEquals("本机新", repo.task(id)?.title, "旧日戳归一化后仍应晚于本机当前毫秒修改")
        assertEquals(today, epochDayOfMillis(repo.task(id)!!.updatedAt))
        assertEquals(
            epochDayStartMillis(legacyRemoteDay),
            repo.data.tasks.first { it.uuid == "legacy-remote" }.updatedAt,
            "远端旧日戳合并时应归一化为本地日零点毫秒",
        )
    }
}
