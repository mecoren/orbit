package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.navigation.OrbitNavKey
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.navigation.orbitNavBackStackOf
import cn.wait.orbit.cmp.navigation.supportsWideMaster
import cn.wait.orbit.cmp.navigation.syncOrbitNavBackStack
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue

/** 第四十轮：miuix-nav 页面栈键模型与单向同步纯逻辑。 */
class Round40NavStackTest {
    @Test
    fun navKeyContentKeyIncludesDepthAndScreenIdentity() {
        val detailAtOne = OrbitNavKey(Screen.Detail(7L), 1)
        val detailAtTwo = OrbitNavKey(Screen.Detail(7L), 2)
        val otherAtTwo = OrbitNavKey(Screen.Detail(8L), 2)
        assertEquals("1:Detail(taskId=7)", detailAtOne.contentKey)
        assertNotEquals(detailAtOne.contentKey, detailAtTwo.contentKey)
        assertNotEquals(detailAtTwo.contentKey, otherAtTwo.contentKey)
        assertEquals(detailAtOne, OrbitNavKey(Screen.Detail(7L), 1))
    }

    @Test
    fun syncPushesPopsReplacesAndKeepsSurvivingPaneState() {
        val backStack = orbitNavBackStackOf(listOf(Screen.Today))
        assertEquals(listOf<Any>(OrbitNavKey(Screen.Today, 0)), backStack.toList())

        syncOrbitNavBackStack(backStack, listOf(Screen.Today, Screen.TaskList(spec("inbox"))))
        assertEquals(2, backStack.size)
        assertEquals(OrbitNavKey(Screen.TaskList(spec("inbox")), 1), backStack[1])

        // 同深度替换：内容键变化，旧条目让位新条目。
        syncOrbitNavBackStack(backStack, listOf(Screen.Today, Screen.Detail(9L)))
        assertEquals(2, backStack.size)
        assertEquals(OrbitNavKey(Screen.Detail(9L), 1), backStack[1])

        // 出栈只截断尾部，保留前缀条目。
        val root = backStack[0]
        syncOrbitNavBackStack(backStack, listOf(Screen.Today))
        assertEquals(1, backStack.size)
        assertTrue(backStack[0] === root)

        // 空目标栈保持现状（模块栈不会为空）。
        syncOrbitNavBackStack(backStack, emptyList())
        assertEquals(1, backStack.size)
    }

    @Test
    fun syncIsIdempotentWhenScreensMatch() {
        val backStack = orbitNavBackStackOf(listOf(Screen.Today, Screen.Detail(3L)))
        val before = backStack.toList()
        syncOrbitNavBackStack(backStack, listOf(Screen.Today, Screen.Detail(3L)))
        assertEquals(before, backStack.toList())
    }

    @Test
    fun wideMasterEligibilityMatchesShellPolicy() {
        assertTrue(supportsWideMaster(Screen.Today))
        assertTrue(supportsWideMaster(Screen.Sidebar))
        assertTrue(supportsWideMaster(Screen.Calendar))
        assertTrue(supportsWideMaster(Screen.Matrix))
        assertTrue(supportsWideMaster(Screen.Search))
        assertTrue(supportsWideMaster(Screen.Logbook))
        assertTrue(supportsWideMaster(Screen.TaskList(spec("inbox"))))
        assertTrue(!supportsWideMaster(Screen.Settings))
        assertTrue(!supportsWideMaster(Screen.Detail(1L)))
    }

    private fun spec(name: String) =
        cn.wait.orbit.cmp.data.model
            .TaskListSpec(title = name)
}
