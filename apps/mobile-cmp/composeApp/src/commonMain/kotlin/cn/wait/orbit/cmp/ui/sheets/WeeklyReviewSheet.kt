package cn.wait.orbit.cmp.ui.sheets

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitMotion
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.theme.orbitTransition
import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.startOfWeek
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import top.yukonga.miuix.kmp.basic.Text

private enum class ReviewStep(val title: String, val description: String, val icon: OrbitIconName) {
    OVERDUE("逾期任务", "已过截止还没完成，顺延或决定去留", OrbitIconName.clock),
    UNDATED("无日期任务", "没有截止日容易被遗忘，给它们一个日期", OrbitIconName.calendar),
    STALLED("停滞任务", "超过 7 天没有动过，唤醒或直接跳过", OrbitIconName.flame),
}

/**
 * 周回顾三步向导（对齐 Flutter weekly_review_sheet）。
 *
 * 固定顺序：逾期 → 无日期 → 停滞；行内动作只顺延/排期/跳过（无完成、
 * 无改项目），「动一动」只刷新 updatedAt。处理过的任务从当前清单消失，
 * 最后一步返回后结束。projectId 非空时只看该项目（回顾中心入口）。
 */
@Composable
fun WeeklyReviewSheet(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
    projectId: Long? = null,
    onFinished: (() -> Unit)? = null,
) {
    val colors = OrbitTheme.colors
    val today = todayLocal().epochDay()
    val nextMonday = dateFromEpochDay(today).startOfWeek().toEpochDays().toInt() + 7
    // 第四十六轮：逾期/无日期/停滞倒排候选 + 精确校验；remember 按修订号键控，
    // 不再每次重组重新 filter 全量 activeTasks（旧 scoped 新列表还会让 remember 失效）。
    val buckets =
        remember(state.repo.tasksRevision, state.repo.projectsRevision, projectId, today) {
            state.repo.weeklyReview(today, projectId)
        }
    var step by remember { mutableStateOf(0) }
    var handled by remember { mutableStateOf(emptySet<Long>()) }

    fun rowsFor(target: ReviewStep): List<Task> {
        val source = when (target) {
            ReviewStep.OVERDUE -> buckets.overdue
            ReviewStep.UNDATED -> buckets.undated
            ReviewStep.STALLED -> buckets.stalled
        }
        return source.filter { it.id !in handled }
    }

    fun setDue(task: Task, targetDay: Int) {
        state.repo.setDue(task.id, targetDay, task.dueTime ?: (18 * 60))
        handled = handled + task.id
        state.showToast("已顺延：${task.title.take(12)}")
    }

    fun wake(task: Task) {
        state.repo.updateTask(task.id) { it }
        handled = handled + task.id
        state.showToast("已唤醒：${task.title.take(12)}")
    }

    val current = ReviewStep.entries[step]
    val rows = rowsFor(current)

    OrbitSheet(
        title = "周回顾 · ${current.title}",
        subtitle = "第 ${step + 1} / 3 步",
        onDismiss = overlay::dismiss,
    ) {
        // 第五十八轮：三步进度段颜色过渡（与命令面板 R50 / 月历 R51 / 矩阵行 R52 同源；
        // 减弱动效由 orbitTransition 直接落终态）。
        val colorSpec = orbitTransition<Color>(OrbitMotion.fast, OrbitMotion.standard)
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            ReviewStep.entries.forEachIndexed { index, _ ->
                val segmentColor by animateColorAsState(
                    targetValue = if (index <= step) colors.accent else colors.surfaceSecondary,
                    animationSpec = colorSpec,
                    label = "review-step-segment-$index",
                )
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .height(3.dp)
                        .clip(RoundedCornerShape(2.dp))
                        .background(segmentColor),
                )
            }
        }
        Spacer(Modifier.height(12.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            OrbitIcon(current.icon, colors.accent, size = 20.dp)
            Spacer(Modifier.width(8.dp))
            Text(current.description, color = colors.secondaryText, fontSize = 12.sp)
        }
        Spacer(Modifier.height(10.dp))
        if (rows.isEmpty()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(colors.surfaceSecondary)
                    .padding(horizontal = 12.dp, vertical = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OrbitIcon(OrbitIconName.checkCircle2, colors.success, size = 18.dp)
                Spacer(Modifier.width(8.dp))
                Text("${current.title}已处理完", color = colors.secondaryText, fontSize = 13.sp)
            }
        } else {
            rows.forEach { task ->
                Row(
                    modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        task.title,
                        color = colors.bodyText,
                        fontSize = 14.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                    Spacer(Modifier.width(8.dp))
                    when (current) {
                        ReviewStep.OVERDUE -> {
                            ActionChip("今天") { setDue(task, today) }
                            ActionChip("明天") { setDue(task, today + 1) }
                        }
                        ReviewStep.UNDATED -> {
                            ActionChip("今天") { setDue(task, today) }
                            ActionChip("明天") { setDue(task, today + 1) }
                            ActionChip("下周") { setDue(task, nextMonday) }
                        }
                        ReviewStep.STALLED -> {
                            ActionChip("动一动") { wake(task) }
                        }
                    }
                    ActionChip("跳过", muted = true) { handled = handled + task.id }
                }
            }
        }
        if (current == ReviewStep.OVERDUE && rows.isNotEmpty()) {
            Spacer(Modifier.height(10.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OrbitTonalButton("全部顺延到今天", onClick = {
                    rows.toList().forEach { setDue(it, today) }
                }, modifier = Modifier.weight(1f))
                OrbitTonalButton("全部顺延到明天", onClick = {
                    rows.toList().forEach { setDue(it, today + 1) }
                }, modifier = Modifier.weight(1f))
            }
        }
        Spacer(Modifier.height(16.dp))
        if (step < ReviewStep.entries.lastIndex) {
            OrbitPrimaryButton("下一步", onClick = { step += 1 }, modifier = Modifier.fillMaxWidth())
        } else {
            OrbitPrimaryButton(
                "完成回顾",
                onClick = {
                    onFinished?.invoke()
                    overlay.dismiss()
                    state.showToast("周回顾完成 · 已处理 ${handled.size} 项")
                },
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

@Composable
private fun ActionChip(label: String, muted: Boolean = false, onClick: () -> Unit) {
    val colors = OrbitTheme.colors
    val colorSpec = orbitTransition<Color>(OrbitMotion.fast, OrbitMotion.standard)
    val textColor by animateColorAsState(
        targetValue = if (muted) colors.secondaryText else colors.accent,
        animationSpec = colorSpec,
        label = "review-chip-text-$label",
    )
    val background by animateColorAsState(
        targetValue = if (muted) colors.surfaceSecondary else colors.accent.copy(alpha = 0.10f),
        animationSpec = colorSpec,
        label = "review-chip-bg-$label",
    )
    Text(
        label,
        color = textColor,
        fontSize = 12.sp,
        fontWeight = if (muted) FontWeight.Normal else FontWeight.Medium,
        modifier = Modifier
            .padding(start = 6.dp)
            .clip(RoundedCornerShape(8.dp))
            .background(background)
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 5.dp),
    )
}
