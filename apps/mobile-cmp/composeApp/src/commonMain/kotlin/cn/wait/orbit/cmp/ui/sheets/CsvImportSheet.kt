package cn.wait.orbit.cmp.ui.sheets

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitDimens
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.monthDayText
import cn.wait.orbit.cmp.data.CsvImportPreview
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import top.yukonga.miuix.kmp.basic.Text

/**
 * CSV / ICS 导入预览弹层（对齐 Flutter 设置页导入卡）。
 *
 * 预览只读：显示前 N 行映射结果与全量「待导入/跳过」统计；确认后整批追加入库，
 * 项目/标签按标题自动创建。跳过行原因随统计回显，不阻断其他行。
 */
@Composable
fun CsvImportPreviewSheet(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
    content: String,
    preview: CsvImportPreview,
    fileName: String?,
) {
    val colors = OrbitTheme.colors
    val stats = preview.stats

    OrbitSheet(
        title = "导入预览",
        subtitle = "${preview.preset.label}${fileName?.let { " · $it" } ?: ""}",
        onDismiss = overlay::dismiss,
    ) {
        Text(
            "待导入 ${stats.success} 项 · 跳过 ${stats.skipped} 项",
            color = colors.bodyText,
            fontSize = 14.sp,
        )
        Spacer(Modifier.height(OrbitDimens.space8))
        if (preview.rows.isEmpty()) {
            Text("没有可导入的行", color = colors.secondaryText, fontSize = 12.sp)
        } else {
            preview.rows.forEach { row ->
                Row(
                    modifier = Modifier.fillMaxWidth().height(36.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        if (row.skipReason != null) "第 ${row.sourceLine} 行" else row.title,
                        color = if (row.skipReason != null) colors.deactivatedText else colors.titleText,
                        fontSize = 13.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                    Text(
                        row.skipReason ?: buildList {
                            row.projectTitle?.let(::add)
                            row.dueDate?.let { add(dateFromEpochDay(it).monthDayText()) }
                        }.joinToString(" · "),
                        color = colors.secondaryText,
                        fontSize = 11.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            if (stats.success > preview.rows.size) {
                Text(
                    "…其余 ${stats.success - preview.rows.size} 项未预览",
                    color = colors.deactivatedText,
                    fontSize = 11.sp,
                )
            }
        }
        if (stats.notes.isNotEmpty()) {
            Spacer(Modifier.height(OrbitDimens.space8))
            stats.notes.take(3).forEach { note ->
                Text(note, color = colors.deactivatedText, fontSize = 11.sp)
            }
        }
        Spacer(Modifier.height(OrbitDimens.space16))
        Row(horizontalArrangement = Arrangement.spacedBy(OrbitDimens.space12)) {
            OrbitTonalButton("取消", onClick = overlay::dismiss, modifier = Modifier.weight(1f))
            OrbitPrimaryButton(
                "导入 ${stats.success} 项",
                enabled = stats.success > 0,
                modifier = Modifier.weight(1f),
                onClick = {
                    val result = state.repo.importCsvPreset(content, preview.preset)
                    val message = buildString {
                        append("已导入 ${result.success} 项")
                        if (result.skipped > 0) append("，跳过 ${result.skipped} 项")
                    }
                    state.showToast(message)
                    overlay.dismiss()
                },
            )
        }
    }
}
