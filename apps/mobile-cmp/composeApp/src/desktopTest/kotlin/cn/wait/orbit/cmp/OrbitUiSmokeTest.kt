package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeRight
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import kotlinx.serialization.json.Json
import org.junit.Test
import java.io.File
import javax.imageio.ImageIO
import kotlin.test.assertTrue

private class UiMemoryStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/**
 * 离屏 UI 冒烟：不依赖锁屏桌面也能验证真实 Compose 渲染、底部导航与页面切换。
 * 截图落 docs/screenshots（gitignore），作为本机视觉证据。
 */
@OptIn(ExperimentalTestApi::class)
class OrbitUiSmokeTest {

    @Test
    fun wideLayoutRendersNavigationRailAndKeepsNavigation() = runSkikoComposeUiTest(size = Size(1200f, 800f)) {
        val repo = OrbitRepository(UiMemoryStorage())
        setContent { OrbitApp(repo) }
        waitForIdle()

        // ≥840dp 走常驻导航轨：模块项仍在、可切换，不出现崩溃。
        onNodeWithContentDescription("视图").assertExists()
        onNodeWithContentDescription("清单").performClick()
        waitForIdle()
        // OS4 清单页头：左云同步、右设置（搜索入口在列表功能行里）。
        onNodeWithContentDescription("设置").assertExists()
        capture("18-wide-rail")
    }

    @Test
    fun rendersAndNavigatesAllModules() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(UiMemoryStorage())
        setContent { OrbitApp(repo) }
        waitForIdle()

        // 今天：页头 + 逾期/今天分段 + 种子任务
        onAllNodesWithText("今天")[0].assertExists()
        // 逾期卡头行文案为「逾期 · N」（对齐 Flutter `_overdueHeadRow`）。
        onNodeWithText("逾期", substring = true).assertExists()
        onAllNodesWithText("写移动端对齐方案")[0].assertExists()
        onNodeWithText("每日容量").assertExists()
        capture("01-today")

        // 弹层：快速添加（Miuix OverlayBottomSheet 原生遮罩/形变/拖拽柄）
        onNodeWithContentDescription("新建任务").performClick()
        waitForIdle()
        onNode(hasSetTextAction()).assertExists()
        onNodeWithContentDescription("更多操作").assertExists()
        capture("01a-quick-add-sheet")
        // 快速添加无标题行（对齐 Flutter）：点遮罩关闭
        onRoot().performTouchInput { click(Offset(200f, 60f)) }
        waitForIdle()

        // 清单：页头循迹 + 快捷视图 + 项目
        onNodeWithContentDescription("清单").performClick()
        waitForIdle()
        onNodeWithText("循迹").assertExists()
        onNodeWithText("我的一天").assertExists()
        onNode(hasVerticalScrollAction).performScrollToNode(hasText("工作"))
        onNodeWithText("工作").assertExists()
        capture("02-sidebar")

        // 日历：月历（页头标题为月份大字 + 左右翻页）
        onNodeWithContentDescription("日历").performClick()
        waitForIdle()
        onNodeWithContentDescription("上一页").assertExists()
        capture("03-calendar")

        // 日历四档：周 / 议程 / 时间 / 回月历
        onNodeWithContentDescription("切换日历视图", substring = true).performClick()
        waitForIdle()
        onNodeWithText("周").performClick()
        waitForIdle()
        capture("03a-calendar-week")
        onNodeWithContentDescription("切换日历视图", substring = true).performClick()
        waitForIdle()
        onNodeWithText("议程").performClick()
        waitForIdle()
        capture("03b-calendar-agenda")
        onNodeWithContentDescription("切换日历视图", substring = true).performClick()
        waitForIdle()
        onNodeWithText("时间").performClick()
        waitForIdle()
        capture("03c-calendar-timeline")
        onNodeWithContentDescription("切换日历视图", substring = true).performClick()
        waitForIdle()
        onNodeWithText("月历").performClick()
        waitForIdle()

        // 更多 → 统计
        onNodeWithContentDescription("更多").performClick()
        waitForIdle()
        onNodeWithText("统计").performClick()
        waitForIdle()
        onNodeWithText("连续完成").assertExists()
        // 统计页新增热力图横向滚动容器：取第一个可滚动节点（页面 LazyColumn）。
        onAllNodes(hasVerticalScrollAction).onFirst().performScrollToNode(hasText("完成热力图"))
        onNodeWithText("完成热力图").assertExists()
        capture("04-stats")

        // 更多 → 设置 → 外观
        onNodeWithContentDescription("更多").performClick()
        waitForIdle()
        onNodeWithText("设置").performClick()
        waitForIdle()
        // 备份 / 云同步新页（设置组内直接可见）
        onNode(hasVerticalScrollAction).performScrollToNode(hasText("备份与恢复"))
        waitForIdle()
        onNodeWithText("备份与恢复").performSemanticsAction(SemanticsActions.OnClick)
        waitForIdle()
        onNode(hasVerticalScrollAction).performScrollToNode(hasText("导出本地备份"))
        waitForIdle()
        onNodeWithText("导出本地备份").assertExists()
        onNode(hasVerticalScrollAction).performScrollToNode(hasText("自动备份"))
        waitForIdle()
        onNodeWithText("自动备份").assertExists()
        capture("05a-backup-auto")
        onNodeWithContentDescription("返回").performClick()
        waitForIdle()
        onNode(hasVerticalScrollAction).performScrollToNode(hasText("云同步设置"))
        waitForIdle()
        onNodeWithText("云同步设置").performClick()
        waitForIdle()
        // 云同步配置页：引擎下拉偏好行（对齐 Flutter 连接卡）
        onNodeWithText("引擎").assertExists()
        capture("05b-sync-s3")
        onNodeWithContentDescription("返回").performClick()
        waitForIdle()
        onNode(hasVerticalScrollAction).performScrollToNode(hasText("外观设置"))
        onNodeWithText("外观设置").performClick()
        waitForIdle()
        // 页头「外观」+ 分组标题「外观」两处（对齐 Flutter appearance_page.dart）
        onAllNodesWithText("外观")[0].assertExists()
        capture("05-appearance")

        // 返回 → 视图 → 打开任务详情
        onNodeWithContentDescription("返回").performClick()
        waitForIdle()
        onNodeWithContentDescription("视图").performClick()
        waitForIdle()
        onNodeWithText("写移动端对齐方案").performClick()
        waitForIdle()
        onNodeWithText("任务详情").assertExists()
        onNodeWithText("子任务").assertExists()
        capture("06-detail")

        // 从详情返回今天，再右滑完成逾期任务（左滑=删除，右滑=完成/恢复）
        onNodeWithContentDescription("返回").performClick()
        waitForIdle()
        onNodeWithContentDescription("视图").performClick()
        waitForIdle()
        val overdueTitle = "回复客户邮件"
        val overdueBefore = repo.activeTasks.first { it.title == overdueTitle }
        onNodeWithText(overdueTitle).performTouchInput { swipeRight() }
        waitForIdle()
        assertTrue(repo.task(overdueBefore.id)!!.done, "右滑应完成 $overdueTitle")
        mainClock.advanceTimeBy(4_000)
        waitForIdle()

        // 看板 / 表格：清单 → 项目 → 视图切换
        onNodeWithContentDescription("清单").performClick()
        waitForIdle()
        onNode(hasVerticalScrollAction).performScrollToNode(hasText("工作"))
        waitForIdle()
        // 悬浮底栏覆盖底部：把下一行滚入视口后，「工作」行才在底栏之上可点。
        onNode(hasVerticalScrollAction).performScrollToNode(hasText("个人"))
        waitForIdle()
        onNodeWithText("工作").performClick()
        waitForIdle()
        onNodeWithContentDescription("列表选项").performClick()
        waitForIdle()
        onNodeWithText("看板").performClick()
        waitForIdle()
        // 默认按项目分组（对齐 Flutter）：项目视图列头即当前项目；再切「按状态」验证三列。
        onAllNodesWithText("工作")[0].assertExists()
        onNodeWithContentDescription("列表选项").performClick()
        waitForIdle()
        onNodeWithText("按状态").performScrollTo().performClick()
        waitForIdle()
        onAllNodesWithText("待办")[0].assertExists()
        capture("08-board")
        onNodeWithContentDescription("列表选项").performClick()
        waitForIdle()
        onNodeWithText("表格").performClick()
        waitForIdle()
        onNodeWithText("标题").assertExists()
        onNodeWithText("时长").assertExists()
        capture("09-table")
        onNodeWithContentDescription("返回").performClick()
        waitForIdle()

        // 筛选器空态 + 分诊入口（侧栏未分组独立卡 → 列表 ⋮ 菜单「分诊未分组」）
        onNode(hasVerticalScrollAction).performScrollToNode(hasText("未分组"))
        onNodeWithText("未分组").performClick()
        waitForIdle()
        onNodeWithContentDescription("列表选项").performClick()
        waitForIdle()
        onNodeWithText("分诊未分组").performScrollTo().performClick()
        waitForIdle()
        onNodeWithText("收件箱分诊").assertExists()
        capture("10-triage")
        mainClock.advanceTimeBy(4_000)
        waitForIdle()
        capture("11-triage-after-toast")
        onRoot().performTouchInput { click(Offset(28f, 28f)) }
        waitForIdle()
        // 分诊从列表菜单进入：退回列表页后再返回侧栏
        onNodeWithContentDescription("返回").performClick()
        waitForIdle()
        onNode(hasVerticalScrollAction).performScrollToNode(hasText("筛选器"))
        onNodeWithText("筛选器").performClick()
        waitForIdle()
        onNodeWithText("还没有筛选器").assertExists()
        onRoot().performTouchInput { click(Offset(28f, 28f)) }
        waitForIdle()

        // 快速添加链路：FAB → NLP（日期/时刻/优先级）→ 创建 → 今天列表可见
        onNodeWithContentDescription("新建任务").performClick()
        waitForIdle()
        onNode(hasSetTextAction()).performTextInput("今天 15:00 !3 开周会")
        waitForIdle()
        onNodeWithContentDescription("创建任务").performClick()
        waitForIdle()
        onNodeWithContentDescription("视图").performClick()
        waitForIdle()
        onAllNodesWithText("开周会")[0].assertExists()
        val created = repo.activeTasks.firstOrNull { it.title == "开周会" }
        assertTrue(created != null && created.priority == 3 && created.dueTime == 15 * 60)
        capture("07-quick-add")
    }

    private fun ComposeUiTest.capture(name: String) {
        val dir = File(System.getProperty("orbit.screenshotDir") ?: "../docs/screenshots")
        dir.mkdirs()
        val image = onRoot().captureToImage().toAwtImage()
        val file = File(dir, "$name.png")
        ImageIO.write(image, "png", file)
        assertTrue(file.length() > 10_000, "screenshot too small: ${file.length()} bytes")
        // 关键页视觉基线守卫：按 16px 采样，拒绝空白/全黑/单色帧（渲染回归即拦）。
        val colors = HashSet<Int>()
        var nonDark = 0
        var samples = 0
        var y = 0
        while (y < image.height) {
            var x = 0
            while (x < image.width) {
                val rgb = image.getRGB(x, y)
                colors += rgb and 0x00ffffff
                val r = (rgb shr 16) and 0xff
                val g = (rgb shr 8) and 0xff
                val b = rgb and 0xff
                if (r + g + b > 120) nonDark++
                samples++
                x += 16
            }
            y += 16
        }
        assertTrue(colors.size >= 4, "screenshot $name 颜色数过少（疑似空白帧）：${colors.size}")
        assertTrue(nonDark * 100 / samples >= 5, "screenshot $name 非暗像素过少：$nonDark/$samples")
        println("SCREENSHOT_OK ${file.absolutePath} ${file.length()} bytes colors=${colors.size} nonDark=${nonDark * 100 / samples}%")
    }
}
