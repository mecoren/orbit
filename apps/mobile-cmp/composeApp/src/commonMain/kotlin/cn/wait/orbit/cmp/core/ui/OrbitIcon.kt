package cn.wait.orbit.cmp.core.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * Orbit 线性图标（lucide 24dp 网格、2px 圆头描边）。
 *
 * 与 Flutter 端 LucideIcons 同源：路径数据由 `scripts/gen-icons.mjs` 从
 * lucide-static 生成，运行期用 Compose PathParser 解析并缓存，避免引入
 * 额外图标依赖。描边宽度按尺寸等比缩放，视觉与 24dp 原图一致。
 */
@Composable
fun OrbitIcon(
    name: OrbitIconName,
    tint: Color,
    modifier: Modifier = Modifier,
    size: Dp = 24.dp,
    strokeWidth: Float = 2f,
    contentDescription: String? = null,
) {
    // 路径解析全局缓存一次（图标名是封闭枚举，上界固定）；LazyColumn 回收
    // 行后重新组合不再重复 PathParser.parsePathString。
    val paths = remember(name) { iconPathCache.getOrPut(name) { parseIconPaths(name) } }
    val semantics = if (contentDescription != null) {
        Modifier.semantics { this.contentDescription = contentDescription }
    } else {
        Modifier
    }
    Canvas(modifier = modifier.then(semantics).size(size)) {
        val scale = this.size.minDimension / 24f
        withTransform({
            scale(scaleX = scale, scaleY = scale, pivot = Offset.Zero)
        }) {
            paths.forEach { path ->
                drawPath(
                    path = path,
                    color = tint,
                    style = Stroke(
                        width = strokeWidth,
                        cap = StrokeCap.Round,
                        join = StrokeJoin.Round,
                    ),
                )
            }
        }
    }
}

// bounded-by-data: 图标名是封闭枚举（50 项），缓存上界即枚举大小。
private val iconVectorCache = mutableMapOf<OrbitIconName, ImageVector>()

// bounded-by-data: 图标名是封闭枚举，路径缓存上界即枚举大小。
private val iconPathCache = mutableMapOf<OrbitIconName, List<Path>>()

private fun parseIconPaths(name: OrbitIconName): List<Path> =
    OrbitIconPaths[name].orEmpty().map { d ->
        Path().apply { PathParser().parsePathString(d).toPath(this) }
    }

/**
 * 图标路径 → ImageVector（供 Miuix NavigationBarItem 等只吃 ImageVector 的
 * 组件使用；黑色描边由调用方 Icon 的 tint 着色）。
 */
fun orbitIconVector(name: OrbitIconName): ImageVector = iconVectorCache.getOrPut(name) {
    val builder = ImageVector.Builder(
        name = name.name,
        defaultWidth = 24.dp,
        defaultHeight = 24.dp,
        viewportWidth = 24f,
        viewportHeight = 24f,
    )
    OrbitIconPaths[name].orEmpty().forEach { d ->
        builder.addPath(
            pathData = PathParser().parsePathString(d).toNodes(),
            stroke = SolidColor(Color.Black),
            strokeLineWidth = 2f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        )
    }
    builder.build()
}
