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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.monthTitle
import cn.wait.orbit.cmp.core.time.startOfWeek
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
import cn.wait.orbit.cmp.ui.sheets.showSelectSheet
import cn.wait.orbit.cmp.ui.sheets.showTaskActions
import kotlinx.datetime.LocalDate
import cn.wait.orbit.cmp.core.time.number
import top.yukonga.miuix.kmp.basic.Text

private enum class CalendarViewMode(val label: String) {
    MONTH("月历"),
    WEEK("周"),
    AGENDA("议程"),
}

private data class DayGroup(val day: Int, val date: LocalDate, val tasks: List<Task>)

/**
 * 日历：月历 / 周 / 议程三档。
 *
 * 月历 = 整月网格 + 选中日列表；周 = 单周条 + 本周按日分组；议程 = 隐藏
 * 网格、整月按日分组。页头箭头在周档按周位移，其余按月；「今天」回位、
 * 年视图入口不变。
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
    var viewMode by remember { mutableStateOf(CalendarViewMode.MONTH) }

    val monthStart = LocalDate(year, month, 1).epochDay()
    val monthEnd = monthStart + cn.wait.orbit.cmp.core.time.daysInMonth(year, month) - 1
    val weekStart = dateFromEpochDay(selected).startOfWeek().epochDay()
    val weekEnd = weekStart + 6
    val rangeStart = when (viewMode) {
        CalendarViewMode.MONTH -> monthStart
        CalendarViewMode.WEEK -> weekStart
        CalendarViewMode.AGENDA -> monthStart
    }
    val rangeEnd = when (viewMode) {
        CalendarViewMode.MONTH -> monthEnd
        CalendarViewMode.WEEK -> weekEnd
        CalendarViewMode.AGENDA -> monthEnd
    }
    val groups = remember(tasks, rangeStart, rangeEnd) {
        cn.wait.orbit.cmp.data.groupTasksByDay(tasks, rangeStart, rangeEnd).map { group ->
            DayGroup(group.day, dateFromEpochDay(group.day), group.tasks)
        }
    }
    val dotDays = remember(tasks, year, month) {
        tasks.filter { !it.done && it.dueDate != null }
            .mapNotNull { task ->
                val d = dateFromEpochDay(task.dueDate!!)
                if (d.year == year && d.month.number == month) d.day else null
            }
            .toSet()
    }
    val weekDotDays = remember(tasks, weekStart) {
        tasks.filter { !it.done && it.dueDate != null && it.dueDate in weekStart..weekEnd }
            .map { it.dueDate!! }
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

    fun shift(delta: Int) {
        if (viewMode == CalendarViewMode.WEEK) {
            val next = selected + delta * 7
            val date = dateFromEpochDay(next)
            state.calendarSelectedDay = next
            state.calendarYear = date.year
            state.calendarMonth = date.month.number
        } else {
            shiftMonth(delta)
        }
    }

    fun selectDay(day: Int) {
        state.calendarSelectedDay = day
        val date = dateFromEpochDay(day)
        state.calendarYear = date.year
        state.calendarMonth = date.month.number
    }

    val weekStartDate = dateFromEpochDay(weekStart)
    val weekEndDate = dateFromEpochDay(weekEnd)

    Column(modifier = Modifier.fillMaxSize()) {
        OrbitPageHeader(
            title = "日历",
            subtitle = when (viewMode) {
                CalendarViewMode.MONTH -> monthTitle(year, month)
                CalendarViewMode.WEEK -> "${weekStartDate.month.number}月${weekStartDate.day}日 - " +
                    "${weekEndDate.month.number}月${weekEndDate.day}日"
                CalendarViewMode.AGENDA -> "${year}年${month}月"
            },
            actions = {
                OrbitIconButton(OrbitIconName.ellipsis, "日历视图", onClick = {
                    showSelectSheet(
                        overlay,
                        "日历视图",
                        CalendarViewMode.entries.map { it.label },
                        viewMode.ordinal,
                    ) { index -> viewMode = CalendarViewMode.entries[index] }
                })
                OrbitIconButton(OrbitIconName.chevronLeft, "上一页", onClick = { shift(-1) })
                OrbitIconButton(OrbitIconName.chevronRight, "下一页", onClick = { shift(1) })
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
            when (viewMode) {
                CalendarViewMode.MONTH -> {
                    item(key = "grid") {
                        OrbitCardBox(padding = PaddingValues(12.dp)) {
                            OrbitMonthGrid(
                                year = year,
                                month = month,
                                selectedDay = selectedDate.let {
                                    if (it.year == year && it.month.number == month) it.day else null
                                },
                                taskDotDays = dotDays,
                                holidayMarkers = holidayMarkers,
                                onSelectDay = { day -> selectDay(LocalDate(year, month, day).epochDay()) },
                            )
                        }
                    }
                    item(key = "day-header") { DayHeader(state, selectedDate, dayTasks.size) }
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
                CalendarViewMode.WEEK -> {
                    item(key = "week-strip") {
                        OrbitCardBox(padding = PaddingValues(10.dp)) {
                            WeekStrip(
                                selected = selected,
                                weekStart = weekStart,
                                taskDotDays = weekDotDays,
                                holidayOf = { day -> state.repo.holiday(dateFromEpochDay(day).toString()) },
                                onSelectDay = { day -> selectDay(day) },
                            )
                        }
                    }
                    if (groups.isEmpty()) {
                        item(key = "week-empty") {
                            OrbitEmptyState(OrbitIconName.calendarCheck, "本周没有任务", "左右箭头切换周")
                        }
                    }
                    dayGroups(groups, state, overlay)
                }
                CalendarViewMode.AGENDA -> {
                    item(key = "agenda-header") {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            OrbitSectionLabel("${year}年${month}月的任务")
                            Spacer(Modifier.weight(1f))
                            Text("共 ${groups.sumOf { it.tasks.size }} 项", color = colors.secondaryText, fontSize = 12.sp)
                        }
                    }
                    if (groups.isEmpty()) {
                        item(key = "agenda-empty") {
                            OrbitEmptyState(OrbitIconName.calendarCheck, "这个月还没有任务", "左右箭头切换月份")
                        }
                    }
                    dayGroups(groups, state, overlay)
                }
            }
        }
    }
}

@Composable
private fun DayHeader(state: OrbitAppState, date: LocalDate, count: Int) {
    val colors = OrbitTheme.colors
    val holiday = state.repo.holiday(date.toString())
    Row(verticalAlignment = Alignment.CenterVertically) {
        OrbitSectionLabel(
            "${date.month.number}月${date.day}日 ${date.weekdayText()}" +
                if (holiday != null) " · ${holiday.name}${if (holiday.isOffDay) "（休）" else "（班）"}" else "",
        )
        Spacer(Modifier.weight(1f))
        Text("共 $count 项", color = colors.secondaryText, fontSize = 12.sp)
    }
}

private fun androidx.compose.foundation.lazy.LazyListScope.dayGroups(
    groups: List<DayGroup>,
    state: OrbitAppState,
    overlay: cn.wait.orbit.cmp.ui.components.OrbitOverlayState,
) {
    groups.forEach { group ->
        item(key = "day-${group.day}") {
            Column {
                DayHeader(state, group.date, group.tasks.size)
                OrbitCardBox(padding = PaddingValues(vertical = 2.dp)) {
                    group.tasks.forEach { task ->
                        SwipeableTaskRow(
                            state = state,
                            task = task,
                            rowBackground = OrbitTheme.colors.surface,
                            onOpen = { state.openTask(task.id) },
                            onLongPress = { showTaskActions(state, overlay, task.id) },
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun WeekStrip(
    selected: Int,
    weekStart: Int,
    taskDotDays: Set<Int>,
    holidayOf: (Int) -> cn.wait.orbit.cmp.data.model.HolidayEntry?,
    onSelectDay: (Int) -> Unit,
) {
    val colors = OrbitTheme.colors
    Row(modifier = Modifier.fillMaxWidth()) {
        repeat(7) { index ->
            val day = weekStart + index
            val date = dateFromEpochDay(day)
            val isSelected = day == selected
            val holiday = holidayOf(day)
            Column(
                modifier = Modifier
                    .weight(1f)
                    .clip(RoundedCornerShape(10.dp))
                    .clickable { onSelectDay(day) }
                    .padding(vertical = 4.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text(
                    date.weekdayText().removePrefix("周"),
                    color = colors.secondaryText,
                    fontSize = 10.sp,
                    textAlign = TextAlign.Center,
                )
                Box(
                    modifier = Modifier
                        .size(30.dp)
                        .clip(CircleShape)
                        .background(if (isSelected) colors.accent else Color.Transparent),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        date.day.toString(),
                        color = if (isSelected) Color.White else colors.titleText,
                        fontSize = 13.sp,
                        fontWeight = if (isSelected) FontWeight.SemiBold else FontWeight.Normal,
                    )
                }
                Box(
                    modifier = Modifier
                        .size(4.dp)
                        .clip(CircleShape)
                        .background(
                            when {
                                holiday != null && holiday.isOffDay -> colors.destructive
                                holiday != null -> colors.success
                                day in taskDotDays -> colors.accent
                                else -> Color.Transparent
                            },
                        ),
                )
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
