package cn.wait.orbit.cmp.ui.sheets

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitDimens
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.monthDayText
import cn.wait.orbit.cmp.data.CsvImportJob
import cn.wait.orbit.cmp.data.CsvImportPreview
import cn.wait.orbit.cmp.data.CsvImportRunner
import cn.wait.orbit.cmp.data.ImportPhase
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import top.yukonga.miuix.kmp.basic.LinearProgressIndicator
import top.yukonga.miuix.kmp.basic.ProgressIndicatorDefaults
import top.yukonga.miuix.kmp.basic.Text

/**
 * CSV / ICS 导入预览弹层（对齐 Flutter 设置页导入卡）。
 *
 * 预览只读：显示前 N 行映射结果与全量「待导入/跳过」统计；确认后启动
 * 后台导入任务（解析/映射/分批落库都在 Default 线程），弹层内显示进度条
 * 与「取消导入」；取消保留已提交批次（与 Flutter Rust job 口径一致）。
 */
@Composable
fun CsvImportPreviewSheet(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
    content: String,
    preview: CsvImportPreview,
    fileName: String?,
    byteSize: Int? = null,
) {
    val colors = OrbitTheme.colors
    val stats = preview.stats
    val scope = rememberCoroutineScope()
    var job by remember { mutableStateOf<CsvImportJob?>(null) }
    var cancelling by remember { mutableStateOf(false) }

    fun close() {
        job?.cancel()
        overlay.dismiss()
    }

    OrbitSheet(
        title = "导入预览",
        subtitle = "${preview.preset.label}${fileName?.let { " · $it" } ?: ""}",
        onDismiss = ::close,
    ) {
        val status = job?.status
        if (status?.running == true) {
            Text(
                if (status.phase == ImportPhase.PARSING) {
                    "正在解析文件… ${(status.fraction * 100).toInt()}%"
                } else {
                    "正在导入 ${status.processed}/${status.total}（已导入 ${status.imported} 项）"
                },
                color = colors.titleText,
                fontSize = 14.sp,
            )
            Spacer(Modifier.height(OrbitDimens.space8))
            LinearProgressIndicator(
                modifier = Modifier.fillMaxWidth(),
                progress = status.fraction,
                height = 4.dp,
                colors = ProgressIndicatorDefaults.progressIndicatorColors(
                    foregroundColor = colors.accent,
                    backgroundColor = colors.divider,
                ),
            )
            Spacer(Modifier.height(OrbitDimens.space16))
            OrbitTonalButton(
                if (cancelling) "正在取消…" else "取消导入",
                enabled = !cancelling,
                modifier = Modifier.fillMaxWidth(),
                onClick = {
                    cancelling = true
                    job?.cancel()
                },
            )
            return@OrbitSheet
        }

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
            OrbitTonalButton("取消", onClick = ::close, modifier = Modifier.weight(1f))
            OrbitPrimaryButton(
                "导入 ${stats.success} 项",
                enabled = stats.success > 0,
                modifier = Modifier.weight(1f),
                onClick = {
                    if (job?.status?.running == true) return@OrbitPrimaryButton
                    cancelling = false
                    job = CsvImportRunner.start(
                        repo = state.repo,
                        content = content,
                        preset = preview.preset,
                        scope = scope,
                        byteSize = byteSize,
                    ) { done ->
                        when (done.phase) {
                            ImportPhase.DONE -> {
                                val message = buildString {
                                    append("已导入 ${done.imported} 项")
                                    if (done.skipped > 0) append("，跳过 ${done.skipped} 项")
                                }
                                state.showToast(message)
                                overlay.dismiss()
                            }
                            ImportPhase.CANCELLED -> {
                                state.showToast("已取消导入：已导入 ${done.imported} 项")
                                overlay.dismiss()
                            }
                            ImportPhase.FAILED ->
                                state.showToast("导入失败：${done.error ?: "格式错误"}")
                            else -> Unit
                        }
                    }
                },
            )
        }
    }
}
