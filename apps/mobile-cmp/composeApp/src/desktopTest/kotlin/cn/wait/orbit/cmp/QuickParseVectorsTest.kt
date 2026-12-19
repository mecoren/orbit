package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.QuickParse
import cn.wait.orbit.cmp.data.model.Label
import cn.wait.orbit.cmp.data.model.Project
import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.int
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals

/** 双端共享 NLP 向量（apps/desktop-tauri/.../parse-quick-input-vectors.json）逐条回归。 */
class QuickParseVectorsTest {

    @Test
    fun matchesSharedVectors() {
        val path = listOf(
            File("../../../apps/desktop-tauri/src/features/todo/shared/parse-quick-input-vectors.json"),
            File("../../apps/desktop-tauri/src/features/todo/shared/parse-quick-input-vectors.json"),
            File("apps/desktop-tauri/src/features/todo/shared/parse-quick-input-vectors.json"),
        ).firstOrNull { it.exists() } ?: error("共享向量文件未找到")
        val root = Json.parseToJsonElement(path.readText()).jsonObject
        val nowStr = root.getValue("now").jsonPrimitive.content
        val today = LocalDate.parse(nowStr.substring(0, 10))
        val nowMinutes = nowStr.substring(11, 13).toInt() * 60 + nowStr.substring(14, 16).toInt()
        val projects = root.getValue("projects").jsonArray.map {
            val o = it.jsonObject
            Project(
                id = o.getValue("id").jsonPrimitive.longOrNull!!,
                uuid = "p",
                title = o.getValue("title").jsonPrimitive.content,
            )
        }
        val labels = root.getValue("labels").jsonArray.map {
            val o = it.jsonObject
            Label(
                id = o.getValue("id").jsonPrimitive.longOrNull!!,
                title = o.getValue("title").jsonPrimitive.content,
                hexColor = "#EF4444",
            )
        }

        val vectors = root.getValue("vectors").jsonArray
        for (vector in vectors) {
            val obj = vector.jsonObject
            val name = obj["name"]?.jsonPrimitive?.content ?: "vector"
            val input = obj.getValue("input").jsonPrimitive.content
            val exp = obj["expect"]?.jsonObject ?: continue
            val parsed = QuickParse.parse(input, today, projects, labels, nowMinutes)

            assertEquals(exp["title"]?.jsonPrimitive?.content, parsed.title, "$name: title")
            val due = exp["due"]?.jsonPrimitive?.content
            if (due == null) {
                assertEquals(null, parsed.dueDate, "$name: dueDate")
                assertEquals(null, parsed.dueTime, "$name: dueTime")
            } else {
                val date = LocalDate.parse(due.substring(0, 10))
                assertEquals(date.toEpochDays().toInt(), parsed.dueDate, "$name: dueDate")
                if (exp["dueHasTime"]?.jsonPrimitive?.booleanOrNull == true) {
                    val hm = due.substring(11, 16)
                    assertEquals(
                        hm.substring(0, 2).toInt() * 60 + hm.substring(3, 5).toInt(),
                        parsed.dueTime,
                        "$name: dueTime",
                    )
                } else {
                    assertEquals(null, parsed.dueTime, "$name: dueTime")
                }
            }
            assertEquals(exp["priority"]?.jsonPrimitive?.intOrNull ?: 0, parsed.priority ?: 0, "$name: priority")
            assertEquals(exp["projectId"]?.jsonPrimitive?.longOrNull, parsed.projectId, "$name: projectId")
            val expectedLabels = exp["labelIds"]?.jsonArray?.map { it.jsonPrimitive.longOrNull!! } ?: emptyList()
            assertEquals(expectedLabels, parsed.labelIds, "$name: labelIds")
            assertEquals(exp["durationMinutes"]?.jsonPrimitive?.intOrNull, parsed.durationMinutes, "$name: duration")
            val repeat = exp["repeat"]?.jsonObject
            if (repeat == null) {
                assertEquals(0, parsed.repeatMode, "$name: repeatMode")
            } else {
                assertEquals(repeat.getValue("mode").jsonPrimitive.int, parsed.repeatMode, "$name: repeatMode")
                assertEquals(repeat.getValue("after").jsonPrimitive.int, parsed.repeatAfter, "$name: repeatAfter")
                assertEquals(repeat.getValue("weekdays").jsonPrimitive.int, parsed.repeatWeekdays, "$name: repeatWeekdays")
            }
        }
        assertEquals(54, vectors.size, "共享向量数量应保持 54")
    }
}
