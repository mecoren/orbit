package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.lunar.LunarCalendar
import cn.wait.orbit.cmp.core.theme.OrbitMotion
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.formatMinutes
import cn.wait.orbit.cmp.core.time.monthTitle
import cn.wait.orbit.cmp.core.time.nowLocalDateTime
import cn.wait.orbit.cmp.core.time.nextMonday
import cn.wait.orbit.cmp.core.time.startOfWeek
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.time.weekdayText
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.data.HolidayService
import cn.wait.orbit.cmp.data.MotionDirection
import cn.wait.orbit.cmp.data.motionDirection
import cn.wait.orbit.cmp.data.motionDirectionForDelta
import cn.wait.orbit.cmp.data.TimelineBlock
import cn.wait.orbit.cmp.data.timelineBlocksForDay
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitMonthGrid
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.orbitBottomNavClearance
import cn.wait.orbit.cmp.ui.components.orbitDirectionalReveal
import cn.wait.orbit.cmp.ui.components.OrbitSectionLabel
import cn.wait.orbit.cmp.ui.components.SwipeableTaskRow
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.ui.sheets.showDatePicker
import cn.wait.orbit.cmp.ui.sheets.showQuickAdd
import cn.wait.orbit.cmp.ui.sheets.showSelectSheet
import cn.wait.orbit.cmp.ui.sheets.showTaskActions
import kotlinx.datetime.LocalDate
import cn.wait.orbit.cmp.core.time.number
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import top.yukonga.miuix.kmp.basic.Text
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage

private enum class CalendarViewMode(val label: String) {
    MONTH("月历"),
    WEEK("周"),
    AGENDA("议程"),
    TIMELINE("时间"),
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
    val dayCompact = state.repo.settings.calendarDayCompact
    var viewMode by remember { mutableStateOf(CalendarViewMode.MONTH) }
    var revealDirection by remember { mutableStateOf(MotionDirection.NONE) }
    var timelineSpan by remember { mutableStateOf(1) }
    var monthCollapsed by remember { mutableStateOf(false) }
    var agendaScrollToken by remember { mutableStateOf(0) }
    val agendaListState = rememberLazyListState()

    val monthStart = LocalDate(year, month, 1).epochDay()
    val monthEnd = monthStart + cn.wait.orbit.cmp.core.time.daysInMonth(year, month) - 1
    val weekStart = dateFromEpochDay(selected).startOfWeek().epochDay()
    val weekEnd = weekStart + 6
    val revealKey =
        when (viewMode) {
            CalendarViewMode.MONTH, CalendarViewMode.AGENDA -> Triple(viewMode.ordinal, year, month)
            CalendarViewMode.WEEK -> Triple(viewMode.ordinal, weekStart, 0)
            CalendarViewMode.TIMELINE -> Triple(viewMode.ordinal, selected, timelineSpan)
        }
    val timelineEnd = selected + timelineSpan - 1
    val rangeStart = when (viewMode) {
        CalendarViewMode.MONTH -> monthStart
        CalendarViewMode.WEEK -> weekStart
        CalendarViewMode.AGENDA -> monthStart
        CalendarViewMode.TIMELINE -> selected
    }
    val rangeEnd = when (viewMode) {
        CalendarViewMode.MONTH -> monthEnd
        CalendarViewMode.WEEK -> weekEnd
        CalendarViewMode.AGENDA -> monthEnd
        CalendarViewMode.TIMELINE -> timelineEnd
    }
    val groups = remember(tasks, rangeStart, rangeEnd) {
        cn.wait.orbit.cmp.data.groupTasksByDay(
            state.repo.tasksDueBetween(rangeStart, rangeEnd),
            rangeStart,
            rangeEnd,
        ).map { group ->
            DayGroup(group.day, dateFromEpochDay(group.day), group.tasks)
        }
    }
    // 月圆点（第四十六轮）：区间截止日倒排候选，只为当月有截止日的任务建桶，不扫全表。
    val monthStartDay = LocalDate(year, month, 1).epochDay()
    val monthEndDay = monthStartDay + cn.wait.orbit.cmp.core.time.daysInMonth(year, month)
    val monthDots = remember(tasks, year, month) {
        val dotDays = HashSet<Int>()
        val dotTasks = HashMap<Int, ArrayList<Task>>()
        state.repo.tasksDueBetween(monthStartDay, monthEndDay - 1).forEach { task ->
            if (task.done) return@forEach
            val due = task.dueDate ?: return@forEach
            if (due < monthStartDay || due >= monthEndDay) return@forEach
            val day = dateFromEpochDay(due).day
            dotDays += day
            dotTasks.getOrPut(day) { ArrayList() } += task
        }
        dotDays to dotTasks.mapValues { (_, list) -> list.sortedBy { it.id }.map { it.id } }
    }
    val dotDays = monthDots.first
    // 每日圆点挂的任务 id（最多显示 4 个 +「+N」；点圆点改期）
    val dotTasksByDay = monthDots.second
    val weekDotDays = remember(tasks, weekStart, weekEnd) {
        state.repo.tasksDueBetween(weekStart, weekEnd)
            .asSequence()
            .filter { !it.done && it.dueDate != null && it.dueDate in weekStart..weekEnd }
            .map { it.dueDate!! }
            .toHashSet()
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
        state.repo.tasksDueOn(selected)
            .sortedWith(compareBy({ it.done }, { it.dueTime ?: Int.MAX_VALUE }))
    }
    val timelineBlocks = remember(tasks, selected, timelineSpan, viewMode) {
        if (viewMode == CalendarViewMode.TIMELINE) {
            (0 until timelineSpan).associateWith { offset ->
                timelineBlocksForDay(state.repo.tasksForCalendarDay(selected + offset), selected + offset)
            }
        } else {
            emptyMap()
        }
    }

    fun shiftMonth(delta: Int) {
        revealDirection = motionDirectionForDelta(delta)
        var m = state.calendarMonth + delta
        var y = state.calendarYear
        if (m < 1) { m = 12; y-- }
        if (m > 12) { m = 1; y++ }
        state.calendarYear = y
        state.calendarMonth = m
    }

    fun shift(delta: Int) {
        revealDirection = motionDirectionForDelta(delta)
        when (viewMode) {
            CalendarViewMode.WEEK -> {
                val next = selected + delta * 7
                val date = dateFromEpochDay(next)
                state.calendarSelectedDay = next
                state.calendarYear = date.year
                state.calendarMonth = date.month.number
            }
            CalendarViewMode.TIMELINE -> {
                val next = selected + delta * timelineSpan
                val date = dateFromEpochDay(next)
                state.calendarSelectedDay = next
                state.calendarYear = date.year
                state.calendarMonth = date.month.number
            }
            else -> shiftMonth(delta)
        }
    }

    fun selectDay(day: Int) {
        revealDirection = MotionDirection.NONE
        state.calendarSelectedDay = day
        val date = dateFromEpochDay(day)
        state.calendarYear = date.year
        state.calendarMonth = date.month.number
    }

    /**
     * 点圆点改期（对齐 Flutter `_rescheduleFromDot`）：原截止带时刻保留时分，
     * 无时刻按目标日 18:00 收口；同日不写库。
     */
    fun applyReschedule(task: Task, targetDay: Int) {
        val next = cn.wait.orbit.cmp.data.RescheduleDue.target(task.dueDate, task.dueTime, targetDay) ?: return
        state.undoable("已改期") {
            state.repo.setDue(task.id, next.first, next.second)
        }
    }

    fun rescheduleTask(taskId: Long) {
        val task = state.repo.task(taskId) ?: return
        val today = todayLocal().epochDay()
        showSelectSheet(overlay, "改期到", listOf("今天", "明天", "下周", "选择日期…"), 0) { index ->
            when (index) {
                0 -> applyReschedule(task, today)
                1 -> applyReschedule(task, today + 1)
                2 -> applyReschedule(task, todayLocal().nextMonday().epochDay())
                else -> showDatePicker(
                    overlay,
                    task.dueDate,
                    task.dueTime,
                    holidays = state.repo.data.holidays,
                ) { day, _ ->
                    if (day != null) applyReschedule(task, day)
                }
            }
        }
    }

    val weekStartDate = dateFromEpochDay(weekStart)
    val weekEndDate = dateFromEpochDay(weekEnd)

    val scope = rememberCoroutineScope()
    val today = todayLocal()
    val reduceMotion = cn.wait.orbit.cmp.core.theme.LocalOrbitReduceMotion.current
    // 对齐 Flutter `_setViewMode`：每次切换到议程档，若当月存在今天分组则动画定位到今天。
    LaunchedEffect(viewMode, agendaScrollToken, groups, reduceMotion) {
        if (viewMode != CalendarViewMode.AGENDA || agendaScrollToken == 0) return@LaunchedEffect
        val todayIndex = groups.indexOfFirst { it.day == todayLocal().epochDay() }
        if (todayIndex >= 0) {
            withFrameNanos { }
            if (reduceMotion) {
                agendaListState.scrollToItem(todayIndex + 1)
            } else {
                agendaListState.animateScrollToItem(todayIndex + 1)
            }
        }
    }
    OrbitGlassHeaderPage(
        header = {
        OrbitPageHeader(
            title = "日历",
            titleWidget = {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    OrbitIconButton(OrbitIconName.chevronLeft, "上一页", onClick = {
                        if (viewMode == CalendarViewMode.WEEK || viewMode == CalendarViewMode.TIMELINE) {
                            shift(-1)
                        } else {
                            shiftMonth(-1)
                        }
                    })
                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .clickable { state.navigate(Screen.YearOverview(year)) },
                        horizontalArrangement = Arrangement.Center,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        if (year != today.year) {
                            Text(
                                "${year}年",
                                color = colors.secondaryText,
                                fontSize = 14.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                            Spacer(Modifier.width(3.dp))
                        }
                        Text(
                            "${month}月",
                            color = colors.titleText,
                            fontSize = 20.sp,
                            fontWeight = FontWeight.ExtraBold,
                            maxLines = 1,
                        )
                        Spacer(Modifier.width(5.dp))
                        Text(
                            monthRelativeLabel(selectedDate, year, month, today),
                            color = colors.secondaryText,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                        )
                    }
                    OrbitIconButton(OrbitIconName.chevronRight, "下一页", onClick = {
                        if (viewMode == CalendarViewMode.WEEK || viewMode == CalendarViewMode.TIMELINE) {
                            shift(1)
                        } else {
                            shiftMonth(1)
                        }
                    })
                }
            },
            actions = {
                OrbitIconButton(OrbitIconName.calendarCheck, "回到今天", onClick = {
                    revealDirection = MotionDirection.NONE
                    val now = todayLocal()
                    state.calendarYear = now.year
                    state.calendarMonth = now.month.number
                    state.calendarSelectedDay = now.epochDay()
                })
                OrbitIconButton(
                    when (viewMode) {
                        CalendarViewMode.MONTH -> OrbitIconName.calendar
                        CalendarViewMode.WEEK -> OrbitIconName.calendarDays
                        CalendarViewMode.AGENDA -> OrbitIconName.list
                        CalendarViewMode.TIMELINE -> OrbitIconName.clock
                    },
                    "切换日历视图（当前：${viewMode.label}）",
                    onClick = {
                        showSelectSheet(
                            overlay,
                            "日历视图",
                            CalendarViewMode.entries.map { it.label },
                            viewMode.ordinal,
                        ) { index ->
                            val next = CalendarViewMode.entries[index]
                            revealDirection = motionDirection(viewMode.ordinal, next.ordinal)
                            viewMode = next
                            if (next == CalendarViewMode.AGENDA) agendaScrollToken += 1
                        }
                    },
                )
                OrbitIconButton(OrbitIconName.calendarDays, "更新节假日", onClick = {
                    scope.launch {
                        val y = todayLocal().year
                        runCatching { holidayService.fetchYear(y) }
                            .onSuccess {
                                state.repo.saveHolidays(it)
                                state.showToast("已更新 $y 年节假日 ${it.size} 天")
                            }
                            .onFailure { state.showToast("更新失败：${it.message}") }
                    }
                })
            },
        )
        },
    ) {
        LazyColumn(
            state = agendaListState,
            modifier = Modifier.fillMaxSize().orbitDirectionalReveal(revealKey, revealDirection),
            contentPadding = PaddingValues(
                start = 12.dp,
                end = 12.dp,
                top = 56.dp + 4.dp,
                bottom = orbitBottomNavClearance(extra = 16.dp),
            ),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            when (viewMode) {
                CalendarViewMode.MONTH -> {
                    item(key = "grid") {
                        val swipeThreshold = with(LocalDensity.current) { 60.dp.toPx() }
                        Box(
                            modifier = Modifier.fillMaxWidth(),
                            contentAlignment = Alignment.Center,
                        ) {
                            Box(
                                modifier = Modifier
                                    .widthIn(max = 520.dp)
                                    .pointerInput(year, month, monthCollapsed) {
                                        var dx = 0f
                                        var dy = 0f
                                        detectDragGestures(
                                            onDragStart = {
                                                dx = 0f
                                                dy = 0f
                                            },
                                            onDrag = { change, amount ->
                                                change.consume()
                                                dx += amount.x
                                                dy += amount.y
                                            },
                                            onDragEnd = {
                                                // 与 Flutter 月历同款：上滑收成单行周条、下滑展开整月；
                                                // 横向位移仍翻月（纵向优先于横向仅当纵向位移更大）。
                                                if (kotlin.math.abs(dy) > kotlin.math.abs(dx) &&
                                                    kotlin.math.abs(dy) >= swipeThreshold
                                                ) {
                                                    monthCollapsed = dy < 0
                                                } else if (kotlin.math.abs(dx) >= swipeThreshold) {
                                                    shiftMonth(if (dx < 0) 1 else -1)
                                                }
                                            },
                                            onDragCancel = {
                                                dx = 0f
                                                dy = 0f
                                            },
                                        )
                                    },
                            ) {
                                if (monthCollapsed) {
                                    WeekStrip(
                                        selected = selected,
                                        weekStart = weekStart,
                                        taskDotDays = weekDotDays,
                                        holidayOf = { day -> state.repo.holiday(dateFromEpochDay(day).toString()) },
                                        onSelectDay = { day -> selectDay(day) },
                                    )
                                } else {
                                    OrbitMonthGrid(
                                        year = year,
                                        month = month,
                                        selectedDay = selectedDate.let {
                                            if (it.year == year && it.month.number == month) it.day else null
                                        },
                                        taskDotDays = dotDays,
                                        dayDotTasks = dotTasksByDay,
                                        holidayMarkers = holidayMarkers,
                                        onSelectDay = { day -> selectDay(LocalDate(year, month, day).epochDay()) },
                                        onDotClick = { _, taskId -> rescheduleTask(taskId) },
                                        onLongPressDay = { day ->
                                            selectDay(LocalDate(year, month, day).epochDay())
                                            showQuickAdd(state, overlay)
                                        },
                                    )
                                }
                            }
                        }
                    }
                    item(key = "day-header") {
                        DayHeader(
                            state = state,
                            date = selectedDate,
                            count = dayTasks.size,
                            compact = dayCompact,
                            onToggleCompact = {
                                state.repo.updateSettings { it.copy(calendarDayCompact = !it.calendarDayCompact) }
                            },
                        )
                    }
                    item(key = "day-list") {
                        if (dayCompact && dayTasks.isNotEmpty()) {
                            Column(modifier = Modifier.fillMaxWidth()) {
                                val todayDay = todayLocal().epochDay()
                                dayTasks.forEach { task ->
                                    Row(
                                        modifier = Modifier.fillMaxWidth().padding(bottom = 4.dp),
                                        verticalAlignment = Alignment.Top,
                                    ) {
                                        Box(
                                            modifier = Modifier.width(42.dp).padding(top = 10.dp),
                                            contentAlignment = Alignment.TopEnd,
                                        ) {
                                            val minutes = task.dueTime?.takeIf { it > 0 }
                                            if (minutes != null) {
                                                val overdue = !task.done && task.dueDate != null && task.dueDate < todayDay
                                                Text(
                                                    formatMinutes(minutes),
                                                    color = if (overdue) colors.destructive else colors.accent,
                                                    fontSize = 12.sp,
                                                    maxLines = 1,
                                                )
                                            }
                                        }
                                        Spacer(Modifier.width(8.dp))
                                        Box(Modifier.weight(1f)) {
                                            OrbitCardBox(padding = PaddingValues(vertical = 2.dp)) {
                                                SwipeableTaskRow(
                                                    state = state,
                                                    task = task,
                                                    rowBackground = colors.surface,
                                                    descriptionMarker = !task.description.isNullOrBlank(),
                                                    onOpen = { state.openTask(task.id) },
                                                    onLongPress = { showTaskActions(state, overlay, task.id) },
                                                )
                                            }
                                        }
                                    }
                                }
                            }
                        } else {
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
                                            descriptionMarker = !task.description.isNullOrBlank(),
                                            onOpen = { state.openTask(task.id) },
                                            onLongPress = { showTaskActions(state, overlay, task.id) },
                                        )
                                    }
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
                CalendarViewMode.TIMELINE -> {
                    item(key = "timeline-spans") {
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            listOf(1 to "日", 3 to "三日", 7 to "周", 14 to "两周").forEach { (span, label) ->
                                OrbitChip(
                                    label,
                                    timelineSpan == span,
                                    onClick = {
                                        if (timelineSpan != span) {
                                            revealDirection = MotionDirection.NONE
                                            timelineSpan = span
                                        }
                                    },
                                )
                            }
                        }
                    }
                    val hasTimeline = timelineBlocks.values.any { it.isNotEmpty() }
                    if (!hasTimeline) {
                        item(key = "timeline-empty") {
                            OrbitEmptyState(
                                OrbitIconName.calendarCheck,
                                "暂无时段",
                                "给任务设置截止时刻后会出现在时间轴",
                            )
                        }
                    }
                    (0 until timelineSpan).forEach { offset ->
                        val day = selected + offset
                        val blocks = timelineBlocks[day].orEmpty()
                        item(key = "timeline-$day") {
                            Column {
                                DayHeader(state, dateFromEpochDay(day), blocks.size)
                                TimelineDayView(state, day, blocks)
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun DayHeader(
    state: OrbitAppState,
    date: LocalDate,
    count: Int,
    compact: Boolean = false,
    onToggleCompact: (() -> Unit)? = null,
) {
    val colors = OrbitTheme.colors
    val holiday = state.repo.holiday(date.toString())
    Row(verticalAlignment = Alignment.CenterVertically) {
        OrbitSectionLabel(
            "${date.month.number}月${date.day}日 ${date.weekdayText()}" +
                if (holiday != null) " · ${holiday.name}${if (holiday.isOffDay) "（休）" else "（班）"}" else "",
        )
        LunarCalendar.label(date)?.let { sub ->
            Spacer(Modifier.width(6.dp))
            Text(sub, color = colors.secondaryText, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Spacer(Modifier.weight(1f))
        Text("共 $count 项", color = colors.secondaryText, fontSize = 12.sp)
        if (onToggleCompact != null) {
            OrbitIconButton(
                if (compact) OrbitIconName.list else OrbitIconName.clock,
                if (compact) "切换为卡片样式" else "切换为时间线样式",
                onClick = onToggleCompact,
                size = 16.dp,
            )
        }
    }
}

private val TIMELINE_HOUR_HEIGHT = 48.dp

/**
 * 时间轴日视图（对齐 Flutter `OrbitTimelineDay`）：24h × 48dp 比例网格，
 * 块按起止分钟绝对定位、重叠按车道平分宽度；长按上下拖 15 分钟吸附。
 */
@Composable
private fun TimelineDayView(state: OrbitAppState, day: Int, blocks: List<TimelineBlock>) {
    val colors = OrbitTheme.colors
    val density = LocalDensity.current
    val haptics = LocalHapticFeedback.current
    val reduceMotion = cn.wait.orbit.cmp.core.theme.LocalOrbitReduceMotion.current
    val hourHeightPx = with(density) { TIMELINE_HOUR_HEIGHT.toPx() }
    var draggingId by remember { mutableStateOf<Long?>(null) }
    var dragDy by remember { mutableStateOf(0f) }
    val dragDp = with(density) { dragDy.toDp() }
    val lastSnapStep = remember { intArrayOf(0) }
    val maxLanes = blocks.maxOfOrNull { it.laneCount }?.coerceAtLeast(1) ?: 1
    var minuteTick by remember(day) { mutableStateOf(0) }
    val isToday = day == todayLocal().epochDay()
    LaunchedEffect(isToday) {
        if (!isToday) return@LaunchedEffect
        while (true) {
            delay(60_000)
            minuteTick++
        }
    }
    val nowMinutes = if (isToday) {
        remember(minuteTick) {
            val now = nowLocalDateTime()
            now.hour * 60 + now.minute
        }
    } else {
        null
    }

    OrbitCardBox(padding = PaddingValues(horizontal = 10.dp, vertical = 6.dp)) {
        Row(modifier = Modifier.fillMaxWidth().height(TIMELINE_HOUR_HEIGHT * 24f)) {
            Column(modifier = Modifier.width(42.dp)) {
                for (hour in 0..23) {
                    Box(modifier = Modifier.height(TIMELINE_HOUR_HEIGHT)) {
                        if (hour % 2 == 0) {
                            Text(
                                hour.toString().padStart(2, '0') + ":00",
                                color = colors.deactivatedText,
                                fontSize = 10.sp,
                            )
                        }
                    }
                }
            }
            BoxWithConstraints(modifier = Modifier.weight(1f).fillMaxHeight()) {
                val slotWidth = maxWidth / maxLanes.toFloat()
                for (hour in 0..23) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .offset(y = TIMELINE_HOUR_HEIGHT * hour.toFloat())
                            .height(1.dp)
                            .background(colors.divider),
                    )
                }
                if (nowMinutes != null) {
                    val nowFraction = nowMinutes / 60f
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .offset(y = TIMELINE_HOUR_HEIGHT * nowFraction),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            formatMinutes(nowMinutes),
                            color = colors.onAccent,
                            fontSize = 9.sp,
                            fontWeight = FontWeight.SemiBold,
                            modifier = Modifier
                                .clip(RoundedCornerShape(4.dp))
                                .background(colors.destructive)
                                .padding(horizontal = 4.dp, vertical = 1.dp),
                        )
                        Spacer(Modifier.width(3.dp))
                        Box(Modifier.size(5.dp).clip(CircleShape).background(colors.destructive))
                        Box(Modifier.weight(1f).height(1.dp).background(colors.destructive))
                    }
                }
                blocks.forEach { block ->
                    val projectColor = state.repo.project(block.task.projectId)?.let { hexColor(it.hexColor) }
                    val top = TIMELINE_HOUR_HEIGHT * (block.startMinute / 60f)
                    val rawHeight = TIMELINE_HOUR_HEIGHT * ((block.endMinute - block.startMinute) / 60f)
                    val blockHeight = maxOf(rawHeight, 20.dp)
                    val dragging = draggingId == block.task.id
                    val blockShape = RoundedCornerShape(6.dp)
                    Row(
                        modifier = Modifier
                            .offset(
                                x = slotWidth * block.lane.toFloat(),
                                y = top + if (dragging) dragDp else 0.dp,
                            )
                            .graphicsLayer {
                                val lifted = dragging && !reduceMotion
                                scaleX = if (lifted) OrbitMotion.dragLiftScale else 1f
                                scaleY = if (lifted) OrbitMotion.dragLiftScale else 1f
                                shadowElevation = if (lifted) 8.dp.toPx() else 0f
                                shape = blockShape
                                clip = lifted
                            }
                            .width((slotWidth - 2.dp).coerceAtLeast(12.dp))
                            .height(blockHeight)
                            .clip(blockShape)
                            .background(
                                when {
                                    dragging -> colors.accent.copy(alpha = 0.26f)
                                    block.task.done -> colors.surfaceSecondary
                                    projectColor != null -> projectColor.copy(alpha = 0.16f)
                                    else -> colors.accent.copy(alpha = 0.10f)
                                },
                            )
                            .pointerInput(block.task.id, block.startMinute, block.endMinute) {
                                detectDragGesturesAfterLongPress(
                                    onDragStart = {
                                        draggingId = block.task.id
                                        dragDy = 0f
                                        lastSnapStep[0] = 0
                                        cn.wait.orbit.cmp.data.performOrbitHaptic(haptics, cn.wait.orbit.cmp.data.OrbitHapticAction.DRAG_START)
                                    },
                                    onDrag = { change, amount ->
                                        change.consume()
                                        dragDy += amount.y
                                        val step = (dragDy / hourHeightPx * 4).roundToInt()
                                        if (step != lastSnapStep[0]) {
                                            lastSnapStep[0] = step
                                            cn.wait.orbit.cmp.data.performOrbitHaptic(haptics, cn.wait.orbit.cmp.data.OrbitHapticAction.DRAG_START)
                                        }
                                    },
                                    onDragEnd = {
                                        val steps = (dragDy / hourHeightPx * 4).roundToInt()
                                        if (steps != 0) {
                                            val duration = block.task.durationMinutes?.takeIf { it > 0 }
                                                ?: cn.wait.orbit.cmp.data.DEFAULT_BLOCK_MINUTES
                                            val maxStart = (1440 - duration).coerceAtLeast(0)
                                            val current = block.startMinute
                                            val next = (current + steps * 15).coerceIn(0, maxStart)
                                            if (next != current) {
                                                state.undoable("已调整时段") {
                                                    val explicitStart =
                                                        block.task.startDate != null && block.task.startTime != null
                                                    if (explicitStart) {
                                                        state.repo.updateTask(block.task.id) { it.copy(startTime = next) }
                                                    } else {
                                                        // 截止倒推块只写 due，绝不种 start_date；
                                                        // dueTime = 新起点 + 时长（对齐 timeslotDropPatch）。
                                                        state.repo.setDue(
                                                            block.task.id,
                                                            block.task.dueDate,
                                                            (next + duration).coerceIn(0, 1439),
                                                        )
                                                    }
                                                }
                                            }
                                        }
                                        draggingId = null
                                        dragDy = 0f
                                    },
                                    onDragCancel = {
                                        draggingId = null
                                        dragDy = 0f
                                    },
                                )
                            }
                            .clickable { state.openTask(block.task.id) }
                            .padding(horizontal = 5.dp, vertical = 2.dp),
                        verticalAlignment = Alignment.Top,
                    ) {
                        if (projectColor != null) {
                            Box(
                                modifier = Modifier
                                    .padding(top = 2.dp)
                                    .width(3.dp)
                                    .height(blockHeight - 6.dp)
                                    .clip(CircleShape)
                                    .background(projectColor),
                            )
                            Spacer(Modifier.width(4.dp))
                        }
                        Column(modifier = Modifier.weight(1f)) {
                            // 拖拽中按吸附目标显示新时刻（15 分钟档），松手落库后回显真实值。
                            val shownStart = if (dragging) {
                                val steps = (dragDy / hourHeightPx * 4).roundToInt()
                                val duration = block.task.durationMinutes?.takeIf { it > 0 }
                                    ?: cn.wait.orbit.cmp.data.DEFAULT_BLOCK_MINUTES
                                (block.startMinute + steps * 15).coerceIn(0, (1440 - duration).coerceAtLeast(0))
                            } else {
                                block.startMinute
                            }
                            val shownEnd = (shownStart + (block.endMinute - block.startMinute)).coerceAtMost(1440)
                            Text(
                                "${formatMinutes(shownStart)}-${formatMinutes(shownEnd)}",
                                color = colors.secondaryText,
                                fontSize = 10.sp,
                                maxLines = 1,
                            )
                            Text(
                                block.task.title,
                                color = if (block.task.done) colors.deactivatedText else colors.bodyText,
                                fontSize = 12.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }
        }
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
                            descriptionMarker = !task.description.isNullOrBlank(),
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

private const val YEAR_MIN = 1901
private const val YEAR_MAX = 2100

/**
 * 年视图：左右滑动翻年（1901–2100），12 个迷你月历 3 列。
 *
 * 标记口径对齐 Flutter：今天 = 强调色圆角实心 + 白字；春节（正月初一）红杠；
 * 农历每月初一蓝杠；周末数字走强调色。点任意日期回月历并定位到该日。
 */
@Composable
fun YearOverviewScreen(state: OrbitAppState, year: Int) {
    val colors = OrbitTheme.colors
    val today = todayLocal()
    val safeYear = year.coerceIn(YEAR_MIN, YEAR_MAX)
    val pager = rememberPagerState(initialPage = safeYear - YEAR_MIN) { YEAR_MAX - YEAR_MIN + 1 }
    val scope = rememberCoroutineScope()
    val reduceMotion = cn.wait.orbit.cmp.core.theme.LocalOrbitReduceMotion.current
    fun goToYear(page: Int) {
        scope.launch {
            if (reduceMotion) {
                pager.scrollToPage(page)
            } else {
                pager.animateScrollToPage(page)
            }
        }
    }
    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(
            title = "年视图",
            subtitle = "左右滑动翻年 · 点击日期回到月历",
            onBack = { state.back() },
            actions = {
            OrbitIconButton(OrbitIconName.chevronLeft, "上一年", onClick = {
            goToYear((pager.currentPage - 1).coerceAtLeast(0))
            })
            OrbitIconButton(OrbitIconName.chevronRight, "下一年", onClick = {
            goToYear((pager.currentPage + 1).coerceAtMost(YEAR_MAX - YEAR_MIN))
            })
            OrbitIconButton(OrbitIconName.calendarCheck, "回到今年", onClick = {
            goToYear(today.year.coerceIn(YEAR_MIN, YEAR_MAX) - YEAR_MIN)
            })
            },
            )
        },
    ) {
        Column(modifier = Modifier.fillMaxSize().padding(top = 56.dp)) {
        HorizontalPager(state = pager, modifier = Modifier.weight(1f)) { page ->
            val shownYear = YEAR_MIN + page
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(
                    start = 12.dp,
                    end = 12.dp,
                    top = 4.dp,
                    bottom = orbitBottomNavClearance(extra = 16.dp),
                ),
                verticalArrangement = Arrangement.spacedBy(20.dp),
            ) {
                item(key = "year-head") { YearHead(state, shownYear) }
                items((0 until 4).toList(), key = { it }) { row ->
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        for (col in 0 until 3) {
                            val month = row * 3 + col + 1
                            Box(Modifier.weight(1f)) {
                                MiniMonth(shownYear, month) { day ->
                                    state.calendarYear = shownYear
                                    state.calendarMonth = month
                                    state.calendarSelectedDay = LocalDate(shownYear, month, day).epochDay()
                                    state.back()
                                }
                            }
                        }
                    }
                }
            }
        }
        }
    }
}

@Composable
private fun YearHead(state: OrbitAppState, year: Int) {
    val colors = OrbitTheme.colors
    val done = remember(state.repo.tasksRevision, state.repo.projectsRevision, year) {
        state.repo.doneCountInYear(year)
    }
    Row(verticalAlignment = Alignment.Top) {
        Text(
            "$year",
            color = colors.titleText,
            fontSize = 44.sp,
            fontWeight = FontWeight.ExtraBold,
        )
        Spacer(Modifier.width(12.dp))
        Column(Modifier.padding(top = 10.dp)) {
            LegendLine(colors.destructive, cn.wait.orbit.cmp.core.lunar.LunarCalendar.lunarYearLabel(year))
            Spacer(Modifier.height(6.dp))
            LegendLine(colors.accent, "农历初一")
        }
        Spacer(Modifier.weight(1f))
        Text(
            "全年完成 $done 项",
            color = colors.secondaryText,
            fontSize = 11.sp,
            modifier = Modifier.padding(top = 10.dp),
        )
    }
}

@Composable
private fun LegendLine(color: Color, label: String) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.width(16.dp).height(2.dp).background(color, RoundedCornerShape(1.dp)))
        Spacer(Modifier.width(6.dp))
        Text(label, color = OrbitTheme.colors.secondaryText, fontSize = 11.sp)
    }
}

@Composable
private fun MiniMonth(year: Int, month: Int, onPick: (Int) -> Unit) {
    val colors = OrbitTheme.colors
    val today = todayLocal()
    val offset = cn.wait.orbit.cmp.core.time.firstDayOffsetOfMonth(year, month)
    val days = cn.wait.orbit.cmp.core.time.daysInMonth(year, month)
    val isCurrentMonth = today.year == year && today.month.number == month
    Column {
        Text(
            "$month 月",
            color = if (isCurrentMonth) colors.accent else colors.titleText,
            fontSize = 14.sp,
            fontWeight = FontWeight.Bold,
            modifier = Modifier.clickable { onPick(1) }.padding(vertical = 2.dp),
        )
        Row(modifier = Modifier.fillMaxWidth()) {
            listOf("一", "二", "三", "四", "五", "六", "日").forEach { label ->
                Box(Modifier.weight(1f), contentAlignment = Alignment.Center) {
                    Text(label, color = colors.deactivatedText, fontSize = 8.sp)
                }
            }
        }
        for (row in 0 until 6) {
            Row(modifier = Modifier.fillMaxWidth()) {
                for (col in 0 until 7) {
                    val day = row * 7 + col - offset + 1
                    Box(modifier = Modifier.weight(1f), contentAlignment = Alignment.Center) {
                        if (day in 1..days) {
                            val date = LocalDate(year, month, day)
                            val isToday = date == today
                            val isWeekend = col >= 5
                            val lunar = cn.wait.orbit.cmp.core.lunar.LunarCalendar.info(date)
                            val mark = lunar?.takeIf { it.day == 1 && !it.isLeap }?.let {
                                if (it.month == 1) colors.destructive else colors.accent
                            }
                            Box(
                                modifier = Modifier
                                    .size(18.dp)
                                    .clip(RoundedCornerShape(6.dp))
                                    .background(if (isToday) colors.accent else Color.Transparent)
                                    .clickable { onPick(day) },
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    "$day",
                                    color = when {
                                        isToday -> colors.onAccent
                                        isWeekend -> colors.accent
                                        else -> colors.secondaryText
                                    },
                                    fontSize = 9.sp,
                                    fontWeight = if (isToday) FontWeight.Bold else FontWeight.Normal,
                                )
                                if (mark != null) {
                                    Box(
                                        Modifier
                                            .align(Alignment.BottomCenter)
                                            .padding(bottom = 1.dp)
                                            .width(10.dp)
                                            .height(2.dp)
                                            .background(mark, RoundedCornerShape(1.dp)),
                                    )
                                }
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

/**
 * 页头月份相对日文案（对齐 Flutter `_monthRelativeLabel`）：
 * 选中日在本月时锚定选中日，否则锚定当月 1 号，显示「今天 / N天前 / N天后」。
 */
private fun monthRelativeLabel(selected: LocalDate, year: Int, month: Int, today: LocalDate): String {
    val anchor = if (selected.year == year && selected.month.number == month) {
        selected
    } else {
        LocalDate(year, month, 1)
    }
    val diff = anchor.epochDay() - today.epochDay()
    return when {
        diff == 0 -> "今天"
        diff < 0 -> "${-diff}天前"
        else -> "${diff}天后"
    }
}
