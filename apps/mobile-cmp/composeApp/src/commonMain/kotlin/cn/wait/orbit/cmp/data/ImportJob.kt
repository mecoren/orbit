package cn.wait.orbit.cmp.data

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/** 导入阶段（进度条文案按此切换）。 */
enum class ImportPhase { PARSING, IMPORTING, DONE, CANCELLED, FAILED }

data class ImportStatus(
    val phase: ImportPhase,
    val processed: Int = 0,
    val total: Int = 0,
    val imported: Int = 0,
    val skipped: Int = 0,
    val error: String? = null,
) {
    val fraction: Float
        get() = if (total > 0) (processed.toFloat() / total).coerceIn(0f, 1f) else 0f

    val running: Boolean get() = phase == ImportPhase.PARSING || phase == ImportPhase.IMPORTING
}

/**
 * 导入任务（对齐 Flutter 设置页的 csvImportJob 轮询体验）。
 *
 * 解析/映射/分批落库全在 `Dispatchers.Default`；UI 只读 [status]。
 * [cancel] 是协作式取消：解析阶段每 8K 字符退出（不落库），导入阶段在
 * 批次边界退出（已提交批次保留），与 Flutter Rust job 的行边界口径一致。
 */
class CsvImportJob internal constructor() {
    var status: ImportStatus by mutableStateOf(ImportStatus(ImportPhase.PARSING))
        private set

    private var coroutine: Job? = null
    private var cancelRequested = false

    internal fun attach(job: Job) {
        coroutine = job
    }

    internal fun update(block: (ImportStatus) -> ImportStatus) {
        status = block(status)
    }

    internal fun isCancelled(): Boolean = cancelRequested || coroutine?.isCancelled == true

    fun cancel() {
        cancelRequested = true
    }
}

object CsvImportRunner {
    /**
     * 启动导入任务；[onFinished] 在后台线程回调最终状态（调用方负责
     * 收尾弹层/轻提示）。[byteSize] 已知时跳过整串重新编码测大小。
     */
    fun start(
        repo: OrbitRepository,
        content: String,
        preset: CsvImportPreset,
        scope: CoroutineScope,
        byteSize: Int? = null,
        onFinished: (ImportStatus) -> Unit = {},
    ): CsvImportJob {
        val job = CsvImportJob()
        job.attach(
            scope.launch(Dispatchers.Default) {
                try {
                    val rows = mapCsvRows(
                        content = content,
                        preset = preset,
                        byteSize = byteSize,
                        onProgress = { processed, total ->
                            job.update {
                                it.copy(phase = ImportPhase.PARSING, processed = processed, total = total)
                            }
                        },
                        isCancelled = job::isCancelled,
                    )
                    job.update {
                        it.copy(phase = ImportPhase.IMPORTING, processed = 0, total = rows.size)
                    }
                    val stats = repo.importCsvRowsIncremental(
                        rows = rows,
                        isCancelled = job::isCancelled,
                        onProgress = { processed, imported, skipped ->
                            job.update {
                                it.copy(processed = processed, imported = imported, skipped = skipped)
                            }
                        },
                    )
                    job.update {
                        it.copy(
                            phase = if (stats.cancelled) ImportPhase.CANCELLED else ImportPhase.DONE,
                            processed = if (stats.cancelled) it.processed else it.total.coerceAtLeast(it.processed),
                            imported = stats.success,
                            skipped = stats.skipped,
                        )
                    }
                } catch (e: ImportCancelledException) {
                    job.update { it.copy(phase = ImportPhase.CANCELLED) }
                } catch (e: Throwable) {
                    job.update { it.copy(phase = ImportPhase.FAILED, error = e.message ?: "导入失败") }
                }
                onFinished(job.status)
            },
        )
        return job
    }
}
