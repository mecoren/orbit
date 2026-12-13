package cn.wait.orbit.cmp.data

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.model.Activity
import cn.wait.orbit.cmp.data.model.AppSettings
import cn.wait.orbit.cmp.data.model.Comment
import cn.wait.orbit.cmp.data.model.Label
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.Reminder
import cn.wait.orbit.cmp.data.model.Subtask
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.model.TaskTemplate
import cn.wait.orbit.cmp.data.model.statusLabel
import kotlin.time.Clock
import kotlinx.serialization.json.Json

/**
 * 本地仓库：全部写路径同步更新不可变快照并落盘。
 *
 * 页面永远通过本类读数据（Compose state 自动订阅），不直接持有集合；
 * 软删 = deletedAt 非空（回收站），物理删除只发生在 purge 路径。每次
 * 变更保存整份 JSON —— 当前数据规模（千级任务）下单次 < 5ms，换取
 * 崩溃后零丢失与可测试性。
 */
class OrbitRepository(private val storage: OrbitStorage) {

    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
    }

    var data: OrbitData by mutableStateOf(load())
        private set

    private fun load(): OrbitData {
        val raw = runCatching { storage.read() }.getOrNull()
        if (!raw.isNullOrBlank()) {
            runCatching { return json.decodeFromString(OrbitData.serializer(), raw) }
        }
        return SeedData.build().also { persist(it) }
    }

    private fun persist(value: OrbitData = data) {
        runCatching { storage.write(json.encodeToString(OrbitData.serializer(), value)) }
    }

    private fun mutate(block: (OrbitData) -> OrbitData) {
        data = block(data)
        persist()
    }

    /** 撤销用：整体恢复变更前快照（列表结构共享，成本极低）。 */
    fun restore(snapshot: OrbitData) {
        data = snapshot
        persist()
    }

    // ── 读 ────────────────────────────────────────────────

    val tasks: List<Task> get() = data.tasks
    val projects: List<Project> get() = data.projects
    val labels: List<Label> get() = data.labels
    val templates: List<TaskTemplate> get() = data.templates
    val settings: AppSettings get() = data.settings

    val activeTasks: List<Task> get() = data.tasks.filter { !it.inTrash }
    val trashTasks: List<Task> get() = data.tasks.filter { it.inTrash }
    val activeProjects: List<Project> get() = data.projects.filter { !it.archived }
    val archivedProjects: List<Project> get() = data.projects.filter { it.archived }

    fun task(id: Long): Task? = data.tasks.firstOrNull { it.id == id }
    fun project(id: Long?): Project? = id?.let { pid -> data.projects.firstOrNull { it.id == pid } }
    fun label(id: Long): Label? = data.labels.firstOrNull { it.id == id }
    fun labelsOf(task: Task): List<Label> = task.labelIds.mapNotNull(::label)
    fun subtaskProgress(task: Task): Pair<Int, Int> =
        task.subtasks.count { it.done } to task.subtasks.size

    fun openCount(projectId: Long): Int =
        data.tasks.count { !it.inTrash && !it.done && it.projectId == projectId }

    fun allOpenTaskCount(): Int = data.tasks.count { !it.inTrash && !it.done }

    fun projectTaskCount(projectId: Long): Int =
        data.tasks.count { !it.inTrash && it.projectId == projectId }

    fun sortedProjects(): List<Project> = data.projects
        .filter { !it.archived }
        .sortedWith(compareBy<Project> { it.parentId != null }.thenBy { it.sortOrder })

    // ── 任务写 ─────────────────────────────────────────────

    fun createTask(draft: TaskDraft): Long {
        val today = todayLocal().epochDay()
        val now = Clock.System.now().toEpochMilliseconds()
        var next = data.nextId
        val taskId = next++
        val subtasks = draft.subtaskTitles.filter { it.isNotBlank() }.mapIndexed { index, text ->
            Subtask(next++, text, position = index)
        }
        val reminder = draft.reminderAt?.let { Reminder(next++, it, title = draft.title) }
        val task = Task(
            id = taskId,
            uuid = "task-$taskId-$now",
            title = draft.title.trim(),
            description = draft.description?.takeIf { it.isNotBlank() },
            projectId = draft.projectId,
            priority = draft.priority.coerceIn(0, 5),
            dueDate = draft.dueDate,
            dueTime = draft.dueTime,
            myDayDate = if (draft.myDay) today else null,
            labelIds = draft.labelIds,
            subtasks = subtasks,
            reminders = reminder?.let { listOf(it) } ?: emptyList(),
            position = (data.tasks.minOfOrNull { it.position } ?: 0) - 1,
            createdAt = today,
            updatedAt = today,
            activities = listOf(Activity(now, "create", "创建了任务", now)),
        )
        mutate {
            it.copy(
                tasks = listOf(task) + it.tasks,
                nextId = next,
            )
        }
        return taskId
    }

    fun updateTask(id: Long, activityDetail: String? = null, block: (Task) -> Task) {
        val today = todayLocal().epochDay()
        val now = Clock.System.now().toEpochMilliseconds()
        mutate { d ->
            d.copy(tasks = d.tasks.map { task ->
                if (task.id != id) task
                else {
                    val updated = block(task).copy(updatedAt = today)
                    if (activityDetail != null) {
                        updated.copy(
                            activities = updated.activities + Activity(
                                now + updated.activities.size,
                                "update",
                                activityDetail,
                                now,
                            ),
                        )
                    } else {
                        updated
                    }
                }
            })
        }
    }

    data class ToggleResult(val task: Task, val nowDone: Boolean, val spawned: Task?)

    /**
     * 勾选完成/取消完成。重复任务在完成时派生下一实例（同日/周/月），
     * 下一实例保留标签与子任务结构但清空完成态，并重置提醒。
     */
    fun toggleDone(id: Long): ToggleResult? {
        val task = task(id) ?: return null
        val today = todayLocal().epochDay()
        val now = Clock.System.now().toEpochMilliseconds()
        if (task.done) {
            val reopened = task.copy(
                status = TaskStatus.PENDING,
                doneAt = null,
                updatedAt = today,
                activities = task.activities + Activity(now, "reopen", "重新打开任务", now),
            )
            mutate { d -> d.copy(tasks = d.tasks.map { if (it.id == id) reopened else it }) }
            return ToggleResult(reopened, false, null)
        }

        val completed = task.copy(
            status = TaskStatus.DONE,
            doneAt = today,
            updatedAt = today,
            percentDone = 100,
            activities = task.activities + Activity(now, "done", "完成了任务", now),
        )
        var nextId = data.nextId
        val spawned = if (task.repeatDays > 0) {
            val base = if (task.repeatFromDone) today else (task.dueDate ?: today)
            val nextDue = base + task.repeatDays
            val id2 = nextId++
            completed.copy(
                id = id2,
                uuid = "task-$id2-${now + 1}",
                status = TaskStatus.PENDING,
                doneAt = null,
                percentDone = 0,
                dueDate = nextDue,
                myDayDate = null,
                reminders = emptyList(),
                comments = emptyList(),
                activities = listOf(Activity(now + 1, "create", "由重复任务创建", now + 1)),
                subtasks = task.subtasks.map { it.copy(id = nextId++, done = false) },
                createdAt = today,
                updatedAt = today,
                position = (data.tasks.minOfOrNull { it.position } ?: 0) - 1,
            )
        } else {
            null
        }
        mutate { d ->
            d.copy(
                tasks = d.tasks.map { if (it.id == id) completed else it } + listOfNotNull(spawned),
                nextId = nextId,
            )
        }
        return ToggleResult(task, true, spawned)
    }

    fun softDelete(id: Long) {
        val today = todayLocal().epochDay()
        updateTask(id) { it.copy(deletedAt = today) }
    }

    fun restoreTask(id: Long) {
        updateTask(id) { it.copy(deletedAt = null) }
    }

    fun purgeTask(id: Long) {
        mutate { d -> d.copy(tasks = d.tasks.filterNot { it.id == id }) }
    }

    fun emptyTrash(): Int {
        val count = trashTasks.size
        mutate { d -> d.copy(tasks = d.tasks.filterNot { it.inTrash }) }
        return count
    }

    fun purgeExpired(): Int {
        val threshold = todayLocal().epochDay() - settings.trashRetentionDays
        val expired = data.tasks.filter { it.inTrash && (it.deletedAt ?: Int.MAX_VALUE) < threshold }
        if (expired.isNotEmpty()) {
            mutate { d -> d.copy(tasks = d.tasks.filterNot { it.inTrash && (it.deletedAt ?: Int.MAX_VALUE) < threshold }) }
        }
        return expired.size
    }

    fun toggleFavorite(id: Long) {
        updateTask(id) { it.copy(favorite = !it.favorite) }
    }

    fun setMyDay(id: Long, enabled: Boolean) {
        val today = todayLocal().epochDay()
        updateTask(id) { it.copy(myDayDate = if (enabled) today else null) }
    }

    fun setPriority(id: Long, priority: Int) {
        updateTask(id, "优先级：${Priority.label(priority)}") { it.copy(priority = priority.coerceIn(0, 5)) }
    }

    fun setStatus(id: Long, status: TaskStatus) {
        val today = todayLocal().epochDay()
        updateTask(id, "状态：${statusLabel(status)}") {
            it.copy(
                status = status,
                doneAt = if (status == TaskStatus.DONE) (it.doneAt ?: today) else null,
            )
        }
    }

    fun setDue(id: Long, epochDay: Int?, timeMinutes: Int? = null) {
        updateTask(id, if (epochDay == null) "清除了截止日期" else "截止日期：${epochDay}") {
            it.copy(dueDate = epochDay, dueTime = timeMinutes)
        }
    }

    fun setProject(id: Long, projectId: Long?) {
        updateTask(id, if (projectId == null) "移出项目" else "更换项目") { it.copy(projectId = projectId) }
    }

    fun setDescription(id: Long, description: String) {
        updateTask(id, "更新了描述") { it.copy(description = description.takeIf { d -> d.isNotBlank() }) }
    }

    fun toggleLabel(id: Long, labelId: Long) = updateTask(id) { task ->
        val ids = if (labelId in task.labelIds) task.labelIds - labelId else task.labelIds + labelId
        task.copy(labelIds = ids)
    }

    fun setRepeat(id: Long, days: Int) {
        updateTask(id, if (days == 0) "关闭重复" else "重复：每 $days 天") { it.copy(repeatDays = days) }
    }

    fun moveTask(id: Long, position: Int) = updateTask(id) { it.copy(position = position) }

    fun duplicateTask(id: Long): Long? {
        val source = task(id) ?: return null
        val now = Clock.System.now().toEpochMilliseconds()
        var next = data.nextId
        val id2 = next++
        val copy = source.copy(
            id = id2,
            uuid = "task-$id2-$now",
            title = "${source.title}（副本）",
            status = TaskStatus.PENDING,
            doneAt = null,
            percentDone = 0,
            favorite = false,
            myDayDate = null,
            reminders = emptyList(),
            comments = emptyList(),
            activities = listOf(Activity(now, "create", "复制自任务", now)),
            subtasks = source.subtasks.map { it.copy(id = next++, done = false) },
            createdAt = todayLocal().epochDay(),
            updatedAt = todayLocal().epochDay(),
            deletedAt = null,
            position = (data.tasks.minOfOrNull { it.position } ?: 0) - 1,
        )
        mutate { it.copy(tasks = listOf(copy) + it.tasks, nextId = next) }
        return id2
    }

    // ── 子任务 / 评论 / 提醒 ───────────────────────────────

    fun addSubtask(taskId: Long, title: String) {
        if (title.isBlank()) return
        var next = data.nextId
        val id = next++
        mutate { d ->
            d.copy(
                tasks = d.tasks.map {
                    if (it.id == taskId) it.copy(
                        subtasks = it.subtasks + Subtask(id, title.trim(), position = it.subtasks.size),
                        percentDone = percentOf(it.subtasks + Subtask(id, title.trim())),
                    ) else it
                },
                nextId = next,
            )
        }
    }

    fun toggleSubtask(taskId: Long, subtaskId: Long) {
        mutate { d ->
            d.copy(tasks = d.tasks.map { task ->
                if (task.id != taskId) task
                else {
                    val subs = task.subtasks.map { if (it.id == subtaskId) it.copy(done = !it.done) else it }
                    task.copy(subtasks = subs, percentDone = percentOf(subs))
                }
            })
        }
    }

    fun deleteSubtask(taskId: Long, subtaskId: Long) {
        mutate { d ->
            d.copy(tasks = d.tasks.map { task ->
                if (task.id != taskId) task
                else {
                    val subs = task.subtasks.filterNot { it.id == subtaskId }
                    task.copy(subtasks = subs, percentDone = percentOf(subs))
                }
            })
        }
    }

    private fun percentOf(subs: List<Subtask>): Int =
        if (subs.isEmpty()) 0 else subs.count { it.done } * 100 / subs.size

    fun addComment(taskId: Long, content: String) {
        if (content.isBlank()) return
        var next = data.nextId
        val id = next++
        val at = Clock.System.now().toEpochMilliseconds()
        mutate { d ->
            d.copy(
                tasks = d.tasks.map {
                    if (it.id == taskId) it.copy(comments = it.comments + Comment(id, content.trim(), at)) else it
                },
                nextId = next,
            )
        }
    }

    fun deleteComment(taskId: Long, commentId: Long) {
        mutate { d ->
            d.copy(tasks = d.tasks.map {
                if (it.id == taskId) it.copy(comments = it.comments.filterNot { c -> c.id == commentId }) else it
            })
        }
    }

    fun addReminder(taskId: Long, remindAt: Long) {
        var next = data.nextId
        val id = next++
        mutate { d ->
            d.copy(
                tasks = d.tasks.map {
                    if (it.id == taskId) it.copy(reminders = it.reminders + Reminder(id, remindAt)) else it
                },
                nextId = next,
            )
        }
    }

    fun deleteReminder(taskId: Long, reminderId: Long) {
        mutate { d ->
            d.copy(tasks = d.tasks.map {
                if (it.id == taskId) it.copy(reminders = it.reminders.filterNot { r -> r.id == reminderId }) else it
            })
        }
    }

    // ── 项目 ───────────────────────────────────────────────

    fun createProject(title: String, hexColor: String, parentId: Long? = null): Long {
        var next = data.nextId
        val id = next++
        val project = Project(
            id = id,
            uuid = "project-$id-${Clock.System.now().toEpochMilliseconds()}",
            title = title.trim(),
            hexColor = hexColor,
            sortOrder = (data.projects.maxOfOrNull { it.sortOrder } ?: -1) + 1,
            parentId = parentId,
        )
        mutate { it.copy(projects = it.projects + project, nextId = next) }
        return id
    }

    fun updateProject(id: Long, block: (Project) -> Project) {
        mutate { d -> d.copy(projects = d.projects.map { if (it.id == id) block(it) else it }) }
    }

    fun archiveProject(id: Long) = updateProject(id) { it.copy(archived = true) }
    fun restoreProject(id: Long) = updateProject(id) { it.copy(archived = false) }

    /** 项目下有未完成任务时拒绝删除（对齐 Flutter 删除保护）。 */
    fun deleteProject(id: Long): Boolean {
        if (openCount(id) > 0) return false
        val today = todayLocal().epochDay()
        mutate { d ->
            d.copy(
                projects = d.projects.filterNot { it.id == id },
                tasks = d.tasks.map { if (it.projectId == id) it.copy(projectId = null, updatedAt = today) else it },
            )
        }
        return true
    }

    fun moveProjectToParent(id: Long, parentId: Long?) {
        if (id == parentId) return
        updateProject(id) { it.copy(parentId = parentId) }
    }

    fun markProjectReviewed(id: Long) {
        val today = todayLocal().epochDay()
        updateProject(id) { it.copy(reviewLastAt = today, reviewSnoozeUntil = null) }
    }

    fun snoozeProjectReview(id: Long, days: Int) {
        val today = todayLocal().epochDay()
        updateProject(id) { it.copy(reviewSnoozeUntil = today + days) }
    }

    fun projectsDueForReview(): List<Project> {
        val today = todayLocal().epochDay()
        return activeProjects.filter { p ->
            val interval = p.reviewIntervalDays ?: return@filter false
            val snooze = p.reviewSnoozeUntil
            if (snooze != null && snooze > today) return@filter false
            val last = p.reviewLastAt ?: (today - interval - 1)
            last + interval <= today
        }
    }

    // ── 标签 ───────────────────────────────────────────────

    fun createLabel(title: String, hexColor: String): Long {
        var next = data.nextId
        val id = next++
        mutate { it.copy(labels = it.labels + Label(id, title.trim(), hexColor), nextId = next) }
        return id
    }

    fun updateLabel(id: Long, title: String, hexColor: String) {
        mutate { d -> d.copy(labels = d.labels.map { if (it.id == id) it.copy(title = title, hexColor = hexColor) else it }) }
    }

    fun deleteLabel(id: Long) {
        mutate { d ->
            d.copy(
                labels = d.labels.filterNot { it.id == id },
                tasks = d.tasks.map { if (id in it.labelIds) it.copy(labelIds = it.labelIds - id) else it },
            )
        }
    }

    // ── 模板 ───────────────────────────────────────────────

    fun createTemplate(template: TaskTemplate): Long {
        var next = data.nextId
        val id = next++
        mutate { it.copy(templates = it.templates + template.copy(id = id), nextId = next) }
        return id
    }

    fun deleteTemplate(id: Long) {
        mutate { d -> d.copy(templates = d.templates.filterNot { it.id == id }) }
    }

    fun applyTemplate(templateId: Long): Long? {
        val template = templates.firstOrNull { it.id == templateId } ?: return null
        val today = todayLocal().epochDay()
        return createTask(
            TaskDraft(
                title = template.title,
                projectId = template.projectId,
                priority = template.priority,
                dueDate = template.dueOffsetDays?.let { today + it },
                labelIds = template.labelIds,
                subtaskTitles = template.subtaskTitles,
            ),
        )
    }

    // ── 设置 / 检索 / 统计 ────────────────────────────────

    fun updateSettings(block: (AppSettings) -> AppSettings) {
        mutate { it.copy(settings = block(it.settings)) }
    }

    data class SearchResult(
        val tasks: List<Task>,
        val projects: List<Project>,
        val comments: List<Pair<Task, Comment>>,
    )

    fun search(keyword: String): SearchResult {
        val q = keyword.trim()
        if (q.isEmpty()) return SearchResult(emptyList(), emptyList(), emptyList())
        return SearchResult(
            tasks = activeTasks.filter {
                it.title.contains(q, true) || it.description?.contains(q, true) == true
            }.sortedBy { it.dueDate ?: Int.MAX_VALUE },
            projects = data.projects.filter { it.title.contains(q, true) },
            comments = activeTasks.flatMap { task ->
                task.comments.filter { it.content.contains(q, true) }.map { task to it }
            },
        )
    }

    fun resetToSeed() {
        data = SeedData.build()
        persist()
    }
}
