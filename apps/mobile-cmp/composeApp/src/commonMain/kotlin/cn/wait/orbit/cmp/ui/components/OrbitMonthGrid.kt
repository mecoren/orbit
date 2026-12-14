package cn.wait.orbit.cmp.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.lunar.LunarCalendar
import cn.wait.orbit.cmp.data.model.HolidayEntry
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import kotlinx.datetime.LocalDate
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.firstDayOffsetOfMonth
import cn.wait.orbit.cmp.core.time.daysInMonth
import cn.wait.orbit.cmp.core.time.todayLocal
import top.yukonga.miuix.kmp.basic.NumberPicker
import top.yukonga.miuix.kmp.basic.Text

/**
 * 月历网格（周一为周首）：今日实心强调色、选中描边、任务圆点。
 *
 * 几何与 Flutter OrbitMonthCalendar 对齐：7 列等宽、日格 40dp、
 * 数字 14sp、圆点 3dp；上下月补齐格留空不可点。
 *
 * 圆点最多 4 个，超出显示「+N」；[onDotClick] 供点圆点改期，
 * [onLongPressDay] 供长按新建（与 Flutter 月历手势同口径）。
 */
@Composable
fun OrbitMonthGrid(
    year: Int,
    month: Int,
    selectedDay: Int?,
    modifier: Modifier = Modifier,
    taskDotDays: Set<Int> = emptySet(),
    dayDotTasks: Map<Int, List<Long>> = emptyMap(),
    holidayMarkers: Map<Int, HolidayEntry> = emptyMap(),
    onSelectDay: (Int) -> Unit,
    onDotClick: ((Int, Long) -> Unit)? = null,
    onLongPressDay: ((Int) -> Unit)? = null,
) {
    val colors = OrbitTheme.colors
    val today = todayLocal()
    val offset = firstDayOffsetOfMonth(year, month)
    val days = daysInMonth(year, month)
    val cells = 42
    Column(modifier = modifier.fillMaxWidth()) {
        Row(modifier = Modifier.fillMaxWidth().padding(bottom = 4.dp)) {
            listOf("一", "二", "三", "四", "五", "六", "日").forEach { label ->
                Text(
                    label,
                    modifier = Modifier.weight(1f),
                    color = colors.deactivatedText,
                    fontSize = 11.sp,
                    textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                )
            }
        }
        for (row in 0 until 6) {
            Row(modifier = Modifier.fillMaxWidth()) {
                for (col in 0 until 7) {
                    val index = row * 7 + col
                    val day = index - offset + 1
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .height(50.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        if (day in 1..days) {
                            val isToday = today.year == year && today.month.number == month && today.day == day
                            val isSelected = selectedDay == day
                            Column(
                                horizontalAlignment = Alignment.CenterHorizontally,
                                modifier = Modifier.pointerInput(day) {
                                    detectTapGestures(
                                        onTap = { onSelectDay(day) },
                                        onLongPress = { onLongPressDay?.invoke(day) },
                                    )
                                },
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(30.dp)
                                        .clip(CircleShape)
                                        .then(
                                            when {
                                                isToday -> Modifier.background(colors.accent)
                                                isSelected -> Modifier.border(1.5.dp, colors.accent, CircleShape)
                                                else -> Modifier
                                            },
                                        ),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(
                                        text = day.toString(),
                                        color = when {
                                            isToday -> Color.White
                                            isSelected -> colors.accent
                                            col >= 5 -> colors.secondaryText
                                            else -> colors.bodyText
                                        },
                                        fontSize = 14.sp,
                                        fontWeight = if (isToday || isSelected) FontWeight.SemiBold else FontWeight.Normal,
                                    )
                                }
                                val lunar = LunarCalendar.info(LocalDate(year, month, day))
                                val lunarLabel = if (lunar == null) null else {
                                    lunar.solarTerm ?: if (lunar.day == 1) {
                                        (if (lunar.isLeap) "闰" else "") + lunar.monthName
                                    } else {
                                        lunar.dayName
                                    }
                                }
                                val holiday = holidayMarkers[day]
                                val label = when {
                                    holiday != null -> if (holiday.isOffDay) "休" else "班"
                                    else -> lunarLabel
                                }
                                Text(
                                    text = label ?: "",
                                    color = when {
                                        holiday?.isOffDay == true -> colors.destructive
                                        holiday != null -> colors.secondaryText
                                        lunar?.solarTerm != null -> colors.accent
                                        else -> colors.deactivatedText
                                    },
                                    fontSize = 8.sp,
                                    maxLines = 1,
                                )
                                val dotIds = dayDotTasks[day].orEmpty().take(4)
                                val dotTotal = dayDotTasks[day]?.size ?: 0
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(1.dp),
                                    modifier = Modifier.height(8.dp),
                                ) {
                                    if (dotIds.isNotEmpty()) {
                                        dotIds.forEach { taskId ->
                                            Box(
                                                modifier = Modifier
                                                    .size(3.dp)
                                                    .clip(CircleShape)
                                                    .background(colors.accent)
                                                    .then(
                                                        if (onDotClick != null) {
                                                            Modifier.pointerInput(day, taskId) {
                                                                detectTapGestures {
                                                                    onDotClick(day, taskId)
                                                                }
                                                            }
                                                        } else {
                                                            Modifier
                                                        },
                                                    ),
                                            )
                                        }
                                        if (dotTotal > 4) {
                                            Text("+${dotTotal - 4}", color = colors.accent, fontSize = 7.sp)
                                        }
                                    } else if (day in taskDotDays) {
                                        Box(
                                            modifier = Modifier
                                                .size(3.dp)
                                                .clip(CircleShape)
                                                .background(colors.accent),
                                        )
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
fun TimePresetRow(
    selectedMinutes: Int?,
    onSelect: (Int?) -> Unit,
    modifier: Modifier = Modifier,
) {
    val presets = listOf(null to "无时刻", 9 * 60 to "09:00", 12 * 60 to "12:00", 18 * 60 to "18:00", 21 * 60 to "21:00")
    val presetValues = presets.mapNotNull { it.first }
    // 非整档时间（如 07:30）自动展开滚轮，保证任意时分都能看到/调整。
    var customOpen by remember { mutableStateOf(false) }
    val isCustom = selectedMinutes != null && selectedMinutes !in presetValues
    Column(modifier = modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            presets.forEach { (minutes, label) ->
                OrbitChip(
                    text = label,
                    selected = selectedMinutes == minutes && !customOpen,
                    onClick = {
                        customOpen = false
                        onSelect(minutes)
                    },
                )
            }
            OrbitChip(
                text = "自定义",
                selected = customOpen || isCustom,
                onClick = {
                    if (!customOpen) {
                        if (selectedMinutes == null || selectedMinutes in presetValues) onSelect(9 * 60)
                        customOpen = true
                    } else {
                        customOpen = false
                    }
                },
            )
        }
        if (customOpen || isCustom) {
            Spacer(Modifier.height(8.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                val current = selectedMinutes ?: (9 * 60)
                NumberPicker(
                    value = current / 60,
                    onValueChange = { hour -> onSelect(hour * 60 + current % 60) },
                    range = 0..23,
                    label = { it.toString().padStart(2, '0') + " 时" },
                    visibleItemCount = 3,
                    wrapAround = true,
                    itemHeight = 40.dp,
                    modifier = Modifier.weight(1f),
                )
                NumberPicker(
                    value = current % 60,
                    onValueChange = { minute -> onSelect((current / 60) * 60 + minute) },
                    range = 0..59,
                    label = { it.toString().padStart(2, '0') + " 分" },
                    visibleItemCount = 3,
                    wrapAround = true,
                    itemHeight = 40.dp,
                    modifier = Modifier.weight(1f),
                )
            }
        }
    }
}

/** 日历内日期分桶（供月历圆点/右栏列表共用）。 */
fun tasksOnDay(tasks: List<cn.wait.orbit.cmp.data.model.Task>, day: LocalDate): List<cn.wait.orbit.cmp.data.model.Task> =
    tasks.filter { !it.inTrash && it.dueDate == day.epochDay() }
