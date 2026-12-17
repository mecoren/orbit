package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.platform.isDebugBuild
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.data.DevSeedClearResult
import cn.wait.orbit.cmp.data.DevSeedCounts
import cn.wait.orbit.cmp.data.DevSeedResult
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.OrbitSettingsCard
import cn.wait.orbit.cmp.ui.components.OrbitSettingsDesc
import cn.wait.orbit.cmp.ui.components.OrbitSettingsDivider
import cn.wait.orbit.cmp.ui.components.OrbitSettingsNote
import cn.wait.orbit.cmp.ui.components.OrbitSettingsRow
import cn.wait.orbit.cmp.ui.components.OrbitSettingsTitle
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import cn.wait.orbit.cmp.ui.sheets.showConfirm
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import top.yukonga.miuix.kmp.basic.Text

/**
 * 测试数据页（仅调试构建可见，对齐 Flutter test_data_page.dart）。
 *
 * 三档规模 300/1200/5000；生成与清除各走两步确认（每步 3 秒冷静期）；
 * 示例数据标题带「【示例】」前缀、uuid 以 `dev-seed-` 开头，可整批清除，
 * 手工数据不受影响。非调试构建只渲染「不可用」说明。
 */
@Composable
fun TestDataScreen(state: OrbitAppState) {
    val overlay = LocalOverlay.current
    val colors = OrbitTheme.colors
    val scope = rememberCoroutineScope()
    val debug = remember { isDebugBuild() }
    val scales = listOf(300, 1200, 5000)
    var taskCount by remember { mutableIntStateOf(1200) }
    var busy by remember { mutableStateOf<String?>(null) }
    var seeded by remember { mutableStateOf<DevSeedResult?>(null) }
    var cleared by remember { mutableStateOf<DevSeedClearResult?>(null) }

    fun confirmTwice(action: String, destructive: Boolean, onConfirmed: () -> Unit) {
        val isSeed = action == "seed"
        val n = taskCount
        showConfirm(
            overlay,
            if (isSeed) "生成示例数据（第 1 步 / 共 2 步）" else "清除示例数据（第 1 步 / 共 2 步）",
            if (isSeed) {
                "将写入约 ${formatCount(n)} 条示例任务，以及按固定比例派生的子任务、提醒、评论、标签关联与任务关联；生成前会先清掉上一批示例数据，手工数据不受影响。"
            } else {
                "将删除库中 uuid 以 dev-seed- 开头的全部示例行（项目、标签、任务、子任务、提醒、评论、关联），手工数据不受影响。"
            },
            "继续",
            destructive = false,
            holdSeconds = 3,
        ) {
            showConfirm(
                overlay,
                if (isSeed) "再次确认生成（第 2 步 / 共 2 步）" else "再次确认清除（第 2 步 / 共 2 步）",
                if (isSeed) {
                    "再确认一次：本次会先删掉上一批示例数据，再写入 ${formatCount(n)} 条任务；写入后可在本页用「清除示例」撤销。"
                } else {
                    "再确认一次：删除是物理删除、不可撤销，确认后需重新生成才能恢复示例数据。"
                },
                if (isSeed) "确认生成" else "确认清除",
                destructive = destructive,
                holdSeconds = 3,
            ) {
                onConfirmed()
            }
        }
    }

    fun seed() {
        if (busy != null) return
        val n = taskCount
        confirmTwice("seed", destructive = false) {
            busy = "seed"
            scope.launch {
                val outcome = withContext(Dispatchers.Default) {
                    runCatching { state.repo.devSeedDemoData(n) }
                }
                busy = null
                outcome.onSuccess { result ->
                    seeded = result
                    cleared = null
                    state.showToast("已写入 ${formatCount(result.created.total)} 行示例数据（用时 ${result.elapsedMs} ms）")
                }.onFailure {
                    state.showToast("生成测试数据失败：${it.message ?: "未知错误"}")
                }
            }
        }
    }

    fun clear() {
        if (busy != null) return
        confirmTwice("clear", destructive = true) {
            busy = "clear"
            scope.launch {
                val outcome = withContext(Dispatchers.Default) {
                    runCatching { state.repo.devSeedClear() }
                }
                busy = null
                outcome.onSuccess { result ->
                    cleared = result
                    seeded = null
                    state.showToast("已清除 ${formatCount(result.removed.total)} 行示例数据（用时 ${result.elapsedMs} ms）")
                }.onFailure {
                    state.showToast("清除测试数据失败：${it.message ?: "未知错误"}")
                }
            }
        }
    }

    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(title = "测试数据", onBack = { state.back() })
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = 56.dp + 16.dp, bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (!debug) {
                item(key = "unavailable") {
                    Column {
                        OrbitSettingsTitle("测试数据")
                        OrbitSettingsCard {
                            Text(
                                "当前不是开发构建，测试数据功能不可用。",
                                color = colors.secondaryText,
                                fontSize = 13.sp,
                                modifier = Modifier.padding(16.dp),
                            )
                        }
                    }
                }
                return@LazyColumn
            }
            item(key = "scale") {
                Column {
                    OrbitSettingsTitle("生成规模")
                    OrbitSettingsCard {
                        OrbitSettingsDesc(
                            "一键写入覆盖各读通道的示例项目 / 标签 / 任务 / 子任务 / 提醒 / 评论 / 关联。子任务等按固定比例派生；日期档覆盖已完成、逾期、今天到期、未来 30 天与无日期。",
                        )
                        Spacer(Modifier.height(12.dp))
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            scales.forEach { n ->
                                if (taskCount == n) {
                                    OrbitPrimaryButton(
                                        "${formatCount(n)} 条任务",
                                        onClick = { taskCount = n },
                                        modifier = Modifier.weight(1f),
                                        enabled = busy == null,
                                    )
                                } else {
                                    OrbitTonalButton(
                                        "${formatCount(n)} 条任务",
                                        onClick = { taskCount = n },
                                        modifier = Modifier.weight(1f),
                                        enabled = busy == null,
                                    )
                                }
                            }
                        }
                        Spacer(Modifier.height(16.dp))
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            OrbitPrimaryButton(
                                if (busy == "seed") "生成中…" else "一键生成",
                                onClick = { seed() },
                                modifier = Modifier.weight(1f),
                                enabled = busy == null,
                            )
                            OrbitTonalButton(
                                if (busy == "clear") "清除中…" else "清除示例",
                                onClick = { clear() },
                                modifier = Modifier.weight(1f),
                                enabled = busy == null,
                                danger = true,
                            )
                        }
                        Spacer(Modifier.height(12.dp))
                        OrbitSettingsNote(
                            "生成与清除都需要连续确认两次（第 1 步说明范围，第 2 步再次确认），每步确认钮有 3 秒冷静期；示例数据可随时整批清除，与手工数据互不影响。",
                        )
                    }
                }
            }
            seeded?.let { result ->
                item(key = "seeded") {
                    Column {
                        OrbitSettingsTitle("生成结果")
                        OrbitSettingsCard {
                            ResultHeader(
                                title = "已写入 ${formatCount(result.created.total)} 行",
                                subtitle = "用时 ${result.elapsedMs} ms" +
                                    if (result.cleared.total > 0) "，先清掉上一批 ${formatCount(result.cleared.total)} 行" else "",
                            )
                            ResultRows(result.created)
                        }
                    }
                }
            }
            cleared?.let { result ->
                item(key = "cleared") {
                    Column {
                        OrbitSettingsTitle("清理结果")
                        OrbitSettingsCard {
                            ResultHeader(
                                title = "已清除 ${formatCount(result.removed.total)} 行",
                                subtitle = "用时 ${result.elapsedMs} ms；手工数据不受影响",
                            )
                            ResultRows(result.removed)
                        }
                    }
                }
            }
            item(key = "footnote") {
                Text(
                    "示例数据的标题带「【示例】」前缀、uuid 以 dev-seed- 开头，便于与手工数据区分；生产构建不显示本页。",
                    color = colors.secondaryText,
                    fontSize = 12.sp,
                    lineHeight = 18.sp,
                    modifier = Modifier.padding(horizontal = 16.dp),
                )
            }
        }
    }
}

@Composable
private fun ResultHeader(title: String, subtitle: String) {
    val colors = OrbitTheme.colors
    Column(modifier = Modifier.fillMaxWidth().padding(start = 16.dp, top = 12.dp, end = 16.dp, bottom = 4.dp)) {
        Text(title, color = colors.bodyText, fontSize = 13.sp)
        Spacer(Modifier.height(4.dp))
        Text(subtitle, color = colors.secondaryText, fontSize = 11.sp)
    }
}

@Composable
private fun ResultRows(counts: DevSeedCounts) {
    val rows = listOf(
        "项目" to counts.projects,
        "标签" to counts.labels,
        "任务（含回收站）" to counts.tasks,
        "子任务" to counts.subtasks,
        "提醒" to counts.reminders,
        "评论" to counts.comments,
        "标签关联" to counts.taskLabels,
        "任务关联" to counts.taskRelations,
    ).filter { it.second > 0 }
    rows.forEachIndexed { index, (label, value) ->
        if (index > 0) OrbitSettingsDivider()
        OrbitSettingsRow(title = label, value = formatCount(value))
    }
}

private fun formatCount(n: Int): String {
    val s = n.toString()
    val sb = StringBuilder()
    for (i in s.indices) {
        if (i > 0 && (s.length - i) % 3 == 0) sb.append(',')
        sb.append(s[i])
    }
    return sb.toString()
}
