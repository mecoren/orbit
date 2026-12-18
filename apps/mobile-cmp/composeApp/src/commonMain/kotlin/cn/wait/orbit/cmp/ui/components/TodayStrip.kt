package cn.wait.orbit.cmp.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.CapacityLevel
import cn.wait.orbit.cmp.data.capacityHint
import cn.wait.orbit.cmp.data.capacityLevel
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.todayLoadMinutes
import top.yukonga.miuix.kmp.basic.Text

/**
 * 今日上下文条（对齐 Flutter TodayStrip / 桌面 today-strip）。
 *
 * 40dp 固定单行：今日已达成 N 项（成功色）+ 分隔线 + 今日已排/预算
 * （超载红、偏紧缺省色警告）+「每日容量」编辑入口。三空（无完成、无排程、
 * 未设预算）自隐藏，不占位。
 */
@Composable
fun TodayStrip(
    tasks: List<Task>,
    budgetMinutes: Int?,
    onTapBudget: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = OrbitTheme.colors
    val today = todayLocal().epochDay()
    val doneToday = tasks.count { it.done && it.doneAt == today }
    val load = todayLoadMinutes(tasks, today)
    if (doneToday == 0 && load == 0 && budgetMinutes == null) return

    val level = capacityLevel(load, budgetMinutes)
    val loadColor = when (level) {
        CapacityLevel.OVER -> colors.destructive
        CapacityLevel.TIGHT -> colors.warning
        else -> colors.titanium
    }
    Row(
        modifier = modifier
            .fillMaxWidth()
            .height(40.dp)
            .background(colors.surface.copy(alpha = 0.90f))
            .padding(horizontal = 16.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        OrbitIcon(OrbitIconName.checkCircle2, colors.success, size = 16.dp)
        Spacer(Modifier.width(4.dp))
        Text("今日已达成 ", color = colors.secondaryText, fontSize = 12.sp, maxLines = 1)
        Text(
            doneToday.toString(),
            color = if (doneToday > 0) colors.success else colors.secondaryText,
            fontSize = 12.sp,
            fontWeight = FontWeight.Bold,
        )
        Text(" 项", color = colors.secondaryText, fontSize = 12.sp, maxLines = 1)
        Spacer(Modifier.width(12.dp))
        Box(Modifier.width(1.dp).height(12.dp).background(colors.divider))
        Spacer(Modifier.width(12.dp))
        OrbitIcon(OrbitIconName.clock, loadColor, size = 16.dp)
        Spacer(Modifier.width(4.dp))
        Text(
            capacityHint(load, budgetMinutes),
            color = loadColor,
            fontSize = 12.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f, fill = false),
        )
        Spacer(Modifier.width(8.dp))
        Row(
            modifier = Modifier
                .clip(RoundedCornerShape(999.dp))
                .background(colors.tile)
                .clickable(onClick = onTapBudget)
                .padding(horizontal = 8.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("每日容量", color = colors.titanium, fontSize = 12.sp)
            Spacer(Modifier.width(4.dp))
            OrbitIcon(OrbitIconName.pencil, colors.titanium2, size = 12.dp)
        }
    }
}
