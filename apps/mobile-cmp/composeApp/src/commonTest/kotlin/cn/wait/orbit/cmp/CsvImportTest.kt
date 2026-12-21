package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.data.CsvImportPreset
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.mapCsvRows
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.parseCsvRows
import cn.wait.orbit.cmp.data.previewCsvImport
import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

private class ImportStorage(var text: String? = null) : OrbitStorage {
    override fun read(): String? = text
    override fun write(text: String) { this.text = text }
}

private fun importRepo(): OrbitRepository =
    OrbitRepository(ImportStorage(Json.encodeToString(OrbitData.serializer(), OrbitData())))

private fun day(y: Int, m: Int, d: Int): Int = LocalDate(y, m, d).epochDay()

/**
 * CSV / ICS 导入映射：解析器转义、四档预设字段口径、预览统计与执行落库。
 * 日期断言用 epochDay 计算，不写死跨年常量。
 */
class CsvImportTest {

    @Test
    fun parserHandlesBomQuotesCommasAndCrlf() {
        val rows = parseCsvRows("\uFEFFa,b\r\n\"x,y\",\"he said \"\"hi\"\"\"\n")
        assertEquals(listOf("a", "b"), rows[0])
        assertEquals(listOf("x,y", "he said \"hi\""), rows[1])
    }

    @Test
    fun coreFlutterCsvFormatImportsAndCmpExportMatchesCoreColumns() {
        val due = day(2026, 12, 20)
        val start = day(2026, 12, 18)
        val done = day(2026, 12, 17)
        // Flutter/core plaintext_export CSV：snake_case 列 + 毫秒日期 + 分号标签
        val coreCsv = "\uFEFF" + "id,title,project,labels,priority,status,done,done_at,due_date,start_date,percent_done,description,created_at,updated_at\n" +
            "7,核心导出,工作,标签A;标签B,4,done,1,${epochDayStartMillis(done)},${epochDayStartMillis(due)},${epochDayStartMillis(start)},50,\"描述,带逗号\",${epochDayStartMillis(start)},${epochDayStartMillis(start)}"
        val repo = importRepo()
        assertEquals(1, repo.importCsvPreset(coreCsv, CsvImportPreset.ORBIT).success)
        val imported = repo.activeTasks.single()
        assertEquals("核心导出", imported.title)
        assertEquals(due, imported.dueDate)
        assertEquals(start, imported.startDate)
        assertEquals(done, imported.doneAt)
        assertEquals(4, imported.priority)
        assertEquals("描述,带逗号", imported.description)
        assertEquals(setOf("标签A", "标签B"), repo.labelsOf(imported).map { it.title }.toSet())
        assertEquals(50, imported.percentDone)
        assertEquals(TaskStatus.DONE, imported.status)

        // CMP 导出的表头与 Flutter/core 14 列一致，可被 Flutter 按 Orbit 预设直接读回。
        val target = importRepo()
        val pid = target.createProject("工作", "#3B82F6")
        val lid = target.createLabel("重要", "#F59E0B")
        val taskId = target.createTask(
            TaskDraft(
                title = "CMP 导出",
                projectId = pid,
                priority = 3,
                dueDate = due,
                startDate = start,
                labelIds = listOf(lid),
            ),
        )
        target.updateTask(taskId) { it.copy(percentDone = 40) }
        val exported = target.exportCsv()
        assertTrue(exported.startsWith("\uFEFFid,title,project,labels,priority,status,done,done_at,due_date,start_date,percent_done,description,created_at,updated_at"))
        val back = importRepo()
        assertEquals(1, back.importCsvPreset(exported, CsvImportPreset.ORBIT).success)
        val roundTrip = back.activeTasks.single()
        assertEquals("CMP 导出", roundTrip.title)
        assertEquals(due, roundTrip.dueDate)
        assertEquals(start, roundTrip.startDate)
        assertEquals(3, roundTrip.priority)
        assertEquals(40, roundTrip.percentDone)
        assertEquals(listOf("重要"), back.labelsOf(roundTrip).map { it.title })
    }

    @Test
    fun orbitPresetRoundTripsExportColumns() {
        val csv = "title,description,project,priority,dueDate,dueTime,myDay,repeatDays,labels,status\n" +
            "\"任务 A\",\"描述,带逗号\",工作,3,20454,540,1,2,标签1|标签2,doing"
        val preview = previewCsvImport(csv, CsvImportPreset.ORBIT)
        assertEquals(1, preview.stats.success)
        assertEquals(0, preview.stats.skipped)
        val row = preview.rows.single()
        assertEquals("任务 A", row.title)
        assertEquals("描述,带逗号", row.description)
        assertEquals(3, row.priority)
        assertEquals(20454, row.dueDate)
        assertEquals(540, row.dueTime)
        assertTrue(row.myDay)
        assertEquals(2, row.repeatDays)
        assertEquals(listOf("标签1", "标签2"), row.labelNames)
        assertEquals(TaskStatus.DOING, row.status)

        val repo = importRepo()
        val stats = repo.importCsvPreset(csv, CsvImportPreset.ORBIT)
        assertEquals(1, stats.success)
        val task = repo.activeTasks.single()
        assertEquals("任务 A", task.title)
        assertEquals(20454, task.dueDate)
        assertEquals(540, task.dueTime)
        assertNotNull(task.myDayDate)
        assertEquals(2, task.repeatDays)
        assertEquals(2, repo.labels.size)
        assertEquals(1, repo.projects.size)
    }

    @Test
    fun todoistPresetSkipsNonTaskRows() {
        val csv = "Type,Content,Description,Priority,Completed Date,Due Date,List Name\n" +
            "task,\"写周报\",desc,P1,2026-09-07,2026-09-08,工作\n" +
            "section,\"分区\",,,,,\n"
        val rows = mapCsvRows(csv, CsvImportPreset.TODOIST)
        assertEquals(2, rows.size)
        assertEquals("task", "task")
        assertNull(rows[0].skipReason)
        assertEquals("写周报", rows[0].title)
        assertEquals(4, rows[0].priority)
        assertEquals(TaskStatus.DONE, rows[0].status)
        assertEquals(day(2026, 9, 7), rows[0].doneDay)
        assertEquals(day(2026, 9, 8), rows[0].dueDate)
        assertEquals("工作", rows[0].projectTitle)
        assertEquals("非 Task 类型行（type=section）", rows[1].skipReason)

        val repo = importRepo()
        val stats = repo.importCsvPreset(csv, CsvImportPreset.TODOIST)
        assertEquals(1, stats.success)
        assertEquals(1, stats.skipped)
        assertEquals(1, stats.notes.size)
        val task = repo.activeTasks.single()
        assertEquals(TaskStatus.DONE, task.status)
        assertEquals(day(2026, 9, 7), task.doneAt)
        assertEquals(1, repo.projects.size)
    }

    @Test
    fun ticktickPresetMapsPriorityAndDates() {
        val csv = "Summary,Note,Priority,Completed Time,Due Date,Start Date,List Name\n" +
            "买菜,note,高,,2026/9/8,2026/9/7,生活"
        val row = mapCsvRows(csv, CsvImportPreset.TICKTICK).single()
        assertEquals("买菜", row.title)
        assertEquals(3, row.priority)
        assertNull(row.doneDay)
        assertEquals(day(2026, 9, 8), row.dueDate)
        assertEquals(day(2026, 9, 7), row.startDate)
        assertEquals("生活", row.projectTitle)
    }

    @Test
    fun icsPresetParsesVtodoAndIgnoresEvent() {
        val ics = "BEGIN:VCALENDAR\r\n" +
            "BEGIN:VEVENT\r\nSUMMARY:会议\r\nEND:VEVENT\r\n" +
            "BEGIN:VTODO\r\n" +
            "SUMMARY:写\\;周报\r\n" +
            "DESCRIPTION:第一行\\n第二行\r\n" +
            "CATEGORIES:工作\r\n" +
            "PRIORITY:2\r\n" +
            "STATUS:IN-PROCESS\r\n" +
            "DUE;TZID=Asia/Shanghai:20260908T143000\r\n" +
            "DTSTART;VALUE=DATE:20260907\r\n" +
            "END:VTODO\r\n" +
            "END:VCALENDAR\r\n"
        val row = mapCsvRows(ics, CsvImportPreset.ICS).single()
        assertEquals("写;周报", row.title)
        assertEquals("第一行\n第二行", row.description)
        assertEquals("工作", row.projectTitle)
        assertEquals(4, row.priority)
        assertEquals(TaskStatus.DOING, row.status)
        assertEquals(day(2026, 9, 8), row.dueDate)
        assertEquals(14 * 60 + 30, row.dueTime)
        assertEquals(day(2026, 9, 7), row.startDate)
        assertNull(row.startTime)
    }

    @Test
    fun icsPresetUnfoldsContinuationLines() {
        val ics = "BEGIN:VCALENDAR\nBEGIN:VTODO\nSUMMARY:很长\n 的标题\nEND:VTODO\nEND:VCALENDAR\n"
        assertEquals("很长的标题", mapCsvRows(ics, CsvImportPreset.ICS).single().title)
    }

    @Test
    fun icsExportImportsBackWithPriorityAndTimes() {
        val repo = importRepo()
        val projectId = repo.createProject("工作", "#3B82F6")
        repo.createTask(
            TaskDraft(
                title = "导出任务",
                projectId = projectId,
                priority = 5,
                dueDate = day(2026, 9, 8),
                dueTime = 14 * 60 + 30,
                startDate = day(2026, 9, 7),
                durationMinutes = 45,
            ),
        )
        val ics = repo.exportIcs()
        assertTrue(ics.contains("PRIORITY:1"))
        assertTrue(ics.contains("DTSTART;VALUE=DATE:20260907"))
        assertTrue(ics.contains("CATEGORIES:工作"))

        val preview = previewCsvImport(ics, CsvImportPreset.ICS)
        assertEquals(1, preview.stats.success)
        val row = preview.rows.single()
        assertEquals(5, row.priority)
        assertEquals(day(2026, 9, 8), row.dueDate)
        assertEquals(14 * 60 + 30, row.dueTime)
        assertEquals(day(2026, 9, 7), row.startDate)

        val stats = repo.importCsvPreset(ics, CsvImportPreset.ICS)
        assertEquals(1, stats.success)
        val imported = repo.activeTasks.last()
        assertEquals("导出任务", imported.title)
        assertEquals(5, imported.priority)
        assertEquals(day(2026, 9, 8), imported.dueDate)
        assertEquals(14 * 60 + 30, imported.dueTime)
        assertEquals(day(2026, 9, 7), imported.startDate)
        assertEquals(repo.projects.single().id, imported.projectId)
    }

    @Test
    fun orbitPresetParsesDecimalPercentAndSkipsBlankRows() {
        val csv = "title,labels,priority,percent_done\n" +
            "任务A,标签A;标签B,3,33.333333333333336\n" +
            ",,,\n" +
            "\"\",\"\",\"\",\"\"\n" +
            "任务B,,,40\n"
        val preview = previewCsvImport(csv, CsvImportPreset.ORBIT)
        assertEquals(2, preview.stats.success)
        assertEquals(0, preview.stats.skipped)
        val rowA = preview.rows.first { it.title == "任务A" }
        assertEquals(33, rowA.percentDone)
        assertEquals(listOf("标签A", "标签B"), rowA.labelNames)

        val repo = importRepo()
        val stats = repo.importCsvPreset(csv, CsvImportPreset.ORBIT)
        assertEquals(2, stats.success)
        assertEquals(33, repo.activeTasks.first { it.title == "任务A" }.percentDone)
        assertEquals(40, repo.activeTasks.first { it.title == "任务B" }.percentDone)
        assertEquals(setOf("标签A", "标签B"), repo.labelsOf(repo.activeTasks.first { it.title == "任务A" }).map { it.title }.toSet())
    }

    @Test
    fun csvExportQuotesCarriageReturn() {
        val repo = importRepo()
        repo.createTask(TaskDraft(title = "CR 任务", description = "第一行\r第二行"))
        val exported = repo.exportCsv()
        assertTrue(exported.contains("\"第一行\r第二行\""))
    }

    @Test
    fun icsImportNormalizesMidnightAndExportMatchesCoreShape() {
        val coreIcs = "BEGIN:VCALENDAR\r\n" +
            "BEGIN:VTODO\r\n" +
            "UID:u1@orbit\r\n" +
            "SUMMARY:全天任务\r\n" +
            "DUE;TZID=Asia/Shanghai:20260908T000000\r\n" +
            "DTSTART;TZID=Asia/Shanghai:20260907T000000\r\n" +
            "END:VTODO\r\n" +
            "END:VCALENDAR\r\n"
        val row = mapCsvRows(coreIcs, CsvImportPreset.ICS).single()
        assertEquals(day(2026, 9, 8), row.dueDate)
        assertNull(row.dueTime)
        assertEquals(day(2026, 9, 7), row.startDate)
        assertNull(row.startTime)

        val repo = importRepo()
        repo.createTask(TaskDraft(title = "全天任务", description = "", dueDate = day(2026, 9, 8)))
        val ics = repo.exportIcs()
        assertTrue(Regex("UID:[^\\r\\n]+@orbit\\r\\n").containsMatchIn(ics))
        assertTrue(!ics.contains("DESCRIPTION:"))
        assertTrue(Regex("DUE;TZID=[^:]+:20260908T000000\\r\\n").containsMatchIn(ics))
    }

    @Test
    fun previewReportsSkipNotes() {
        val csv = "title,description,project,priority,dueDate,dueTime,myDay,repeatDays,labels,status\n" +
            ",空标题,,0,,,,,,\n" +
            "正常,,,,,,,,,\n"
        val preview = previewCsvImport(csv, CsvImportPreset.ORBIT)
        assertEquals(1, preview.stats.success)
        assertEquals(1, preview.stats.skipped)
        assertTrue(preview.stats.notes.single().startsWith("第 2 行跳过：标题为空"))
    }

    @Test
    fun parseCancelsCooperatively() {
        var calls = 0
        val preview = runCatching {
            previewCsvImport(
                content = "title\n" + (1..5000).joinToString("\n") { "任务 $it" },
                preset = CsvImportPreset.ORBIT,
                isCancelled = { calls++ > 0 },
            )
        }
        assertTrue(preview.exceptionOrNull() is cn.wait.orbit.cmp.data.ImportCancelledException)
    }

    @Test
    fun incrementalImportKeepsCommittedBatchesOnCancel() {
        val csv = "title\n" + (1..10).joinToString("\n") { "任务 $it" }
        val repo = importRepo()
        val rows = mapCsvRows(csv, CsvImportPreset.ORBIT)
        var processed = 0
        val stats = repo.importCsvRowsIncremental(
            rows = rows,
            batchSize = 3,
            isCancelled = { processed >= 6 },
            onProgress = { p, _, _ -> processed = p },
        )
        assertTrue(stats.cancelled)
        assertEquals(6, stats.success)
        assertEquals(6, repo.activeTasks.size)
        assertTrue(repo.activeTasks.all { it.title.startsWith("任务 ") })
    }

    @Test
    fun incrementalImportCommitsAllWithoutCancel() {
        val csv = "title\n" + (1..7).joinToString("\n") { "任务 $it" }
        val repo = importRepo()
        val stats = repo.importCsvRowsIncremental(mapCsvRows(csv, CsvImportPreset.ORBIT), batchSize = 2)
        assertTrue(!stats.cancelled)
        assertEquals(7, stats.success)
        assertEquals(7, repo.activeTasks.size)
    }
}
