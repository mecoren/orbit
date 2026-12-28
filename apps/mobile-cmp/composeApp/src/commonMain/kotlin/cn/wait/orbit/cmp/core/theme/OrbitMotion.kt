package cn.wait.orbit.cmp.core.theme

import androidx.compose.animation.core.AnimationSpec
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Easing
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf

/**
 * 应用动效 token —— 与 Flutter 参考壳 `core/theme/app_motion.dart` 同源。
 *
 * 动效参数单一来源：所有动画时长与缓动一律取此处常量，UI 层不再写裸毫秒数
 * 与裸 `Curves`/`CubicBezierEasing`（`style-check` 同时禁止裸 `Duration`）。
 * 时长按 Compose 习惯以毫秒整数暴露，直接传给 `tween(OrbitMotion.normal)`。
 */
object OrbitMotion {
    // ── 时长（毫秒） ──

    /** 跟手追踪（手势进度逐帧直驱，不加平滑）。 */
    val instant = 0

    /** 快速动画：按压反馈、状态切换、即时确认感。 */
    val fast = 150

    /** 中速动画：图标切换、淡入淡出、勾选填充、列表行入场。 */
    val normal = 220

    /** 慢速动画：容器形变、展开收起、同步对勾回弹。 */
    val slow = 300

    /** 视图切换（日期选择器日/年月/年三态切换）。 */
    val viewSwitch = 200

    /** 完成态删除线绘制。 */
    val strikethrough = 260

    /** 完成态行内强调浅底闪退（第四十四轮；与勾选弹跳/删除线同段收尾）。 */
    val completionFlash = 340

    /** 页面入栈转场（自右滑入）。 */
    val pageEnter = 280

    /** 页面出栈转场（反向播放，略快于入栈）。 */
    val pageExit = 220

    /** 滚动定位时长（日历选中日滚到分组 / 年视图翻年）。 */
    val scrollSettle = 260

    /** 数值滚动（统计卡片计数）。 */
    val counter = 520

    /** 列表错峰入场单行时长与步进延迟。 */
    val reveal = 320
    val staggerStep = 24

    /** 骨架屏微光周期。 */
    val shimmer = 1100

    // ── 曲线 ──

    /** 通用收尾曲线：起势快、收尾干净（easeOutQuint 近似）。 */
    val standard: Easing = CubicBezierEasing(0.22f, 1.0f, 0.36f, 1.0f)

    /** 强调转场曲线（M3 emphasized：起势果断、中途缓、收尾沉稳）。 */
    val emphasized: Easing = CubicBezierEasing(0.2f, 0.0f, 0.0f, 1.0f)

    /** 元素入场（快速起步，适合淡入/缩放出现）。 */
    val decelerate: Easing = CubicBezierEasing(0.05f, 0.7f, 0.1f, 1.0f)

    /** 元素退场（缓缓起步、加速离场）。 */
    val accelerate: Easing = CubicBezierEasing(0.3f, 0.0f, 0.8f, 0.15f)

    /** 路由入栈缓动（= easeOutCubic）。 */
    val pageInCubic: Easing = CubicBezierEasing(0.215f, 0.61f, 0.355f, 1.0f)

    /** 路由出栈缓动（= easeInCubic）。 */
    val pageOutCubic: Easing = CubicBezierEasing(0.55f, 0.055f, 0.675f, 0.19f)

    /** 弹跳收尾曲线（星标弹跳、同步对勾回弹等小尺寸元素；大尺寸容器不适用）。 */
    val bounce: Easing = CubicBezierEasing(0.34f, 1.56f, 0.64f, 1.0f)

    // ── 缩放档 ──

    /** 星标切换弹跳峰值。 */
    val starBounceScale = 1.3f

    /** 拖拽抬起缩放（任务行 / 项目行拖动中）。 */
    val dragLiftScale = 1.02f

    /** 按压缩放（可点击卡片/按钮的按下反馈）。 */
    val pressScale = 0.97f
}

/** 应用内「减弱动态效果」开关（外观页持久化）；默认关闭。 */
val LocalOrbitReduceMotion = compositionLocalOf { false }

/** 统一 tween 规格：减弱动态时落 snap() 直接到终态。 */
@Composable
fun orbitTween(
    durationMillis: Int,
    easing: Easing = OrbitMotion.standard,
): AnimationSpec<Float> =
    if (LocalOrbitReduceMotion.current || durationMillis <= 0) {
        snap()
    } else {
        tween(durationMillis = durationMillis, easing = easing)
    }

/** 统一弹簧规格：减弱动态时落 snap()。 */
@Composable
fun orbitSpring(
    dampingRatio: Float = Spring.DampingRatioNoBouncy,
    stiffness: Float = Spring.StiffnessMedium,
): AnimationSpec<Float> =
    if (LocalOrbitReduceMotion.current) {
        snap()
    } else {
        spring(dampingRatio = dampingRatio, stiffness = stiffness)
    }

/** 通用值过渡规格（颜色等非 Float 目标；减弱动态时落 snap()）。 */
@Composable
fun <T> orbitTransition(
    durationMillis: Int,
    easing: Easing = OrbitMotion.standard,
): AnimationSpec<T> =
    if (LocalOrbitReduceMotion.current || durationMillis <= 0) {
        snap()
    } else {
        tween(durationMillis = durationMillis, easing = easing)
    }
