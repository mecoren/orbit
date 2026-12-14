package cn.wait.orbit.cmp

import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Window
import androidx.compose.ui.window.application
import androidx.compose.ui.window.rememberWindowState
import cn.wait.orbit.cmp.data.OrbitRepository
import kotlinx.coroutines.runBlocking

fun main() = application {
    Window(
        onCloseRequest = {
            // 关窗前把后台合批窗内的最后一次快照落盘，避免杀掉进程丢最后一批改动。
            OrbitRepository.active?.let { repo -> runBlocking { repo.flush() } }
            exitApplication()
        },
        state = rememberWindowState(size = DpSize(420.dp, 920.dp)),
        title = "循迹 Orbit",
    ) {
        OrbitApp()
    }
}
