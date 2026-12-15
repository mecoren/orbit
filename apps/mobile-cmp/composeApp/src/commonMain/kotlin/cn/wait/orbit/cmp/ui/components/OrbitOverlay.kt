package cn.wait.orbit.cmp.ui.components

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.navigation.ToastState
import com.moriafly.salt.ui.UnstableSaltUiApi
import com.moriafly.salt.ui.material.GlassSource
import top.yukonga.miuix.kmp.anim.folmeSpring
import kotlinx.coroutines.delay
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.basic.TextButton
import top.yukonga.miuix.kmp.basic.ButtonDefaults

/**
 * 全局 Overlay 承载：底部浮起卡 + 0.45 遮罩。
 *
 * 页面内任何弹层都通过 `LocalOverlay.current.show { ... }` 打开，避免各页
 * 重复实现 Dialog/BottomSheet；层级在底栏与 FAB 之上，点遮罩即关闭。
 */
class OrbitOverlayState {
    var content: (@Composable () -> Unit)? by mutableStateOf(null)
        private set

    fun show(content: @Composable () -> Unit) {
        this.content = content
    }

    fun dismiss() {
        content = null
    }
}

val LocalOverlay = staticCompositionLocalOf { OrbitOverlayState() }

@Composable
fun OrbitOverlayHost(state: OrbitOverlayState) {
    // 遮罩/形变/拖拽/返回键全部由承载方的 Miuix OverlayBottomSheet 负责；
    // 宿主只做单槽挂载，替换内容即替换当前弹层。
    state.content?.invoke()
}

/** 顶部轻提示（3.5s 自动收起，动作按钮恒在卡片最右）。 */
@Composable
fun OrbitToastHost(toast: ToastState?, onDismiss: () -> Unit) {
    val colors = OrbitTheme.colors
    var last by remember { mutableStateOf<ToastState?>(null) }
    if (toast != null) last = toast
    LaunchedEffect(toast?.id) {
        if (toast != null) {
            delay(3500)
            onDismiss()
        }
    }
    AnimatedVisibility(
        visible = toast != null,
        enter = slideInVertically(
            animationSpec = folmeSpring(damping = 0.9f, response = 0.38f),
            initialOffsetY = { -it },
        ) + fadeIn(tween(120)),
        exit = slideOutVertically(
            animationSpec = folmeSpring(damping = 0.9f, response = 0.38f),
            targetOffsetY = { -it },
        ) + fadeOut(tween(100)),
        modifier = Modifier.fillMaxSize(),
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .padding(horizontal = 16.dp, vertical = 8.dp),
            contentAlignment = Alignment.TopCenter,
        ) {
            val current = last ?: return@Box
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .shadow(8.dp, OrbitShapes.medium)
                    .clip(OrbitShapes.medium)
                    .background(colors.surfaceElevated)
                    .padding(horizontal = 16.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    current.text,
                    color = colors.titleText,
                    fontSize = 14.sp,
                    modifier = Modifier.weight(1f),
                    maxLines = 2,
                )
                if (current.actionLabel != null) {
                    Spacer(Modifier.width(8.dp))
                    TextButton(
                        text = current.actionLabel,
                        onClick = {
                            current.onAction?.invoke()
                            onDismiss()
                        },
                        colors = ButtonDefaults.textButtonColors(textColor = colors.accent),
                        minHeight = 32.dp,
                    )
                }
            }
        }
    }
}

/**
 * 悬浮主钮（56dp 圆钮；长按套用模板）。
 *
 * 传入 [glassSource] 时走 SaltUI 原生玻璃（Flutter 端 OS4 玻璃 FAB 的对位），
 * 图标转主题强调色并加一圈描边保证白底可辨识；无采样源时回落实心强调色，
 * 测试壳与独立页面不依赖壳层接线。
 */
@OptIn(ExperimentalFoundationApi::class, UnstableSaltUiApi::class)
@Composable
fun OrbitFab(
    onClick: () -> Unit,
    onLongClick: () -> Unit,
    modifier: Modifier = Modifier,
    glassSource: GlassSource? = null,
) {
    val colors = OrbitTheme.colors
    if (glassSource != null) {
        OrbitGlassPanel(
            source = glassSource,
            shape = CircleShape,
            modifier = modifier
                .size(56.dp)
                .shadow(6.dp, CircleShape),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .clip(CircleShape)
                    .border(1.dp, colors.outline.copy(alpha = 0.85f), CircleShape)
                    .semantics { contentDescription = "新建任务" }
                    .combinedClickable(onClick = onClick, onLongClick = onLongClick),
                contentAlignment = Alignment.Center,
            ) {
                OrbitIcon(OrbitIconName.plus, colors.accent, size = 26.dp, strokeWidth = 2.2f)
            }
        }
        return
    }
    Box(
        modifier = modifier
            .size(56.dp)
            .shadow(6.dp, CircleShape)
            .clip(CircleShape)
            .background(colors.accent)
            .semantics { contentDescription = "新建任务" }
            .combinedClickable(onClick = onClick, onLongClick = onLongClick),
        contentAlignment = Alignment.Center,
    ) {
        OrbitIcon(OrbitIconName.plus, Color.White, size = 26.dp, strokeWidth = 2.2f)
    }
}
