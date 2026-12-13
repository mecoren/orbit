package cn.wait.orbit.cmp.navigation

import cn.wait.orbit.cmp.data.model.TaskListSpec

/** 页面清单：所有页面都是不可变对象，作为每页签名参与栈管理。 */
sealed interface Screen {
    data object Today : Screen
    data object Sidebar : Screen
    data object Calendar : Screen
    data object Matrix : Screen
    data object Stats : Screen
    data object Search : Screen
    data object Trash : Screen
    data object Settings : Screen
    data object Appearance : Screen
    data object Labels : Screen
    data object Templates : Screen
    data object NavModules : Screen
    data object About : Screen
    data object NotificationHistory : Screen
    data object SavedFilters : Screen
    data object Triage : Screen
    data object SyncSettings : Screen
    data object SyncConflicts : Screen
    data object Backup : Screen
    data class TaskList(val spec: TaskListSpec) : Screen
    data class Detail(val taskId: Long) : Screen
    data class ProjectEdit(val projectId: Long?) : Screen
    data class YearOverview(val year: Int) : Screen
    data class ReviewCenter(val projectId: Long? = null) : Screen
}

/** 通知点击等外部入口：待消费的任务 id（由 Activity 写入）。 */
object PendingNavigation {
    var taskId: Long? = null

    /** 通知动作：complete / snooze（由通知按钮写入，解锁后消费）。 */
    var pendingAction: String? = null
    var pendingReminderId: Long? = null
}

/** 全局快速添加的默认语境（由当前页面推导）。 */
data class QuickAddDefaults(
    val dueDate: Int? = null,
    val projectId: Long? = null,
    val myDay: Boolean = false,
)
