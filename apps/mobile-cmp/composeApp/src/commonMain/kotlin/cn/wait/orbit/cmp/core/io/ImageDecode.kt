package cn.wait.orbit.cmp.core.io

import androidx.compose.ui.graphics.ImageBitmap

/**
 * 附件图片解码端口。
 *
 * Android 用 BitmapFactory，桌面/iOS 用 Skia 解码；失败返回 null（预览层
 * 显示「无法预览」而不是崩溃）。调用方负责 remember 缓存，避免逐帧解码。
 */
expect fun decodeImageBitmap(bytes: ByteArray, maxDimension: Int = 0): ImageBitmap?
