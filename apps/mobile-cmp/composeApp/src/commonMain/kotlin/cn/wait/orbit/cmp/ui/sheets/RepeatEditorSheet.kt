package cn.wait.orbit.cmp.ui.sheets

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.monthDayText
import cn.wait.orbit.cmp.core.time.monthTitle
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.RepeatDraft
import cn.wait.orbit.cmp.data.RepeatEnd
import cn.wait.orbit.cmp.data.RepeatMode
import cn.wait.orbit.cmp.data.previewNextRepeatDay
import cn.wait.orbit.cmp.core.time.weekdayText
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitMonthGrid
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import top.yukonga.miuix.kmp.basic.NumberPicker
import top.yukonga.miuix.kmp.basic.Text

/**
 * 重复规则编辑器（对齐 Flutter repeat_edit_sheet 的完整自定义面板）：
 * 模式（不重复/每天/每周/每月/每年）+ 间隔 + 周几掩码 + 每月日号/第 N 个星期
 * + 结束（永不/次数/日期）+ 完成后顺延。一次「确定」提交，不做嵌套弹层。
 */
fun showRepeatEditor(
    overlay: OrbitOverlayState,
    initial: RepeatDraft,
    /** 预览锚点（任务当前截止日；null = 不显示「下次」预览）。 */
    anchorDay: Int? = null,
    onSave: (RepeatDraft) -> Unit,
) {
    overlay.show {
        val colors = OrbitTheme.colors
        var draft by remember { mutableStateOf(initial) }
        var showEndCalendar by remember { mutableStateOf(false) }
        var submitted by remember { mutableStateOf(false) }
        val today = remember { todayLocal() }
        val monthState = remember { mutableStateOf(today.year to today.month.number) }
        OrbitSheet(title = "重复", onDismiss = overlay::dismiss) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                listOf(
                    RepeatMode.NONE to "不重复",
                    RepeatMode.DAILY to "每天",
                    RepeatMode.WEEKLY to "每周",
                    RepeatMode.MONTHLY to "每月",
                    RepeatMode.YEARLY to "每年",
                ).forEach { (mode, label) ->
                    OrbitChip(label, draft.mode == mode, onClick = {
                        draft = draft.copy(
                            mode = mode,
                            after = 1,
                            weekdays = 0,
                            monthMode = 0,
                            nthWeek = 0,
                            endType = if (mode == RepeatMode.NONE) RepeatEnd.NEVER else draft.endType,
                            endParam = if (mode == RepeatMode.NONE) 0 else draft.endParam,
                        )
                        showEndCalendar = false
                    })
                }
            }
            val nextDay = previewNextRepeatDay(draft, anchorDay, today.epochDay())
            if (nextDay != null) {
                Spacer(Modifier.height(6.dp))
                val d = dateFromEpochDay(nextDay)
                Text(
                    "下次 ${d.month.number}月${d.day}日（${d.weekdayText()}）",
                    color = colors.accent,
                    fontSize = 12.sp,
                )
            }
            if (draft.mode != RepeatMode.NONE) {
                Spacer(Modifier.height(10.dp))
                Text(
                    "间隔（每 N ${unitLabel(draft.mode)}）",
                    color = colors.secondaryText,
                    fontSize = 12.sp,
                )
                NumberPicker(
                    value = draft.after,
                    onValueChange = { draft = draft.copy(after = it.coerceAtLeast(1)) },
                    range = 1..99,
                    label = { "每 $it ${unitLabel(draft.mode)}" },
                    visibleItemCount = 3,
                    itemHeight = 36.dp,
                    modifier = Modifier.fillMaxWidth(),
                )
                if (draft.mode == RepeatMode.WEEKLY || (draft.mode == RepeatMode.MONTHLY && draft.monthMode == 1)) {
                    Spacer(Modifier.height(8.dp))
                    Text(
                        if (draft.mode == RepeatMode.WEEKLY) "星期几（可多选）" else "星期几（单选）",
                        color = colors.secondaryText,
                        fontSize = 12.sp,
                    )
                    Spacer(Modifier.height(6.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        listOf("一", "二", "三", "四", "五", "六", "日").forEachIndexed { index, label ->
                            val bit = 1 shl index
                            OrbitChip(label, draft.weekdays and bit != 0, onClick = {
                                draft = if (draft.mode == RepeatMode.MONTHLY) {
                                    draft.copy(weekdays = bit)
                                } else {
                                    draft.copy(weekdays = draft.weekdays xor bit)
                                }
                            })
                        }
                    }
                }
                if (draft.mode == RepeatMode.MONTHLY) {
                    Spacer(Modifier.height(8.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OrbitChip("按日号", draft.monthMode == 0, onClick = {
                            draft = draft.copy(monthMode = 0, nthWeek = 0)
                        })
                        OrbitChip("第几个星期", draft.monthMode == 1, onClick = {
                            draft = draft.copy(monthMode = 1)
                        })
                    }
                    if (draft.monthMode == 1) {
                        Spacer(Modifier.height(6.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            (1..5).forEach { nth ->
                                OrbitChip("第 $nth", draft.nthWeek == nth, onClick = {
                                    draft = draft.copy(nthWeek = nth)
                                })
                            }
                            OrbitChip("最后", draft.nthWeek == 6, onClick = {
                                draft = draft.copy(nthWeek = 6)
                            })
                        }
                    }
                }
                Spacer(Modifier.height(10.dp))
                Text("结束", color = colors.secondaryText, fontSize = 12.sp)
                Spacer(Modifier.height(6.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OrbitChip("永不", draft.endType == RepeatEnd.NEVER, onClick = {
                        draft = draft.copy(endType = RepeatEnd.NEVER, endParam = 0)
                        showEndCalendar = false
                    })
                    OrbitChip("次数", draft.endType == RepeatEnd.AFTER_COUNT, onClick = {
                        draft = draft.copy(
                            endType = RepeatEnd.AFTER_COUNT,
                            endParam = if (draft.endParam <= 0) 1 else draft.endParam,
                        )
                        showEndCalendar = false
                    })
                    OrbitChip("日期", draft.endType == RepeatEnd.ON_DATE, onClick = {
                        draft = draft.copy(
                            endType = RepeatEnd.ON_DATE,
                            endParam = if (draft.endParam <= 0) today.epochDay() else draft.endParam,
                        )
                        showEndCalendar = true
                    })
                }
                when (draft.endType) {
                    RepeatEnd.AFTER_COUNT -> {
                        Spacer(Modifier.height(6.dp))
                        NumberPicker(
                            value = draft.endParam.coerceIn(1, 99),
                            onValueChange = { draft = draft.copy(endParam = it) },
                            range = 1..99,
                            label = { "剩 $it 次" },
                            visibleItemCount = 3,
                            itemHeight = 36.dp,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                    RepeatEnd.ON_DATE -> {
                        Spacer(Modifier.height(6.dp))
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(
                                "结束日期：${dateFromEpochDay(draft.endParam).monthDayText()}",
                                color = colors.bodyText,
                                fontSize = 13.sp,
                                modifier = Modifier.weight(1f),
                            )
                            OrbitTonalButton(
                                if (showEndCalendar) "收起" else "选择",
                                onClick = { showEndCalendar = !showEndCalendar },
                            )
                        }
                        if (showEndCalendar) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                OrbitIconButton(OrbitIconName.chevronLeft, "上个月", onClick = {
                                    val (y, m) = monthState.value
                                    val nm = if (m == 1) 12 else m - 1
                                    monthState.value = (if (m == 1) y - 1 else y) to nm
                                })
                                Text(
                                    monthTitle(monthState.value.first, monthState.value.second),
                                    color = colors.titleText,
                                    fontSize = 14.sp,
                                    modifier = Modifier.weight(1f),
                                    textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                                )
                                OrbitIconButton(OrbitIconName.chevronRight, "下个月", onClick = {
                                    val (y, m) = monthState.value
                                    val nm = if (m == 12) 1 else m + 1
                                    monthState.value = (if (m == 12) y + 1 else y) to nm
                                })
                            }
                            OrbitMonthGrid(
                                year = monthState.value.first,
                                month = monthState.value.second,
                                selectedDay = draft.endParam.takeIf {
                                    dateFromEpochDay(it).year == monthState.value.first &&
                                        dateFromEpochDay(it).month.number == monthState.value.second
                                }?.let { dateFromEpochDay(it).day },
                                onSelectDay = { day ->
                                    draft = draft.copy(
                                        endType = RepeatEnd.ON_DATE,
                                        endParam = kotlinx.datetime.LocalDate(
                                            monthState.value.first,
                                            monthState.value.second,
                                            day,
                                        ).epochDay(),
                                    )
                                },
                            )
                        }
                    }
                }
                Spacer(Modifier.height(10.dp))
                OrbitChip("完成后按完成日推进", draft.fromDone, onClick = {
                    draft = draft.copy(fromDone = !draft.fromDone)
                })
            }
            Spacer(Modifier.height(16.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp), modifier = Modifier.fillMaxWidth()) {
                OrbitTonalButton(
                    "取消",
                    onClick = { if (!submitted) overlay.dismiss() },
                    modifier = Modifier.weight(1f),
                )
                OrbitPrimaryButton(
                    "确定",
                    onClick = {
                        if (submitted) return@OrbitPrimaryButton
                        submitted = true
                        onSave(draft.normalized())
                        overlay.dismiss()
                    },
                    modifier = Modifier.weight(1f),
                    enabled = !submitted,
                )
            }
        }
    }
}

private fun unitLabel(mode: Int): String = when (mode) {
    RepeatMode.DAILY -> "天"
    RepeatMode.WEEKLY -> "周"
    RepeatMode.MONTHLY -> "个月"
    RepeatMode.YEARLY -> "年"
    else -> "天"
}
