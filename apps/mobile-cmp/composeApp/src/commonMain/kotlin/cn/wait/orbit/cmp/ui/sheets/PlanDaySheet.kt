package cn.wait.orbit.cmp.ui.sheets

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitDimens
import cn.wait.orbit.cmp.core.theme.OrbitMyDayAmber
import cn.wait.orbit.cmp.core.theme.OrbitOverdueRed
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.nowLocalDateTime
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.PlanSlot
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.OrbitActionRow
import cn.wait.orbit.cmp.ui.components.OrbitCheckbox
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.ui.components.OrbitOptionList
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.OrbitTextButton
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import cn.wait.orbit.cmp.ui.components.OrbitDivider
import kotlinx.datetime.LocalDateTime
import top.yukonga.miuix.kmp.basic.Text

private val TIME_OPTIONS = (0..1410 step 30).toList()
private val GRANULARITY_OPTIONS = listOf(5, 10, 15, 30, 60)
private val DEFAULT_TASK_OPTIONS = listOf(15, 30, 45, 60, 90, 120)

private fun hhmm(minute: Int): String =
    "${(minute / 60).toString().padStart(2, '0')}:${(minute % 60).toString().padStart(2, '0')}"

/** 存量非档位值补进选项，避免当前值在列表里找不到（对齐 Flutter 选档口径）。 */
private fun optionsWithCurrent(base: List<Int>, current: Int): List<Int> =
    (base + current).distinct().sorted()

/**
 * 「规划今天」排程预览弹层（F3 / ADR 0013，对齐 Flutter plan_day_sheet）。
 *
 * 只读预览 + 勾选应用：槽位行可逐条取消；应用写 `myDayDate + startDate +
 * startTime`（不改 dueDate），prev 快照进轻提示撤销钮。预览 `now` 在打开时
 * 固定（[nowOverride] 仅测试注入），作息保存后重开弹层按新偏好重算。
 */
@Composable
fun PlanDaySheet(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
    nowOverride: LocalDateTime? = null,
) {
    val colors = OrbitTheme.colors
    val repo = state.repo
    val now = remember { nowOverride ?: nowLocalDateTime() }
    val plan = remember(repo.data, now) { repo.dayPlanPreview(now = now) }
    var selected by remember(plan.slots.map { it.taskId }) {
        mutableStateOf(plan.slots.map { it.taskId }.toSet())
    }
    var applied by remember { mutableStateOf(false) }

    OrbitSheet(
        title = "规划今天",
        subtitle = "剩余可排 ${plan.capacityMinutes} 分钟 · 候选 ${plan.loadMinutes} 分钟",
        onDismiss = overlay::dismiss,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            OrbitTextButton("排程作息", onClick = {
                overlay.show { PlanPrefsSheet(state, overlay, nowOverride) }
            })
            Spacer(Modifier.weight(1f))
            Text("只读预览 · 勾选后应用", color = colors.deactivatedText, fontSize = 11.sp)
        }
        Spacer(Modifier.height(OrbitDimens.space8))

        if (plan.overloaded) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(OrbitShapes.small)
                    .background(OrbitMyDayAmber.copy(alpha = 0.12f))
                    .padding(OrbitDimens.space8),
            ) {
                Text(
                    "候选总量超出今日剩余容量 ${plan.loadMinutes - plan.capacityMinutes} 分钟，建议把低优先级项移到明天",
                    color = OrbitMyDayAmber,
                    fontSize = 12.sp,
                )
            }
            Spacer(Modifier.height(OrbitDimens.space8))
        }

        if (plan.slots.isEmpty() && plan.unscheduled.isEmpty()) {
            OrbitEmptyState(
                icon = OrbitIconName.calendarCheck,
                title = "没有可规划的任务",
                hint = "给任务设置截止、加入我的一天或填写预计时长后给出建议",
            )
        } else {
            plan.slots.forEach { slot ->
                PlanSlotRow(
                    slot = slot,
                    checked = slot.taskId in selected,
                    onToggle = {
                        applied = false
                        selected = if (slot.taskId in selected) {
                            selected - slot.taskId
                        } else {
                            selected + slot.taskId
                        }
                    },
                )
            }
            if (plan.unscheduled.isNotEmpty()) {
                Spacer(Modifier.height(OrbitDimens.space12))
                Text(
                    "未排入（${plan.unscheduled.size}）",
                    color = colors.secondaryText,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                )
                Spacer(Modifier.height(OrbitDimens.space6))
                plan.unscheduled.forEach { item ->
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            item.title,
                            color = colors.secondaryText,
                            fontSize = 13.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                        Text(item.reason, color = colors.secondaryText, fontSize = 11.sp)
                    }
                }
            }
            if (plan.slots.isNotEmpty()) {
                Spacer(Modifier.height(OrbitDimens.space12))
                OrbitPrimaryButton(
                    text = if (applied) "已应用" else "应用到 ${selected.size} 条任务",
                    enabled = selected.isNotEmpty() && !applied,
                    modifier = Modifier.fillMaxWidth(),
                    onClick = {
                        if (applied) return@OrbitPrimaryButton
                        val result = repo.applyDayPlan(plan, selected)
                        if (result.applied.isNotEmpty()) {
                            applied = true
                            state.showToast(
                                "已应用 ${result.applied.size} 条排程",
                                actionLabel = "撤销",
                            ) {
                                repo.undoDayPlan(result.applied)
                            }
                        }
                    },
                )
            }
        }
    }
}

@Composable
private fun PlanSlotRow(slot: PlanSlot, checked: Boolean, onToggle: () -> Unit) {
    val colors = OrbitTheme.colors
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(OrbitShapes.small)
            .background(colors.surfaceSecondary)
            .clickable(onClick = onToggle)
            .padding(horizontal = OrbitDimens.space12, vertical = OrbitDimens.space4),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        OrbitCheckbox(checked = checked, onClick = onToggle)
        Text(
            "${hhmm(slot.startMinute)} – ${hhmm(slot.endMinute)}",
            color = colors.secondaryText,
            fontSize = 12.sp,
            modifier = Modifier.width(96.dp),
        )
        Text(
            slot.title,
            color = colors.titleText,
            fontSize = 14.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        Spacer(Modifier.width(OrbitDimens.space8))
        Text(
            slot.reason,
            color = if (slot.reason.startsWith("已逾期")) OrbitOverdueRed else colors.secondaryText,
            fontSize = 11.sp,
        )
    }
    Spacer(Modifier.height(6.dp))
}

/**
 * 「排程作息」编辑弹层（F3 阶段三，对齐 Flutter plan_prefs_sheet）。
 *
 * 七项逐项选档：工作开始/结束、午休开始/结束、排程粒度、无时长兜底、
 * 逾期是否纳入。点行就地展开选项列表（不叠第二层弹层）；保存走
 * [OrbitRepository.setDayPlanPrefs] 钳制并回显存后生效值。
 */
@Composable
fun PlanPrefsSheet(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
    nowOverride: LocalDateTime? = null,
) {
    var draft by remember { mutableStateOf(state.repo.dayPlanPrefs()) }
    var expanded by remember { mutableStateOf<String?>(null) }
    var submitted by remember { mutableStateOf(false) }

    // 层栈：排程作息压在「规划今天」之上，收层即回到下方仍保活的规划面板。
    fun backToPlan() {
        if (submitted) return
        submitted = true
        overlay.dismiss()
    }

    OrbitSheet(
        title = "排程作息",
        subtitle = "保存在本机（不参与云同步）；越界值保存时自动回落默认",
        onDismiss = { if (!submitted) overlay.dismiss() },
    ) {
        PrefRow("工作开始", hhmm(draft.workStartMinute)) {
            expanded = if (expanded == "ws") null else "ws"
        }
        if (expanded == "ws") {
            OptionPicker(optionsWithCurrent(TIME_OPTIONS, draft.workStartMinute), draft.workStartMinute, ::hhmm) { value ->
                draft = draft.copy(workStartMinute = value)
                expanded = null
            }
        }
        PrefRow("工作结束", hhmm(draft.workEndMinute)) {
            expanded = if (expanded == "we") null else "we"
        }
        if (expanded == "we") {
            OptionPicker(optionsWithCurrent(TIME_OPTIONS, draft.workEndMinute), draft.workEndMinute, ::hhmm) { value ->
                draft = draft.copy(workEndMinute = value)
                expanded = null
            }
        }
        PrefRow("午休开始", hhmm(draft.lunchStartMinute)) {
            expanded = if (expanded == "ls") null else "ls"
        }
        if (expanded == "ls") {
            OptionPicker(optionsWithCurrent(TIME_OPTIONS, draft.lunchStartMinute), draft.lunchStartMinute, ::hhmm) { value ->
                draft = draft.copy(lunchStartMinute = value)
                expanded = null
            }
        }
        PrefRow("午休结束", hhmm(draft.lunchEndMinute)) {
            expanded = if (expanded == "le") null else "le"
        }
        if (expanded == "le") {
            OptionPicker(optionsWithCurrent(TIME_OPTIONS, draft.lunchEndMinute), draft.lunchEndMinute, ::hhmm) { value ->
                draft = draft.copy(lunchEndMinute = value)
                expanded = null
            }
        }
        PrefRow("排程粒度", "${draft.granularityMinutes} 分钟") {
            expanded = if (expanded == "gran") null else "gran"
        }
        if (expanded == "gran") {
            OptionPicker(
                optionsWithCurrent(GRANULARITY_OPTIONS, draft.granularityMinutes),
                draft.granularityMinutes,
                label = { "${it} 分钟" },
                onPick = { value ->
                    draft = draft.copy(granularityMinutes = value)
                    expanded = null
                },
            )
        }
        PrefRow("无时长兜底", "${draft.defaultTaskMinutes} 分钟") {
            expanded = if (expanded == "default") null else "default"
        }
        if (expanded == "default") {
            OptionPicker(
                optionsWithCurrent(DEFAULT_TASK_OPTIONS, draft.defaultTaskMinutes),
                draft.defaultTaskMinutes,
                label = { "${it} 分钟" },
                onPick = { value ->
                    draft = draft.copy(defaultTaskMinutes = value)
                    expanded = null
                },
            )
        }
        PrefRow(
            label = if (draft.includeOverdue) "逾期任务：纳入排程" else "逾期任务：不排程",
            value = "点击切换",
        ) {
            draft = draft.copy(includeOverdue = !draft.includeOverdue)
        }
        OrbitDivider()
        Spacer(Modifier.height(OrbitDimens.space12))
        Row(horizontalArrangement = Arrangement.spacedBy(OrbitDimens.space12)) {
            OrbitTonalButton(
                "取消",
                onClick = ::backToPlan,
                modifier = Modifier.weight(1f),
                enabled = !submitted,
            )
            OrbitPrimaryButton(
                "保存作息",
                modifier = Modifier.weight(1f),
                enabled = !submitted,
                onClick = {
                    if (submitted) return@OrbitPrimaryButton
                    state.repo.setDayPlanPrefs(draft)
                    backToPlan()
                },
            )
        }
    }
}

@Composable
private fun PrefRow(
    label: String,
    value: String,
    onClick: () -> Unit,
) {
    OrbitActionRow(
        icon = OrbitIconName.clock,
        title = label,
        trailing = value,
        onClick = onClick,
    )
}

@Composable
private fun OptionPicker(
    options: List<Int>,
    current: Int,
    label: (Int) -> String,
    onPick: (Int) -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(OrbitShapes.small)
            .background(OrbitTheme.colors.surfaceSecondary)
            .heightIn(max = 240.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = OrbitDimens.space4),
    ) {
        OrbitOptionList(options.map { label(it) to (it == current) }) { index ->
            onPick(options[index])
        }
    }
}
