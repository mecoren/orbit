package cn.wait.orbit.cmp.ui.screens

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.gestures.detectTapGestures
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
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import top.yukonga.miuix.kmp.basic.PullToRefresh
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitMotion
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.theme.orbitTween
import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.isoDayNumber
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.DistributionSlice
import cn.wait.orbit.cmp.data.HeatmapGeometry
import cn.wait.orbit.cmp.data.StatsSummary
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitPageHeaderHeight
import cn.wait.orbit.cmp.ui.components.OrbitPullToRefreshTexts
import cn.wait.orbit.cmp.ui.components.OrbitReveal
import cn.wait.orbit.cmp.ui.components.OrbitSkeletonList
import cn.wait.orbit.cmp.ui.components.orbitBottomNavClearance
import cn.wait.orbit.cmp.ui.components.OrbitStatTile
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.ui.components.orbitClickable
import cn.wait.orbit.cmp.ui.components.orbitHoverFocusRing
import cn.wait.orbit.cmp.ui.components.orbitPressHighlight
import kotlinx.datetime.LocalDate
import top.yukonga.miuix.kmp.basic.Text
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage

/** 大数据集统计聚合移到工作线程；小数据集保持同步。 */
private const val LARGE_STATS_PROJECTION_THRESHOLD = 2_000

/** 统计投影结果 + 是否在途：在途期间界面显示骨架，不混用旧年份数据与新标题。 */
private data class StatsProjection(
    val summary: StatsSummary,
    val pending: Boolean,
)

@Composable
private fun rememberStatsSummary(
    state: OrbitAppState,
    year: Int,
    today: LocalDate,
): StatsProjection {
    val tasks = state.repo.activeTasks
    if (tasks.size < LARGE_STATS_PROJECTION_THRESHOLD) {
        val summary = remember(state.repo.tasksRevision, state.repo.projectsRevision, year) {
            state.repo.stats(year, today)
        }
        return remember(summary) { StatsProjection(summary, pending = false) }
    }
    val key = Triple(state.repo.tasksRevision, state.repo.projectsRevision, year)
    val initial = remember { state.repo.stats(year, today) }
    var summary by remember { mutableStateOf(initial) }
    var summaryKey by remember { mutableStateOf(key) }
    LaunchedEffect(key) {
        if (summaryKey == key) return@LaunchedEffect
        val next = withContext(Dispatchers.Default) { state.repo.stats(year, today) }
        summary = next
        summaryKey = key
    }
    return StatsProjection(summary, pending = summaryKey != key)
}

/** 统计仪表盘：5 概览 + 连续完成 + 年热力图 + 三组分布。 */
@Composable
fun StatsScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    val today = todayLocal()
    var year by remember { mutableStateOf(today.year) }
    var refreshing by remember { mutableStateOf(false) }
    val pullScope = rememberCoroutineScope()
    val projection = rememberStatsSummary(state, year, today)
    val summary = projection.summary
    val pending = projection.pending

    OrbitGlassHeaderPage(
        header = {
        OrbitPageHeader(
            title = "统计",
            subtitle = if (pending) "正在统计…" else "完成率 ${summary.completionRate}% · 共 ${summary.total} 项",
        )
        },
    ) {
        PullToRefresh(
            isRefreshing = refreshing,
            onRefresh = {
                refreshing = true
                pullScope.launch {
                    state.refreshData()
                    delay(300)
                    refreshing = false
                }
            },
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = OrbitPageHeaderHeight + 8.dp),
            color = colors.accent,
            refreshTexts = OrbitPullToRefreshTexts,
        ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = 16.dp,
                end = 16.dp,
                top = 56.dp + 8.dp,
                bottom = orbitBottomNavClearance(extra = 16.dp),
            ),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (pending) {
                item(key = "stats-loading-tiles") {
                    OrbitSkeletonList(rows = 4, modifier = Modifier.fillMaxWidth())
                }
                item(key = "stats-loading-body") {
                    OrbitSkeletonList(rows = 6, modifier = Modifier.fillMaxWidth())
                }
            } else if (summary.total == 0) {
                item(key = "empty") {
                    OrbitEmptyState(
                        icon = OrbitIconName.barChart3,
                        title = "暂无统计数据",
                        hint = "创建并完成任务后，这里会显示你的完成趋势",
                    )
                }
            } else {
            item(key = "overview-1") {
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    OrbitStatTile("总任务", summary.total.toString(), Modifier.weight(1f))
                    OrbitStatTile("已完成", summary.done.toString(), Modifier.weight(1f))
                    OrbitStatTile("未完成", summary.pending.toString(), Modifier.weight(1f))
                }
            }
            item(key = "overview-2") {
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    OrbitStatTile("近 7 天完成", summary.doneLast7.toString(), Modifier.weight(1f))
                    OrbitStatTile("近 30 天完成", summary.doneLast30.toString(), Modifier.weight(1f))
                }
            }
            item(key = "streak") {
                OrbitCardBox {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        OrbitIcon(OrbitIconName.flame, hexColor("#F59E0B"), size = 22.dp)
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
                    OrbitReveal {
                        OrbitHeatmap(
                            startDay = summary.heatmapStart,
                            endDay = summary.heatmapEnd,
                            counts = summary.heatmap,
                            availableYears = summary.availableYears,
                            year = year,
                            onYearChange = { if (it <= today.year) year = it },
                        )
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
                    title = "星期分布（已完成）",
                    slices = summary.weekdayDist,
                    emptyHint = "还没有完成记录",
                )
            }
            }
        }
        }
    }
}

/**
 * 年历完成热力图（对齐 Flutter `OrbitHeatmap` 口径）：
 * 12dp 格 + 2dp 隙、周一起始、顶部月份标签、左侧周一/周三/周五、右侧年份列、
 * 底部「少/多」图例；点选格子描边并在图例右侧显示「日期: N 个完成」。
 *
 * 当前年窗口是「今天往前 364 天」的滚动年（由 StatsCalc 给出 start/end），
 * 网格向前补位到周一；补位格与窗口内零值格同样渲染，窗口后不画。
 */
@Composable
private fun OrbitHeatmap(
    startDay: Int,
    endDay: Int,
    counts: Map<Int, Int>,
    availableYears: List<Int>,
    year: Int,
    onYearChange: (Int) -> Unit,
) {
    val colors = OrbitTheme.colors
    val measurer = rememberTextMeasurer()
    val density = LocalDensity.current
    val start = dateFromEpochDay(startDay)
    val gridStart = startDay - (start.dayOfWeek.isoDayNumber - 1)
    val totalDays = endDay - gridStart + 1
    val weeks = (totalDays + 6) / 7
    var picked by remember(startDay, endDay) { mutableStateOf<Int?>(null) }

    val cellDp = 12.dp
    val gapDp = 2.dp
    val labelHeight = 14.dp
    val gridWidth = (cellDp + gapDp) * weeks - gapDp
    val gridHeight = labelHeight + (cellDp + gapDp) * 7
    val labelStyle = TextStyle(fontSize = 10.sp, color = colors.secondaryText)
    val stepPx = with(density) { (cellDp + gapDp).toPx() }
    val labelPx = with(density) { labelHeight.toPx() }
    fun pickAt(
        pos: Offset,
        toggle: Boolean,
    ) {
        val day = HeatmapGeometry.dayAt(pos.x, pos.y, stepPx, labelPx, weeks, gridStart, endDay) ?: return
        picked = if (toggle && picked == day) null else day
    }

    Column {
        Row(verticalAlignment = Alignment.Top) {
            // 周几标签列：顶部让位月份行，只标 周一/周三/周五。
            Column(Modifier.width(28.dp)) {
                Spacer(Modifier.height(labelHeight))
                listOf("周一", "", "周三", "", "周五", "", "").forEach { label ->
                    Box(
                        modifier = Modifier.height(cellDp + gapDp).fillMaxWidth(),
                        contentAlignment = Alignment.CenterEnd,
                    ) {
                        if (label.isNotEmpty()) Text(label, color = colors.secondaryText, fontSize = 10.sp)
                    }
                }
            }
            Spacer(Modifier.width(6.dp))
            val scroll = rememberScrollState()
            // 与 Flutter 的 reverse 滚动同观感：默认停在最新一周（右侧）。
            LaunchedEffect(scroll.maxValue) { scroll.scrollTo(scroll.maxValue) }
            Box(
                modifier = Modifier
                    .weight(1f)
                    .horizontalScroll(scroll),
            ) {
                Canvas(
                    modifier = Modifier
                        .width(gridWidth)
                        .height(gridHeight)
                        .semantics { contentDescription = "完成热力图，点按或长按拖动选择日期" }
                        .pointerInput(startDay, endDay) {
                            detectTapGestures { pos -> pickAt(pos, toggle = true) }
                        }
                        .pointerInput(startDay, endDay, weeks) {
                            detectDragGesturesAfterLongPress(
                                onDragStart = { pos -> pickAt(pos, toggle = false) },
                                onDrag = { change, _ ->
                                    change.consume()
                                    pickAt(change.position, toggle = false)
                                },
                            )
                        },
                ) {
                    val gap = gapDp.toPx()
                    val cell = cellDp.toPx()
                    val step = cell + gap
                    val labelPx = labelHeight.toPx()
                    fun cellColor(count: Int): Color = when {
                        count <= 0 -> colors.surfaceSecondary
                        count >= 4 -> colors.accent.copy(alpha = 0.90f)
                        count == 3 -> colors.accent.copy(alpha = 0.68f)
                        count == 2 -> colors.accent.copy(alpha = 0.45f)
                        else -> colors.accent.copy(alpha = 0.22f)
                    }
                    // 月份标签：只在月份首次出现的那一列绘制。
                    for (week in 0 until weeks) {
                        val day = gridStart + week * 7
                        val date = dateFromEpochDay(day)
                        val previous = if (week == 0) null else dateFromEpochDay(day - 7)
                        if (previous == null || previous.month.number != date.month.number) {
                            drawText(
                                textMeasurer = measurer,
                                text = "${date.month.number}月",
                                style = labelStyle,
                                topLeft = Offset(week * step, 0f),
                            )
                        }
                    }
                    for (index in 0 until totalDays) {
                        val day = gridStart + index
                        val col = index / 7
                        val row = index % 7
                        val topLeft = Offset(col * step, labelPx + row * step)
                        drawRoundRect(
                            color = cellColor(counts[day] ?: 0),
                            topLeft = topLeft,
                            size = Size(cell, cell),
                            cornerRadius = CornerRadius(3.dp.toPx()),
                        )
                        if (picked == day) {
                            drawRoundRect(
                                color = colors.titleText,
                                topLeft = topLeft,
                                size = Size(cell, cell),
                                cornerRadius = CornerRadius(3.dp.toPx()),
                                style = Stroke(width = 1.dp.toPx()),
                            )
                        }
                    }
                }
            }
            // 年份列（与 Flutter 一致贴热力图右侧；选中实心强调色）。
            Column(
                modifier = Modifier.padding(start = 8.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                availableYears.forEach { y ->
                    val selected = y == year
                    val interaction = remember { MutableInteractionSource() }
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(6.dp))
                            .background(if (selected) colors.accent else Color.Transparent)
                            .orbitPressHighlight(interaction, RoundedCornerShape(6.dp))
                            .orbitHoverFocusRing(interaction, cornerRadius = 6.dp)
                            .orbitClickable(onClick = { onYearChange(y) }, interactionSource = interaction)
                            .padding(horizontal = 6.dp, vertical = 2.dp),
                    ) {
                        Text(
                            "$y",
                            color = if (selected) colors.onAccent else colors.secondaryText,
                            fontSize = 10.sp,
                        )
                    }
                }
            }
        }
        Spacer(Modifier.height(8.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("少", color = colors.deactivatedText, fontSize = 11.sp)
            Spacer(Modifier.width(4.dp))
            listOf(0, 1, 2, 3, 4).forEach { count ->
                Box(
                    Modifier
                        .size(cellDp)
                        .clip(RoundedCornerShape(3.dp))
                        .background(
                            when {
                                count == 0 -> colors.surfaceSecondary
                                count == 1 -> colors.accent.copy(alpha = 0.22f)
                                count == 2 -> colors.accent.copy(alpha = 0.45f)
                                count == 3 -> colors.accent.copy(alpha = 0.68f)
                                else -> colors.accent.copy(alpha = 0.90f)
                            },
                        ),
                )
                Spacer(Modifier.width(gapDp))
            }
            Spacer(Modifier.width(4.dp))
            Text("多", color = colors.deactivatedText, fontSize = 11.sp)
            picked?.let { day ->
                val date = dateFromEpochDay(day)
                val label =
                    "${date.year}-${date.month.number.toString().padStart(2, '0')}-${date.day.toString().padStart(2, '0')}: " +
                        "${counts[day] ?: 0} 个完成"
                Spacer(Modifier.width(8.dp))
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .semantics { contentDescription = "热力图选中 $label" },
                    contentAlignment = Alignment.CenterEnd,
                ) {
                    Text(
                        label,
                        color = colors.onAccent,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Medium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier
                            .clip(RoundedCornerShape(8.dp))
                            .background(colors.accent)
                            .padding(horizontal = 8.dp, vertical = 4.dp),
                    )
                }
            }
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
                val targetFraction = total.toFloat() / max
                val fraction by animateFloatAsState(
                    targetValue = targetFraction,
                    animationSpec = orbitTween(OrbitMotion.slow, OrbitMotion.standard),
                    label = "orbitDist-${slice.label}",
                )
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .height(6.dp)
                        .clip(RoundedCornerShape(3.dp))
                        .background(colors.surfaceSecondary),
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth(fraction)
                            .height(6.dp),
                    ) {
                        if (slice.done > 0) {
                            Box(
                                Modifier
                                    .weight(slice.done.toFloat())
                                    .height(6.dp)
                                    .background(hexColor(slice.colorHex)),
                            )
                        }
                        if (slice.value > 0) {
                            Box(
                                Modifier
                                    .weight(slice.value.toFloat())
                                    .height(6.dp)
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
