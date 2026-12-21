package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.FullBackupEnvelope
import cn.wait.orbit.cmp.data.FullBackupService
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlinx.serialization.json.Json
import org.junit.Test
import java.io.File
import javax.imageio.ImageIO
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

private class Round25Storage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/**
 * 第二十五轮备份与恢复页 1:1 回归：四段结构、自动备份下拉偏好行、恢复预览两段 5s 冷静期、
 * schema 不一致第三段确认与设备身份保留。
 */
@OptIn(ExperimentalTestApi::class)
class Round25BackupUiTest {
    private fun withIsolatedBackupDir(block: (File) -> Unit) {
        val dir =
            File("build/test-backups-round25").apply {
                deleteRecursively()
                mkdirs()
            }
        val previous = System.getProperty("orbit.backupDir")
        System.setProperty("orbit.backupDir", dir.absolutePath)
        try {
            block(dir)
        } finally {
            if (previous == null) System.clearProperty("orbit.backupDir") else System.setProperty("orbit.backupDir", previous)
            dir.deleteRecursively()
        }
    }

    private fun ComposeUiTest.openBackup(repo: OrbitRepository) {
        setContent { OrbitApp(repo) }
        waitForIdle()
        onNodeWithContentDescription("更多").performClick()
        waitForIdle()
        onNodeWithText("设置").performClick()
        waitForIdle()
        onNode(hasVerticalScrollAction).performScrollToNode(hasText("备份与恢复"))
        waitForIdle()
        // 隐藏桌面摘要/小组件卡后该行贴近底部；直接触发语义点击，避免玻璃底栏覆盖坐标。
        onNodeWithText("备份与恢复").performSemanticsAction(SemanticsActions.OnClick)
        waitForIdle()
    }

    private fun ComposeUiTest.scrollTo(label: String) {
        onNode(hasVerticalScrollAction).performScrollToNode(hasText(label))
        waitForIdle()
    }

    private fun ComposeUiTest.waitForText(
        text: String,
        timeout: Long = 10_000,
    ) {
        waitUntil(timeoutMillis = timeout) {
            onAllNodesWithText(text, substring = true).fetchSemanticsNodes().isNotEmpty()
        }
    }

    private fun ComposeUiTest.capture(name: String) {
        val dir = File(System.getProperty("orbit.screenshotDir") ?: "../docs/screenshots")
        dir.mkdirs()
        val image = onRoot().captureToImage().toAwtImage()
        ImageIO.write(image, "png", File(dir, "$name.png"))
    }

    @Test
    fun fourSectionsAndAutoBackupUseDropdownPreferenceRows() =
        withIsolatedBackupDir {
            runSkikoComposeUiTest(size = Size(412f, 915f)) {
                val repo = OrbitRepository(Round25Storage())
                repo.setSyncPassword("secret-123")
                openBackup(repo)
                capture("25-backup-top")

                onNodeWithText("导出本地备份").assertExists()
                onNodeWithText("备份到云端").assertExists()
                onNodeWithText("从本地文件恢复").assertExists()
                onNodeWithText("从云端副本恢复").assertExists()
                onNode(hasVerticalScrollAction).performScrollToNode(hasText("自动备份"))
                waitForIdle()
                onNodeWithText("频率").assertExists()
                onNodeWithText("写入本机备份目录").assertExists()
                onNodeWithText("上传云端副本").assertExists()
                onNodeWithText("仅保留最新一份").assertExists()
                capture("25-backup-auto")

                // 频率：关闭 → 每天，自动出现小时/分钟两行并回写排期
                onNodeWithText("频率").performClick()
                waitForIdle()
                onNodeWithText("每天").performClick()
                waitForIdle()
                assertEquals("daily", repo.settings.backup.scheduleType)
                assertTrue(repo.settings.backup.enabled)
                assertTrue(repo.settings.backup.nextBackupAt > 0)
                onNodeWithText("小时").assertExists()
                onNodeWithText("分钟").assertExists()
                onNodeWithText("03 时").assertExists()

                // 小时：03 时 → 12 时（Miuix 玻璃下拉可滚动，目标项先滚入可视区）
                onNodeWithText("小时").performClick()
                waitForIdle()
                onNodeWithText("12 时").performScrollTo().performClick()
                waitForIdle()
                assertEquals(12, repo.settings.backup.hour)
                assertEquals(0, repo.settings.backup.minute)

                // 分钟：00 分 → 15 分
                onNodeWithText("分钟").performClick()
                waitForIdle()
                onNodeWithText("15 分").performClick()
                waitForIdle()
                assertEquals(15, repo.settings.backup.minute)

                // 频率：每天 → 每小时，并写 scheduleMinute（两者语义分离）
                onNodeWithText("频率").performClick()
                waitForIdle()
                onNodeWithText("每小时").performClick()
                waitForIdle()
                assertEquals("hourly", repo.settings.backup.scheduleType)
                onAllNodesWithText("分钟")[0].performClick()
                waitForIdle()
                onNodeWithText("30 分").performClick()
                waitForIdle()
                assertEquals(30, repo.settings.backup.scheduleMinute)

                // 目标开关至少保留一个
                onNodeWithText("上传云端副本").performClick()
                waitForIdle()
                assertFalse(repo.settings.backup.targetCloud)
                onNodeWithText("写入本机备份目录").performClick()
                waitForIdle()
                assertTrue(repo.settings.backup.targetLocal, "最后一个备份目标不可关闭")
                onNodeWithText("至少保留一个备份目标").assertExists()
            }
        }

    @Test
    fun restorePreviewEnforcesTwoFiveSecondHoldsAndPreservesDeviceIdentity() =
        withIsolatedBackupDir { dir ->
            val source = OrbitRepository(Round25Storage())
            source.setSyncPassword("secret-123")
            source.createTask(TaskDraft(title = "预览样本"))
            val sourceDevice = FullBackupService(source).ensureDeviceId()
            val payload = FullBackupService(source).exportBytes()
            File(dir, "round25-preview.orfullsync").writeBytes(payload)

            runSkikoComposeUiTest(size = Size(412f, 915f)) {
                val target = OrbitRepository(Round25Storage())
                target.setSyncPassword("secret-123")
                target.updateSettings { it.copy(deviceId = "cmp-target-device") }
                target.createTask(TaskDraft(title = "本机旧任务"))
                openBackup(target)
                scrollTo("round25-preview.orfullsync")
                onNodeWithText("round25-preview.orfullsync").performClick()
                waitForText("从备份恢复全部数据")

                onNodeWithText("来源：round25-preview.orfullsync").assertExists()
                onNodeWithText("来源设备：$sourceDevice", substring = true).assertExists()
                onNodeWithText("任务：共 1（存活 1 · 已完成 0 · 回收站 0）", substring = true).assertExists()
                onNodeWithText("抽样任务").assertExists()
                onNodeWithText("· 预览样本").assertExists()
                onNodeWithText("确认恢复（5s）").assertExists()
                capture("25-backup-restore-preview")

                mainClock.advanceTimeBy(5_200)
                waitForIdle()
                onNodeWithText("确认恢复").performClick()
                waitForIdle()
                onNodeWithText("最后确认：立即覆盖恢复").assertExists()
                onNodeWithText("确认并恢复（5s）").assertExists()

                mainClock.advanceTimeBy(5_200)
                waitForIdle()
                onNodeWithText("确认并恢复").performClick()
                waitForText("已恢复 1 条记录")

                assertEquals(listOf("预览样本"), target.activeTasks.map { it.title })
                assertEquals("cmp-target-device", target.settings.deviceId, "恢复不得覆盖本机设备标识")
                assertTrue(target.syncCryptoConfigured)
            }
        }

    @Test
    fun schemaMismatchAddsThirdHoldConfirmation() =
        withIsolatedBackupDir { dir ->
            val source = OrbitRepository(Round25Storage())
            source.setSyncPassword("secret-123")
            source.createTask(TaskDraft(title = "结构版本样本"))
            val envelope = Json.decodeFromString(FullBackupEnvelope.serializer(), FullBackupService(source).exportPayload())
            val future =
                Json.encodeToString(
                    FullBackupEnvelope.serializer(),
                    envelope.copy(schemaVersion = FullBackupEnvelope.CURRENT_SCHEMA_VERSION + 5),
                )
            File(dir, "round25-future.orfullsync").writeText(future)

            runSkikoComposeUiTest(size = Size(412f, 915f)) {
                val target = OrbitRepository(Round25Storage())
                target.setSyncPassword("secret-123")
                openBackup(target)
                scrollTo("round25-future.orfullsync")
                onNodeWithText("round25-future.orfullsync").performClick()
                waitForText("从备份恢复全部数据")
                onNodeWithText("结构版本不一致", substring = true).assertExists()

                mainClock.advanceTimeBy(5_200)
                waitForIdle()
                onNodeWithText("确认恢复").performClick()
                waitForIdle()
                mainClock.advanceTimeBy(5_200)
                waitForIdle()
                onNodeWithText("确认并恢复").performClick()
                waitForIdle()
                onNodeWithText("版本不一致仍要恢复").assertExists()
                onNodeWithText("仍然恢复（5s）").assertExists()

                mainClock.advanceTimeBy(5_200)
                waitForIdle()
                onNodeWithText("仍然恢复").performClick()
                waitForText("已恢复 1 条记录")
                assertTrue(target.activeTasks.any { it.title == "结构版本样本" })
            }
        }
}
