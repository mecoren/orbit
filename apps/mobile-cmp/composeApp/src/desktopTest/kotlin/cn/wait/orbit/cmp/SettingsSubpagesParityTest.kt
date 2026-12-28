package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.test.swipe
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.ThemeMode
import kotlinx.serialization.json.Json
import org.junit.Test
import java.io.File
import javax.imageio.ImageIO
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

private class SubpagesStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/**
 * 第二十三轮设置子页回归：外观四行下拉偏好、标签/模板管理、通知历史下拉与空态、
 * 节假日缓存页、诊断/存储清理、关于/更新日志/开源族、调试测试数据页两步确认。
 */
@OptIn(ExperimentalTestApi::class)
class SettingsSubpagesParityTest {

    private fun ComposeUiTest.openSettings(repo: OrbitRepository) {
        setContent { OrbitApp(repo) }
        waitForIdle()
        onNodeWithContentDescription("更多").performClick()
        waitForIdle()
        onNodeWithText("设置").performClick()
        waitForIdle()
    }

    private fun ComposeUiTest.scrollSettingsTo(label: String) {
        onNode(hasVerticalScrollAction).performScrollToNode(hasText(label))
        waitForIdle()
        // performScrollToNode 只把目标滚到视口底缘：若落入悬浮底栏遮挡区，
        // 点击会被底栏吞掉（甚至切走模块），先轻拖一档抬进安全区再点。
        val bottom = onNodeWithText(label).fetchSemanticsNode().boundsInRoot.bottom
        if (bottom > 760f) nudgeUp()
    }

    private fun ComposeUiTest.back() {
        onNodeWithContentDescription("返回").performClick()
        waitForIdle()
    }

    /** 缓慢上拖 260px（无惯性），把落在悬浮底栏下方的行抬进可点区域。 */
    private fun ComposeUiTest.nudgeUp() {
        onNode(hasVerticalScrollAction).performTouchInput {
            swipe(
                start = center,
                end = Offset(center.x, center.y - 260f),
                durationMillis = 300,
            )
        }
        waitForIdle()
    }

    /** 离屏截图落 `docs/screenshots/`（gitignore，仅本机验收证据）。 */
    private fun ComposeUiTest.capture(name: String) {
        val dir = File(System.getProperty("orbit.screenshotDir") ?: "../docs/screenshots")
        dir.mkdirs()
        val image = onRoot().captureToImage().toAwtImage()
        ImageIO.write(image, "png", File(dir, "$name.png"))
        assertTrue(File(dir, "$name.png").length() > 10_000, "截图 $name 应非空")
    }

    @Test
    fun appearanceUsesFiveDropdownPreferenceRows() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(SubpagesStorage())
        openSettings(repo)
        scrollSettingsTo("外观设置")
        onNodeWithText("外观设置").performClick()
        waitForIdle()
        onNodeWithText("主题模式").assertExists()
        onNodeWithText("字号").assertExists()
        onNodeWithText("字重").assertExists()
        onNodeWithText("主题色").assertExists()
        onNodeWithText("底栏样式").performScrollTo().assertExists()
        onAllNodesWithText("跟随系统")[0].assertExists()
        onNodeWithText("亮暗随系统或手动指定").assertExists()
        onNodeWithText("全文文本缩放档位").assertExists()
        onNodeWithText("标题与正文的笔画粗细").assertExists()
        onNodeWithText("强调色与整套表面配色").assertExists()
        onNodeWithText("底部导航栏形态（OS4 玻璃 / 悬浮 / 经典）").assertExists()
        onAllNodesWithText("浅色")[0].assertExists()
        onAllNodesWithText("深色")[0].assertExists()

        // 顶部亮/暗预览卡直接切换主题模式
        onAllNodesWithText("深色")[0].performClick()
        waitForIdle()
        assertEquals(ThemeMode.DARK, repo.settings.themeMode)
        assertEquals("深色", repo.settings.themeMode.label())

        // 字号下拉：小 / 标准 / 大
        onNodeWithText("字号").performClick()
        waitForIdle()
        onNodeWithText("大").performClick()
        waitForIdle()
        assertEquals(1.15f, repo.settings.fontScale)

        // 字重下拉：常规 / 适中 / 加粗
        onNodeWithText("字重").performClick()
        waitForIdle()
        onNodeWithText("适中").performClick()
        waitForIdle()
        assertEquals(500, repo.settings.fontWeight)

        // 底栏样式下拉：OS4 玻璃 / 悬浮 / 经典
        onNodeWithText("底栏样式").performScrollTo().performClick()
        waitForIdle()
        onNodeWithText("悬浮").performClick()
        waitForIdle()
        assertEquals("FLOATING", repo.settings.bottomBarStyle)
        onNodeWithText("底栏样式").performScrollTo().performClick()
        waitForIdle()
        onNodeWithText("经典").performClick()
        waitForIdle()
        assertEquals("CLASSIC", repo.settings.bottomBarStyle)

        // 主题色 → 自定义（嵌套取色弹层可开可取消）→ 选预设色
        onNodeWithText("主题色").performScrollTo().performClick()
        waitForIdle()
        onNodeWithText("自定义…").performScrollTo().performClick()
        waitForIdle()
        onNodeWithText("自定义颜色").assertExists()
        onNodeWithText("取消").performClick()
        waitForIdle()
        onNodeWithText("主题色").performScrollTo().performClick()
        waitForIdle()
        onNodeWithText("红").performClick()
        waitForIdle()
        assertEquals("#F44336", repo.settings.accentHex)
        capture("20-r23-appearance")
    }

    @Test
    fun labelAndTemplateManagersMatchFlutter() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(SubpagesStorage())
        openSettings(repo)

        // ── 标签管理 ───────────────────────────────────────
        scrollSettingsTo("标签管理")
        onNodeWithText("标签管理").performClick()
        waitForIdle()
        onAllNodesWithText("标签")[0].assertExists()
        onNodeWithText("标签用于跨项目归类任务；列表页可按标签筛选，看板与表格会显示标签色点。").assertExists()
        onNodeWithText("新建标签").performClick()
        waitForIdle()
        onNode(hasSetTextAction()).performTextInput("测试标签甲")
        waitForIdle()
        onNodeWithText("保存").performClick()
        waitForIdle()
        assertTrue(repo.labels.any { it.title == "测试标签甲" }, "新建标签应落库")
        onAllNodesWithText("测试标签甲")[0].assertExists()
        capture("21-r23-label-manager")
        // 行内色点改色入口打开标签颜色抽屉
        onAllNodesWithContentDescription("更换颜色")[0].performClick()
        waitForIdle()
        onNodeWithText("标签颜色").assertExists()
        onRoot().performTouchInput { click(Offset(200f, 40f)) }
        waitForIdle()
        back()

        // ── 任务模板：点击卡片编辑 + 下拉偏好「不预填」 ──────
        scrollSettingsTo("任务模板")
        onNodeWithText("任务模板").performClick()
        waitForIdle()
        onNodeWithText("新建模板").performClick()
        waitForIdle()
        onAllNodes(hasSetTextAction()).onFirst().performTextInput("测试模板甲")
        waitForIdle()
        onNodeWithText("优先级").assertExists()
        onNodeWithText("截止偏移").assertExists()
        assertEquals(2, onAllNodesWithText("不预填").fetchSemanticsNodes().size, "优先级与截止偏移默认均为不预填")
        onNodeWithText("保存").performClick()
        waitForIdle()
        val template = repo.templates.firstOrNull { it.name == "测试模板甲" }
        assertTrue(template != null, "新建模板应落库")
        assertNull(template.priority, "不预填模板不应写入优先级")
    }

    @Test
    fun notificationHistoryAndHolidayCacheMatchFlutter() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(SubpagesStorage())
        repo.logNotification("reminder_due", 0L, "测试通知甲", 1_700_000_000_000L)
        openSettings(repo)

        scrollSettingsTo("通知历史")
        onNodeWithText("通知历史").performClick()
        waitForIdle()
        onNodeWithText("提醒设置").assertExists()
        onNodeWithText("历史记录").assertExists()
        onNodeWithText("类型").assertExists()
        onNodeWithText("全部").assertExists()
        onNodeWithText("测试通知甲").assertExists()
        onAllNodesWithText("到期")[0].assertExists()
        onNodeWithText("类型").performClick()
        waitForIdle()
        onNodeWithText("推迟").performClick()
        waitForIdle()
        onNodeWithText("暂无通知历史").assertExists()
        back()

        scrollSettingsTo("节假日数据缓存")
        onNodeWithText("节假日数据缓存").performClick()
        waitForIdle()
        if (onAllNodesWithText("缓存概览").fetchSemanticsNodes().isEmpty()) {
            // 行落在悬浮底栏下方时点击被吞：轻拖一档再点一次
            nudgeUp()
            onNodeWithText("节假日数据缓存").performClick()
            waitForIdle()
        }
        onAllNodesWithText("节假日数据缓存")[0].assertExists()
        onNodeWithText("缓存概览").assertExists()
        onNodeWithText("立即更新").assertExists()
        onNodeWithText("按年份范围获取").assertExists()
        onAllNodesWithText("更新该年")[0].assertExists()
        capture("22-r23-holiday-cache")
    }

    @Test
    fun diagnosticsAndStorageCleanupMatchFlutter() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(SubpagesStorage())
        openSettings(repo)
        scrollSettingsTo("诊断")
        onNodeWithText("诊断").performClick()
        waitForIdle()
        if (onAllNodesWithText("本地存储").fetchSemanticsNodes().isEmpty()) {
            // 诊断行落到悬浮底栏下方时点击被吞：轻拖一档后再点一次
            nudgeUp()
            onNodeWithText("诊断").performClick()
            waitForIdle()
        }
        onNodeWithText("本地存储").assertExists()
        onNodeWithText("刷新").assertExists()
        onNode(hasVerticalScrollAction).performScrollToNode(hasText("采样场景"))
        waitForIdle()
        onAllNodesWithText("采样场景")[0].assertExists()
        back()

        scrollSettingsTo("存储清理")
        onNodeWithText("存储清理").performClick()
        waitForIdle()
        onNodeWithText("本地缓存").assertExists()
        onNodeWithText("通知历史").assertExists()
        onNodeWithText("节假日缓存").assertExists()
        onNodeWithText("自动备份").assertExists()
    }

    @Test
    fun aboutChangelogAndOpenSourceMatchFlutter() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(SubpagesStorage())
        openSettings(repo)
        scrollSettingsTo("版本")
        onNodeWithText("版本").performClick()
        waitForIdle()
        onNodeWithText("循迹").assertExists()
        onNodeWithText("检查更新").assertExists()
        onNodeWithText("查看历史版本").assertExists()
        onNodeWithText("查看开源组件").assertExists()
        onNodeWithText("查看开源许可").assertExists()
        onNodeWithText("数据经端到端同步加密，仅你持有密钥。").assertExists()

        onNodeWithText("查看历史版本").performClick()
        waitForIdle()
        onNodeWithText("v0.1.5").assertExists()
        onAllNodesWithText("项更新", substring = true)[0].assertExists()
        onNodeWithText("v0.1.5").performClick()
        waitForIdle()
        onNodeWithText("信息").assertExists()
        onNodeWithText("摘要").assertExists()
        onAllNodesWithText("变更（", substring = true)[0].assertExists()
        // 0.1.5 为多壳集中发版：首条徽标为「新增」
        onAllNodesWithText("新增")[0].assertExists()
        capture("23-r23-changelog-detail")
        back()
        back()

        onNodeWithText("查看开源组件").performClick()
        waitForIdle()
        onNodeWithText("筛选与排序").assertExists()
        onNodeWithText("来源").assertExists()
        onNodeWithText("排序").assertExists()
        onNodeWithText("Miuix Glass").assertExists()
        onNodeWithText("Miuix UI").performClick()
        waitForIdle()
        onNodeWithText("基础信息").assertExists()
        onNodeWithText("说明").assertExists()
        onNodeWithText("链接").assertExists()
        back()
        back()

        onNodeWithText("查看开源许可").performClick()
        waitForIdle()
        onNodeWithText("Apache-2.0").assertExists()
        onNodeWithText("Apache-2.0").performClick()
        waitForIdle()
        onNodeWithText("许可全文").assertExists()
    }

    @Test
    fun debugTestDataPageSeedsAndClearsWithTwoStepConfirm() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(SubpagesStorage())
        val manualCount = repo.data.tasks.size
        openSettings(repo)
        scrollSettingsTo("测试数据")
        onNodeWithText("测试数据").performClick()
        waitForIdle()
        onNodeWithText("生成规模").assertExists()
        onNodeWithText("1,200 条任务").assertExists()
        onNodeWithText("5,000 条任务").assertExists()

        onNodeWithText("一键生成").performClick()
        waitForIdle()
        onNodeWithText("生成示例数据（第 1 步 / 共 2 步）").assertExists()
        // 3 秒冷静期内确认钮禁用并显示倒计时
        mainClock.advanceTimeBy(3_500)
        waitForIdle()
        onNodeWithText("继续").performClick()
        waitForIdle()
        onNodeWithText("再次确认生成（第 2 步 / 共 2 步）").assertExists()
        mainClock.advanceTimeBy(3_500)
        waitForIdle()
        onNodeWithText("确认生成").performClick()
        waitUntil("生成 1200 条示例数据", 20_000) {
            repo.data.tasks.count { it.uuid.startsWith("dev-seed-") } == 1200
        }
        waitForIdle()
        assertEquals(manualCount + 1200, repo.data.tasks.size)
        capture("24-r23-test-data")

        onNodeWithText("清除示例").performClick()
        waitForIdle()
        onNodeWithText("清除示例数据（第 1 步 / 共 2 步）").assertExists()
        mainClock.advanceTimeBy(3_500)
        waitForIdle()
        onNodeWithText("继续").performClick()
        waitForIdle()
        onNodeWithText("再次确认清除（第 2 步 / 共 2 步）").assertExists()
        mainClock.advanceTimeBy(3_500)
        waitForIdle()
        onNodeWithText("确认清除").performClick()
        waitUntil("清除全部示例数据", 20_000) {
            repo.data.tasks.none { it.uuid.startsWith("dev-seed-") }
        }
        waitForIdle()
        assertEquals(manualCount, repo.data.tasks.size)
    }
}

private fun ThemeMode.label(): String = when (this) {
    ThemeMode.SYSTEM -> "跟随系统"
    ThemeMode.LIGHT -> "浅色"
    ThemeMode.DARK -> "深色"
}
