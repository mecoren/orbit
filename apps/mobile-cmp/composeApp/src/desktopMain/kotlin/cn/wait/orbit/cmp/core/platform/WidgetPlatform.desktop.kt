package cn.wait.orbit.cmp.core.platform

/** 桌面端没有系统小组件/磁贴：空实现（不影响主路径）。 */
actual object WidgetPlatform {
    actual fun refresh(snapshot: WidgetSnapshot) = Unit
    actual fun consumeToggles(): List<WidgetToggle> = emptyList()
    actual fun requestPinTile(): Boolean = false
}
