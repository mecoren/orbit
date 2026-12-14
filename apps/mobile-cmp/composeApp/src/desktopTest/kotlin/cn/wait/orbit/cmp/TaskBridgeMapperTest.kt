package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.TaskBridgeMapper
import cn.wait.orbit.cmp.data.model.Task
import java.io.File
import kotlinx.datetime.TimeZone
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import org.junit.Test
import kotlin.test.assertEquals

/**
 * ADR 0014 的跨端契约夹具：Flutter DTO JSON → CMP Task。
 *
 * 夹具是共享真相源（fixtures/cross-shell/），任何一侧字段/时间单位变化都必须
 * 同时改夹具与两端断言；本测试防止 CMP Kotlin 仓库与 Flutter/Rust DTO 静默漂移。
 */
class TaskBridgeMapperTest {

    private fun fixture(name: String): File {
        var dir: File? = File(System.getProperty("user.dir")).absoluteFile
        while (dir != null) {
            val candidate = File(dir, "fixtures/cross-shell/$name")
            if (candidate.isFile) return candidate
            dir = dir.parentFile
        }
        error("找不到 fixtures/cross-shell/$name")
    }

    @Test
    fun mapsFlutterDtoToCmpTaskUsingFixedUtc() {
        val flutter = Json.parseToJsonElement(
            fixture("task_flutter_dto_v1.json").readText(),
        ).jsonObject
        val expected = Json.decodeFromString<Task>(
            fixture("task_cmp_expected_v1.json").readText(),
        )
        val mapped = TaskBridgeMapper.fromFlutterDto(flutter, TimeZone.UTC)
        assertEquals(expected, mapped)
    }
}
