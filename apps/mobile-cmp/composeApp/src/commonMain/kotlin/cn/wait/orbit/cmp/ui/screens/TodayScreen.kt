package cn.wait.orbit.cmp.ui.screens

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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitTheme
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

/** 今天视图：逾期 + 今天两段，页头进度线按今日完成比例。 */
@Composable
fun TodayScreen(state: OrbitAppState) {
    val overlay = LocalOverlay.current
    val today = todayLocal()
    val todayDay = today.epochDay()
    val tasks = state.repo.activeTasks
    val overdue = remember(tasks, todayDay) {
        tasks.filter { !it.done && it.dueDate != null && it.dueDate < todayDay }
            .sortedWith(compareByDescending<cn.wait.orbit.cmp.data.model.Task> { it.priority }.thenBy { it.dueDate })
    }
    val todayTasks = remember(tasks, todayDay) {
        tasks.filter { !it.done && (it.dueDate == todayDay || it.myDayDate == todayDay) }
            .sortedWith(compareByDescending<cn.wait.orbit.cmp.data.model.Task> { it.priority }.thenBy { it.dueTime ?: Int.MAX_VALUE })
    }
    val doneToday = remember(tasks, todayDay) { tasks.filter { it.done && it.doneAt == todayDay } }
    val total = overdue.size + todayTasks.size + doneToday.size
    val progress = if (total == 0) 0f else (doneToday.size.toFloat() / total)
    // 页头视图菜单（Flutter 今天页标题本身是可点的视图菜单触发器，⋮ 同源）：
    // 标题 + 下箭头、未完成计数、日期副标三段信息都对齐 Flutter 今天页头。
    val openViewOptions: () -> Unit = {
        overlay.show {
            OrbitSheet(title = "今天", onDismiss = overlay::dismiss) {
                OrbitActionRow(OrbitIconName.calendarCheck, "规划今天", onClick = {
                    overlay.show { cn.wait.orbit.cmp.ui.sheets.PlanDaySheet(state, overlay) }
                }, trailing = null)
                OrbitActionRow(OrbitIconName.sun, "我的一天", onClick = {
                    overlay.dismiss()
                    state.selectModule(cn.wait.orbit.cmp.data.model.NavModule.TODAY)
                    state.openTaskList(
                        cn.wait.orbit.cmp.data.model.TaskListSpec(
                            title = "我的一天",
                            quickView = QuickView.MY_DAY,
                        ),
                    )
                }, trailing = null)
                OrbitActionRow(OrbitIconName.calendar, "计划内", onClick = {
                    overlay.dismiss()
                    state.openTaskList(cn.wait.orbit.cmp.data.model.TaskListSpec(title = "计划内", quickView = QuickView.UPCOMING))
                }, trailing = null)
                OrbitActionRow(OrbitIconName.checkCircle2, "已完成", onClick = {
                    overlay.dismiss()
                    state.openTaskList(cn.wait.orbit.cmp.data.model.TaskListSpec(title = "已完成", quickView = QuickView.DONE))
                }, trailing = null)
                OrbitActionRow(OrbitIconName.layers2, "全部任务", onClick = {
                    overlay.dismiss()
                    state.openTaskList(cn.wait.orbit.cmp.data.model.TaskListSpec(title = "全部任务", quickView = QuickView.ALL))
                }, trailing = null)
            }
        }
    }

    Column(modifier = Modifier.fillMaxSize()) {
        OrbitPageHeader(
            title = "今天",
            titleWidget = {
                Column(
                    modifier = Modifier
                        .clip(RoundedCornerShape(8.dp))
                        .clickable(onClick = openViewOptions),
                ) {
                    Row(verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
                        Text(
                            "今天",
                            color = OrbitTheme.colors.titleText,
                            fontSize = 18.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                        Spacer(Modifier.width(4.dp))
                        OrbitIcon(
                            OrbitIconName.chevronDown,
                            OrbitTheme.colors.secondaryText,
                            size = 16.dp,
                        )
                        Spacer(Modifier.width(6.dp))
                        Text(
                            "${overdue.size + todayTasks.size}",
                            color = OrbitTheme.colors.secondaryText,
                            fontSize = 13.sp,
                        )
                    }
                    Text(
                        "${today.month.number}月${today.day}日 ${today.weekdayText()}",
                        color = OrbitTheme.colors.secondaryText,
                        fontSize = 11.sp,
                        lineHeight = 13.2.sp,
                    )
                }
            },
            progress = progress,
            actions = {
                OrbitIconButton(OrbitIconName.ellipsis, "视图选项", onClick = openViewOptions)
            },
        )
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
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = 16.dp,
                end = 16.dp,
                top = 8.dp,
                bottom = orbitBottomNavClearance(extra = 16.dp),
            ),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            if (overdue.isNotEmpty()) {
                item(key = "overdue-label") {
                    Row(modifier = Modifier.padding(top = 8.dp, bottom = 4.dp)) {
                        Text("逾期", color = OrbitTheme.colors.destructive, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                        Spacer(Modifier.weight(1f))
                        Text(
                            "全部顺延",
                            color = OrbitTheme.colors.accent,
                            fontSize = 12.sp,
                            modifier = Modifier
                                .clip(RoundedCornerShape(8.dp))
                                .background(OrbitTheme.colors.accent.copy(alpha = 0.10f))
                                .clickable {
                                    state.undoable("已顺延 ${overdue.size} 项") {
                                        state.repo.postponeOverdue(overdue.map { it.id })
                                    }
                                }
                                .padding(horizontal = 8.dp, vertical = 3.dp),
                        )
                        Spacer(Modifier.width(8.dp))
                        Text("${overdue.size}", color = OrbitTheme.colors.destructive, fontSize = 12.sp)
                    }
                }
                items(overdue, key = { "o-${it.id}" }) { task ->
                    SwipeableTaskRow(
                        state = state,
                        task = task,
                        onOpen = { state.openTask(task.id) },
                        onLongPress = { showTaskActions(state, overlay, task.id) },
                    )
                }
            }
            if (todayTasks.isNotEmpty()) {
                item(key = "today-label") {
                    Row(modifier = Modifier.padding(top = 12.dp, bottom = 4.dp)) {
                        Text("今天", color = OrbitTheme.colors.accent, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                        Spacer(Modifier.weight(1f))
                        Text("${todayTasks.size}", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp)
                    }
                }
                items(todayTasks, key = { "t-${it.id}" }) { task ->
                    SwipeableTaskRow(
                        state = state,
                        task = task,
                        onOpen = { state.openTask(task.id) },
                        onLongPress = { showTaskActions(state, overlay, task.id) },
                    )
                }
            }
            if (doneToday.isNotEmpty() && !state.repo.settings.hideCompleted) {
                item(key = "done-label") {
                    OrbitSectionLabel("已完成 ${doneToday.size}", modifier = Modifier.padding(top = 16.dp, bottom = 4.dp))
                }
                items(doneToday, key = { "d-${it.id}" }) { task ->
                    SwipeableTaskRow(
                        state = state,
                        task = task,
                        onOpen = { state.openTask(task.id) },
                        onLongPress = { showTaskActions(state, overlay, task.id) },
                    )
                }
            }
            if (overdue.isEmpty() && todayTasks.isEmpty()) {
                item(key = "empty") {
                    OrbitEmptyState(
                        icon = OrbitIconName.calendarCheck,
                        title = "今天没有待办",
                        hint = "点击右下角 + 添加一项",
                    )
                }
            }
        }
    }
}
