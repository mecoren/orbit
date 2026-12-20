package cn.wait.orbit.cmp

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher

/** 匹配视口内的纵向可滚动容器（排除根级横向 Pager 的 ScrollBy 与离屏相邻页）。 */
val hasVerticalScrollAction: SemanticsMatcher =
    SemanticsMatcher.keyIsDefined(SemanticsProperties.VerticalScrollAxisRange)
        .and(
            SemanticsMatcher("Vertical scrollable is on screen") { node ->
                node.boundsInRoot.left >= -1f
            },
        )
