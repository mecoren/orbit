package cn.wait.orbit.cmp.core.platform

import android.content.Context
import android.content.Intent
import cn.wait.orbit.cmp.data.AndroidAppContext

/**
 * 厂商 ROM 角标广播（ShortcutBadger 同款机制的核心子集）：
 * - 原生/部分启动器：`BADGE_COUNT_UPDATE`
 * - 小米 MIUI：`APPLICATION_ICON_UPDATE`（extraBadgeNumber）
 * - 华为 EMUI：`CHANGE_APPLICATION_ICON_NUM`（badge_number）
 *
 * 不支持角标的 ROM 上广播可能抛异常或无人接收；全吞，不影响主流程。
 */
actual object BadgePlatform {
    private const val ACTIVITY_CLASS = "cn.wait.orbit.cmp.MainActivity"

    actual fun setCount(count: Int) {
        if (!AndroidAppContext.isInitialized()) return
        val context = AndroidAppContext.context
        val safe = count.coerceAtLeast(0)
        safeSend(context, "android.intent.action.BADGE_COUNT_UPDATE") {
            putExtra("badge_count", safe)
            putExtra("badge_count_package_name", context.packageName)
            putExtra("badge_count_class_name", ACTIVITY_CLASS)
        }
        safeSend(context, "android.intent.action.APPLICATION_ICON_UPDATE") {
            putExtra("extraapplication", context.packageName)
            putExtra("extraBadgeNumber", safe)
        }
        safeSend(context, "com.huawei.android.launcher.action.CHANGE_APPLICATION_ICON_NUM") {
            putExtra("package_name", context.packageName)
            putExtra("class_name", ACTIVITY_CLASS)
            putExtra("badge_number", safe)
        }
    }

    private inline fun safeSend(context: Context, action: String, fill: Intent.() -> Unit) {
        runCatching { context.sendBroadcast(Intent(action).apply(fill)) }
    }
}
