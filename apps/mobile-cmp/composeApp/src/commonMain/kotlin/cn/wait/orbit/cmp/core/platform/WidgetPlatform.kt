package cn.wait.orbit.cmp.core.platform

import cn.wait.orbit.cmp.data.model.Task
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.serialization.Serializable

/** 小组件一行（Android RemoteViews 只读这几列）。 */
@Serializable
data class WidgetItem(
    val id: Long,
    val title: String,
    val priority: Int,
    val done: Boolean,
)

/** 小组件数据面（应用写、widget 进程读；不含任何加密内容以外的新信息）。 */
@Serializable
data class WidgetSnapshot(
    val updatedAt: Long,
    val count: Int,
    val items: List<WidgetItem>,
)

/** 小组件勾选队列项：广播先入队，应用回到前台时落库。 */
@Serializable
data class WidgetToggle(val taskId: Long, val done: Boolean)

/**
 * 桌面小组件 / 快捷磁贴端口。
 *
 * Android：SharedPreferences + AppWidgetManager（RemoteViews）；
 * 桌面 / iOS 无等价系统组件，空实现（不报错、不影响主路径）。
 */
expect object WidgetPlatform {
    fun refresh(snapshot: WidgetSnapshot)
    fun consumeToggles(): List<WidgetToggle>
    fun requestPinTile(): Boolean
}

/**
 * 勾选队列的落库时机：广播只能写系统偏好（进程可能未起、加密库拿不到主密码），
 * 因此 Activity.onResume 发出一次「回到前台」信号，由根装配消费队列并落库。
 */
object WidgetEvents {
    val resumptions = MutableStateFlow(0)

    fun notifyResume() {
        resumptions.value += 1
    }
}

/** 小组件快照构建（纯函数）：今日截止 + 逾期未完成，按优先级降序/截止升序/id 升序（对齐 core widget_api）。 */
object WidgetSnapshotBuilder {
    const val LIMIT = 5

    fun build(tasks: List<Task>, today: Int, now: Long = 0L): WidgetSnapshot {
        val due = tasks.asSequence()
            .filter { it.deletedAt == null && !it.done && it.dueDate != null && it.dueDate <= today }
            .sortedWith(
                compareByDescending<Task> { it.priority }
                    .thenBy { it.dueDate }
                    .thenBy { it.id },
            )
            .toList()
        return WidgetSnapshot(
            updatedAt = now,
            count = due.size,
            items = due.take(LIMIT).map {
                WidgetItem(id = it.id, title = it.title, priority = it.priority, done = it.done)
            },
        )
    }
}
