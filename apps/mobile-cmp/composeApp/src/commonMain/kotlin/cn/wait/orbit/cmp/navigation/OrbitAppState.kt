package cn.wait.orbit.cmp.navigation

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.isoDayNumber
import cn.wait.orbit.cmp.core.time.startOfWeek
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.CloudSyncService
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.model.NavModule
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.core.time.number
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** 轻提示（顶部浮卡）：actionLabel 非空时提供撤销等动作。 */
data class ToastState(
    val id: Long,
    val text: String,
    val actionLabel: String? = null,
    val onAction: (() -> Unit)? = null,
)

/** 可作为宽屏左侧主栏的任务来源页（Expanded 主从分栏判定；HomeShell 与返回优先级共用）。 */
fun supportsWideMaster(screen: Screen): Boolean =
    when (screen) {
        Screen.Today, Screen.Sidebar, Screen.Calendar, Screen.Matrix, Screen.Search, Screen.Logbook,
        is Screen.TaskList -> true
        else -> false
    }

/**
 * 应用导航状态机。
 *
 * 每个导航模块独立持栈（对齐 Flutter StatefulShellRoute.indexedStack）；
 * 换模块保存原栈，返回先弹当前模块栈，栈底再返回则交系统退出。
 * 底栏只显示启用模块的前 4 个，其余进「更多」；启用顺序由设置页维护。
 */
class OrbitAppState(val repo: OrbitRepository) {

    var activeModule by mutableStateOf(
        repo.settings.enabledModules.firstOrNull() ?: NavModule.TODAY,
    )
        private set

    var toast by mutableStateOf<ToastState?>(null)
        private set

    /** 底部「更多」模块菜单展开态（根快捷键/返回守卫与 HomeShell 菜单共享）。 */
    var moreMenuExpanded by mutableStateOf(false)

    /** 日历当前选中日（全局快速添加按它取默认日期）。 */
    var calendarSelectedDay by mutableStateOf(todayLocal().epochDay())

    /** 日历显示的年/月（年视图跳回时复用）。 */
    var calendarYear by mutableStateOf(todayLocal().year)
    var calendarMonth by mutableStateOf(todayLocal().month.number)

    /** 列表 ⋮「保存为筛选器」带入构建器的预填条件（消费后清空）。 */
    var pendingSavedFilterDraft by mutableStateOf<cn.wait.orbit.cmp.data.model.TaskFilterConditions?>(null)
        private set

    private val stacks = mutableStateMapOf<NavModule, androidx.compose.runtime.snapshots.SnapshotStateList<Screen>>()
    /** 跨模块访问历史（LIFO、相邻去重、上限 32；对齐 Flutter OrbitNavHistory）。 */
    private val moduleHistory = mutableListOf<NavModule>()
    // bounded: 6 项最近命令（本机设置持久化，去重、最新在前；未知 id 读取时忽略）
    private val recentCommandIds =
        ArrayList<CommandId>(6).also { list ->
            repo.settings.recentCommands.forEach { name ->
                CommandId.entries.firstOrNull { it.name == name }?.let { id ->
                    if (id !in list) list += id
                }
            }
            while (list.size > 6) list.removeAt(list.lastIndex)
        }
    private var toastSeq = 0L

    val enabledModules: List<NavModule> get() = repo.settings.enabledModules
    val bottomModules: List<NavModule> get() = enabledModules.take(4)
    val moreModules: List<NavModule> get() = enabledModules.drop(4)

    private fun rootOf(module: NavModule): Screen = when (module) {
        NavModule.TODAY -> Screen.Today
        NavModule.SIDEBAR -> Screen.Sidebar
        NavModule.CALENDAR -> Screen.Calendar
        NavModule.MATRIX -> Screen.Matrix
        NavModule.STATS -> Screen.Stats
        NavModule.SEARCH -> Screen.Search
        NavModule.TRASH -> Screen.Trash
        NavModule.SETTINGS -> Screen.Settings
    }

    fun stack(module: NavModule = activeModule): androidx.compose.runtime.snapshots.SnapshotStateList<Screen> =
        stacks.getOrPut(module) { mutableStateListOf(rootOf(module)) }

    val currentScreen: Screen get() = stack().last()
    val canGoBack: Boolean get() = stack().size > 1

    /** 最近一次页面栈操作方向：true=入栈（新页自右滑入），false=出栈（回到上一页）。 */
    var navForward by mutableStateOf(true)
        private set

    /** 多步编辑历史（会话内有界 20 步）：UI 只订阅下面四个镜像状态。 */
    private val editHistory = cn.wait.orbit.cmp.data.EditHistory()

    var canUndo by mutableStateOf(false)
        private set
    var canRedo by mutableStateOf(false)
        private set
    var undoLabel by mutableStateOf<String?>(null)
        private set
    var redoLabel by mutableStateOf<String?>(null)
        private set

    private fun syncHistoryState() {
        canUndo = editHistory.canUndo
        canRedo = editHistory.canRedo
        undoLabel = editHistory.undoLabel
        redoLabel = editHistory.redoLabel
    }

    /** 宽屏 Expanded 布局（主从分栏由 HomeShell 按窗口宽度维护）。 */
    var expandedLayout by mutableStateOf(false)
        private set

    /** Expanded 主从分栏当前是否生效（任务来源页 + 详情右栏；壳层与返回优先级共用同一判据）。 */
    val wideSplitActive: Boolean
        get() {
            if (!expandedLayout) return false
            val current = stack()
            return current.size >= 2 &&
                current.last() is Screen.Detail &&
                supportsWideMaster(current[current.size - 2])
        }

    fun updateExpandedLayout(expanded: Boolean) {
        if (expandedLayout != expanded) expandedLayout = expanded
    }

    /** 是否还有可回退的跨模块历史（模块栈底返回上一操作模块，对齐 Flutter goBack）。 */
    val hasModuleHistory: Boolean
        get() = moduleHistory.any { it != activeModule && it in enabledModules }

    fun selectModule(module: NavModule) {
        if (module == activeModule) {
            // 重复点击当前页签：弹回该模块根页（对齐 Flutter 同分支
            // `goToModule(initialLocation: true)` 的语义）。
            val current = stack(module)
            if (current.size > 1) {
                navForward = false
                current.clear()
                current.add(rootOf(module))
            }
            return
        }
        moduleHistory.remove(module)
        if (moduleHistory.lastOrNull() != activeModule) {
            moduleHistory.add(activeModule)
            if (moduleHistory.size > 32) moduleHistory.removeAt(0)
        }
        activeModule = module
        stack(module)
    }

    /** 当前页签内推入页面（详情/子页），返回键逐层弹出。 */
    fun navigate(screen: Screen) {
        navForward = true
        stack().add(screen)
    }

    fun replaceCurrent(screen: Screen) {
        navForward = true
        val current = stack()
        current[current.lastIndex] = screen
    }

    /** 移除当前页（保存后关闭编辑页等场景）。 */
    fun closeCurrent() {
        val current = stack()
        if (current.size > 1) {
            navForward = false
            current.removeAt(current.lastIndex)
        }
    }

    /** 返回上一页；栈底先回上一操作模块（保持其页面栈），无历史返回 false 交平台退出。 */
    fun back(): Boolean {
        val current = stack()
        if (current.size > 1) {
            navForward = false
            current.removeAt(current.lastIndex)
            return true
        }
        while (moduleHistory.isNotEmpty()) {
            val prev = moduleHistory.removeAt(moduleHistory.lastIndex)
            if (prev != activeModule && prev in enabledModules) {
                activeModule = prev
                stack(prev)
                return true
            }
        }
        return false
    }

    fun openTask(taskId: Long) {
        if (expandedLayout && currentScreen is Screen.Detail) {
            // 宽屏主从分栏已打开详情时点另一任务：原地替换右栏，不叠加第二层详情。
            navForward = true
            replaceCurrent(Screen.Detail(taskId))
        } else {
            navigate(Screen.Detail(taskId))
        }
    }

    fun openTaskList(spec: TaskListSpec) = navigate(Screen.TaskList(spec))

    /** 打开快捷视图列表（侧栏与命令面板共用；完成档默认展示已完成）。 */
    fun openQuickView(view: QuickView) {
        openTaskList(
            TaskListSpec(
                title = view.label,
                quickView = view,
                showCompletedDefault = view == QuickView.DONE,
            ),
        )
    }

    /**
     * 切换列表隐藏已完成：列表以「已完成」折叠卡承载完成行（展开 = 显示），
     * 切换折叠态并同步 `hideCompleted` 偏好（命令面板与列表 ⋮ 菜单共用同一状态）。
     */
    fun toggleHideCompleted() {
        repo.updateSettings { settings ->
            val show = !settings.doneSectionOpen
            settings.copy(doneSectionOpen = show, hideCompleted = !show)
        }
    }

    /** 打开筛选器页并带入当前列表条件，进入后自动弹出预填的构建器（对齐 Flutter）。 */
    fun openSavedFiltersWithDraft(conditions: cn.wait.orbit.cmp.data.model.TaskFilterConditions) {
        pendingSavedFilterDraft = conditions
        navigate(Screen.SavedFilters)
    }

    fun consumeSavedFilterDraft(): cn.wait.orbit.cmp.data.model.TaskFilterConditions? {
        val draft = pendingSavedFilterDraft
        pendingSavedFilterDraft = null
        return draft
    }

    fun quickAddDefaults(): QuickAddDefaults {
        val today = todayLocal()
        val todayDay = today.epochDay()
        // 对齐 Flutter quickViewCreateDefaults：快捷视图内新建自动带视图标记，
        // 防止任务创建后不满足过滤条件立刻从当前视图消失。
        fun viewDefaults(view: QuickView?): QuickAddDefaults = when (view) {
            QuickView.MY_DAY -> QuickAddDefaults(myDay = true)
            QuickView.TODAY, QuickView.UPCOMING ->
                QuickAddDefaults(dueDate = todayDay, dueTime = 18 * 60, applyViewDueHour = true)
            QuickView.NEXT_7_DAYS -> {
                // 周内（周一~周五）锚当周周五 18:00；周末锚周日 18:00。
                val offset = if (today.dayOfWeek.isoDayNumber in 1..5) 4 else 6
                QuickAddDefaults(
                    dueDate = today.startOfWeek().epochDay() + offset,
                    dueTime = 18 * 60,
                    applyViewDueHour = true,
                )
            }
            QuickView.FAVORITE -> QuickAddDefaults(favorite = true)
            else -> QuickAddDefaults()
        }
        return when (
            val screen =
                if (expandedLayout && currentScreen is Screen.Detail && stack().size > 1) {
                    stack()[stack().size - 2]
                } else {
                    currentScreen
                }
        ) {
            is Screen.Today -> viewDefaults(
                runCatching { QuickView.valueOf(repo.settings.todayQuickView) }.getOrDefault(QuickView.TODAY),
            )
            is Screen.Calendar -> QuickAddDefaults(dueDate = calendarSelectedDay)
            is Screen.TaskList -> viewDefaults(screen.spec.quickView).copy(projectId = screen.spec.projectId)
            is Screen.ProjectEdit -> QuickAddDefaults(projectId = screen.projectId)
            else -> QuickAddDefaults()
        }
    }

    /** 下拉刷新：已配置云同步时执行一次完整双向同步（拉取+推送；失败静默，不打断手势）。 */
    suspend fun refreshData() {
        val cfg = repo.settings.syncConfig
        if (!cfg.enabled || cfg.serverUrl.isBlank()) return
        if (!repo.syncCryptoConfigured || !repo.syncCryptoUnlocked) return
        withContext(Dispatchers.Default) {
            runCatching { CloudSyncService(repo).sync(cfg) }
        }
    }

    fun showToast(text: String, actionLabel: String? = null, onAction: (() -> Unit)? = null) {
        toast = ToastState(++toastSeq, text, actionLabel, onAction)
    }

    /** 记录命令面板最近执行项：内存 LRU 同步回本机设置（重启后保留，未知 id 忽略）。 */
    fun rememberCommand(id: CommandId) {
        recentCommandIds.remove(id)
        recentCommandIds.add(0, id)
        while (recentCommandIds.size > 6) recentCommandIds.removeAt(recentCommandIds.lastIndex)
        val encoded = recentCommandIds.map { it.name }
        if (repo.settings.recentCommands != encoded) {
            repo.updateSettings { it.copy(recentCommands = encoded) }
        }
    }

    fun recentCommands(): List<CommandId> = recentCommandIds.toList()

    /** 搜索页最近搜索（本机偏好，读取清洗；与 recentCommands 同口径）。 */
    fun recentSearches(): List<String> =
        cn.wait.orbit.cmp.data.RecentSearches.normalize(repo.settings.recentSearches)

    fun rememberSearch(raw: String) {
        val current = repo.settings.recentSearches
        val next = cn.wait.orbit.cmp.data.RecentSearches.add(raw, current)
        if (next != current) repo.updateSettings { it.copy(recentSearches = next) }
    }

    fun removeRecentSearch(raw: String) {
        val current = repo.settings.recentSearches
        val next = cn.wait.orbit.cmp.data.RecentSearches.remove(raw, current)
        if (next != current) repo.updateSettings { it.copy(recentSearches = next) }
    }

    fun clearRecentSearches() {
        if (repo.settings.recentSearches.isNotEmpty()) {
            repo.updateSettings { it.copy(recentSearches = emptyList()) }
        }
    }

    fun dismissToast() {
        toast = null
    }

    /**
     * 执行一次写操作并记入多步编辑历史：toast 提供「撤销」，撤销后 toast 提供
     * 「重做」；历史优先记录增量差分，不捕获整份快照。
     */
    fun <T> undoable(text: String, action: () -> T): T {
        val before = repo.data
        val result = action()
        recordUndoable(text, before)
        return result
    }

    /** 直接写操作（批量完成等）在 mutation 后登记历史并弹撤销轻提示。 */
    fun recordUndoable(text: String, before: cn.wait.orbit.cmp.data.model.OrbitData) {
        if (editHistory.record(text, before, repo.data)) {
            syncHistoryState()
            showToast(text, "撤销") { undo() }
        } else {
            showToast(text)
        }
    }

    /** 完成任务（携带多步历史撤销入口，供 TaskRow 使用）。 */
    fun completeTaskWithUndo(taskId: Long) {
        val before = repo.data
        val result = repo.toggleDone(taskId) ?: return
        val text = when {
            !result.nowDone -> "已恢复为待办"
            result.spawned != null -> "已完成 · 下一实例已排期"
            else -> "已完成"
        }
        recordUndoable(text, before)
    }

    fun deleteTaskWithUndo(taskId: Long) {
        val before = repo.data
        repo.softDelete(taskId)
        recordUndoable("已移入回收站", before)
    }

    fun setStatus(taskId: Long, status: TaskStatus) {
        val before = repo.data
        repo.setStatus(taskId, status)
        recordUndoable(if (status == TaskStatus.DONE) "已完成" else "状态已更新", before)
    }

    /** 撤销上一步；成功后 toast 提供「重做」。 */
    fun undo(): Boolean {
        val step = editHistory.undo() ?: return false
        applyEditStep(step)
        syncHistoryState()
        showToast("已撤销：${step.label}", "重做") { redo() }
        return true
    }

    /** 重做刚撤销的一步；成功后 toast 提供「撤销」。 */
    fun redo(): Boolean {
        val step = editHistory.redo() ?: return false
        applyEditStep(step)
        syncHistoryState()
        showToast("已重做：${step.label}", "撤销") { undo() }
        return true
    }

    private fun applyEditStep(step: cn.wait.orbit.cmp.data.EditStep) {
        val delta = step.delta
        if (delta != null) {
            repo.applyHistoryDelta(delta)
        } else {
            step.snapshot?.let(repo::restore)
        }
    }

    /** 清空编辑历史（分诊页等独立撤销流程接管时调用，避免历史栈错位）。 */
    fun clearEditHistory() {
        editHistory.clear()
        syncHistoryState()
    }

    fun updateEnabledModules(modules: List<NavModule>, disabled: List<NavModule>? = null) {
        repo.updateSettings { settings ->
            val nextDisabled = disabled ?: (
                settings.disabledModules.filter { it !in modules } +
                    NavModule.entries.filter { it !in modules && it !in settings.disabledModules }
                )
            settings.copy(enabledModules = modules, disabledModules = nextDisabled)
        }
        val active = activeModule
        if (active !in modules) {
            selectModule(modules.firstOrNull() ?: NavModule.TODAY)
        }
    }

    fun navigateToAbout() {
        selectModule(NavModule.SETTINGS)
        navigate(Screen.About)
    }
}
