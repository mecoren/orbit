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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.monthTitle
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.time.weekdayText
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.data.HolidayService
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitMonthGrid
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitSectionLabel
import cn.wait.orbit.cmp.ui.components.SwipeableTaskRow
import cn.wait.orbit.cmp.ui.sheets.showTaskActions
import kotlinx.datetime.LocalDate
import cn.wait.orbit.cmp.core.time.number
import top.yukonga.miuix.kmp.basic.Text

/**
 * 日历：月历（任务圆点/今日强调/选中描边）+ 选中日任务列表。
 * 页头左右箭头切月，右侧「今天」回位，日历图标进年视图。
 */
@Composable
fun CalendarScreen(state: OrbitAppState) {
    val overlay = LocalOverlay.current
    val colors = OrbitTheme.colors
    val year = state.calendarYear
    val month = state.calendarMonth
    val selected = state.calendarSelectedDay
    val selectedDate = dateFromEpochDay(selected)
    val tasks = state.repo.activeTasks
    val dotDays = remember(tasks, year, month) {
        tasks.filter { !it.done && it.dueDate != null }
            .mapNotNull { task ->
                val d = dateFromEpochDay(task.dueDate!!)
                if (d.year == year && d.month.number == month) d.day else null
            }
            .toSet()
    }
    val holidayMarkers = remember(state.repo.data.holidays, year, month) {
        val prefix = "$year-" + month.toString().padStart(2, '0') + "-"
        buildMap {
            state.repo.data.holidays.filter { it.date.startsWith(prefix) }.forEach { entry ->
                entry.date.takeLast(2).toIntOrNull()?.let { put(it, entry) }
            }
        }
    }
    val holidayService = remember { HolidayService() }
    LaunchedEffect(year) {
        if (state.repo.settings.holidayAutoEnabled && year !in state.repo.holidayYears()) {
            runCatching { holidayService.fetchYear(year) }.onSuccess { state.repo.saveHolidays(it) }
        }
    }
    val dayTasks = remember(tasks, selected) {
        tasks.filter { it.dueDate == selected }
            .sortedWith(compareBy({ it.done }, { it.dueTime ?: Int.MAX_VALUE }))
    }

    fun shiftMonth(delta: Int) {
        var m = state.calendarMonth + delta
        var y = state.calendarYear
        if (m < 1) { m = 12; y-- }
        if (m > 12) { m = 1; y++ }
        state.calendarYear = y
        state.calendarMonth = m
    }

    Column(modifier = Modifier.fillMaxSize()) {
        OrbitPageHeader(
            title = "日历",
            subtitle = monthTitle(year, month),
            actions = {
                OrbitIconButton(OrbitIconName.chevronLeft, "上个月", onClick = { shiftMonth(-1) })
                OrbitIconButton(OrbitIconName.chevronRight, "下个月", onClick = { shiftMonth(1) })
                OrbitIconButton(OrbitIconName.calendarCheck, "回到今天", onClick = {
                    val today = todayLocal()
                    state.calendarYear = today.year
                    state.calendarMonth = today.month.number
                    state.calendarSelectedDay = today.epochDay()
                })
                OrbitIconButton(OrbitIconName.calendarDays, "年视图", onClick = {
                    state.navigate(Screen.YearOverview(year))
                })
            },
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 4.dp, bottom = 96.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "grid") {
                OrbitCardBox(padding = PaddingValues(12.dp)) {
                    OrbitMonthGrid(
                        year = year,
                        month = month,
                        selectedDay = selectedDate.let { if (it.year == year && it.month.number == month) it.day else null },
                        taskDotDays = dotDays,
                        holidayMarkers = holidayMarkers,
                        onSelectDay = { day -> state.calendarSelectedDay = LocalDate(year, month, day).epochDay() },
                    )
                }
            }
            item(key = "day-header") {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    val holiday = state.repo.holiday(selectedDate.toString())
                    OrbitSectionLabel(
                        "${selectedDate.month.number}月${selectedDate.day}日 ${selectedDate.weekdayText()}" +
                            if (holiday != null) " · ${holiday.name}${if (holiday.isOffDay) "（休）" else "（班）"}" else "",
                    )
                    Spacer(Modifier.weight(1f))
                    Text(
                        "共 ${dayTasks.size} 项",
                        color = colors.secondaryText,
                        fontSize = 12.sp,
                    )
                }
            }
            item(key = "day-list") {
                OrbitCardBox(padding = PaddingValues(vertical = 2.dp)) {
                    if (dayTasks.isEmpty()) {
                        OrbitEmptyState(
                            icon = OrbitIconName.calendarCheck,
                            title = "这一天还没有安排",
                            hint = "点击右下角 + 快速添加",
                        )
                    } else {
                        dayTasks.forEach { task ->
                            SwipeableTaskRow(
                                state = state,
                                task = task,
                                rowBackground = colors.surface,
                                onOpen = { state.openTask(task.id) },
                                onLongPress = { showTaskActions(state, overlay, task.id) },
                            )
                        }
                    }
                }
            }
        }
    }
}

/** 年视图：12 个迷你月历，点月回到日历并定位该月。 */
@Composable
fun YearOverviewScreen(state: OrbitAppState, year: Int) {
    val colors = OrbitTheme.colors
    val today = todayLocal()
    Column(modifier = Modifier.fillMaxSize()) {
        OrbitPageHeader(
            title = "$year 年",
            subtitle = "全年完成 ${state.repo.activeTasks.count { it.done && it.doneAt != null && dateFromEpochDay(it.doneAt!!).year == year }} 项",
            onBack = { state.back() },
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            items((1..12).toList(), key = { it }) { month ->
                OrbitCardBox(
                    padding = PaddingValues(12.dp),
                    onClick = {
                        state.calendarYear = year
                        state.calendarMonth = month
                        state.back()
                    },
                ) {
                    Text(
                        "$month 月",
                        color = colors.titleText,
                        fontSize = 14.sp,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier.padding(bottom = 6.dp),
                    )
                    MiniMonthGrid(year, month)
                }
            }
        }
    }
}

@Composable
private fun MiniMonthGrid(year: Int, month: Int) {
    val colors = OrbitTheme.colors
    val today = todayLocal()
    val offset = cn.wait.orbit.cmp.core.time.firstDayOffsetOfMonth(year, month)
    val days = cn.wait.orbit.cmp.core.time.daysInMonth(year, month)
    Column {
        for (row in 0 until 6) {
            Row(modifier = Modifier.fillMaxWidth()) {
                for (col in 0 until 7) {
                    val day = row * 7 + col - offset + 1
                    Box(modifier = Modifier.weight(1f).padding(vertical = 1.dp), contentAlignment = Alignment.Center) {
                        if (day in 1..days) {
                            val isToday = today.year == year && today.month.number == month && today.day == day
                            Box(
                                modifier = Modifier
                                    .size(18.dp)
                                    .clip(CircleShape)
                                    .background(if (isToday) colors.accent else androidx.compose.ui.graphics.Color.Transparent),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    "$day",
                                    color = if (isToday) androidx.compose.ui.graphics.Color.White else colors.secondaryText,
                                    fontSize = 9.sp,
                                )
                            }
                        } else {
                            Box(Modifier.size(18.dp))
                        }
                    }
                }
            }
        }
    }
}
