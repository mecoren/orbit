package cn.wait.orbit.cmp

import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isAltPressed
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.type
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Window
import androidx.compose.ui.window.application
import androidx.compose.ui.window.rememberWindowState
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.navigation.AppShortcut
import cn.wait.orbit.cmp.navigation.ListKeyboardGuard
import cn.wait.orbit.cmp.navigation.PendingShortcuts
import cn.wait.orbit.cmp.navigation.TextInputFocusGuard
import cn.wait.orbit.cmp.navigation.yieldsToTextEditing
import kotlinx.coroutines.runBlocking

/**
 * 桌面快捷键映射：仅按下事件触发，Ctrl/Cmd 组合（与文本输入不冲突）。
 * - Ctrl/Cmd+N 新建任务；Ctrl/Cmd+F / K 全局搜索；Ctrl/Cmd+Shift+P 命令面板；Ctrl/Cmd+, 设置；
 * - Alt+Shift+O 应用内快速捕捉（OS 级全局热键需原生扩展，见 docs/PARITY §二）；
 * - Esc 不在预览阶段派发：改为窗口冒泡阶段兜底，焦点内的弹层（命令面板/输入法组合态）
 *   先消费自己那一层，只有无人处理时才转成全局返回，避免一次 Esc 连关两层弹层。
 */
private fun shortcutFor(event: KeyEvent): AppShortcut? {
    if (event.type != KeyEventType.KeyDown) return null
    val accel = event.isCtrlPressed || event.isMetaPressed
    return when {
        accel && event.isShiftPressed && event.key == Key.P -> AppShortcut.PALETTE
        accel && event.isShiftPressed && event.key == Key.Z -> AppShortcut.REDO
        accel && event.key == Key.Z -> AppShortcut.UNDO
        accel && event.key == Key.Y -> AppShortcut.REDO
        accel && event.key == Key.N -> AppShortcut.NEW_TASK
        accel && (event.key == Key.F || event.key == Key.K) -> AppShortcut.SEARCH
        accel && event.key == Key.Comma -> AppShortcut.SETTINGS
        event.isAltPressed && event.isShiftPressed && event.key == Key.O -> AppShortcut.NEW_TASK
        else -> null
    }
}

private fun isPlainEscape(event: KeyEvent): Boolean =
    event.type == KeyEventType.KeyDown &&
        event.key == Key.Escape &&
        !event.isCtrlPressed &&
        !event.isMetaPressed &&
        !event.isAltPressed

fun main() = application {
    Window(
        onCloseRequest = {
            // 关窗前把后台合批窗内的最后一次快照落盘，避免杀掉进程丢最后一批改动。
            OrbitRepository.active?.let { repo -> runBlocking { repo.flush() } }
            exitApplication()
        },
        state = rememberWindowState(size = DpSize(420.dp, 920.dp)),
        title = "循迹 Orbit",
        onPreviewKeyEvent = { event ->
            if (isPlainEscape(event) && ListKeyboardGuard.consumeEscape()) {
                // 列表多选态 Esc 先清选择并消费，不触发全局返回。
                true
            } else {
                val shortcut =
                    shortcutFor(event)?.takeUnless {
                        it.yieldsToTextEditing(TextInputFocusGuard.isEditingText())
                    }
                if (shortcut != null) PendingShortcuts.emit(shortcut)
                shortcut != null
            }
        },
        onKeyEvent = { event ->
            // 冒泡阶段兜底：焦点内弹层/输入法没有消费的 Esc 才转成全局返回（关一层或退栈）。
            if (isPlainEscape(event)) {
                PendingShortcuts.emit(AppShortcut.BACK)
                true
            } else {
                false
            }
        },
    ) {
        OrbitApp()
    }
}
