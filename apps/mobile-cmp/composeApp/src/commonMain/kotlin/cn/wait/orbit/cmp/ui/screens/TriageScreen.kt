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
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.Priority
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.OrbitTextButton
import cn.wait.orbit.cmp.ui.components.TaskRow
import cn.wait.orbit.cmp.ui.components.orbitBottomNavClearance
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.ui.sheets.showConfirm
import cn.wait.orbit.cmp.ui.sheets.showDatePicker
import cn.wait.orbit.cmp.ui.sheets.showPriorityPicker
import cn.wait.orbit.cmp.ui.sheets.showProjectPicker
import top.yukonga.miuix.kmp.basic.Text
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage

/** 分诊撤销快照：整库快照 + 四项计数 + 跳过集合（对齐 Flutter 历史栈）。 */
private data class TriageSnapshot(
    val data: OrbitData,
    val moved: Int,
    val scheduled: Int,
    val skipped: Int,
    val deleted: Int,
    val skippedIds: Set<Long>,
)

/**
 * 收件箱分诊：一次一张卡处理「无项目、未完成」任务。
 * 每个动作都带撤销（页头历史栈逐步回退）；跳过只在本次会话内生效。
 */
@Composable
fun TriageScreen(state: OrbitAppState) {
    val overlay = LocalOverlay.current
    val colors = OrbitTheme.colors
    val today = remember { todayLocal() }
    var skippedIds by remember { mutableStateOf(emptySet<Long>()) }
    var moved by remember { mutableStateOf(0) }
    var scheduled by remember { mutableStateOf(0) }
    var skippedCount by remember { mutableStateOf(0) }
    var deleted by remember { mutableStateOf(0) }
    var history by remember { mutableStateOf(emptyList<TriageSnapshot>()) }
    val inbox = remember(state.repo.tasksRevision, state.repo.projectsRevision, skippedIds) {
        state.repo.activeTasks.filter { it.projectId == null && !it.done && it.id !in skippedIds }
            .sortedWith(compareByDescending<Task> { it.priority }.thenBy { it.dueDate ?: Int.MAX_VALUE })
    }
    val current = inbox.firstOrNull()
    val projectCount = state.repo.activeProjects.size

    /** 记录动作前快照（整库 + 计数），供页头「撤销」逐步回退。 */
    fun record(block: () -> Unit) {
        history = history + TriageSnapshot(state.repo.data, moved, scheduled, skippedCount, deleted, skippedIds)
        block()
    }

    fun undoLast() {
        val last = history.lastOrNull() ?: return
        history = history.dropLast(1)
        state.repo.restore(last.data)
        state.clearEditHistory()
        moved = last.moved
        scheduled = last.scheduled
        skippedCount = last.skipped
        deleted = last.deleted
        skippedIds = last.skippedIds
    }

    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(
            title = "收件箱分诊",
            subtitle = if (current == null) "已清空" else "剩余 ${inbox.size} 项 · 归入项目 / 定优先级 / 改日期",
            onBack = { state.back() },
            actions = {
            if (history.isNotEmpty()) {
            OrbitTextButton("撤销", onClick = { undoLast() })
            }
            },
            )
        },
    ) {
        Column(modifier = Modifier.fillMaxSize().padding(top = 56.dp)) {
        if (current == null) {
            OrbitEmptyState(
                icon = OrbitIconName.checkCircle2,
                title = "收件箱已清空",
                hint = if (moved + scheduled + skippedCount + deleted == 0) {
                    "新任务会出现在这里，逐个归位即可"
                } else {
                    "已分诊 ${moved + scheduled} · 跳过 $skippedCount" +
                        if (deleted > 0) " · 删除 $deleted" else ""
                },
                modifier = Modifier.padding(top = 32.dp),
            )
            return@Column
        }
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = 16.dp,
                end = 16.dp,
                top = 16.dp,
                bottom = orbitBottomNavClearance(extra = 16.dp),
            ),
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
                        OrbitChip("今天", false, onClick = {
                            val target = cn.wait.orbit.cmp.data.RescheduleDue.target(
                                current.dueDate,
                                current.dueTime,
                                today.epochDay(),
                            ) ?: return@OrbitChip
                            record {
                                scheduled++
                                state.undoable("已排到今天") {
                                    state.repo.setDue(current.id, target.first, target.second)
                                }
                            }
                        })
                        OrbitChip("明天", false, onClick = {
                            val target = cn.wait.orbit.cmp.data.RescheduleDue.target(
                                current.dueDate,
                                current.dueTime,
                                today.epochDay() + 1,
                            ) ?: return@OrbitChip
                            record {
                                scheduled++
                                state.undoable("已排到明天") {
                                    state.repo.setDue(current.id, target.first, target.second)
                                }
                            }
                        })
                        OrbitChip("归入项目", false, onClick = {
                            showProjectPicker(state, overlay, current.projectId) { pid ->
                                record {
                                    moved++
                                    state.undoable("已归入项目") { state.repo.setProject(current.id, pid) }
                                }
                            }
                        })
                        OrbitChip("设优先级", false, onClick = {
                            showPriorityPicker(overlay, current.priority) { level ->
                                record {
                                    state.undoable("已设优先级") { state.repo.setPriority(current.id, level) }
                                }
                            }
                        })
                    }
                    Spacer(Modifier.height(8.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OrbitChip("改日期", false, onClick = {
                            showDatePicker(
                                overlay,
                                current.dueDate,
                                current.dueTime,
                                holidays = state.repo.data.holidays,
                            ) { day, time ->
                                record {
                                    if (day != null) scheduled++
                                    state.undoable("已改日期") { state.repo.setDue(current.id, day, time) }
                                }
                            }
                        })
                        if (current.dueDate != null) {
                            OrbitChip("清日期", false, onClick = {
                                record {
                                    state.undoable("已清除日期") { state.repo.setDue(current.id, null) }
                                }
                            })
                        }
                        OrbitChip("跳过", false, onClick = {
                            record {
                                skippedCount++
                                skippedIds = skippedIds + current.id
                            }
                        })
                        OrbitChip("删除", false, onClick = {
                            showConfirm(overlay, "删除任务", "「${current.title}」将移入回收站，可在回收站恢复。", "删除", true) {
                                record {
                                    deleted++
                                    state.deleteTaskWithUndo(current.id)
                                }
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
}
