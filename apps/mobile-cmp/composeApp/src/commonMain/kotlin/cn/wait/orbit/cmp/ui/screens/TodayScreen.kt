package cn.wait.orbit.cmp.ui.screens

import top.yukonga.miuix.kmp.blur.layerBackdrop
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.zIndex
import androidx.compose.ui.Alignment
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.theme.OrbitOverdueRed
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.weekdayText
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.SortDirection
import cn.wait.orbit.cmp.data.model.SortKey
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitActionRow
import cn.wait.orbit.cmp.ui.components.OrbitCardEdge
import cn.wait.orbit.cmp.ui.components.OrbitCardSegment
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitSectionLabel
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.SwipeableTaskRow
import cn.wait.orbit.cmp.ui.components.TodayStrip
import cn.wait.orbit.cmp.ui.components.orbitBottomNavClearance
import cn.wait.orbit.cmp.ui.sheets.showTaskActions
import cn.wait.orbit.cmp.ui.sheets.showTextInputSheet
import top.yukonga.miuix.kmp.basic.Text

import androidx.compose.runtime.CompositionLocalProvider
import cn.wait.orbit.cmp.ui.components.LocalOrbitGlassSource
import cn.wait.orbit.cmp.ui.components.rememberOrbitGlassSource

/** 今天视图：逾期 + 今天两段，页头进度线按今日完成比例。 */
@Composable
fun TodayScreen(state: OrbitAppState) {
    val overlay = LocalOverlay.current
    // 视图菜单选中档写本机偏好（对齐 Flutter loadQuickView/saveQuickView）：
    // 非「今天」档直接在页签根内渲染对应快捷视图，并提供视图菜单切回。
    val savedView = runCatching {
        QuickView.valueOf(state.repo.settings.todayQuickView)
    }.getOrDefault(QuickView.TODAY)
    if (savedView != QuickView.TODAY) {
        TaskListScreen(
            state = state,
            spec = cn.wait.orbit.cmp.data.model.TaskListSpec(
                title = savedView.label,
                quickView = savedView,
            ),
            showViewMenu = true,
            onSelectView = { view ->
                state.repo.updateSettings { it.copy(todayQuickView = view.name) }
            },
        )
        return
    }
    val today = todayLocal()
    val todayDay = today.epochDay()
    val tasks = state.repo.activeTasks
    val overdue = remember(tasks, todayDay) {
        tasks.filter { !it.done && it.dueDate != null && it.dueDate < todayDay }
            .sortedWith(compareByDescending<cn.wait.orbit.cmp.data.model.Task> { it.priority }.thenBy { it.dueDate })
    }
    val todayTasks = remember(tasks, todayDay) {
        tasks.filter { !it.done && it.dueDate == todayDay }
            .sortedWith(compareByDescending<cn.wait.orbit.cmp.data.model.Task> { it.priority }.thenBy { it.dueTime ?: Int.MAX_VALUE })
    }
    val doneToday = remember(tasks, todayDay) { tasks.filter { it.done && it.doneAt == todayDay } }
    val total = overdue.size + todayTasks.size + doneToday.size
    val progress = if (total == 0) 0f else (doneToday.size.toFloat() / total)
    // 页头视图菜单（Flutter 今天页标题即视图菜单触发器）：规划今天 + 九档快捷视图
    // （当前档打勾；选中写本机偏好并就地切换，退出重进仍停在这一档）。
    val openViewOptions: () -> Unit = {
        overlay.show {
            OrbitSheet(title = "视图", onDismiss = overlay::dismiss) {
                OrbitActionRow(OrbitIconName.calendarCheck, "规划今天", onClick = {
                    overlay.dismiss()
                    overlay.show { cn.wait.orbit.cmp.ui.sheets.PlanDaySheet(state, overlay) }
                }, trailing = null)
                QuickView.entries.forEach { view ->
                    OrbitActionRow(
                        icon = view.icon,
                        title = view.label,
                        trailing = if (view == QuickView.TODAY) "✓" else null,
                        onClick = {
                            overlay.dismiss()
                            state.repo.updateSettings { settings ->
                                settings.copy(todayQuickView = view.name)
                            }
                        },
                    )
                }
            }
        }
    }

    val stripVisible = doneToday.isNotEmpty() ||
        state.repo.settings.capacityBudgetMinutes != null ||
        cn.wait.orbit.cmp.data.todayLoadMinutes(state.repo.activeTasks, todayDay) > 0
    val headerGlass = rememberOrbitGlassSource()
    Box(modifier = Modifier.fillMaxSize()) {
        // 采样源只包滚动内容：页头必须是源之外的后置兄弟节点（Miuix blur 口径），
        // 否则自采样会把页头内容抹掉。
        Box(modifier = Modifier.fillMaxSize().layerBackdrop(headerGlass)) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                // 卡片列表左右 12 留白（对齐 Flutter cardListPadding）；
                // 顶部让位页头（56 + 进度线 2）与今日条，滚动时内容穿过页头下方。
                start = 12.dp,
                end = 12.dp,
                top = 58.dp + 4.dp + (if (stripVisible) 40.dp else 0.dp),
                bottom = orbitBottomNavClearance(extra = 16.dp),
            ),
        ) {
            // 对齐 Flutter 标准列表（今天页）：逾期头行 + 逾期行 + 「今天」分隔行 +
            // 今天行拼成同一张分段卡；卡片与外层保持 12 留白，段间 1px divider。
            // 卡内段数 = 逾期头行（有逾期时）+ 逾期行 +「今天」分隔行（两段都有时）+ 今天行。
            val cardRows = (if (overdue.isNotEmpty()) 1 else 0) + overdue.size +
                (if (overdue.isNotEmpty() && todayTasks.isNotEmpty()) 1 else 0) + todayTasks.size
            if (cardRows > 0) {
                var cursor = 0
                if (overdue.isNotEmpty()) {
                    item(key = "overdue-head") {
                        TodayOverdueHead(
                            edge = OrbitCardEdge.of(0, cardRows),
                            count = overdue.size,
                            onPostpone = {
                                state.undoable("已顺延 ${overdue.size} 项") {
                                    state.repo.postponeOverdue(overdue.map { it.id })
                                }
                            },
                        )
                    }
                    val startIndex = 1
                    itemsIndexed(overdue, key = { _, task -> "o-${task.id}" }) { i, task ->
                        SwipeableTaskRow(
                            state = state,
                            task = task,
                            edge = OrbitCardEdge.of(startIndex + i, cardRows),
                            showDetail = state.repo.settings.showDetail,
                            showTags = state.repo.settings.showTags,
                            showProject = state.repo.settings.showProject,
                            onOpen = { state.openTask(task.id) },
                            onLongPress = { showTaskActions(state, overlay, task.id) },
                        )
                    }
                    cursor = startIndex + overdue.size
                    if (todayTasks.isNotEmpty()) {
                        val dividerIndex = cursor
                        item(key = "today-divider") {
                            TodayRestDivider(edge = OrbitCardEdge.of(dividerIndex, cardRows), label = "今天")
                        }
                        cursor = dividerIndex + 1
                    }
                }
                if (todayTasks.isNotEmpty()) {
                    val startIndex = cursor
                    itemsIndexed(todayTasks, key = { _, task -> "t-${task.id}" }) { i, task ->
                        SwipeableTaskRow(
                            state = state,
                            task = task,
                            edge = OrbitCardEdge.of(startIndex + i, cardRows),
                            showDetail = state.repo.settings.showDetail,
                            showTags = state.repo.settings.showTags,
                            showProject = state.repo.settings.showProject,
                            onOpen = { state.openTask(task.id) },
                            onLongPress = { showTaskActions(state, overlay, task.id) },
                        )
                    }
                }
                item(key = "today-gap") { Spacer(Modifier.height(12.dp)) }
            }
            if (doneToday.isNotEmpty() && !state.repo.settings.hideCompleted) {
                item(key = "done-label") {
                    OrbitSectionLabel(
                        "已完成 ${doneToday.size}",
                        modifier = Modifier.padding(start = 4.dp, end = 4.dp, top = 4.dp, bottom = 6.dp),
                    )
                }
                itemsIndexed(doneToday, key = { _, task -> "d-${task.id}" }) { i, task ->
                    SwipeableTaskRow(
                        state = state,
                        task = task,
                        edge = OrbitCardEdge.of(i, doneToday.size),
                        showDetail = state.repo.settings.showDetail,
                        showTags = state.repo.settings.showTags,
                        showProject = state.repo.settings.showProject,
                        onOpen = { state.openTask(task.id) },
                        onLongPress = { showTaskActions(state, overlay, task.id) },
                    )
                }
                item(key = "done-gap") { Spacer(Modifier.height(12.dp)) }
            }
            if (overdue.isEmpty() && todayTasks.isEmpty()) {
                item(key = "empty") {
                    OrbitEmptyState(
                        icon = OrbitIconName.calendarCheck,
                        title = "今天没有待办",
                        hint = "点击右下角 + 添加一项",
                        actionLabel = "新建任务",
                        onAction = { cn.wait.orbit.cmp.ui.sheets.showQuickAdd(state, overlay) },
                    )
                }
            }
        }
        }
        TodayStrip(
            tasks = state.repo.activeTasks,
            budgetMinutes = state.repo.settings.capacityBudgetMinutes,
            onTapBudget = {
                val current = state.repo.settings.capacityBudgetMinutes
                showTextInputSheet(overlay, "每日容量", current?.toString() ?: "", "分钟（留空清除）") { value ->
                    val minutes = value.trim().toIntOrNull()?.takeIf { it > 0 }
                    state.repo.updateSettings { it.copy(capacityBudgetMinutes = minutes) }
                    state.showToast(if (minutes == null) "已清除每日容量" else "每日容量：$minutes 分钟")
                }
            },
            modifier = Modifier
                .align(Alignment.TopCenter)
                .padding(top = 58.dp)
                .zIndex(1f),
        )
        CompositionLocalProvider(LocalOrbitGlassSource provides headerGlass) {
            OrbitPageHeader(
                modifier = Modifier.align(Alignment.TopCenter).zIndex(1f),
                title = "今天",
                titleWidget = {
                    Column(
                        modifier = Modifier
                            .clip(RoundedCornerShape(10.dp))
                            .clickable(onClick = openViewOptions),
                    ) {
                        Text(
                            "${today.month.number}月${today.day}日 ${today.weekdayText()}",
                            color = OrbitTheme.colors.titanium,
                            fontSize = 13.sp,
                            lineHeight = 15.sp,
                        )
                        Row(verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
                            Text(
                                "今天",
                                color = OrbitTheme.colors.ink,
                                fontSize = 32.sp,
                                fontWeight = FontWeight.Bold,
                                lineHeight = 36.sp,
                            )
                            Spacer(Modifier.width(6.dp))
                            OrbitIcon(
                                OrbitIconName.chevronDown,
                                OrbitTheme.colors.titanium,
                                size = 18.dp,
                            )
                            Spacer(Modifier.width(8.dp))
                            Text(
                                "${overdue.size + todayTasks.size}",
                                color = OrbitTheme.colors.titanium,
                                fontSize = 15.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                    }
                },
                progress = progress,
                actions = {
                    OrbitIconButton(OrbitIconName.ellipsis, "视图选项", onClick = openViewOptions)
                },
            )
        }
    }
}

/** 逾期卡头行（卡内首段，对齐 Flutter `_overdueHeadRow`）：警示图标 + 逾期计数 + 顺延。 */
@Composable
private fun TodayOverdueHead(
    edge: OrbitCardEdge,
    count: Int,
    onPostpone: () -> Unit,
) {
    val colors = OrbitTheme.colors
    OrbitCardSegment(edge = edge) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .padding(horizontal = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            OrbitIcon(OrbitIconName.triangleAlert, OrbitOverdueRed, size = 18.dp)
            Spacer(Modifier.width(4.dp))
            Text("逾期 · $count", color = OrbitOverdueRed, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.weight(1f))
            Text(
                "顺延",
                color = colors.accent,
                fontSize = 13.sp,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier
                    .clip(RoundedCornerShape(8.dp))
                    .clickable(onClick = onPostpone)
                    .padding(horizontal = 8.dp, vertical = 8.dp),
            )
        }
    }
}

/** 卡内「今天」分隔行（卡内中段，对齐 Flutter `_restDividerRow`）。 */
@Composable
private fun TodayRestDivider(edge: OrbitCardEdge, label: String) {
    OrbitCardSegment(edge = edge) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 32.dp)
                .padding(horizontal = 16.dp, vertical = 8.dp),
            contentAlignment = Alignment.CenterStart,
        ) {
            Text(label, color = OrbitTheme.colors.secondaryText, fontSize = 12.sp)
        }
    }
}
