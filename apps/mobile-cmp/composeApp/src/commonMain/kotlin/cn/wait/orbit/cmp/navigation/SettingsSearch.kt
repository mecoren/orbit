package cn.wait.orbit.cmp.navigation

/** 设置项搜索结果条目（第四十二轮，对齐 c001apk `SettingsSearchIndex` 做法）。 */
data class SettingsSearchEntry(
    val title: String,
    val section: String,
    val keywords: List<String>,
    val screen: Screen,
)

/**
 * 设置项搜索索引：设置主页各子页入口的标题 + 关键词 + 所属分组。
 *
 * 匹配口径对齐 c001apk：查询按空白分词（忽略大小写），每个词都须命中标题、分组或任一关键词；
 * 空查询不返回结果（设置搜索框下方不展示结果卡）。
 */
object SettingsSearch {
    val entries: List<SettingsSearchEntry> =
        listOf(
            SettingsSearchEntry(
                "云同步设置",
                "同步",
                listOf("云同步", "WebDAV", "S3", "OSS", "阿里云", "服务器", "同步密码", "自动同步", "同步间隔", "TLS", "断开同步"),
                Screen.SyncSettings,
            ),
            SettingsSearchEntry(
                "冲突记录",
                "同步",
                listOf("冲突", "合并", "恢复", "忽略", "云同步"),
                Screen.SyncConflicts,
            ),
            SettingsSearchEntry(
                "备份与恢复",
                "数据安全",
                listOf("备份", "恢复", "加密", "导出", "导入", "全量", "orfullsync", "自动备份", "CSV", "ICS", "JSON"),
                Screen.Backup,
            ),
            SettingsSearchEntry(
                "外观设置",
                "组织",
                listOf("外观", "主题", "深色", "浅色", "纯黑", "高对比", "触感", "震动", "haptic", "反馈", "主题色", "配色", "字体", "字号", "字重", "减弱动态", "动画", "显示"),
                Screen.Appearance,
            ),
            SettingsSearchEntry(
                "标签管理",
                "组织",
                listOf("标签", "颜色", "分类"),
                Screen.Labels,
            ),
            SettingsSearchEntry(
                "任务模板",
                "组织",
                listOf("模板", "预设", "子任务", "复用"),
                Screen.Templates,
            ),
            SettingsSearchEntry(
                "编辑操作",
                "组织",
                listOf("编辑操作", "快速添加", "工具栏", "快捷操作", "按钮"),
                Screen.QuickActions,
            ),
            SettingsSearchEntry(
                "功能模块",
                "组织",
                listOf("功能模块", "底栏", "页签", "导航", "模块"),
                Screen.NavModules,
            ),
            SettingsSearchEntry(
                "通知历史",
                "组织",
                listOf("通知历史", "通知", "提醒记录", "推迟", "跳过"),
                Screen.NotificationHistory,
            ),
            SettingsSearchEntry(
                "存储清理",
                "组织",
                listOf("存储清理", "清理", "缓存", "空间", "数据库维护"),
                Screen.StorageCleanup,
            ),
            SettingsSearchEntry(
                "诊断",
                "组织",
                listOf("诊断", "内存", "性能", "日志", "存储规模"),
                Screen.Diagnostics,
            ),
            SettingsSearchEntry(
                "测试数据",
                "组织",
                listOf("测试数据", "调试", "种子", "dev-seed"),
                Screen.TestData,
            ),
            SettingsSearchEntry(
                "节假日数据缓存",
                "日历与节假日",
                listOf("节假日", "放假", "调休", "农历", "节气", "缓存", "自动更新"),
                Screen.HolidayCache,
            ),
            SettingsSearchEntry(
                "关于",
                "关于",
                listOf("关于", "版本", "更新", "检查更新", "更新通道", "开源"),
                Screen.About,
            ),
            SettingsSearchEntry(
                "更新日志",
                "关于",
                listOf("更新日志", "changelog", "版本历史", "发布记录"),
                Screen.Changelog,
            ),
            SettingsSearchEntry(
                "开源组件",
                "关于",
                listOf("开源组件", "依赖", "组件"),
                Screen.OssComponents,
            ),
            SettingsSearchEntry(
                "开源许可",
                "关于",
                listOf("开源许可", "许可", "许可证", "协议", "license", "Apache", "MIT"),
                Screen.Licenses,
            ),
        )

    /** 按空白分词全词匹配；空查询返回空表。 */
    fun match(query: String): List<SettingsSearchEntry> {
        val tokens =
            query
                .trim()
                .lowercase()
                .split(Regex("\\s+"))
                .filter { it.isNotEmpty() }
        if (tokens.isEmpty()) return emptyList()
        return entries.filter { entry ->
            val haystack =
                buildString {
                    append(entry.title.lowercase())
                    append(' ')
                    append(entry.section.lowercase())
                    entry.keywords.forEach { keyword ->
                        append(' ')
                        append(keyword.lowercase())
                    }
                }
            tokens.all { it in haystack }
        }
    }
}
