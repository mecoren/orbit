package cn.wait.orbit.cmp.ui.sheets

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.TextInputPolicy
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.OrbitActionRow
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.OrbitTextField
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import top.yukonga.miuix.kmp.basic.Text

/**
 * 添加任务关联（对齐 Flutter `_RelationSearchSheet`）：
 * 关键词提交搜索，排除当前任务与已有关联，最多 20 条；点行即建边并关闭。
 */
fun showRelationPicker(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
    taskId: Long,
) {
    overlay.show {
        val colors = OrbitTheme.colors
        var keyword by remember { mutableStateOf("") }
        var results by remember { mutableStateOf<List<Task>>(emptyList()) }
        var searched by remember { mutableStateOf(false) }
        var submitted by remember { mutableStateOf(false) }
        val focus = remember { FocusRequester() }
        val linkedIds =
            remember(state.repo.tasksRevision) {
                state.repo
                    .relationsOf(taskId)
                    .map { it.otherTaskId }
                    .toSet()
            }
        LaunchedEffect(Unit) { focus.requestFocus() }

        fun runSearch() {
            if (submitted) return
            val q = keyword.trim()
            if (q.isEmpty()) {
                results = emptyList()
                searched = false
                return
            }
            results =
                state.repo
                    .search(q)
                    .tasks
                    .filter { it.id != taskId && it.id !in linkedIds && !it.inTrash }
                    .take(20)
            searched = true
        }

        OrbitSheet(title = "添加关联", subtitle = "输入关键词后点搜索（排除本任务与已关联）", onDismiss = overlay::dismiss) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OrbitTextField(
                    keyword,
                    {
                        keyword = it
                        // 改词即清空旧结果，避免把上一关键词的候选误当成当前命中。
                        results = emptyList()
                        searched = false
                    },
                    "搜索任务标题…",
                    modifier =
                        Modifier
                            .weight(1f)
                            .onPreviewKeyEvent { event ->
                                val submitKey =
                                    event.type == KeyEventType.KeyDown &&
                                        (event.key == Key.Enter || event.key == Key.NumPadEnter)
                                if (TextInputPolicy.isSubmitShortcut(event.isCtrlPressed || event.isMetaPressed, submitKey)) {
                                    runSearch()
                                    true
                                } else {
                                    false
                                }
                            },
                    focusRequester = focus,
                )
                OrbitTonalButton("搜索", onClick = { runSearch() })
            }
            Spacer(Modifier.height(8.dp))
            when {
                !searched -> Text("还没有搜索", color = colors.deactivatedText, fontSize = 12.sp)
                results.isEmpty() -> Text("没有匹配任务", color = colors.deactivatedText, fontSize = 12.sp)
                else ->
                    results.forEach { task ->
                        OrbitActionRow(
                            icon = OrbitIconName.checkCircle2,
                            title = task.title,
                            subtitle = state.repo.project(task.projectId)?.title,
                            onClick = {
                                if (!submitted) {
                                    submitted = true
                                    if (state.repo.addRelation(taskId, task.id)) {
                                        state.showToast("已添加关联")
                                    } else {
                                        state.showToast("该任务已关联")
                                    }
                                    overlay.dismiss()
                                }
                            },
                        )
                    }
            }
        }
    }
}
