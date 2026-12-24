package cn.wait.orbit.cmp.core.platform

import kotlin.experimental.ExperimentalNativeApi
import kotlin.native.Platform

actual fun platformDisplayName(): String = "iOS"

actual fun platformMemoryText(): String = "iOS 内存读数未接入（系统不提供公开常驻接口）"

actual fun platformRssBytes(): Long? = null

@OptIn(ExperimentalNativeApi::class)
actual fun isDebugBuild(): Boolean = Platform.isDebugBinary

actual fun orbitNativeGlassSupported(): Boolean = true

/** iOS Compose 图形层支持形状与轮廓形变，直接启用 Miuix 卡片展开转场。 */
actual fun orbitNavExpansionSupported(): Boolean = true
