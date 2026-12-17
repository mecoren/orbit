package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.AutoBackupService
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.BackupPrefs
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.nextBackupAt
import kotlinx.datetime.TimeZone
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.time.Instant

private class BackupMem : OrbitStorage {
    var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String? = text
    override fun write(text: String) { this.text = text }
}

/** 自动备份排期（六档频率）与加密备份恢复。 */
class BackupSchedulerTest {

    private val now = Instant.parse("2026-12-14T10:30:00Z").toEpochMilliseconds()
    private fun at(iso: String) = Instant.parse(iso).toEpochMilliseconds()

    private fun prefs(
        type: String,
        hour: Int = 3,
        minute: Int = 0,
        weekday: Int = 0,
        dayOfMonth: Int = 1,
        month: Int = 1,
        enabled: Boolean = true,
        scheduleMinute: Int? = null,
    ) = BackupPrefs(
        enabled = enabled,
        scheduleType = type,
        hour = hour,
        minute = minute,
        scheduleMinute = scheduleMinute,
        weekday = weekday,
        dayOfMonth = dayOfMonth,
        month = month,
    )

    @Test
    fun hourlyAndDailyCeiling() {
        assertEquals(at("2026-12-14T10:45:00Z"), nextBackupAt(prefs("hourly", minute = 45), now, TimeZone.UTC))
        assertEquals(at("2026-12-14T11:15:00Z"), nextBackupAt(prefs("hourly", minute = 15), now, TimeZone.UTC))
        // 新数据走 scheduleMinute（含 0 分，不能被普通 minute 覆盖）。
        assertEquals(at("2026-12-14T11:05:00Z"), nextBackupAt(prefs("hourly", minute = 45, scheduleMinute = 5), now, TimeZone.UTC))
        assertEquals(at("2026-12-14T11:00:00Z"), nextBackupAt(prefs("hourly", minute = 45, scheduleMinute = 0), now, TimeZone.UTC))
        assertEquals(at("2026-12-14T12:00:00Z"), nextBackupAt(prefs("daily", hour = 12), now, TimeZone.UTC))
        assertEquals(at("2026-12-15T03:00:00Z"), nextBackupAt(prefs("daily", hour = 3), now, TimeZone.UTC))
    }

    @Test
    fun weeklyUsesSundayZeroAndNextWeek() {
        // 2026-12-14 是周一；周一 11:00 还没到。
        assertEquals(at("2026-12-14T11:00:00Z"), nextBackupAt(prefs("weekly", hour = 11, weekday = 1), now, TimeZone.UTC))
        // 周一 09:00 已过 → 下周一。
        assertEquals(at("2026-12-21T09:00:00Z"), nextBackupAt(prefs("weekly", hour = 9, weekday = 1), now, TimeZone.UTC))
        // 0 = 周日。
        assertEquals(at("2026-12-20T03:00:00Z"), nextBackupAt(prefs("weekly", weekday = 0), now, TimeZone.UTC))
    }

    @Test
    fun monthlyYearlyAndOff() {
        assertEquals(at("2026-12-20T03:00:00Z"), nextBackupAt(prefs("monthly", dayOfMonth = 20), now, TimeZone.UTC))
        assertEquals(at("2027-01-01T03:00:00Z"), nextBackupAt(prefs("monthly", dayOfMonth = 1), now, TimeZone.UTC))
        assertEquals(
            at("2026-12-20T03:00:00Z"),
            nextBackupAt(prefs("yearly", month = 12, dayOfMonth = 20), now, TimeZone.UTC),
        )
        assertEquals(
            at("2027-01-01T03:00:00Z"),
            nextBackupAt(prefs("yearly", month = 1, dayOfMonth = 1), now, TimeZone.UTC),
        )
        assertEquals(0L, nextBackupAt(prefs("off"), now, TimeZone.UTC))
        assertEquals(0L, nextBackupAt(prefs("daily", enabled = false), now, TimeZone.UTC))
    }

    @Test
    fun encryptedBackupRestoresWithMasterPassword() {
        val source = OrbitRepository(BackupMem())
        source.createTask(TaskDraft(title = "备份任务"))
        source.enableEncryption("master-123")
        val content = assertNotNull(source.exportEncryptedJson())

        val target = OrbitRepository(BackupMem())
        assertEquals(1, AutoBackupService.restore(target, content, "master-123"))
        assertEquals("备份任务", target.activeTasks.first().title)

        assertFailsWith<IllegalStateException> {
            AutoBackupService.restore(OrbitRepository(BackupMem()), content, "wrong-pass")
        }
    }

    @Test
    fun bothTargetsOffSkipsAndCloudOnlyReportsLocked() {
        val repo = OrbitRepository(BackupMem())
        repo.updateSettings {
            it.copy(
                backup = BackupPrefs(
                    enabled = true,
                    scheduleType = "daily",
                    targetLocal = false,
                    targetCloud = false,
                    nextBackupAt = 1L,
                ),
            )
        }
        assertEquals(null, AutoBackupService.tick(repo, now).message)

        repo.updateSettings {
            it.copy(
                backup = BackupPrefs(
                    enabled = true,
                    scheduleType = "daily",
                    targetLocal = false,
                    targetCloud = true,
                    nextBackupAt = 1L,
                ),
            )
        }
        val cloudOnly = AutoBackupService.tick(repo, now)
        // 未设置同步密码：本轮不产出云端载荷，但要如实提示跳过原因。
        assertEquals(null, cloudOnly.cloudPayload)
        assertEquals(true, cloudOnly.message?.contains("云端跳过") == true)
    }

    @Test
    fun defaultPrefsAreOffWithBothTargetsOn() {
        val defaults = BackupPrefs()
        assertEquals("off", defaults.scheduleType)
        assertEquals(false, defaults.enabled)
        assertEquals(true, defaults.targetLocal)
        assertEquals(true, defaults.targetCloud)
        assertEquals(0L, nextBackupAt(defaults, now, TimeZone.UTC))
    }
}
