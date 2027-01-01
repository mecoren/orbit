package cn.wait.orbit.cmp.data.model

import cn.wait.orbit.cmp.core.ui.OrbitIconName
import kotlinx.serialization.Serializable

/** 任务状态（与 Flutter DTO 的 pending/doing/done 字符串同语义）。 */
@Serializable
enum class TaskStatus { PENDING, DOING, DONE }

/** 任务列表视图档：列表 / 看板 / 表格（对齐 Flutter view_mode）。 */
@Serializable
enum class TaskViewMode(val label: String) {
    LIST("列表"),
    BOARD("看板"),
    TABLE("表格"),
    MATRIX("矩阵"),
}

@Serializable
enum class ThemeMode { SYSTEM, LIGHT, DARK }

/** 底栏样式（参考 c001apk BarStyles）：OS4 玻璃胶囊 / 悬浮图标胶囊 / 经典贴边栏。 */
enum class BottomBarStyle(val label: String) {
    OS4("OS4 玻璃"),
    FLOATING("悬浮"),
    CLASSIC("经典"),
}

/** 容错解析底栏样式（未知/空值回落 OS4，兼容旧数据与旧备份）。 */
fun resolveBottomBarStyle(raw: String): BottomBarStyle =
    runCatching { BottomBarStyle.valueOf(raw.trim().uppercase()) }.getOrDefault(BottomBarStyle.OS4)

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
    TODAY("今天", OrbitIconName.calendar),
    UPCOMING("计划内", OrbitIconName.calendarDays),
    NEXT_7_DAYS("近7天", OrbitIconName.calendarRange),
    ALL("全部任务", OrbitIconName.list),
    OPEN("未完成", OrbitIconName.circleDot),
    DONE("已完成", OrbitIconName.checkCircle2),
    FAVORITE("收藏", OrbitIconName.star),
    NO_DATE("无日期", OrbitIconName.calendarX),
}

@Serializable
enum class SortKey(val label: String) {
    MANUAL("手动排序"),
    DUE("截止日期"),
    START_DATE("开始时间"),
    PRIORITY("优先级"),
    TITLE("标题"),
    CREATED("创建时间"),
}

@Serializable
enum class SortDirection(val label: String) { ASC("升序"), DESC("降序") }

/** 各排序档默认方向（对齐 Flutter `baseSortDir`）：优先级/创建时间默认降序，其余升序。 */
fun SortKey.baseDirection(): SortDirection = when (this) {
    SortKey.PRIORITY, SortKey.CREATED -> SortDirection.DESC
    else -> SortDirection.ASC
}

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
    /** 持续提醒间隔（关闭持续时仍保留，便于重新开启还原）。 */
    val intervalMs: Long? = null,
    /** 是否开启持续提醒（intervalMs 非空只表示“上次用过的间隔”）。 */
    val isConstant: Boolean = false,
    val title: String? = null,
    val notified: Boolean = false,
)

/** 附件（小文件内嵌 base64，随 JSON 备份一并迁移；大文件建议后续外置存储）。 */
@Serializable
data class Attachment(
    val id: Long,
    val fileName: String,
    val mimeType: String,
    val size: Long,
    val dataBase64: String,
    val createdAt: Long,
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
 * 通知历史（本地轨迹，对应 Flutter notification_log）。
 *
 * kind 与 Flutter 同口径：reminder_due / snooze / complete / boot_skip。
 * 本表不进云同步：CloudSyncService 上传前会剥离，避免轨迹跨设备扩散。
 */
@Serializable
data class NotificationLogEntry(
    val id: Long,
    val kind: String,
    val taskId: Long,
    val taskTitle: String,
    val createdAt: Long,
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
    /** 完成时刻毫秒（精确到秒，ICS COMPLETED/OFS2 往返用；旧数据缺省回退 doneAt 日零点）。 */
    val doneAtMs: Long? = null,
    val dueDate: Int? = null,
    val dueTime: Int? = null,
    val startDate: Int? = null,
    /** 开始时刻（当日分钟数，0..1439；null = 只有日期，对齐 Flutter start_date 的整日语义）。 */
    val startTime: Int? = null,
    val repeatDays: Int = 0,
    val repeatWeekdays: Int = 0,
    val repeatFromDone: Boolean = false,
    /** 重复模式：0 不重复 / 1 每天 / 2 每周 / 3 每月 / 4 每年（对齐 Flutter repeat_mode）。 */
    val repeatMode: Int = 0,
    /** 模式内间隔（>=1，单位由模式决定）。 */
    val repeatAfter: Int = 1,
    /** 结束类型：0 永不 / 1 指定日期 / 2 执行次数。 */
    val repeatEndType: Int = 0,
    /** 结束参数：日期=epochDay；次数=剩余执行次数（含当前实例）。 */
    val repeatEndParam: Int = 0,
    /** 每月模式：0 按日号 / 1 按第 N 个星期。 */
    val repeatMonthMode: Int = 0,
    /** 第 N 个星期：1..5，6=最后一个。 */
    val repeatNthWeek: Int = 0,
    val percentDone: Int = 0,
    val position: Int = 0,
    val favorite: Boolean = false,
    val myDayDate: Int? = null,
    val durationMinutes: Int? = null,
    val labelIds: List<Long> = emptyList(),
    val subtasks: List<Subtask> = emptyList(),
    val comments: List<Comment> = emptyList(),
    val reminders: List<Reminder> = emptyList(),
    val attachments: List<Attachment> = emptyList(),
    val activities: List<Activity> = emptyList(),
    val createdAt: Int,
    /** 最后修改时刻（毫秒时间戳，对齐 Flutter/core 毫秒语义；旧日粒度数据加载时迁移）。 */
    val updatedAt: Long,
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
    /** 软删墓碑日（epochDay；非空 = 已删除，同步合并用，过期回收）。 */
    val deletedAt: Int? = null,
    /** 最后修改时刻（毫秒时间戳；合并裁决用，0 = 旧数据未知）。 */
    val updatedAt: Long = 0,
)

@Serializable
data class Label(
    val id: Long,
    val title: String,
    val hexColor: String,
    /** 同步主键（跨设备合并用；旧数据加载时按 id 回填）。 */
    val uuid: String = "",
    /** 软删墓碑日（epochDay；非空 = 已删除，同步合并用，过期回收）。 */
    val deletedAt: Int? = null,
    /** 最后修改时刻（毫秒时间戳；合并裁决用，0 = 旧数据未知）。 */
    val updatedAt: Long = 0,
)

@Serializable
data class TaskTemplate(
    val id: Long,
    val name: String,
    val title: String,
    /** 预填优先级；null = 不预填（对齐 Flutter payload 缺键语义）。 */
    val priority: Int? = null,
    val projectId: Long? = null,
    val labelIds: List<Long> = emptyList(),
    val dueOffsetDays: Int? = null,
    val subtaskTitles: List<String> = emptyList(),
    /** 备注（套用模板时预填任务描述；对齐 Flutter payload 的 notes）。 */
    val notes: String? = null,
    /** 同步主键（跨设备合并用；旧数据加载时按 id 回填）。 */
    val uuid: String = "",
    /** 软删墓碑日（epochDay；非空 = 已删除，同步合并用，过期回收）。 */
    val deletedAt: Int? = null,
    /** 最后修改时刻（毫秒时间戳；合并裁决用）。 */
    val updatedAt: Long = 0,
)

@Serializable
data class SyncConfig(
    val enabled: Boolean = false,
    /** webdav | s3（S3 兼容含阿里云 OSS，按 endpoint 推断 service）。 */
    val protocol: String = "webdav",
    val serverUrl: String = "",
    val username: String = "",
    val password: String = "",
    /** S3：endpoint 复用 serverUrl，bucket/region/ak/sk 独立。 */
    val bucket: String = "",
    val region: String = "",
    val accessKey: String = "",
    val secretKey: String = "",
    val sessionToken: String = "",
    /**
     * 旧版同步口令明文（迁移前存量字段）。
     *
     * 新代码一律走 [SyncCryptoMeta] + 进程内会话；仓库加载时会把这里
     * 的非空值迁成 meta 并清空本字段（见 OrbitRepository 迁移）。
     */
    val syncPassword: String = "",
    val remotePath: String = "orbit/orbit-sync.enc",
    /** 定时同步总开关与间隔（分钟；旧版存量 0 按默认 60 处理，见 [effectiveIntervalMinutes]）。 */
    val autoSyncEnabled: Boolean = true,
    val intervalMinutes: Int = 60,
    /** 修改后立即同步（5s 防抖；需定时同步总开关同时开启）。 */
    val syncOnChange: Boolean = false,
    /** 单请求超时（秒，5–600）。 */
    val timeoutSeconds: Int = 30,
    /** 跳过 TLS 证书校验（自签名场景；有中间人风险）。 */
    val skipTlsVerify: Boolean = false,
    val lastSyncAt: Long = 0L,
    val lastError: String? = null,
) {
    val isS3: Boolean get() = protocol.equals("s3", ignoreCase = true)

    /** 生效的同步间隔（分钟）：旧版关闭开关时曾错误持久化 0，回退默认 60 避免定时同步静默失效。 */
    val effectiveIntervalMinutes: Int get() = intervalMinutes.takeIf { it > 0 } ?: DEFAULT_INTERVAL_MINUTES

    val timeoutMillis: Long get() = timeoutSeconds.coerceIn(5, 600) * 1000L

    companion object {
        const val DEFAULT_INTERVAL_MINUTES = 60
    }
}

/**
 * 同步口令密钥元信息（对齐 Flutter sync_crypto_meta / Rust sync_crypto）。
 *
 * 只存派生校验器，不落明文口令：设置/解锁时用同域盐派生 210k 次，
 * 比对 SHA-256(key)；解锁后的口令只活在进程内（lock 即清）。
 */
@Serializable
data class SyncCryptoMeta(
    val version: Int = 2,
    val verifierBase64: String = "",
    val iterations: Int = 210_000,
) {
    val configured: Boolean get() = verifierBase64.isNotEmpty()
}

/** 同步历史一条（本地留档，不进云同步；上限 20 条）。 */
@Serializable
data class SyncHistoryEntry(
    val at: Long,
    /** sync | push | pull */
    val mode: String,
    val protocol: String,
    val ok: Boolean,
    val message: String,
    val bytes: Long = 0L,
    val conflicts: Int = 0,
)

/** 主密码派生：仅存 salt 与 PBKDF2 校验串，绝不落明文。 */
@Serializable
data class MasterAuth(
    val enabled: Boolean = false,
    val saltBase64: String = "",
    val verifierBase64: String = "",
    val iterations: Int = 600_000,
)

@Serializable
data class HolidayEntry(
    val date: String,
    val name: String,
    val isOffDay: Boolean,
)

/**
 * 自动备份偏好（对齐 Flutter BackupPrefs 的核心字段）。
 *
 * scheduleType：off / hourly / daily / weekly / monthly / yearly；
 * weekday 0=周日；dayOfMonth 1–28；nextBackupAt 为毫秒时间戳。
 */
@Serializable
data class BackupPrefs(
    val enabled: Boolean = false,
    /** off / hourly / daily / weekly / monthly / yearly（默认关闭，对齐 Flutter BackupPrefs.initial）。 */
    val scheduleType: String = "off",
    val hour: Int = 3,
    val minute: Int = 0,
    /** 每小时档的分钟（0–59；null = 旧数据，回退普通 minute；对齐 Flutter scheduleMinute）。 */
    val scheduleMinute: Int? = null,
    val weekday: Int = 0,
    val dayOfMonth: Int = 1,
    val month: Int = 1,
    val keepLatest: Boolean = false,
    /** 备份目标：本机文件 / 云端加密副本（可双开；至少开一个）。 */
    val targetLocal: Boolean = true,
    val targetCloud: Boolean = true,
    val lastBackupAt: Long = 0L,
    val nextBackupAt: Long = 0L,
)

@Serializable
data class AppSettings(
    /** 本机设备标识（备份预览「来源设备」；只在本地生成，导入/同步不覆盖他机身份）。 */
    val deviceId: String = "",
    val themeMode: ThemeMode = ThemeMode.SYSTEM,
    val fontScale: Float = 1f,
    val fontWeight: Int = 400,
    val accentHex: String = "#3482FF",
    val hideCompleted: Boolean = true,
    /** 列表显示偏好（对齐 Flutter display_prefs，本机偏好）。 */
    val showDetail: Boolean = true,
    val showProject: Boolean = true,
    val showTags: Boolean = true,
    val enabledModules: List<NavModule> = NavModule.entries.toList(),
    /** 未启用模块的排序（本机偏好；读路径过滤掉已启用项，缺项按枚举顺序补足）。 */
    val disabledModules: List<NavModule> = emptyList(),
    /** 默认排序档 = 拖拽顺序（对齐 Flutter 列表会话默认 manual）。 */
    val sortKey: SortKey = SortKey.MANUAL,
    /** null = 跟随排序档默认方向（Flutter `_sortDir` 内存态口径）。 */
    val sortDirection: SortDirection? = null,
    val trashRetentionDays: Int = 30,
    val digestEnabled: Boolean = false,
    /** 每日摘要时刻（0–23 时 / 0–59 分；默认 08:00，对齐 Flutter digest 默认档）。 */
    val digestHour: Int = 8,
    val digestMinute: Int = 0,
    /** 到期提醒总开关（关闭后只记历史、不弹窗；对齐 Flutter reminder_enabled）。 */
    val notificationEnabled: Boolean = true,
    /** 每日容量预算（分钟；null = 未设，不做超载判定；对齐 Flutter 默认不设预算）。 */
    val capacityBudgetMinutes: Int? = null,
    val reminderIntervalMs: Long = 5 * 60 * 1000L,
    val startWeekOnMonday: Boolean = true,
    val masterAuth: MasterAuth = MasterAuth(),
    val syncConfig: SyncConfig = SyncConfig(),
    val syncCrypto: SyncCryptoMeta = SyncCryptoMeta(),
    /** 最近 20 次同步/上传/拉取结果（本地留档）。 */
    val syncHistory: List<SyncHistoryEntry> = emptyList(),
    val backup: BackupPrefs = BackupPrefs(),
    val holidayAutoEnabled: Boolean = true,
    /** 上次成功联网更新节假日缓存的时间戳（毫秒；0 = 从未成功）。 */
    val holidayLastUpdateMs: Long = 0L,
    /** 快速添加工具栏档位（字符串名，未知档解析时补进「更多」）。 */
    val quickActionsEnabled: List<String> = listOf("DUE", "REMINDER", "PRIORITY", "LABEL", "PROJECT"),
    val quickActionsHidden: List<String> = listOf("IMAGE", "TEMPLATE", "FULLSCREEN"),
    /** 项目默认视图档（projectId → TaskViewMode.name；缺失回落全局档）。 */
    val projectViewModes: Map<Long, String> = emptyMap(),
    /** 列表页全局视图档（TaskViewMode.name；对齐 Flutter LocalPrefs todo_view_mode）。 */
    val taskViewMode: String = "LIST",
    /** 看板分组档（BoardGroupBy.name；对齐 Flutter todo_kanban_group_by）。 */
    val kanbanGroupBy: String = "PROJECT",
    /** 表格排序列（TableSortColumn.name；空 = 默认顺序）与方向。 */
    val tableSortKey: String = "",
    val tableSortDir: String = "ASC",
    /** 今天页签视图菜单选中档（QuickView.name；对齐 Flutter loadQuickView/saveQuickView 本机偏好）。 */
    val todayQuickView: String = "TODAY",
    /** 列表尾部「已完成」折叠卡展开态（对齐 Flutter todo_done_section_open，默认收起）。 */
    val doneSectionOpen: Boolean = false,
    /** 计划内四段折叠态（逗号分隔的 earlier/today/tomorrow/later；对齐 Flutter todo_planned_collapsed）。 */
    val plannedCollapsed: String = "",
    /** 日历选中日「时间线（紧凑）」样式开关（对齐 Flutter todo_calendar_day_compact 本机偏好）。 */
    val calendarDayCompact: Boolean = false,
    /** 日排程作息偏好（本机偏好，不参与云同步合并）。 */
    val dayPlanPrefs: DayPlanPrefs = DayPlanPrefs(),
    /** 减弱动态效果（本机无障碍偏好；开启动画直接落终态）。 */
    val reduceMotion: Boolean = false,
    /** 应用内更新通道（UpdateChannel.name：STABLE 稳定版 / BETA 预览版；本机偏好，不随导入/同步覆盖）。 */
    val updateChannel: String = "STABLE",
    /** 纯黑模式（仅暗色生效：背景纯黑、卡面近黑层级；本机外观偏好）。 */
    val oledBlack: Boolean = false,
    /** 高对比度（加强正文/次要文字与描边对比；本机外观偏好）。 */
    val highContrast: Boolean = false,
    /** 底栏样式（BottomBarStyle.name：OS4 / FLOATING / CLASSIC；本机外观偏好，未知值回落 OS4）。 */
    val bottomBarStyle: String = "OS4",
    /** 触感反馈总开关（勾选/拖拽/滚动尽头等轻震；本机外观偏好，旧数据默认开启）。 */
    val hapticFeedback: Boolean = true,
    /** 命令面板最近使用（CommandId.name 列表，上限 6，最新在前；本机偏好，未知 id 读取时忽略）。 */
    val recentCommands: List<String> = emptyList(),
    /** 最近搜索（上限 8、最新在前；本机偏好，读取时清洗，不随导入/同步覆盖）。 */
    val recentSearches: List<String> = emptyList(),
)

/**
 * 同步冲突留档（对齐 Flutter sync_conflicts）：只记真并发（双方都在上次
 * 同步后修改过）；删除/复活裁决不留档。纯本地表，不进云同步。
 */
@Serializable
data class SyncConflict(
    val id: Long,
    val tableName: String,
    val recordUuid: String,
    val recordTitle: String,
    /** lww = 更新时间较新者胜；tie_version = 同刻裁决。 */
    val decision: String,
    val loserSide: String,
    val winnerSide: String,
    val loserPayload: String,
    val winnerPayload: String,
    val loserUpdatedAt: Long,
    val winnerUpdatedAt: Long,
    /** unresolved | restored | dismissed。 */
    val resolution: String = "unresolved",
    val createdAt: Long,
    val resolvedAt: Long? = null,
)

/** 任务关联（独立边表，对齐 Flutter todo_task_relations）：A→B 只在 A 侧展示。 */
@Serializable
data class TaskRelation(
    val id: Long,
    val uuid: String,
    val taskId: Long,
    val otherTaskId: Long,
    /** relates_to / blocks / blocked_by / duplicates / duplicated_by。 */
    val relationType: String = "relates_to",
    val createdAt: Int,
    /** 最后修改时刻（毫秒时间戳；合并裁决用）。 */
    val updatedAt: Long,
    val deletedAt: Int? = null,
)

@Serializable
data class OrbitData(
    val tasks: List<Task> = emptyList(),
    val projects: List<Project> = emptyList(),
    val labels: List<Label> = emptyList(),
    val templates: List<TaskTemplate> = emptyList(),
    val settings: AppSettings = AppSettings(),
    val savedFilters: List<SavedFilter> = emptyList(),
    val holidays: List<HolidayEntry> = emptyList(),
    val notificationLog: List<NotificationLogEntry> = emptyList(),
    val syncConflicts: List<SyncConflict> = emptyList(),
    val relations: List<TaskRelation> = emptyList(),
    val nextId: Long = 1L,
)

@Serializable
data class SavedFilter(
    val id: Long,
    val name: String,
    val conditions: TaskFilterConditions,
    /** 同步主键（跨设备合并用；旧数据加载时按 id 回填）。 */
    val uuid: String = "",
    /** 软删墓碑日（epochDay；非空 = 已删除，同步合并用，过期回收）。 */
    val deletedAt: Int? = null,
    /** 最后修改时刻（毫秒时间戳；合并裁决用）。 */
    val updatedAt: Long = 0,
)

/** 筛选条件集合（保存筛选器、任务列表筛选共用）。 */
@Serializable
data class TaskFilterConditions(
    val keyword: String = "",
    val statuses: Set<TaskStatus> = emptySet(),
    val priorities: Set<Int> = emptySet(),
    /** 优先级下限（0 = 不限；1..5 = Pn 及以上，对齐 Flutter `priority_min`）。 */
    val priorityMin: Int = 0,
    val projectIds: Set<Long> = emptySet(),
    val labelIds: Set<Long> = emptySet(),
    val favoriteOnly: Boolean = false,
    val myDayOnly: Boolean = false,
    /** 仅已逾期（未完成且截止日 < 今天，对齐 Flutter `due_overdue`）。 */
    val dueOverdue: Boolean = false,
    val dueWithinDays: Int? = null,
    /** 绝对日期区间（本地零点毫秒；due_from 含 / due_until 不含，对齐 Flutter）。 */
    val dueFromMs: Long? = null,
    val dueUntilMs: Long? = null,
    val createdFromMs: Long? = null,
    val doneFromMs: Long? = null,
    val includeNoDate: Boolean = true,
    /** 提醒三态：null 不限 / true 仅有 / false 仅无（对齐 Flutter `has_reminder`）。 */
    val hasReminder: Boolean? = null,
    /** 附件三态：null 不限 / true 仅有 / false 仅无（对齐 Flutter `has_attachment`）。 */
    val hasAttachment: Boolean? = null,
    /** 未完成子任务三态：null 不限 / true 仅有 / false 仅无（对齐 Flutter `has_open_subtask`）。 */
    val hasOpenSubtask: Boolean? = null,
)

/** 列表筛选规范：快捷视图 / 项目 / 未分组三目标互斥（对齐 Flutter parseQuery）。 */
data class TaskListSpec(
    val title: String,
    val quickView: QuickView? = null,
    val projectId: Long? = null,
    val ungrouped: Boolean = false,
    val showCompletedDefault: Boolean = false,
    val viewMode: TaskViewMode = TaskViewMode.LIST,
    val conditions: TaskFilterConditions? = null,
)

/** 任务列表可调筛选态（页内 ⋮ 菜单与筛选芯片共用）。 */
data class TaskListOptions(
    val hideCompleted: Boolean = true,
    val sortKey: SortKey = SortKey.MANUAL,
    /** null = 跟随排序档默认方向。 */
    val sortDirection: SortDirection? = null,
    val priorityFilter: Set<Int> = emptySet(),
    val labelFilter: Set<Long> = emptySet(),
    val statusFilter: Set<TaskStatus> = emptySet(),
    val keyword: String = "",
)

/** 新建任务草稿（快速添加、表单、模板共用）。 */
data class TaskDraft(
    val title: String,
    val description: String? = null,
    val projectId: Long? = null,
    val priority: Int = 0,
    val status: TaskStatus = TaskStatus.PENDING,
    val dueDate: Int? = null,
    val dueTime: Int? = null,
    val startDate: Int? = null,
    val durationMinutes: Int? = null,
    val percentDone: Int = 0,
    val repeatDays: Int = 0,
    val repeatWeekdays: Int = 0,
    val repeatFromDone: Boolean = false,
    /** 重复模式：0 不重复 / 1 每天 / 2 每周 / 3 每月 / 4 每年（对齐 Flutter repeat_mode）。 */
    val repeatMode: Int = 0,
    /** 模式内间隔（>=1，单位由模式决定）。 */
    val repeatAfter: Int = 1,
    /** 结束类型：0 永不 / 1 指定日期 / 2 执行次数。 */
    val repeatEndType: Int = 0,
    /** 结束参数：日期=epochDay；次数=剩余执行次数（含当前实例）。 */
    val repeatEndParam: Int = 0,
    /** 每月模式：0 按日号 / 1 按第 N 个星期。 */
    val repeatMonthMode: Int = 0,
    /** 第 N 个星期：1..5，6=最后一个。 */
    val repeatNthWeek: Int = 0,
    val myDay: Boolean = false,
    val favorite: Boolean = false,
    val labelIds: List<Long> = emptyList(),
    val subtaskTitles: List<String> = emptyList(),
    val reminderAt: Long? = null,
    /** 持续提醒开关与间隔（毫秒；仅 reminderAt 非空时生效）。 */
    val reminderConstant: Boolean = false,
    val reminderIntervalMs: Long? = null,
)

fun statusLabel(status: TaskStatus): String = when (status) {
    TaskStatus.PENDING -> "待办"
    TaskStatus.DOING -> "进行中"
    TaskStatus.DONE -> "已完成"
}
