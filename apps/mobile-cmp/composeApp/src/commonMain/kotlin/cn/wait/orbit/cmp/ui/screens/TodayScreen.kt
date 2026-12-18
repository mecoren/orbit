package cn.wait.orbit.cmp.ui.screens

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.navigation.OrbitAppState

/**
 * 今天页签根：统一走 [TaskListScreen]（对齐 Flutter `SubListScreen(quickView: today)`）——
 * 标题即视图菜单（九档快捷视图持久化）、页头进度线、今日上下文条与 ⋮ 全量列表能力
 * （筛选/排序/显示设置/批量多选/保存筛选器/周回顾/分诊/规划今天）与标准列表一致。
 */
@Composable
fun TodayScreen(state: OrbitAppState) {
    val savedView = remember(state.repo.settings.todayQuickView) {
        runCatching { QuickView.valueOf(state.repo.settings.todayQuickView) }
            .getOrDefault(QuickView.TODAY)
    }
    TaskListScreen(
        state = state,
        spec = TaskListSpec(title = savedView.label, quickView = savedView),
        showViewMenu = true,
        todayTab = true,
        onSelectView = { view ->
            state.repo.updateSettings { it.copy(todayQuickView = view.name) }
        },
    )
}
