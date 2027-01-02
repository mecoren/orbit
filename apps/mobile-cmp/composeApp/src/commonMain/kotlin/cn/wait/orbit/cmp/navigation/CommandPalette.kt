package cn.wait.orbit.cmp.navigation

import cn.wait.orbit.cmp.core.ui.OrbitIconName

/** 全局命令面板可执行命令（纯入口枚举；执行业务走现有 OrbitAppState/仓储动作）。 */
enum class CommandId {
    NEW_TASK,
    NEW_PROJECT,
    PLAN_DAY,
    UNDO,
    REDO,
    GO_TODAY,
    GO_SIDEBAR,
    GO_CALENDAR,
    GO_MATRIX,
    GO_STATS,
    GO_SEARCH,
    GO_LOGBOOK,
    GO_TRASH,
    GO_SETTINGS,
    GO_BACKUP,
    GO_SYNC_SETTINGS,
    GO_SYNC_CONFLICTS,
    GO_SAVED_FILTERS,
    GO_TEMPLATES,
    GO_DIAGNOSTICS,
    GO_APPEARANCE,
    TOGGLE_THEME,
    TOGGLE_REDUCE_MOTION,
    TOGGLE_HAPTIC,
    TOGGLE_DIGEST,
    SHORTCUT_HELP,
    GO_TRIAGE,
    GO_REVIEW_CENTER,
    WEEKLY_REVIEW,
    GO_LABELS,
    GO_NAV_MODULES,
    GO_QUICK_ACTIONS,
    GO_NOTIFICATION_HISTORY,
    GO_HOLIDAY_CACHE,
    GO_STORAGE_CLEANUP,
    GO_ABOUT,
    TOGGLE_HIDE_COMPLETED,
    QUICK_VIEW_MY_DAY,
    QUICK_VIEW_TODAY,
    QUICK_VIEW_UPCOMING,
    QUICK_VIEW_NEXT_7_DAYS,
    QUICK_VIEW_ALL,
    QUICK_VIEW_OPEN,
    QUICK_VIEW_DONE,
    QUICK_VIEW_FAVORITE,
    QUICK_VIEW_NO_DATE,
}

data class PaletteCommand(
    val id: CommandId,
    val title: String,
    val subtitle: String,
    val icon: OrbitIconName,
    val keywords: String = "",
    val group: String = "命令",
)

/** 不可变命令目录：固定顺序用于无搜索词时的稳定展示。 */
object CommandCatalog {
    val all: List<PaletteCommand> =
        listOf(
            PaletteCommand(CommandId.NEW_TASK, "新建任务", "快速添加任务", OrbitIconName.plus, "new task add 创建 添加", "新建"),
            PaletteCommand(CommandId.NEW_PROJECT, "新建项目", "创建新的项目 / 清单", OrbitIconName.folderOpen, "new project 创建 清单", "新建"),
            PaletteCommand(
                CommandId.PLAN_DAY,
                "规划今天",
                "按作息与时长给出今日排程建议",
                OrbitIconName.calendarCheck,
                "plan day schedule 规划今天 排程 日程 作息",
                "动作",
            ),
            PaletteCommand(CommandId.UNDO, "撤销上一步", "回退最近一次编辑", OrbitIconName.undo, "undo 撤销 回退 历史", "动作"),
            PaletteCommand(CommandId.REDO, "重做", "恢复刚撤销的编辑", OrbitIconName.repeat, "redo 重做 恢复 历史", "动作"),
            PaletteCommand(CommandId.GO_TODAY, "前往视图", "我的一天 / 今天 / 计划内", OrbitIconName.layers, "today view 今天 视图", "导航"),
            PaletteCommand(CommandId.GO_SIDEBAR, "前往清单", "项目与所有待办清单", OrbitIconName.listTodo, "sidebar projects 清单 项目", "导航"),
            PaletteCommand(CommandId.GO_CALENDAR, "前往日历", "月历 / 周 / 议程 / 时间轴", OrbitIconName.calendarDays, "calendar 日历 周 议程", "导航"),
            PaletteCommand(CommandId.GO_MATRIX, "前往四象限", "按重要与紧急排布任务", OrbitIconName.layoutGrid, "matrix eisenhower 四象限", "导航"),
            PaletteCommand(CommandId.GO_STATS, "前往统计", "完成趋势、热力图与分布", OrbitIconName.barChart3, "stats 统计 热力图", "导航"),
            PaletteCommand(CommandId.GO_SEARCH, "全局搜索", "搜索任务、项目与评论", OrbitIconName.search, "search 搜索 查询", "导航"),
            PaletteCommand(CommandId.GO_LOGBOOK, "完成历史", "按完成日回看并恢复已完成任务", OrbitIconName.trophy, "logbook 完成历史 回顾", "导航"),
            PaletteCommand(CommandId.GO_TRASH, "回收站", "恢复或彻底删除已删除任务", OrbitIconName.archive, "trash 回收站 删除", "导航"),
            PaletteCommand(CommandId.GO_SETTINGS, "设置", "应用设置与偏好", OrbitIconName.settings, "settings 设置 偏好", "导航"),
            PaletteCommand(CommandId.GO_BACKUP, "备份与恢复", "全量加密备份 / 自动备份 / 恢复", OrbitIconName.fileText, "backup restore 备份 恢复", "设置"),
            PaletteCommand(
                CommandId.GO_SYNC_SETTINGS,
                "云同步设置",
                "WebDAV / S3 / OSS 连接与调度",
                OrbitIconName.cloud,
                "sync 云同步 webdav s3 oss",
                "设置",
            ),
            PaletteCommand(CommandId.GO_SYNC_CONFLICTS, "同步冲突", "处理并恢复同步冲突记录", OrbitIconName.triangleAlert, "conflict 冲突 同步", "设置"),
            PaletteCommand(CommandId.GO_SAVED_FILTERS, "保存筛选器", "管理条件筛选器", OrbitIconName.filter, "filter 筛选器 条件", "设置"),
            PaletteCommand(CommandId.GO_TEMPLATES, "任务模板", "管理快速添加模板", OrbitIconName.layers2, "template 模板 快速添加", "设置"),
            PaletteCommand(CommandId.GO_DIAGNOSTICS, "诊断", "存储规模与运行读数", OrbitIconName.barChart3, "diagnostics 诊断 存储 内存", "设置"),
            PaletteCommand(CommandId.GO_APPEARANCE, "外观设置", "主题色、字号、字重与动效", OrbitIconName.sun, "appearance theme 外观 主题 字号", "设置"),
            PaletteCommand(CommandId.TOGGLE_THEME, "切换明暗主题", "在浅色与深色主题间切换", OrbitIconName.sun, "theme dark light 主题 深色 浅色", "动作"),
            PaletteCommand(CommandId.TOGGLE_REDUCE_MOTION, "切换减弱动态效果", "关闭 / 开启动效与动画", OrbitIconName.clock, "motion reduce 减弱动态 动效", "动作"),
            PaletteCommand(CommandId.TOGGLE_HAPTIC, "切换触感反馈", "开启 / 关闭触感与震动反馈", OrbitIconName.bell, "haptic vibration 触感 震动 反馈", "动作"),
            PaletteCommand(
                CommandId.TOGGLE_DIGEST,
                "切换每日摘要提醒",
                "开启 / 关闭每日定时摘要通知",
                OrbitIconName.bell,
                "digest daily summary 每日摘要 摘要 通知",
                "动作",
            ),
            PaletteCommand(
                CommandId.SHORTCUT_HELP,
                "快捷键与查询语法",
                "查看桌面快捷键与搜索操作符",
                OrbitIconName.fileText,
                "shortcuts help syntax 帮助 快捷键 语法",
                "帮助",
            ),
            PaletteCommand(CommandId.GO_TRIAGE, "收件箱分诊", "逐条决定未分组任务归属", OrbitIconName.inbox, "triage 分诊 收件箱 未分组", "导航"),
            PaletteCommand(CommandId.GO_REVIEW_CENTER, "回顾中心", "周回顾与项目回顾", OrbitIconName.trophy, "review 回顾 周 项目", "导航"),
            PaletteCommand(
                CommandId.WEEKLY_REVIEW,
                "周回顾",
                "逾期 / 无日期 / 停滞三步清理",
                OrbitIconName.flame,
                "weekly review 周回顾 回顾 逾期 无日期 停滞",
                "动作",
            ),
            PaletteCommand(CommandId.GO_LABELS, "标签管理", "创建、编辑与删除标签", OrbitIconName.tag, "labels 标签管理 标签", "设置"),
            PaletteCommand(CommandId.GO_NAV_MODULES, "功能模块", "显示与排序底栏导航模块", OrbitIconName.layoutGrid, "modules 功能模块 导航 模块", "设置"),
            PaletteCommand(
                CommandId.GO_QUICK_ACTIONS,
                "编辑操作",
                "快速添加工具栏与更多档位",
                OrbitIconName.plus,
                "quick actions 编辑操作 工具栏 快速添加",
                "设置",
            ),
            PaletteCommand(
                CommandId.GO_NOTIFICATION_HISTORY,
                "通知历史",
                "查看提醒、推迟与完成轨迹",
                OrbitIconName.bell,
                "notification history 通知历史 提醒",
                "设置",
            ),
            PaletteCommand(
                CommandId.GO_HOLIDAY_CACHE,
                "节假日管理",
                "按年更新节假日缓存",
                OrbitIconName.calendarDays,
                "holiday 节假日 缓存 更新",
                "设置",
            ),
            PaletteCommand(
                CommandId.GO_STORAGE_CLEANUP,
                "存储清理",
                "清理通知历史、节假日缓存与自动备份",
                OrbitIconName.archive,
                "storage cleanup 存储 清理",
                "设置",
            ),
            PaletteCommand(
                CommandId.GO_ABOUT,
                "关于 Orbit",
                "版本、更新日志、开源组件与许可",
                OrbitIconName.fileText,
                "about 关于 版本 更新日志 开源 许可",
                "设置",
            ),
            PaletteCommand(
                CommandId.TOGGLE_HIDE_COMPLETED,
                "切换隐藏已完成",
                "列表隐藏 / 显示已完成任务",
                OrbitIconName.checkCircle2,
                "hide completed show completed 隐藏已完成 显示已完成 已完成 快捷视图",
                "动作",
            ),
            PaletteCommand(
                CommandId.QUICK_VIEW_MY_DAY,
                "我的一天",
                "只看今天要做的任务",
                OrbitIconName.sun,
                "quick view my day 我的一天 快捷视图",
                "导航",
            ),
            PaletteCommand(
                CommandId.QUICK_VIEW_TODAY,
                "今天",
                "今天到期与逾期任务",
                OrbitIconName.calendar,
                "quick view today 今天 快捷视图",
                "导航",
            ),
            PaletteCommand(
                CommandId.QUICK_VIEW_UPCOMING,
                "计划内",
                "所有有截止日的未完成任务",
                OrbitIconName.calendarDays,
                "quick view upcoming 计划内 即将到来 快捷视图",
                "导航",
            ),
            PaletteCommand(
                CommandId.QUICK_VIEW_NEXT_7_DAYS,
                "近7天",
                "未来七天内到期的任务",
                OrbitIconName.calendarRange,
                "quick view next 7 days week 近7天 本周 快捷视图",
                "导航",
            ),
            PaletteCommand(
                CommandId.QUICK_VIEW_ALL,
                "全部任务",
                "全部待办清单",
                OrbitIconName.list,
                "quick view all 全部任务 快捷视图",
                "导航",
            ),
            PaletteCommand(
                CommandId.QUICK_VIEW_OPEN,
                "未完成",
                "只看未完成任务",
                OrbitIconName.circleDot,
                "quick view open undone 未完成 快捷视图",
                "导航",
            ),
            PaletteCommand(
                CommandId.QUICK_VIEW_DONE,
                "已完成",
                "按完成日回看已完成任务",
                OrbitIconName.checkCircle2,
                "quick view done completed 已完成 快捷视图",
                "导航",
            ),
            PaletteCommand(
                CommandId.QUICK_VIEW_FAVORITE,
                "收藏",
                "只看收藏任务",
                OrbitIconName.star,
                "quick view favorite star 收藏 快捷视图",
                "导航",
            ),
            PaletteCommand(
                CommandId.QUICK_VIEW_NO_DATE,
                "无日期",
                "没有截止日的未完成任务",
                OrbitIconName.calendarX,
                "quick view no date 无日期 快捷视图",
                "导航",
            ),
        )

    fun byId(id: CommandId): PaletteCommand = all.first { it.id == id }

    /** 命令面板过滤与排序：标题优先，其次关键词/副标题；同分保持目录顺序。 */
    fun search(query: String): List<Pair<PaletteCommand, FuzzyMatch?>> {
        if (query.isBlank()) return all.map { it to null }
        val indexed = all.withIndex()
        return indexed
            .mapNotNull { (index, command) ->
                val match =
                    fuzzyMatch(query, command.title)
                        ?: fuzzyMatch(query, command.keywords)
                        ?: fuzzyMatch(query, command.subtitle)
                if (match == null) null else Triple(index, command, match)
            }.sortedWith(compareByDescending<Triple<Int, PaletteCommand, FuzzyMatch>> { it.third.score }.thenBy { it.first })
            .map { it.second to it.third }
    }
}

data class FuzzyMatch(
    val score: Int,
    val ranges: List<IntRange>,
)

/**
 * 子序列模糊匹配（大小写不敏感、忽略查询内空白）：连续命中、词边界与靠前命中
 * 加分，返回按原文本索引的高亮区间；不匹配返回 null。
 */
fun fuzzyMatch(
    query: String,
    text: String,
): FuzzyMatch? {
    val q = query.filterNot { it.isWhitespace() }
    if (q.isEmpty()) return FuzzyMatch(0, emptyList())
    if (text.isEmpty() || q.length > text.length) return null
    var qi = 0
    var score = 0
    var last = -2
    val ranges = ArrayList<IntRange>()
    var rangeStart = -1
    for (i in text.indices) {
        if (qi >= q.length) break
        if (!text[i].equals(q[qi], ignoreCase = true)) continue
        if (i == last + 1) {
            score += 10
        } else {
            score += 2
            if (i == 0 || !text[i - 1].isLetterOrDigit()) score += 5
            if (rangeStart >= 0) {
                ranges += rangeStart..last
                rangeStart = -1
            }
        }
        if (rangeStart < 0) {
            rangeStart = i
            score += (8 - i / 4).coerceAtLeast(0)
        }
        last = i
        qi++
    }
    if (qi < q.length) return null
    if (rangeStart >= 0) ranges += rangeStart..last
    return FuzzyMatch(score, ranges)
}
