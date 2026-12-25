package cn.wait.orbit.cmp.navigation

import androidx.compose.runtime.compositionLocalOf
import top.yukonga.miuix.kmp.nav.core.NavBackStack
import top.yukonga.miuix.kmp.nav.core.NavKey
import top.yukonga.miuix.kmp.nav.core.navBackStackOf

/**
 * 页面栈条目（第四十轮）：把 [Screen] 值 + 栈深包装成 miuix-nav 的 [NavKey]。
 *
 * - `depth` 是页面在模块栈中的下标，同一页面值可因深度不同拥有独立条目；
 * - [contentKey] 同时包含深度与页面签名，保证栈内唯一（供 NavDisplay 的条目身份 /
 *   saveable 状态 / ViewModel 存储使用），并在 `navTransitionSource` 绑定目标键时按值相等命中；
 * - 仅内存使用（`navBackStackOf`），不参与 `rememberNavBackStack` 的进程恢复序列化。
 */
data class OrbitNavKey(
    val screen: Screen,
    val depth: Int,
) : NavKey {
    val contentKey: String get() = "$depth:$screen"
}

/** 当前 NavDisplay 条目在模块栈中的深度；非 NavDisplay 语境（独立页面测试/宽屏分栏）为 null。 */
val LocalOrbitNavDepth = compositionLocalOf<Int?> { null }

/** 由页面栈生成目标条目的键（展开转场绑定与栈同步共用同一口径）。 */
fun orbitNavKeyOf(
    screen: Screen,
    depth: Int,
): OrbitNavKey = OrbitNavKey(screen, depth)

/**
 * 共享元素展开来源键（第四十二轮，对齐 c001apk `FeedExpansion` 做法）：
 * 任务行的 `navTransitionSource` 在转场期间若被重组/重新放置，可凭此键接回已捕获的
 * 来源锚点；要求同一目标（详情）在同一来源页的多个来源之间稳定且唯一，按任务 id 派生。
 */
fun orbitExpansionSourceKey(taskId: Long): String = "task-row-$taskId"

/** 初始化空栈种子：模块栈始终至少含根页，NavDisplay 要求 backStack 非空。 */
fun orbitNavBackStackOf(screens: List<Screen>): NavBackStack =
    navBackStackOf(*screens.mapIndexed { index, screen -> OrbitNavKey(screen, index) }.toTypedArray())

/**
 * 把 [backStack] 同步到期望页面栈（原地增删/替换，保持生还条目的内容键与状态）。
 *
 * 前缀按 `contentKey`（深度 + 页面签名）比较：同深度的新页面视为替换（旧条目退场、
 * 新条目入场）；追加即入栈、截断即出栈；空目标栈保持现状（模块栈不会为空）。
 */
fun syncOrbitNavBackStack(
    backStack: NavBackStack,
    screens: List<Screen>,
) {
    if (screens.isEmpty()) return
    val desired = screens.mapIndexed { index, screen -> OrbitNavKey(screen, index) }
    var shared = 0
    while (shared < backStack.size && shared < desired.size) {
        val current = backStack[shared] as? OrbitNavKey ?: break
        if (current.contentKey != desired[shared].contentKey) break
        if (current != desired[shared]) backStack[shared] = desired[shared]
        shared += 1
    }
    while (backStack.size > shared) backStack.removeAt(backStack.lastIndex)
    for (index in shared until desired.size) backStack.add(desired[index])
}
