package cn.wait.orbit.cmp.data

/**
 * 关于页内容源（版本日志 / 开源组件 / 许可）。
 *
 * 版本真值来自桌面主清单，由 `scripts/sync-version.mjs` 生成 BuildInfo；
 * 日志条目与 core `changelog/data.rs` 同版本口径（parity-check 校验版本前缀）。
 */
data class ChangelogEntry(
    val version: String,
    val date: String,
    val summary: String,
    val changes: List<String>,
    /** 与 changes 一一对应的类别键（feature/fix/refactor/chore），缺省按 chore 展示。 */
    val categories: List<String> = emptyList(),
)

/** 组件来源（对齐 Flutter 开源页的来源筛选；按 CMP 技术栈分类）。 */
enum class OssSource(val label: String) {
    KOTLIN("Kotlin"),
    COMPOSE("Compose"),
    ANDROIDX("AndroidX"),
    OTHER("其他"),
}

/** 开源组件排序档（对齐 Flutter：默认 / 名称 A→Z / 名称 Z→A / 按来源）。 */
enum class OssSort(val label: String) {
    DEFAULT("默认排序"),
    NAME_ASC("名称 A→Z"),
    NAME_DESC("名称 Z→A"),
    SOURCE("按来源"),
}

data class OssComponent(
    val name: String,
    val version: String,
    val license: String,
    val homepage: String,
    val note: String,
    val source: OssSource = OssSource.OTHER,
)

data class LicenseEntry(val name: String, val spdx: String, val text: String)

object AboutContent {

    val changelog: List<ChangelogEntry> = listOf(
        ChangelogEntry(
            version = "0.1.4",
            date = "2026-11-28",
            summary = "桌面稳定性修复：关窗驻留过久后托盘/通知唤起不再卡死，二次实例启动看门狗与主线程心跳留痕；到期提醒卡改为 10 秒自动收。",
            changes = listOf(
                "桌面关窗驻留回收后主窗唤起改投递到事件循环上下文，消除窗口过程内重建窗口的死锁",
                "二次实例启动看门狗 + 主线程心跳，卡死判据双条件确认后重新拉起",
                "桌面到期提醒卡停留 10 秒自动收，悬停/按住时暂停计时",
                "冷启动 8s 兜底不再重弹用户刚关掉的窗口",
            ),
            categories = listOf("fix", "fix", "fix", "fix"),
        ),
        ChangelogEntry(
            version = "0.1.3",
            date = "2026-11-27",
            summary = "双端能力对齐与数据一致性修复：移动端状态筛选多选、应用内更新下载安装；桌面修复关窗驻留后唤起、提醒相对档；同步/备份/ICS/热力图/节假日跨年等缺陷收口。",
            changes = listOf(
                "移动端列表状态筛选改多选（全部/未完成/待办/进行中/已完成）",
                "移动端「检查更新」应用内下载并安装 APK，失败回退发布页",
                "桌面关窗驻留过久后托盘/通知唤起窗口停在后台打不开",
                "sync push 快照误记已消费、v2 备份导出跳行/重复、ICS 往返退一天",
                "增量迁移 0003：同步表 uuid 唯一索引与 FTS 活行谓词",
            ),
            categories = listOf("feature", "feature", "fix", "fix", "refactor"),
        ),
        ChangelogEntry(
            version = "0.1.2",
            date = "2026-11-25",
            summary = "本地优先待办核心收敛：云同步（WebDAV/S3/OSS）端到端加密、全量备份与恢复、回收站 TTL、统计与热力图、附件内容寻址。",
            changes = listOf(
                "云同步三协议 + 两层密钥体系 + 全量备份",
                "回收站软删与 30 天 TTL，恢复/彻底删除/清空",
                "统计仪表盘、年热力图与四象限/看板/表格多视图",
                "附件内容寻址、CSV/ICS 导入导出",
            ),
            categories = listOf("feature", "feature", "feature", "feature"),
        ),
        ChangelogEntry(
            version = "0.1.1",
            date = "2026-09-05",
            summary = "移动端首个完整可用版本：今天/清单/日历/四象限/统计/搜索/设置，任务详情、快速添加与本地持久化。",
            changes = listOf(
                "八模块底部导航与可配置模块顺序",
                "任务详情、快速添加 NLP、重复与提醒",
                "日历月/周/议程/时间轴四档与农历/节假日",
                "应用锁与生物识别（Android）",
            ),
            categories = listOf("feature", "feature", "feature", "feature"),
        ),
        ChangelogEntry(
            version = "0.1.0",
            date = "2026-09-01",
            summary = "首个公开版本：本地优先待办管理，无账号、无遥测、端到端加密。",
            changes = listOf(
                "项目 / 任务 / 子任务 / 标签 / 提醒 / 评论",
                "本地 SQLCipher 加密与云同步",
                "桌面（Tauri）与移动（Flutter）双壳",
            ),
            categories = listOf("feature", "feature", "feature"),
        ),
    )

    val components: List<OssComponent> = listOf(
        OssComponent("Compose Multiplatform", "1.13.0", "Apache-2.0", "https://github.com/JetBrains/compose-multiplatform", "本端全部 UI 与运行时（Android / Desktop / iOS）", OssSource.COMPOSE),
        OssComponent("Miuix UI", "0.9.5-rc06", "Apache-2.0", "https://github.com/compose-miuix-ui/miuix", "UI 组件主体：按钮/勾选/输入/弹层/导航/原生玻璃（miuix-blur）", OssSource.COMPOSE),
        OssComponent("SaltUI", "3.1.0", "Apache-2.0", "https://github.com/Moriafly/SaltUI", "开关组件（Switcher）与 SaltTheme 主题桥", OssSource.COMPOSE),
        OssComponent("Kotlin", "2.5.0", "Apache-2.0", "https://kotlinlang.org", "KMP 编译器与标准库", OssSource.KOTLIN),
        OssComponent("kotlinx.coroutines", "1.11.0", "Apache-2.0", "https://github.com/Kotlin/kotlinx.coroutines", "后台落盘、提醒轮询、备份排期", OssSource.KOTLIN),
        OssComponent("kotlinx.serialization", "1.13.0", "Apache-2.0", "https://github.com/Kotlin/kotlinx.serialization", "本地 JSON 持久化与备份", OssSource.KOTLIN),
        OssComponent("kotlinx-datetime", "0.9.0", "Apache-2.0", "https://github.com/Kotlin/kotlinx-datetime", "本地日界与日期运算", OssSource.KOTLIN),
        OssComponent("Ktor", "3.6.3", "Apache-2.0", "https://ktor.io", "WebDAV / S3 / OSS 同步 HTTP 客户端", OssSource.KOTLIN),
        OssComponent("cryptography-kotlin", "0.6.0", "Apache-2.0", "https://github.com/whyoleg/cryptography-kotlin", "AES-256-GCM 与 PBKDF2", OssSource.KOTLIN),
        OssComponent("AndroidX Activity Compose", "1.13.0", "Apache-2.0", "https://developer.android.com/jetpack/androidx", "Android 页面承载与结果回调", OssSource.ANDROIDX),
        OssComponent("AndroidX Biometric", "1.4.0", "Apache-2.0", "https://developer.android.com/jetpack/androidx", "指纹解锁闸门", OssSource.ANDROIDX),
        OssComponent("Lucide Icons（自绘路径）", "0.4x", "ISC", "https://lucide.dev", "桌面/移动共享线性图标路径数据", OssSource.OTHER),
    )

    /** 开源页筛选/排序纯函数（筛选不持久化，退出重进回默认，对齐 Flutter）。 */
    fun filteredComponents(source: OssSource?, query: String, sort: OssSort): List<OssComponent> {
        val keyword = query.trim()
        val filtered = components.filter {
            (source == null || it.source == source) &&
                (keyword.isBlank() || it.name.contains(keyword, true) || it.note.contains(keyword, true))
        }
        return when (sort) {
            OssSort.DEFAULT -> filtered
            OssSort.NAME_ASC -> filtered.sortedBy { it.name.lowercase() }
            OssSort.NAME_DESC -> filtered.sortedByDescending { it.name.lowercase() }
            OssSort.SOURCE -> filtered.sortedWith(
                compareBy<OssComponent> { it.source.ordinal }.thenBy { it.name.lowercase() },
            )
        }
    }

    private val apache2 = """
        Apache License 2.0
        允许在遵守以下条件的前提下使用、复制、修改、分发：
        1. 保留版权、专利、商标与归属声明；
        2. 修改文件须显著标注；
        3. 分发时附带本许可与 NOTICE（如有）；
        4. 不得使用贡献者商标背书。
        本软件按「现状」提供，不附带任何明示或默示担保。
        完整文本：https://www.apache.org/licenses/LICENSE-2.0
    """.trimIndent()

    private val isc = """
        ISC License
        允许出于任何目的使用、复制、修改、分发本软件及其文档，
        前提是保留版权声明与许可声明。本软件按「现状」提供，
        作者不对使用后果承担任何责任。
    """.trimIndent()

    val licenses: List<LicenseEntry> = listOf(
        LicenseEntry("Apache License 2.0", "Apache-2.0", apache2),
        LicenseEntry("ISC License", "ISC", isc),
    )
}
