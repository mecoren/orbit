package cn.wait.orbit.cmp.ui.components

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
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

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun OrbitOverlayHost(state: OrbitOverlayState) {
    val shown = state.content
    var lastContent by remember { mutableStateOf<(@Composable () -> Unit)?>(null) }
    if (shown != null) lastContent = shown

    AnimatedVisibility(
        visible = shown != null,
        enter = fadeIn(tween(120)),
        exit = fadeOut(tween(100)),
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Color.Black.copy(alpha = 0.45f))
                .combinedClickable(
                    indication = null,
                    interactionSource = remember { MutableInteractionSource() },
                    onClick = state::dismiss,
                ),
            contentAlignment = Alignment.BottomCenter,
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .navigationBarsPadding()
                    .imePadding()
                    .padding(16.dp)
                    .combinedClickable(
                        indication = null,
                        interactionSource = remember { MutableInteractionSource() },
                        onClick = {},
                    ),
            ) {
                AnimatedVisibility(
                    visible = shown != null,
                    // 与库内 OverlayBottomSheet 同一条 folme 弹簧（damping 0.9 / response 0.38s）。
                    enter = slideInVertically(
                        animationSpec = folmeSpring(damping = 0.9f, response = 0.38f),
                        initialOffsetY = { it / 4 },
                    ) + fadeIn(tween(120)),
                    exit = slideOutVertically(
                        animationSpec = folmeSpring(damping = 0.9f, response = 0.38f),
                        targetOffsetY = { it / 4 },
                    ) + fadeOut(tween(100)),
                ) {
                    lastContent?.invoke()
                }
            }
        }
    }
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

/** 悬浮主钮（56dp 强调色圆钮；长按套用模板）。 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun OrbitFab(
    onClick: () -> Unit,
    onLongClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = OrbitTheme.colors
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
