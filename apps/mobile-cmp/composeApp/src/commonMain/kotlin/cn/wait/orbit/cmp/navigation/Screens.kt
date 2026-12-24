package cn.wait.orbit.cmp.navigation

import cn.wait.orbit.cmp.data.model.TaskListSpec
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/** 页面清单：所有页面都是不可变对象，作为每页签名参与栈管理。 */
sealed interface Screen {
    data object Today : Screen
    data object Sidebar : Screen
    data object Calendar : Screen
    data object Matrix : Screen
    data object Stats : Screen
    data object Search : Screen
    data object Trash : Screen
    data object Logbook : Screen
    data object Settings : Screen
    data object Appearance : Screen
    data object Labels : Screen
    data object Templates : Screen
    data object NavModules : Screen
    data object QuickActions : Screen
    data object Diagnostics : Screen
    data object StorageCleanup : Screen
    data object About : Screen
    data object Changelog : Screen
    data class ChangelogDetail(val version: String) : Screen
    data object OssComponents : Screen
    data class OssDetail(val name: String) : Screen
    data object Licenses : Screen
    data class LicenseDetail(val spdx: String) : Screen
    data object NotificationHistory : Screen
    data object HolidayCache : Screen
    data object TestData : Screen
    data object SavedFilters : Screen
    data object Triage : Screen
    data object SyncSettings : Screen
    data object SyncConflicts : Screen
    data object Backup : Screen
    data class TaskList(val spec: TaskListSpec) : Screen
    data class Detail(val taskId: Long) : Screen
    data class ProjectEdit(val projectId: Long?, val parentId: Long? = null) : Screen
    data class YearOverview(val year: Int) : Screen
    data class ReviewCenter(val projectId: Long? = null) : Screen
}

/**
 * 外部导航意图（通知点击 / 通知动作 / 快捷方式）。
 *
 * 用 StateFlow 而不是普通 var：Activity 在进程存活时的 `onNewIntent` 写入
 * 必须触发已组合的 UI 重组；普通 var 只在首帧消费，热进程点击会失效。
 */
sealed interface NavIntent {
    data class OpenTask(val taskId: Long) : NavIntent
    data class ReminderAction(val taskId: Long, val action: String, val reminderId: Long? = null) : NavIntent
    /** 启动器静态快捷方式：new_task / today / search。 */
    data class Shortcut(val action: String) : NavIntent
    data class ShareText(val text: String) : NavIntent
    data class ShareImage(
        val fileName: String,
        val mimeType: String,
        val base64: String,
        /** 图文同享时保留文本，快速添加面板预填标题。 */
        val text: String? = null,
    ) : NavIntent
}

/** 通知点击等外部入口：由 Activity 写入，根装配持续收集并消费。 */
object PendingNavigation {
    private val _intents = MutableStateFlow<NavIntent?>(null)
    val intents: StateFlow<NavIntent?> = _intents.asStateFlow()

    fun emit(intent: NavIntent) {
        _intents.value = intent
    }

    fun consume() {
        _intents.value = null
    }
}

/** 全局快速添加的默认语境（由当前页面推导）。 */
data class QuickAddDefaults(
    val dueDate: Int? = null,
    val projectId: Long? = null,
    val myDay: Boolean = false,
    /** 视图默认时刻（今天/计划内/近 7 天 18:00）；无显式时刻的截止落到该时刻。 */
    val dueTime: Int? = null,
    /** 收藏视图静默附加收藏标记。 */
    val favorite: Boolean = false,
    /** 在按截止分桶的视图内，无显式时刻的截止统一归一到 dueTime。 */
    val applyViewDueHour: Boolean = false,
)
