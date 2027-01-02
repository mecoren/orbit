package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.epochDayOfMillis
import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.core.time.monthTitle
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.model.SavedFilter
import cn.wait.orbit.cmp.data.model.TaskFilterConditions
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.model.statusLabel
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.orbitBottomNavClearance
import cn.wait.orbit.cmp.ui.components.OrbitActionRow
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitDivider
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitMonthGrid
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.OrbitTextField
import cn.wait.orbit.cmp.ui.components.OrbitTextButton
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.ui.components.orbitClickable
import cn.wait.orbit.cmp.ui.components.orbitHoverFocusRing
import cn.wait.orbit.cmp.ui.components.orbitPressHighlight
import cn.wait.orbit.cmp.data.Priority
import cn.wait.orbit.cmp.ui.sheets.showConfirm
import top.yukonga.miuix.kmp.basic.Text
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage

/** 保存筛选器：列表（行内展开命中预览）+ 条件构建器（状态/优先级/项目/标签/截止/开关）。 */
@Composable
fun SavedFiltersScreen(state: OrbitAppState) {
    val today = todayLocal().epochDay()
    val filterCounts = remember(state.repo.tasksRevision, state.repo.projectsRevision, state.repo.savedFilters, today) {
        // 第四十六轮：条件倒排候选剪枝 + 精确校验，不再每个筛选器全表扫描。
        state.repo.savedFilters.associate { filter ->
            filter.id to state.repo.savedFilterCount(filter.conditions, today)
        }
    }

    val overlay = LocalOverlay.current
    val filters = state.repo.savedFilters
    var expandedId by remember { mutableStateOf<Long?>(null) }
    LaunchedEffect(Unit) {
        state.consumeSavedFilterDraft()?.let { draft ->
            showFilterEditor(state, overlay, null, draft)
        }
    }
    OrbitGlassHeaderPage(
        header = {
        OrbitPageHeader(
            title = "筛选器",
            subtitle = "${filters.size} 个已保存",
            onBack = { state.back() },
            actions = {
                OrbitIconButton(OrbitIconName.plus, "新建筛选器", onClick = { showFilterEditor(state, overlay, null) })
            },
        )
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = 16.dp,
                end = 16.dp,
                top = 56.dp + 16.dp,
                bottom = orbitBottomNavClearance(extra = 16.dp),
            ),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            if (filters.isEmpty()) {
                item {
                    OrbitEmptyState(
                        OrbitIconName.filter,
                        "还没有筛选器",
                        "把常用条件保存下来，一键回到同一批任务",
                        actionLabel = "新建筛选器",
                        onAction = { showFilterEditor(state, overlay, null) },
                    )
                }
            }
            filters.forEach { filter ->
                item(key = filter.id) {
                    OrbitCardBox(
                        padding = PaddingValues(14.dp),
                        onClick = { expandedId = if (expandedId == filter.id) null else filter.id },
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            OrbitIcon(OrbitIconName.filter, OrbitTheme.colors.accent, size = 18.dp)
                            Spacer(Modifier.width(10.dp))
                            Column(Modifier.weight(1f)) {
                                Text(filter.name, color = OrbitTheme.colors.bodyText, fontSize = 15.sp, fontWeight = FontWeight.Medium)
                                Text(
                                    conditionSummary(filter.conditions),
                                    color = OrbitTheme.colors.secondaryText,
                                    fontSize = 11.sp,
                                )
                            }
                            Text(
                                "${filterCounts[filter.id] ?: 0} 项",
                                color = OrbitTheme.colors.secondaryText,
                                fontSize = 12.sp,
                            )
                            OrbitIconButton(OrbitIconName.ellipsis, "筛选器操作", onClick = {
                                overlay.show {
                                    OrbitSheet(title = filter.name, onDismiss = overlay::dismiss) {
                                        OrbitActionRow(OrbitIconName.pencil, "编辑", onClick = {
                                            overlay.dismiss()
                                            showFilterEditor(state, overlay, filter)
                                        }, trailing = null)
                                        OrbitActionRow(OrbitIconName.layers2, "应用", onClick = {
                                            overlay.dismiss()
                                            state.openTaskList(TaskListSpec(title = filter.name, conditions = filter.conditions))
                                        }, trailing = null)
                                        OrbitDivider()
                                        OrbitActionRow(OrbitIconName.trash2, "删除", danger = true, onClick = {
                                            showConfirm(overlay, "删除筛选器", "确定删除「${filter.name}」？", "删除", true) {
                                                state.undoable("已删除筛选器「${filter.name}」") {
                                                    state.repo.deleteSavedFilter(filter.id)
                                                }
                                                overlay.dismiss()
                                            }
                                        }, trailing = null)
                                    }
                                }
                            }, size = 16.dp)
                        }
                        if (expandedId == filter.id) {
                            val matched = remember(filter.id, state.repo.tasksRevision, state.repo.projectsRevision, state.repo.savedFilters, today) {
                                state.repo.savedFilterTasks(filter.conditions, today)
                            }
                            OrbitDivider(Modifier.padding(top = 10.dp))
                            if (matched.isEmpty()) {
                                Text(
                                    "当前条件下没有匹配任务",
                                    color = OrbitTheme.colors.secondaryText,
                                    fontSize = 12.sp,
                                    modifier = Modifier.padding(top = 10.dp, bottom = 6.dp),
                                )
                            } else {
                            Text(
                                "共 ${matched.size} 项 · 预览前 ${minOf(20, matched.size)} 项",
                                color = OrbitTheme.colors.secondaryText,
                                fontSize = 11.sp,
                                modifier = Modifier.padding(top = 8.dp),
                            )
                            matched.take(20).forEach { task ->
                                val interaction = remember { MutableInteractionSource() }
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .orbitPressHighlight(interaction, OrbitShapes.small)
                                        .orbitHoverFocusRing(interaction, OrbitShapes.small)
                                        .orbitClickable(
                                            onClick = { state.openTask(task.id) },
                                            interactionSource = interaction,
                                        )
                                        .padding(vertical = 6.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    OrbitIcon(
                                        if (task.done) OrbitIconName.checkCircle2 else OrbitIconName.circle,
                                        if (task.done) OrbitTheme.colors.deactivatedText else OrbitTheme.colors.accent,
                                        size = 14.dp,
                                    )
                                    Spacer(Modifier.width(8.dp))
                                    Text(
                                        task.title,
                                        color = if (task.done) OrbitTheme.colors.deactivatedText else OrbitTheme.colors.bodyText,
                                        fontSize = 13.sp,
                                        maxLines = 1,
                                        modifier = Modifier.weight(1f),
                                    )
                                    if (task.done) {
                                        Text("已完成", color = OrbitTheme.colors.deactivatedText, fontSize = 10.sp)
                                    }
                                }
                            }
                            OrbitTextButton(
                                "查看全部 ${matched.size} 项",
                                onClick = {
                                    state.openTaskList(TaskListSpec(title = filter.name, conditions = filter.conditions))
                                },
                            )
                            }
                        }
                    }
                }
            }
        }
    }
}

fun conditionSummary(c: TaskFilterConditions): String {
    val parts = mutableListOf<String>()
    if (c.keyword.isNotBlank()) parts += "关键词「${c.keyword}」"
    if (c.statuses.isNotEmpty()) parts += c.statuses.joinToString("/") { statusLabel(it) }
    if (c.priorities.isNotEmpty()) parts += c.priorities.sortedDescending().joinToString("/") { "P$it" }
    if (c.priorityMin > 0) parts += if (c.priorityMin >= 5) "仅 P5" else "P${c.priorityMin} 及以上"
    if (c.projectIds.isNotEmpty()) parts += "${c.projectIds.size} 个项目"
    if (c.labelIds.isNotEmpty()) parts += "${c.labelIds.size} 个标签"
    if (c.favoriteOnly) parts += "收藏"
    if (c.myDayOnly) parts += "我的一天"
    if (c.dueOverdue) parts += "仅已逾期"
    c.hasOpenSubtask?.let { parts += if (it) "有未完成子任务" else "无未完成子任务" }
    c.hasReminder?.let { parts += if (it) "有提醒" else "无提醒" }
    c.hasAttachment?.let { parts += if (it) "有附件" else "无附件" }
    c.dueFromMs?.let { parts += "截止晚于 ${filterDateText(it)}" }
    c.dueUntilMs?.let { parts += "截止早于 ${filterDateText(it)}" }
    c.createdFromMs?.let { parts += "创建晚于 ${filterDateText(it)}" }
    c.doneFromMs?.let { parts += "完成晚于 ${filterDateText(it)}" }
    c.dueWithinDays?.let { days -> parts += if (days == 1) "截止今天" else "截止 $days 天内" }
    return parts.ifEmpty { listOf("所有任务") }.joinToString(" · ")
}

private fun filterDateText(millis: Long): String =
    dateFromEpochDay(epochDayOfMillis(millis)).toString()

/** 保存筛选器绝对日期维度（四个字段与 Flutter 同名同语义）。 */
private enum class FilterDateField(val label: String) {
    DUE_FROM("截止晚于"),
    DUE_UNTIL("截止早于"),
    CREATED_FROM("创建晚于"),
    DONE_FROM("完成晚于"),
}

private fun TaskFilterConditions.dateFor(field: FilterDateField): Long? = when (field) {
    FilterDateField.DUE_FROM -> dueFromMs
    FilterDateField.DUE_UNTIL -> dueUntilMs
    FilterDateField.CREATED_FROM -> createdFromMs
    FilterDateField.DONE_FROM -> doneFromMs
}

private fun TaskFilterConditions.withDate(field: FilterDateField, value: Long?): TaskFilterConditions =
    when (field) {
        FilterDateField.DUE_FROM -> copy(dueFromMs = value)
        FilterDateField.DUE_UNTIL -> copy(dueUntilMs = value)
        FilterDateField.CREATED_FROM -> copy(createdFromMs = value)
        FilterDateField.DONE_FROM -> copy(doneFromMs = value)
    }

private fun showFilterEditor(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
    existing: SavedFilter?,
    initialConditions: TaskFilterConditions? = null,
) {
    overlay.show {
        var name by remember { mutableStateOf(existing?.name ?: "") }
        var conditions by remember {
            mutableStateOf(existing?.conditions ?: initialConditions ?: TaskFilterConditions())
        }
        var pickerField by remember { mutableStateOf<FilterDateField?>(null) }
        var submitted by remember { mutableStateOf(false) }
        var pickerYear by remember { mutableStateOf(todayLocal().year) }
        var pickerMonth by remember { mutableStateOf(todayLocal().month.number) }
        var customDays by remember {
            val initial = existing?.conditions ?: initialConditions ?: conditions
            mutableStateOf(
                initial.dueWithinDays?.takeIf { it > 0 && it !in listOf(1, 7, 30) }?.toString() ?: "",
            )
        }
        OrbitSheet(title = if (existing == null) "新建筛选器" else "编辑筛选器", onDismiss = overlay::dismiss) {
            OrbitTextField(name, { name = it }, "筛选器名称（如：本周工作）")
            Spacer(Modifier.height(12.dp))
            Text("状态", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                TaskStatus.entries.forEach { status ->
                    OrbitChip(
                        statusLabel(status),
                        status in conditions.statuses,
                        onClick = {
                            conditions = conditions.copy(
                                statuses = if (status in conditions.statuses) conditions.statuses - status
                                else conditions.statuses + status,
                            )
                        },
                    )
                }
            }
            Spacer(Modifier.height(10.dp))
            Text("优先级下限", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            Row(modifier = Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                listOf(0 to "不限", 1 to "P1 及以上", 2 to "P2 及以上", 3 to "P3 及以上", 4 to "P4 及以上", 5 to "仅 P5")
                    .forEach { (min, label) ->
                        OrbitChip(
                            label,
                            conditions.priorityMin == min && conditions.priorities.isEmpty(),
                            onClick = {
                                conditions = conditions.copy(priorityMin = min, priorities = emptySet())
                            },
                            dotColor = if (min > 0) hexColor(Priority.color(min)) else null,
                        )
                    }
            }
            Spacer(Modifier.height(10.dp))
            Text("项目", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            Row(modifier = Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                state.repo.activeProjects.forEach { project ->
                    OrbitChip(
                        project.title,
                        project.id in conditions.projectIds,
                        onClick = {
                            conditions = conditions.copy(
                                projectIds = if (project.id in conditions.projectIds) conditions.projectIds - project.id
                                else conditions.projectIds + project.id,
                            )
                        },
                        dotColor = hexColor(project.hexColor),
                    )
                }
            }
            if (state.repo.labels.isNotEmpty()) {
                Spacer(Modifier.height(10.dp))
                Text("标签", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                Row(modifier = Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    state.repo.labels.forEach { label ->
                        OrbitChip(
                            label.title,
                            label.id in conditions.labelIds,
                            onClick = {
                                conditions = conditions.copy(
                                    labelIds = if (label.id in conditions.labelIds) conditions.labelIds - label.id
                                    else conditions.labelIds + label.id,
                                )
                            },
                            dotColor = hexColor(label.hexColor),
                        )
                    }
                }
            }
            Spacer(Modifier.height(10.dp))
            Text("截止", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                // 今天 = 半开区间 [today, today+1)，与 7/30 天窗口同口径（0 天恒无命中）。
                listOf(null to "不限", 1 to "今天", 7 to "7 天内", 30 to "30 天内").forEach { (days, label) ->
                    OrbitChip(label, conditions.dueWithinDays == days, onClick = {
                        customDays = if (days == null || days in listOf(1, 7, 30)) "" else days.toString()
                        conditions = conditions.copy(
                            dueWithinDays = days,
                            dueFromMs = null,
                            dueUntilMs = null,
                        )
                    })
                }
            }
            Spacer(Modifier.height(8.dp))
            OrbitTextField(
                value = customDays,
                onValueChange = { input ->
                    val digits = input.filter(Char::isDigit).take(4)
                    customDays = digits
                    val days = digits.toIntOrNull()?.takeIf { it > 0 }
                    conditions = conditions.copy(
                        dueWithinDays = days,
                        dueFromMs = null,
                        dueUntilMs = null,
                    )
                },
                placeholder = "自定义天数（如 14）",
                singleLine = true,
            )
            Spacer(Modifier.height(8.dp))
            Text("绝对日期", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            FilterDateField.entries.forEach { field ->
                val value = conditions.dateFor(field)
                Row(verticalAlignment = Alignment.CenterVertically) {
                    OrbitActionRow(
                        icon = OrbitIconName.calendar,
                        title = field.label,
                        onClick = {
                            pickerField = field
                            val base = value?.let { dateFromEpochDay(epochDayOfMillis(it)) } ?: todayLocal()
                            pickerYear = base.year
                            pickerMonth = base.month.number
                        },
                        trailing = value?.let { filterDateText(it) } ?: "选择",
                        modifier = Modifier.weight(1f),
                    )
                    if (value != null) {
                        OrbitIconButton(OrbitIconName.x, "清除${field.label}", onClick = {
                            conditions = conditions.withDate(field, null)
                        }, size = 14.dp)
                    }
                }
            }
            pickerField?.let { field ->
                Row(verticalAlignment = Alignment.CenterVertically) {
                    OrbitIconButton(OrbitIconName.chevronLeft, "上个月", onClick = {
                        if (pickerMonth == 1) {
                            pickerMonth = 12
                            pickerYear -= 1
                        } else {
                            pickerMonth -= 1
                        }
                    }, size = 16.dp)
                    Text(
                        monthTitle(pickerYear, pickerMonth),
                        color = OrbitTheme.colors.titleText,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.SemiBold,
                        textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                        modifier = Modifier.weight(1f),
                    )
                    OrbitIconButton(OrbitIconName.chevronRight, "下个月", onClick = {
                        if (pickerMonth == 12) {
                            pickerMonth = 1
                            pickerYear += 1
                        } else {
                            pickerMonth += 1
                        }
                    }, size = 16.dp)
                    OrbitIconButton(OrbitIconName.x, "关闭日期选择", onClick = { pickerField = null }, size = 14.dp)
                }
                OrbitMonthGrid(
                    year = pickerYear,
                    month = pickerMonth,
                    selectedDay =
                        conditions.dateFor(field)?.let { dateFromEpochDay(epochDayOfMillis(it)) }
                            ?.takeIf { it.year == pickerYear && it.month.number == pickerMonth }
                            ?.day,
                    onSelectDay = { day ->
                        val picked = kotlinx.datetime.LocalDate(pickerYear, pickerMonth, day).epochDay()
                        val next = conditions.withDate(field, epochDayStartMillis(picked))
                        conditions =
                            if (field == FilterDateField.DUE_FROM || field == FilterDateField.DUE_UNTIL) {
                                next.copy(dueWithinDays = null)
                            } else {
                                next
                            }
                        pickerField = null
                    },
                )
            }
            Spacer(Modifier.height(10.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OrbitChip("仅已逾期", conditions.dueOverdue, onClick = {
                    conditions = conditions.copy(dueOverdue = !conditions.dueOverdue)
                })
                OrbitChip("仅收藏", conditions.favoriteOnly, onClick = {
                    conditions = conditions.copy(favoriteOnly = !conditions.favoriteOnly)
                })
                OrbitChip("我的一天", conditions.myDayOnly, onClick = {
                    conditions = conditions.copy(myDayOnly = !conditions.myDayOnly)
                })
            }
            TriStateFilterRow("提醒", conditions.hasReminder) { value ->
                conditions = conditions.copy(hasReminder = value)
            }
            TriStateFilterRow("附件", conditions.hasAttachment) { value ->
                conditions = conditions.copy(hasAttachment = value)
            }
            TriStateFilterRow("未完成子任务", conditions.hasOpenSubtask) { value ->
                conditions = conditions.copy(hasOpenSubtask = value)
            }
            Spacer(Modifier.height(16.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                OrbitTonalButton(
                    "取消",
                    onClick = { if (!submitted) overlay.dismiss() },
                    modifier = Modifier.weight(1f),
                )
                OrbitPrimaryButton(
                    "保存",
                    onClick = {
                        if (submitted) return@OrbitPrimaryButton
                        submitted = true
                        if (existing == null) {
                            state.repo.createSavedFilter(name, conditions)
                        } else {
                            state.repo.updateSavedFilter(existing.id, name, conditions)
                        }
                        overlay.dismiss()
                    },
                    modifier = Modifier.weight(1f),
                    enabled = name.isNotBlank() && !submitted,
                )
            }
        }
    }
}

/** 三态筛选行（不限 / 仅有 / 仅无）：提醒、附件、未完成子任务共用。 */
@Composable
private fun TriStateFilterRow(
    label: String,
    value: Boolean?,
    onChange: (Boolean?) -> Unit,
) {
    Column(modifier = Modifier.padding(top = 10.dp)) {
        Text(label, color = OrbitTheme.colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
        Spacer(Modifier.height(6.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf(null to "不限", true to "仅有", false to "仅无").forEach { (option, text) ->
                OrbitChip(text, value == option, onClick = { onChange(option) })
            }
        }
    }
}
