package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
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
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.isoDayNumber
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.DistributionSlice
import cn.wait.orbit.cmp.data.StatsCalc
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitStatTile
import cn.wait.orbit.cmp.ui.components.hexColor
import kotlinx.datetime.LocalDate
import top.yukonga.miuix.kmp.basic.Text

/** 统计仪表盘：5 概览 + 连续完成 + 年热力图 + 三组分布。 */
@Composable
fun StatsScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    val today = todayLocal()
    var year by remember { mutableStateOf(today.year) }
    val summary = remember(state.repo.data, year) {
        StatsCalc.aggregate(state.repo.tasks, state.repo.projects, year, today)
    }

    Column(modifier = Modifier.fillMaxSize()) {
        OrbitPageHeader(
            title = "统计",
            subtitle = "完成率 ${summary.completionRate}% · 共 ${summary.total} 项",
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 96.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "overview-1") {
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    OrbitStatTile("总任务", summary.total.toString(), Modifier.weight(1f))
                    OrbitStatTile("已完成", summary.done.toString(), Modifier.weight(1f))
                }
            }
            item(key = "overview-2") {
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    OrbitStatTile("未完成", summary.pending.toString(), Modifier.weight(1f))
                    OrbitStatTile("近 7 天完成", summary.doneLast7.toString(), Modifier.weight(1f))
                    OrbitStatTile("近 30 天完成", summary.doneLast30.toString(), Modifier.weight(1f))
                }
            }
            item(key = "streak") {
                OrbitCardBox {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        OrbitIcon(OrbitIconName.flame, hexColor("#F59E0B"), size = 28.dp)
                        Spacer(Modifier.width(12.dp))
                        Column(Modifier.weight(1f)) {
                            Text("连续完成", color = colors.secondaryText, fontSize = 12.sp)
                            Text(
                                "${summary.streak} 天　历史最长 ${summary.bestStreak} 天",
                                color = colors.titleText,
                                fontSize = 18.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                        Text(
                            if (summary.doneToday) "今天已完成" else "今天还没完成任何任务",
                            color = if (summary.doneToday) colors.success else colors.secondaryText,
                            fontSize = 12.sp,
                        )
                    }
                }
            }
            item(key = "heatmap") {
                OrbitCardBox {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("完成热力图", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                        Text("$year 年 · ${summary.heatmap.values.sum()} 个完成", color = colors.secondaryText, fontSize = 11.sp)
                    }
                    Spacer(Modifier.height(8.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        summary.availableYears.forEach { y ->
                            OrbitChip("$y", year == y, onClick = { if (y <= today.year) year = y })
                        }
                    }
                    Spacer(Modifier.height(8.dp))
                    OrbitHeatmap(year = year, counts = summary.heatmap)
                    Spacer(Modifier.height(8.dp))
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("少", color = colors.deactivatedText, fontSize = 10.sp)
                        Spacer(Modifier.width(4.dp))
                        listOf(0.12f, 0.28f, 0.5f, 0.72f, 1f).forEach { alpha ->
                            Box(
                                Modifier
                                    .size(9.dp)
                                    .clip(RoundedCornerShape(2.dp))
                                    .background(if (alpha == 0.12f) colors.divider else colors.accent.copy(alpha = alpha)),
                            )
                            Spacer(Modifier.width(2.dp))
                        }
                        Spacer(Modifier.width(4.dp))
                        Text("多", color = colors.deactivatedText, fontSize = 10.sp)
                    }
                }
            }
            item(key = "project-dist") {
                DistributionCard(
                    title = "项目分布",
                    slices = summary.projectDist,
                    emptyHint = "暂无任务",
                )
            }
            item(key = "priority-dist") {
                DistributionCard(
                    title = "优先级分布",
                    slices = summary.priorityDist.filter { it.value + it.done > 0 },
                    emptyHint = "暂无任务",
                )
            }
            item(key = "weekday-dist") {
                DistributionCard(
                    title = "星期分布",
                    slices = summary.weekdayDist,
                    emptyHint = "还没有完成记录",
                )
            }
        }
    }
}

/** 53 列 × 7 行年历热力图（Canvas 单次绘制，避免 371 个组合节点）。 */
@Composable
private fun OrbitHeatmap(year: Int, counts: Map<Int, Int>) {
    val colors = OrbitTheme.colors
    val start = LocalDate(year, 1, 1)
    val end = LocalDate(year, 12, 31)
    val totalDays = end.epochDay() - start.epochDay() + 1
    val offset = start.dayOfWeek.isoDayNumber - 1
    val weeks = (offset + totalDays + 6) / 7
    val max = counts.values.maxOrNull() ?: 0
    Canvas(
        modifier = Modifier
            .fillMaxWidth()
            .height(96.dp)
            .padding(top = 8.dp),
    ) {
        val gap = 2.dp.toPx()
        val cell = ((size.width - gap * (weeks - 1)) / weeks).coerceAtMost((size.height - gap * 6) / 7)
        val startY = (size.height - (cell * 7 + gap * 6)) / 2
        for (i in 0 until totalDays) {
            val col = (offset + i) / 7
            val row = (offset + i) % 7
            val day = start.epochDay() + i
            val count = counts[day] ?: 0
            val color = when {
                count == 0 -> colors.divider
                max <= 2 -> colors.accent.copy(alpha = 0.9f)
                count.toFloat() / max < 0.25f -> colors.accent.copy(alpha = 0.22f)
                count.toFloat() / max < 0.5f -> colors.accent.copy(alpha = 0.45f)
                count.toFloat() / max < 0.8f -> colors.accent.copy(alpha = 0.68f)
                else -> colors.accent.copy(alpha = 0.9f)
            }
            drawRoundRect(
                color = color,
                topLeft = Offset(col * (cell + gap), startY + row * (cell + gap)),
                size = Size(cell, cell),
                cornerRadius = CornerRadius(2.dp.toPx()),
            )
        }
    }
}

@Composable
private fun DistributionCard(title: String, slices: List<DistributionSlice>, emptyHint: String) {
    val colors = OrbitTheme.colors
    OrbitCardBox {
        Text(title, color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
        Spacer(Modifier.height(10.dp))
        val visible = slices.filter { it.value + it.done > 0 }
        if (visible.isEmpty()) {
            Text(emptyHint, color = colors.deactivatedText, fontSize = 12.sp)
            return@OrbitCardBox
        }
        val max = visible.maxOf { it.value + it.done }.coerceAtLeast(1)
        visible.forEach { slice ->
            val total = slice.value + slice.done
            Row(
                modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(slice.label, color = colors.bodyText, fontSize = 12.sp, modifier = Modifier.width(72.dp), maxLines = 1)
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .height(8.dp)
                        .clip(RoundedCornerShape(4.dp))
                        .background(colors.surfaceSecondary),
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth(total.toFloat() / max)
                            .height(8.dp),
                    ) {
                        if (slice.done > 0) {
                            Box(
                                Modifier
                                    .weight(slice.done.toFloat())
                                    .height(8.dp)
                                    .background(hexColor(slice.colorHex)),
                            )
                        }
                        if (slice.value > 0) {
                            Box(
                                Modifier
                                    .weight(slice.value.toFloat())
                                    .height(8.dp)
                                    .background(hexColor(slice.colorHex).copy(alpha = 0.25f)),
                            )
                        }
                    }
                }
                Spacer(Modifier.width(8.dp))
                Text(
                    "${slice.done} / $total",
                    color = colors.secondaryText,
                    fontSize = 11.sp,
                    modifier = Modifier.width(52.dp),
                )
            }
        }
    }
}
