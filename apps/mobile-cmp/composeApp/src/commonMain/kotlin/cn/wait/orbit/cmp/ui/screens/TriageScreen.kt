package cn.wait.orbit.cmp.ui.screens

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
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.dueDateText
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.Priority
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.TaskRow
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.ui.sheets.showConfirm
import cn.wait.orbit.cmp.ui.sheets.showDatePicker
import cn.wait.orbit.cmp.ui.sheets.showPriorityPicker
import cn.wait.orbit.cmp.ui.sheets.showProjectPicker
import top.yukonga.miuix.kmp.basic.Text

/**
 * 收件箱分诊：一次一张卡处理「无项目、未完成」任务。
 * 每个动作都带撤销；跳过只在本次会话内生效。
 */
@Composable
fun TriageScreen(state: OrbitAppState) {
    val overlay = LocalOverlay.current
    val colors = OrbitTheme.colors
    var skipped by remember { mutableStateOf(emptySet<Long>()) }
    val inbox = remember(state.repo.data, skipped) {
        state.repo.activeTasks.filter { it.projectId == null && !it.done && it.id !in skipped }
            .sortedWith(compareByDescending<Task> { it.priority }.thenBy { it.dueDate ?: Int.MAX_VALUE })
    }
    val current = inbox.firstOrNull()
    val projectCount = state.repo.activeProjects.size

    Column(modifier = Modifier.fillMaxSize()) {
        OrbitPageHeader(
            title = "收件箱分诊",
            subtitle = if (current == null) "已清空" else "剩余 ${inbox.size} 项 · 归入项目 / 定优先级 / 改日期",
            onBack = { state.back() },
        )
        if (current == null) {
            OrbitEmptyState(
                icon = OrbitIconName.checkCircle2,
                title = "收件箱已清空",
                hint = "新任务会出现在这里，逐个归位即可",
                modifier = Modifier.padding(top = 32.dp),
            )
            return@Column
        }
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "card-${current.id}") {
                OrbitCardBox {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        OrbitIcon(OrbitIconName.inbox, colors.accent, size = 18.dp)
                        Spacer(Modifier.width(8.dp))
                        Text("待分诊", color = colors.secondaryText, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                        Spacer(Modifier.weight(1f))
                        Text(
                            "优先级 ${Priority.label(current.priority)}",
                            color = hexColor(Priority.color(current.priority)),
                            fontSize = 11.sp,
                        )
                    }
                    Spacer(Modifier.height(8.dp))
                    Text(current.title, color = colors.titleText, fontSize = 19.sp, fontWeight = FontWeight.SemiBold)
                    if (!current.description.isNullOrBlank()) {
                        Text(current.description, color = colors.secondaryText, fontSize = 13.sp, modifier = Modifier.padding(top = 4.dp))
                    }
                    Row(modifier = Modifier.padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                        OrbitIcon(OrbitIconName.calendar, colors.iconText, size = 14.dp)
                        Spacer(Modifier.width(4.dp))
                        Text(
                            dueDateText(current.dueDate, current.dueTime) ?: "无日期",
                            color = colors.secondaryText,
                            fontSize = 11.sp,
                        )
                        Spacer(Modifier.width(12.dp))
                        OrbitIcon(OrbitIconName.tag, colors.iconText, size = 14.dp)
                        Spacer(Modifier.width(4.dp))
                        Text("${current.labelIds.size} 个标签", color = colors.secondaryText, fontSize = 11.sp)
                    }
                }
            }
            item(key = "actions") {
                OrbitCardBox(padding = PaddingValues(12.dp)) {
                    Text("把它放到哪里？", color = colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                    Spacer(Modifier.height(8.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OrbitChip("归入项目", false, onClick = {
                            showProjectPicker(state, overlay, current.projectId) { pid ->
                                state.undoable("已归入项目") { state.repo.setProject(current.id, pid) }
                            }
                        })
                        OrbitChip("设优先级", false, onClick = {
                            showPriorityPicker(overlay, current.priority) { level ->
                                state.undoable("已设优先级") { state.repo.setPriority(current.id, level) }
                            }
                        })
                        OrbitChip("改日期", false, onClick = {
                            showDatePicker(overlay, current.dueDate, current.dueTime) { day, time ->
                                state.undoable("已改日期") { state.repo.setDue(current.id, day, time) }
                            }
                        })
                        if (current.dueDate != null) {
                            OrbitChip("清日期", false, onClick = {
                                state.undoable("已清除日期") { state.repo.setDue(current.id, null) }
                            })
                        }
                    }
                    Spacer(Modifier.height(8.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OrbitChip("跳过", false, onClick = { skipped = skipped + current.id })
                        OrbitChip("删除", false, onClick = {
                            showConfirm(overlay, "删除任务", "任务将移入回收站。", "删除", true) {
                                state.deleteTaskWithUndo(current.id)
                            }
                        }, dotColor = colors.destructive)
                    }
                    Spacer(Modifier.height(6.dp))
                    Text(
                        "项目共 $projectCount 个；归入项目后不会再出现在分诊队列。",
                        color = colors.deactivatedText,
                        fontSize = 10.sp,
                    )
                }
            }
            item(key = "remaining") {
                Column {
                    Text("队列概览", color = colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                    Spacer(Modifier.height(6.dp))
                    OrbitCardBox(padding = PaddingValues(vertical = 2.dp)) {
                        inbox.take(6).forEach { task ->
                            TaskRow(
                                task = task,
                                repo = state.repo,
                                onToggle = { state.completeTaskWithUndo(task.id) },
                                onOpen = { state.openTask(task.id) },
                                onLongPress = { state.openTask(task.id) },
                            )
                        }
                    }
                }
            }
            item(key = "all") {
                OrbitPrimaryButton(
                    "稍后继续处理",
                    onClick = { state.back() },
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }
    }
}
