package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.EisenhowerQuadrant
import cn.wait.orbit.cmp.data.Priority
import cn.wait.orbit.cmp.data.groupEisenhower
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitCheckbox
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.orbitBottomNavClearance
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.ui.sheets.showTaskActions
import top.yukonga.miuix.kmp.basic.Text

/**
 * 四象限：重要 = 优先级 ≥ 高(3)，紧急 = 截止 ≤ 今天（含逾期）。
 * 2×2 卡片，颜色与 Flutter 象限口径一致（红/琥珀/蓝/绿）。
 */
@Composable
fun MatrixScreen(state: OrbitAppState) {
    val overlay = LocalOverlay.current
    val tasks = state.repo.activeTasks
    val grouped = remember(tasks) { groupEisenhower(tasks) }
    val open = remember(tasks) { tasks.count { !it.done } }
    Column(modifier = Modifier.fillMaxSize()) {
        OrbitPageHeader(
            title = "四象限",
            subtitle = "$open 项未完成 · 按重要/紧急自动分组",
            actions = {
                OrbitIconButton(OrbitIconName.ellipsis, "说明", onClick = {
                    overlay.show {
                        cn.wait.orbit.cmp.ui.components.OrbitSheet(title = "四象限规则", onDismiss = overlay::dismiss) {
                            Text(
                                "重要 = 优先级「高」及以上；紧急 = 截止日期在今天（含逾期）。已完成任务不进入象限。",
                                color = OrbitTheme.colors.secondaryText,
                                fontSize = 14.sp,
                            )
                        }
                    }
                })
            },
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = 16.dp,
                end = 16.dp,
                top = 8.dp,
                bottom = orbitBottomNavClearance(extra = 16.dp),
            ),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            val quadrants = EisenhowerQuadrant.entries
            for (row in quadrants.chunked(2)) {
                item(key = "row-${row.first().name}") {
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        row.forEach { quadrant ->
                            QuadrantCard(
                                state = state,
                                quadrant = quadrant,
                                tasks = grouped[quadrant].orEmpty(),
                                modifier = Modifier.weight(1f),
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun QuadrantCard(
    state: OrbitAppState,
    quadrant: EisenhowerQuadrant,
    tasks: List<Task>,
    modifier: Modifier = Modifier,
) {
    val colors = OrbitTheme.colors
    val overlay = LocalOverlay.current
    val accent = hexColor(quadrant.accentHex)
    OrbitCardBox(modifier = modifier.heightIn(min = 220.dp), padding = PaddingValues(12.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.width(3.dp).heightIn(min = 14.dp).clip(CircleShape).background(accent))
            Spacer(Modifier.width(6.dp))
            Text(
                quadrant.label,
                color = colors.titleText,
                fontSize = 13.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 2,
                modifier = Modifier.weight(1f),
            )
            Text(tasks.size.toString(), color = accent, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
        }
        Spacer(Modifier.padding(top = 6.dp))
        if (tasks.isEmpty()) {
            Text(
                "没有任务",
                color = colors.deactivatedText,
                fontSize = 11.sp,
                modifier = Modifier.padding(vertical = 12.dp),
            )
        } else {
            // 象限内独立滚动：第 5 项起不再被 “+N” 折叠，四象限高度仍保持稳定。
            LazyColumn(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 280.dp),
            ) {
                items(tasks, key = { it.id }) { task ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(OrbitShapesSmall)
                            .clickable { state.openTask(task.id) }
                            .padding(vertical = 2.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        OrbitCheckbox(
                            checked = false,
                            onClick = { state.completeTaskWithUndo(task.id) },
                            priority = task.priority,
                        )
                        Text(
                            task.title,
                            color = colors.bodyText,
                            fontSize = 12.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
            }
        }
    }
}

private val OrbitShapesSmall = androidx.compose.foundation.shape.RoundedCornerShape(8.dp)
