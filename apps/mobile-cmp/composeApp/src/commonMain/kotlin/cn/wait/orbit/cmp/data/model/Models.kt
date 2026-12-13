package cn.wait.orbit.cmp.data.model

import cn.wait.orbit.cmp.core.ui.OrbitIconName
import kotlinx.serialization.Serializable

/** 任务状态（与 Flutter DTO 的 pending/doing/done 字符串同语义）。 */
@Serializable
enum class TaskStatus { PENDING, DOING, DONE }

@Serializable
enum class ThemeMode { SYSTEM, LIGHT, DARK }

/** 底部导航模块池：枚举序 = 分支序，前 4 进底栏，其余进「更多」。 */
@Serializable
enum class NavModule(
    val label: String,
    val icon: OrbitIconName,
    val description: String,
) {
    TODAY("视图", OrbitIconName.layers, "我的一天、今天、计划内等快捷视图"),
    SIDEBAR("清单", OrbitIconName.listTodo, "项目与所有待办清单"),
    CALENDAR("日历", OrbitIconName.calendarDays, "按日期查看与安排任务"),
    MATRIX("四象限", OrbitIconName.layoutGrid, "按重要/紧急排布未完成任务"),
    STATS("统计", OrbitIconName.barChart3, "完成趋势、热力图与分布"),
    SEARCH("搜索", OrbitIconName.search, "搜索任务、项目与评论"),
    TRASH("回收站", OrbitIconName.archive, "恢复或彻底删除已删除任务"),
    SETTINGS("设置", OrbitIconName.settings, "外观、标签、模板与关于"),
}

/** 快捷视图（清单首页九宫格 + 视图页菜单）。 */
@Serializable
enum class QuickView(val label: String, val icon: OrbitIconName) {
    MY_DAY("我的一天", OrbitIconName.sun),
    TODAY("今天", OrbitIconName.calendarCheck),
    UPCOMING("计划内", OrbitIconName.calendar),
    NEXT_7_DAYS("近 7 天", OrbitIconName.clock),
    ALL("全部任务", OrbitIconName.layers2),
    OPEN("未完成", OrbitIconName.circle),
    DONE("已完成", OrbitIconName.checkCircle2),
    FAVORITE("收藏", OrbitIconName.star),
    NO_DATE("无日期", OrbitIconName.circleDot),
}

@Serializable
enum class SortKey(val label: String) {
    MANUAL("手动排序"),
    DUE("截止日期"),
    PRIORITY("优先级"),
    TITLE("标题"),
    CREATED("创建时间"),
}

@Serializable
enum class SortDirection(val label: String) { ASC("升序"), DESC("降序") }

@Serializable
enum class ProjectViewType(val label: String) {
    LIST("列表"),
    BOARD("看板"),
    TABLE("表格"),
    MATRIX("矩阵"),
}

/** 子任务（支持一层 parent 以兼容 Flutter 的多层树展示）。 */
@Serializable
data class Subtask(
    val id: Long,
    val title: String,
    val done: Boolean = false,
    val position: Int = 0,
    val parentId: Long? = null,
)

@Serializable
data class Comment(
    val id: Long,
    val content: String,
    val createdAt: Long,
)

@Serializable
data class Reminder(
    val id: Long,
    val remindAt: Long,
    val intervalMs: Long? = null,
    val title: String? = null,
)

/** 任务活动流（详情页历史记录）。 */
@Serializable
data class Activity(
    val id: Long,
    val kind: String,
    val detail: String,
    val at: Long,
)

/**
 * 任务聚合实体（对应 Flutter TodoTask + 详情五路子集合的内嵌形态）。
 *
 * 审计字段保留软删语义（deletedAt 非空 = 回收站）；日期一律 epochDay，
 * 时刻用「当日分钟数」，避免跨时区把任务分到错误日期。
 */
@Serializable
data class Task(
    val id: Long,
    val uuid: String,
    val title: String,
    val description: String? = null,
    val projectId: Long? = null,
    val priority: Int = 0,
    val status: TaskStatus = TaskStatus.PENDING,
    val doneAt: Int? = null,
    val dueDate: Int? = null,
    val dueTime: Int? = null,
    val startDate: Int? = null,
    val repeatDays: Int = 0,
    val repeatWeekdays: Int = 0,
    val repeatFromDone: Boolean = false,
    val percentDone: Int = 0,
    val position: Int = 0,
    val favorite: Boolean = false,
    val myDayDate: Int? = null,
    val durationMinutes: Int? = null,
    val labelIds: List<Long> = emptyList(),
    val subtasks: List<Subtask> = emptyList(),
    val comments: List<Comment> = emptyList(),
    val reminders: List<Reminder> = emptyList(),
    val activities: List<Activity> = emptyList(),
    val createdAt: Int,
    val updatedAt: Int,
    val deletedAt: Int? = null,
) {
    val done: Boolean get() = status == TaskStatus.DONE
    val inTrash: Boolean get() = deletedAt != null
    val starred: Boolean get() = favorite
}

@Serializable
data class Project(
    val id: Long,
    val uuid: String,
    val title: String,
    val description: String? = null,
    val hexColor: String = "#3B82F6",
    val sortOrder: Int = 0,
    val parentId: Long? = null,
    val archived: Boolean = false,
    val reviewIntervalDays: Int? = null,
    val reviewLastAt: Int? = null,
    val reviewSnoozeUntil: Int? = null,
)

@Serializable
data class Label(
    val id: Long,
    val title: String,
    val hexColor: String,
)

@Serializable
data class TaskTemplate(
    val id: Long,
    val name: String,
    val title: String,
    val priority: Int = 0,
    val projectId: Long? = null,
    val labelIds: List<Long> = emptyList(),
    val dueOffsetDays: Int? = null,
    val subtaskTitles: List<String> = emptyList(),
)

@Serializable
data class AppSettings(
    val themeMode: ThemeMode = ThemeMode.SYSTEM,
    val fontScale: Float = 1f,
    val fontWeight: Int = 400,
    val accentHex: String = "#4E8CFF",
    val hideCompleted: Boolean = true,
    val enabledModules: List<NavModule> = NavModule.entries.toList(),
    val sortKey: SortKey = SortKey.DUE,
    val sortDirection: SortDirection = SortDirection.ASC,
    val trashRetentionDays: Int = 30,
    val digestEnabled: Boolean = false,
    val digestHour: Int = 9,
    val digestMinute: Int = 0,
    val reminderIntervalMs: Long = 5 * 60 * 1000L,
    val startWeekOnMonday: Boolean = true,
)

@Serializable
data class OrbitData(
    val tasks: List<Task> = emptyList(),
    val projects: List<Project> = emptyList(),
    val labels: List<Label> = emptyList(),
    val templates: List<TaskTemplate> = emptyList(),
    val settings: AppSettings = AppSettings(),
    val nextId: Long = 1L,
)

/** 列表筛选规范：快捷视图 / 项目 / 未分组三目标互斥（对齐 Flutter parseQuery）。 */
data class TaskListSpec(
    val title: String,
    val quickView: QuickView? = null,
    val projectId: Long? = null,
    val ungrouped: Boolean = false,
    val showCompletedDefault: Boolean = false,
)

/** 任务列表可调筛选态（页内 ⋮ 菜单与筛选芯片共用）。 */
data class TaskListOptions(
    val hideCompleted: Boolean = true,
    val sortKey: SortKey = SortKey.DUE,
    val sortDirection: SortDirection = SortDirection.ASC,
    val priorityFilter: Set<Int> = emptySet(),
    val labelFilter: Set<Long> = emptySet(),
    val keyword: String = "",
)

/** 新建任务草稿（快速添加、表单、模板共用）。 */
data class TaskDraft(
    val title: String,
    val description: String? = null,
    val projectId: Long? = null,
    val priority: Int = 0,
    val dueDate: Int? = null,
    val dueTime: Int? = null,
    val myDay: Boolean = false,
    val labelIds: List<Long> = emptyList(),
    val subtaskTitles: List<String> = emptyList(),
    val reminderAt: Long? = null,
)

fun statusLabel(status: TaskStatus): String = when (status) {
    TaskStatus.PENDING -> "待办"
    TaskStatus.DOING -> "进行中"
    TaskStatus.DONE -> "已完成"
}
