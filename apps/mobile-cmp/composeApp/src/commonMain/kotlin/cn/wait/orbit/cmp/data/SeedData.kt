package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.holiday.HolidayData
import cn.wait.orbit.cmp.data.model.AppSettings
import cn.wait.orbit.cmp.data.model.Label
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.Subtask
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskStatus

/**
 * 首启种子数据：日期相对今天生成，保证打开即见「逾期 / 今天 / 未来」
 * 三段与一年的完成热力图。生成使用固定 LCG，重复运行结果稳定。
 */
object SeedData {

    fun build(): OrbitData {
        val today = todayLocal().epochDay()
        var id = 1L
        fun nextId(): Long = id++

        val projects = listOf(
            Project(nextId(), "p-work", "工作", hexColor = "#3B82F6", sortOrder = 0),
            Project(nextId(), "p-personal", "个人", hexColor = "#22C55E", sortOrder = 1),
            Project(nextId(), "p-study", "学习", hexColor = "#F59E0B", sortOrder = 2),
            Project(nextId(), "p-home", "家庭", hexColor = "#EC4899", sortOrder = 3),
        )
        val work = projects[0].id
        val personal = projects[1].id
        val study = projects[2].id
        val home = projects[3].id

        val labels = listOf(
            Label(nextId(), "重要", "#EF4444"),
            Label(nextId(), "会议", "#8B5CF6"),
            Label(nextId(), "外出", "#14B8A6"),
            Label(nextId(), "阅读", "#6366F1"),
        )
        val important = labels[0].id
        val meeting = labels[1].id
        val outside = labels[2].id
        val reading = labels[3].id

        val tasks = mutableListOf<Task>()
        var position = 0

        fun task(
            title: String,
            projectId: Long? = null,
            priority: Int = 0,
            dueOffset: Int? = null,
            dueTime: Int? = null,
            myDayOffset: Int? = null,
            labelIds: List<Long> = emptyList(),
            description: String? = null,
            favorite: Boolean = false,
            subtasks: List<Pair<String, Boolean>> = emptyList(),
            doneAt: Int? = null,
            repeatDays: Int = 0,
        ): Task {
            val tid = nextId()
            val due = dueOffset?.let { today + it }
            val done = doneAt != null
            return Task(
                id = tid,
                uuid = "seed-$tid",
                title = title,
                description = description,
                projectId = projectId,
                priority = priority,
                status = if (done) TaskStatus.DONE else TaskStatus.PENDING,
                doneAt = doneAt,
                dueDate = due,
                dueTime = dueTime,
                myDayDate = myDayOffset?.let { today + it },
                labelIds = labelIds,
                favorite = favorite,
                repeatDays = repeatDays,
                subtasks = subtasks.mapIndexed { index, (text, isDone) ->
                    Subtask(nextId(), text, isDone, index)
                },
                position = position++,
                createdAt = today - 6,
                updatedAt = epochDayStartMillis(today),
                percentDone = if (subtasks.isEmpty()) 0 else (subtasks.count { it.second } * 100 / subtasks.size),
            )
        }

        // 逾期段
        tasks += task(
            "提交季度项目复盘",
            work,
            priority = 4,
            dueOffset = -2,
            dueTime = 18 * 60,
            labelIds = listOf(important),
            description = "整理 Q4 里程碑、风险与下季度重点，发到项目群。",
            subtasks = listOf("收集团队数据" to true, "补齐风险清单" to false),
        )
        tasks += task("回复客户邮件", work, priority = 3, dueOffset = -1, dueTime = 10 * 60)
        tasks += task("续订域名", personal, dueOffset = -5, dueTime = 9 * 60)

        // 今天段
        tasks += task(
            "晨会同步进度",
            work,
            priority = 3,
            dueOffset = 0,
            dueTime = 9 * 60 + 30,
            myDayOffset = 0,
            labelIds = listOf(meeting),
        )
        tasks += task(
            "写移动端对齐方案",
            work,
            priority = 4,
            dueOffset = 0,
            dueTime = 15 * 60,
            myDayOffset = 0,
            labelIds = listOf(important),
            description = "CMP 复刻的三阶段计划与验收口径。",
            subtasks = listOf("梳理页面清单" to true, "列出桥接口径" to false, "排期" to false),
        )
        tasks += task(
            "跑步 5 公里",
            personal,
            priority = 2,
            dueOffset = 0,
            dueTime = 19 * 60,
            myDayOffset = 0,
            labelIds = listOf(outside),
        )
        tasks += task("读完《设计系统》第三章", study, priority = 2, dueOffset = 0, myDayOffset = 0, labelIds = listOf(reading))
        tasks += task("给家里打电话", home, priority = 1, myDayOffset = 0)

        // 未来段
        tasks += task("评审新版看板设计", work, priority = 3, dueOffset = 1, dueTime = 14 * 60, labelIds = listOf(meeting))
        tasks += task("整理读书笔记", study, priority = 1, dueOffset = 2, labelIds = listOf(reading))
        tasks += task("周末采购清单", home, dueOffset = 4)
        tasks += task("预约体检", personal, priority = 2, dueOffset = 7)
        tasks += task("月度账单核对", personal, priority = 2, dueOffset = 12)

        // 无日期段
        tasks += task("整理照片库", personal, priority = 0)
        tasks += task("研究 Compose 性能指标", study, priority = 2, favorite = true)

        // 已完成段（今天与最近）
        tasks += task("整理会议纪要", work, dueOffset = -1, doneAt = today - 1)
        tasks += task("修复登录页闪烁", work, priority = 3, dueOffset = -2, doneAt = today - 2)
        tasks += task("更新依赖版本", work, priority = 2, dueOffset = -3, doneAt = today - 3)
        tasks += task("整理桌面", personal, doneAt = today)

        // 一年完成历史：固定 LCG 让热力图有层次（不写入今天之前的逾期面）
        var state = 20261213L
        fun nextRandom(bound: Int): Int {
            state = (state * 6364136223846793005L + 1442695040888963407L)
            return ((state ushr 33) % bound).toInt()
        }
        for (offset in 1..364) {
            val day = today - offset
            val count = nextRandom(4)
            repeat(count) { index ->
                val tid = nextId()
                tasks += Task(
                    id = tid,
                    uuid = "seed-history-$tid",
                    title = "已完成事项 ${offset}-${index + 1}",
                    projectId = projects[nextRandom(projects.size)].id,
                    status = TaskStatus.DONE,
                    doneAt = day,
                    dueDate = day,
                    position = position++,
                    createdAt = day,
                    updatedAt = epochDayStartMillis(day),
                )
            }
        }

        return OrbitData(
            tasks = tasks,
            projects = projects,
            labels = labels,
            templates = emptyList(),
            settings = AppSettings(),
            holidays = HolidayData.days,
            nextId = id,
        )
    }
}
