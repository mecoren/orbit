package cn.wait.orbit.cmp.ui.components

import androidx.compose.animation.animateColorAsState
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.lunar.LunarCalendar
import cn.wait.orbit.cmp.data.model.HolidayEntry
import cn.wait.orbit.cmp.core.theme.OrbitMotion
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.theme.orbitTransition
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
 * 几何与 Flutter `OrbitMonthCalendar(size=large)` 逐值对齐：日格高 74dp、
 * 日号 19.5sp（今天/选中 w700）、农历副标 12sp、圆点 4dp + 16dp 行高、
 * 今天块为 10dp 圆角矩形；休/班为 14dp 右上角圆徽标 + 低透明识别底。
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
    OrbitReveal(revealKey = "$year-$month") {
    Column(modifier = modifier.fillMaxWidth()) {
        Row(modifier = Modifier.fillMaxWidth().padding(bottom = 4.dp)) {
            listOf("一", "二", "三", "四", "五", "六", "日").forEach { label ->
                Text(
                    label,
                    modifier = Modifier.weight(1f),
                    color = colors.secondaryText,
                    fontSize = 14.sp,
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
                            .height(74.dp)
                            .padding(horizontal = 3.dp, vertical = 3.dp),
                    ) {
                        if (day in 1..days) {
                            val date = LocalDate(year, month, day)
                            val isToday = today.year == year && today.month.number == month && today.day == day
                            val isSelected = selectedDay == day
                            val holiday = holidayMarkers[day]
                            val isOffDay = holiday?.isOffDay == true
                            val isWorkday = holiday != null && !isOffDay
                            val dotIds = dayDotTasks[day].orEmpty().take(4)
                            val dotTotal = dayDotTasks[day]?.size ?: 0
                            val cellShape = RoundedCornerShape(10.dp)
                            // 今天 = 强调色实心块；选中（非今天）= 强调色描边；
                            // 休/班底色为低透明识别底（Flutter 同款）。
                            val cellBackground = when {
                                isToday -> colors.accent
                                isOffDay -> colors.calendarWeekend.copy(alpha = 0.10f)
                                isWorkday -> colors.warning.copy(alpha = 0.08f)
                                else -> Color.Transparent
                            }
                            val dayColor = when {
                                isToday -> colors.onAccent
                                isSelected -> colors.accent
                                col >= 5 -> colors.calendarWeekend
                                else -> colors.titleText
                            }
                            // 第五十一轮：选中日/今日切换时底色、描边与日号色平滑过渡（减弱动效由 orbitTransition 直落终态）。
                            val colorSpec = orbitTransition<Color>(OrbitMotion.fast, OrbitMotion.standard)
                            val animatedCellBackground by animateColorAsState(
                                targetValue = cellBackground,
                                animationSpec = colorSpec,
                                label = "month-cell-bg",
                            )
                            val animatedBorderColor by animateColorAsState(
                                targetValue = if (isSelected && !isToday) colors.accent else Color.Transparent,
                                animationSpec = colorSpec,
                                label = "month-cell-border",
                            )
                            val animatedDayColor by animateColorAsState(
                                targetValue = dayColor,
                                animationSpec = colorSpec,
                                label = "month-cell-day",
                            )
                            val cellInteraction = remember(day) { MutableInteractionSource() }
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .semantics {
                                        contentDescription = "${year}年${month}月${day}日"
                                        this.selected = isSelected
                                    }
                                    .orbitHoverFocusRing(cellInteraction, cornerRadius = 10.dp)
                                    .orbitCombinedClickable(
                                        onClick = { onSelectDay(day) },
                                        onLongClick = onLongPressDay?.let { callback -> { callback(day) } },
                                        role = Role.Button,
                                        interactionSource = cellInteraction,
                                    ),
                            ) {
                                Column(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(cellShape)
                                        .background(animatedCellBackground)
                                        .border(1.5.dp, animatedBorderColor, cellShape)
                                        .padding(vertical = 4.dp),
                                    horizontalAlignment = Alignment.CenterHorizontally,
                                ) {
                                    Text(
                                        text = day.toString(),
                                        color = animatedDayColor,
                                        fontSize = 19.5.sp,
                                        fontWeight = if (isToday || isSelected) FontWeight.Bold else FontWeight.Medium,
                                        maxLines = 1,
                                    )
                                    Text(
                                        text = LunarCalendar.label(date) ?: "",
                                        color = if (isToday) {
                                            colors.onAccent.copy(alpha = 0.9f)
                                        } else {
                                            colors.secondaryText
                                        },
                                        fontSize = 12.sp,
                                        maxLines = 1,
                                        overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
                                    )
                                }
                                Spacer(Modifier.weight(1f))
                                Row(
                                    modifier = Modifier.fillMaxWidth().height(16.dp),
                                    horizontalArrangement = Arrangement.Center,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    if (dotIds.isNotEmpty()) {
                                        dotIds.forEach { taskId ->
                                            Box(
                                                modifier = Modifier
                                                    .weight(1f)
                                                    .height(16.dp)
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
                                                contentAlignment = Alignment.Center,
                                            ) {
                                                Box(
                                                    modifier = Modifier
                                                        .size(4.dp)
                                                        .clip(CircleShape)
                                                        .background(colors.accent)
                                                        .then(
                                                            if (isToday) {
                                                                Modifier.border(
                                                                    1.dp,
                                                                    colors.onAccent.copy(alpha = 0.45f),
                                                                    CircleShape,
                                                                )
                                                            } else {
                                                                Modifier
                                                            },
                                                        ),
                                                )
                                            }
                                        }
                                        if (dotTotal > 4) {
                                            Text(
                                                "+${dotTotal - 4}",
                                                color = if (isToday) {
                                                    colors.onAccent.copy(alpha = 0.9f)
                                                } else {
                                                    colors.secondaryText
                                                },
                                                fontSize = 10.sp,
                                                maxLines = 1,
                                                modifier = Modifier.padding(start = 2.dp),
                                            )
                                        }
                                    } else if (day in taskDotDays) {
                                        Box(
                                            modifier = Modifier
                                                .size(4.dp)
                                                .clip(CircleShape)
                                                .background(colors.accent),
                                        )
                                    }
                                }
                            }
                            if (holiday != null) {
                                Box(
                                    modifier = Modifier
                                        .align(Alignment.TopEnd)
                                        .size(14.dp)
                                        .clip(CircleShape)
                                        .background(
                                            if (isOffDay) colors.calendarWeekend else colors.calendarWorkdayBadge,
                                        ),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(
                                        text = if (isOffDay) "休" else "班",
                                        color = colors.onAccent,
                                        fontSize = 9.sp,
                                        fontWeight = FontWeight.SemiBold,
                                        maxLines = 1,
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
                        // 仅无时刻时落默认 09:00；已有预设时刻展开滚轮时保持原值，避免未调整就被改写。
                        if (selectedMinutes == null) onSelect(9 * 60)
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
