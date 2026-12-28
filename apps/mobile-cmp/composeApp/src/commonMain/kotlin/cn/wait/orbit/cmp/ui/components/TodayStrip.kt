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
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.CapacityLevel
import cn.wait.orbit.cmp.data.TodaySummary
import cn.wait.orbit.cmp.data.capacityHint
import cn.wait.orbit.cmp.data.capacityLevel
import top.yukonga.miuix.kmp.basic.Text

/**
 * 今日上下文条（对齐 Flutter TodayStrip / 桌面 today-strip）。
 *
 * 40dp 固定单行：今日已达成 N 项（成功色）+ 分隔线 + 今日已排/预算
 * （超载红、偏紧缺省色警告）+「每日容量」编辑入口。三空（无完成、无排程、
 * 未设预算）自隐藏，不占位。摘要由仓库增量直方图 O(1) 提供，不再扫全表。
 */
@Composable
fun TodayStrip(
    summary: TodaySummary,
    budgetMinutes: Int?,
    onTapBudget: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = OrbitTheme.colors
    val doneToday = summary.doneToday
    val load = summary.loadMinutes
    if (doneToday == 0 && load == 0 && budgetMinutes == null) return

    val level = capacityLevel(load, budgetMinutes)
    val loadColor = when (level) {
        CapacityLevel.OVER -> colors.destructive
        CapacityLevel.TIGHT -> colors.warning
        else -> colors.secondaryText
    }
    Row(
        modifier = modifier
            .fillMaxWidth()
            .height(40.dp)
            .background(colors.surface)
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
                .clip(RoundedCornerShape(6.dp))
                .clickable(onClick = onTapBudget)
                .padding(horizontal = 4.dp, vertical = 2.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("每日容量", color = colors.secondaryText, fontSize = 11.sp)
            Spacer(Modifier.width(2.dp))
            OrbitIcon(OrbitIconName.pencil, colors.deactivatedText, size = 12.dp)
        }
    }
}
