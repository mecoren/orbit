package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.ui.OrbitIconName
import kotlinx.serialization.Serializable

/**
 * 快速添加面板的快捷操作档（对齐 Flutter `QuickActionId` 的封闭集合）。
 *
 * 只收录本仓真有能力的档位；语音/转笔记等竞品档位不设假功能。
 * 配置存 `AppSettings` 的字符串列表（不进云同步：settings 合并时保留本机）。
 */
@Serializable
enum class QuickActionId(val label: String, val icon: OrbitIconName) {
    DUE("日期", OrbitIconName.calendar),
    REMINDER("提醒", OrbitIconName.bell),
    PRIORITY("优先级", OrbitIconName.flag),
    LABEL("标签", OrbitIconName.tag),
    PROJECT("项目", OrbitIconName.folder),
    IMAGE("图片", OrbitIconName.paperclip),
    TEMPLATE("模板", OrbitIconName.layers2),
    FULLSCREEN("全屏", OrbitIconName.layoutGrid),
    ;

    companion object {
        /** 工具栏默认直显五档（日期与提醒相邻：先定哪天，再定几点喊我）。 */
        val defaultEnabled = listOf(DUE, REMINDER, PRIORITY, LABEL, PROJECT)

        /** 默认收在「更多」菜单里的三档。 */
        val defaultHidden = listOf(IMAGE, TEMPLATE, FULLSCREEN)

        fun fromName(name: String): QuickActionId? = entries.firstOrNull { it.name == name }
    }
}

/**
 * 快速操作配置的纯函数面：解析容错、跨段重排、段内重排。
 *
 * 解析口径与 Flutter 一致：未知档忽略、重复只取首个、不在任一组的档补进
 * 「更多」（跨版本新增档不凭空消失）；键缺失回落默认。
 */
object QuickActions {

    fun read(enabledNames: List<String>, hiddenNames: List<String>): Pair<List<QuickActionId>, List<QuickActionId>> {
        val enabled = enabledNames.mapNotNull(QuickActionId::fromName).distinct().toMutableList()
        val hidden = hiddenNames.mapNotNull(QuickActionId::fromName)
            .filterNot { it in enabled }.distinct().toMutableList()
        for (id in QuickActionId.entries) {
            if (id !in enabled && id !in hidden) hidden += id
        }
        return enabled to hidden
    }

    fun encode(enabled: List<QuickActionId>, hidden: List<QuickActionId>): Pair<List<String>, List<String>> =
        enabled.map { it.name } to hidden.map { it.name }

    /** 把 [id] 从两段中摘出并追加到目标段尾部（保持各段既有相对顺序）。 */
    fun move(
        id: QuickActionId,
        toEnabled: Boolean,
        enabled: List<QuickActionId>,
        hidden: List<QuickActionId>,
    ): Pair<List<QuickActionId>, List<QuickActionId>> {
        val on = enabled.filterNot { it == id }.toMutableList()
        val off = hidden.filterNot { it == id }.toMutableList()
        (if (toEnabled) on else off).add(id)
        return on to off
    }

    /** 段内重排：索引为「旧位先移除」后的插入位（与 Compose 拖拽回调一致）。 */
    fun reorderWithin(list: List<QuickActionId>, from: Int, to: Int): List<QuickActionId> {
        if (from !in list.indices) return list
        val out = list.toMutableList()
        val moved = out.removeAt(from)
        out.add(to.coerceIn(0, out.size), moved)
        return out
    }
}

/** 跨卡片连续拖拽的悬停落点（段落 + 槽位）。 */
data class ReorderHover(val toEnabled: Boolean, val slot: Int)

/**
 * 把「两段列表」展平成一条连续槽位轴（启用段在前、隐藏段在后），
 * 按拖动行数计算悬停落点；拖过边界即进入另一段，支持空段（拖出/拖入）。
 */
fun reorderHover(
    fromEnabled: Boolean,
    fromIndex: Int,
    enabledCount: Int,
    hiddenCount: Int,
    deltaSlots: Int,
): ReorderHover? {
    val total = enabledCount + hiddenCount
    if (total <= 0) return null
    val combined = (if (fromEnabled) fromIndex else enabledCount + fromIndex).coerceIn(0, total - 1)
    val target = (combined + deltaSlots).coerceIn(0, total)
    return if (target < enabledCount) {
        ReorderHover(true, target)
    } else {
        ReorderHover(false, target - enabledCount)
    }
}
