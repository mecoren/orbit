package cn.wait.orbit.cmp.core.platform

/** iOS 小组件（WidgetKit）需 SwiftUI 扩展，本轮未接入：空实现。 */
actual object WidgetPlatform {
    actual fun refresh(snapshot: WidgetSnapshot) = Unit
    actual fun consumeToggles(): List<WidgetToggle> = emptyList()
    actual fun requestPinTile(): Boolean = false
}
