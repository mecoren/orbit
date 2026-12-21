package cn.wait.orbit.cmp.core.platform

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import android.view.View
import android.widget.RemoteViews
import cn.wait.orbit.cmp.data.AndroidAppContext
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/**
 * 小组件 / 磁贴的 Android 实现。
 *
 * - 数据面：SharedPreferences `orbit_widget`（应用每次 mutation 写快照）。
 * - 勾选：广播先入队列（进程可能未起、加密库拿不到主密码），应用回前台
 *   （OrbitActivity.onResume → WidgetEvents）消费并落库，再刷新快照。
 * - RemoteViews 里的布局/ID 用 `getIdentifier` 按名字取，避免库模块引用
 *   应用壳 R（AGP 9 拆分后库不能依赖 app R）。
 */
actual object WidgetPlatform {
    const val PREFS = "orbit_widget"
    const val KEY_COUNT = "widget.header.count"
    const val KEY_ITEMS = "widget.items"
    const val KEY_PENDING = "widget.pending.toggles"

    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }

    private fun prefs(context: Context): android.content.SharedPreferences =
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    private fun context(): Context? = if (AndroidAppContext.isInitialized()) AndroidAppContext.context else null

    actual fun refresh(snapshot: WidgetSnapshot) {
        val ctx = context() ?: return
        prefs(ctx).edit()
            .putInt(KEY_COUNT, snapshot.count)
            .putString(KEY_ITEMS, json.encodeToString(WidgetSnapshot.serializer(), snapshot))
            .apply()
        OrbitWidgetProvider.renderAll(ctx)
    }

    actual fun consumeToggles(): List<WidgetToggle> {
        val ctx = context() ?: return emptyList()
        val raw = prefs(ctx).getString(KEY_PENDING, null) ?: return emptyList()
        prefs(ctx).edit().remove(KEY_PENDING).apply()
        return runCatching {
            json.decodeFromString(ListSerializer(WidgetToggle.serializer()), raw)
        }.getOrDefault(emptyList())
    }

    actual fun requestPinTile(): Boolean {
        val ctx = context() ?: return false
        if (android.os.Build.VERSION.SDK_INT < 33) return false
        return runCatching {
            TileService::class.java
                .getMethod("requestTileAdded", Context::class.java, ComponentName::class.java)
                .invoke(null, ctx, ComponentName(ctx, OrbitTileService::class.java))
            true
        }.getOrDefault(false)
    }

    /** 广播侧入队（由 [OrbitWidgetToggleReceiver] 调用）。 */
    internal fun enqueueToggle(context: Context, taskId: Long, done: Boolean) {
        val prefs = prefs(context)
        val existing = prefs.getString(KEY_PENDING, null)
            ?.let { runCatching { json.decodeFromString(ListSerializer(WidgetToggle.serializer()), it) }.getOrDefault(emptyList()) }
            ?: emptyList()
        val next = existing.filterNot { it.taskId == taskId } + WidgetToggle(taskId, done)
        prefs.edit()
            .putString(KEY_PENDING, json.encodeToString(ListSerializer(WidgetToggle.serializer()), next))
            .apply()

        // 乐观渲染：立即把该行改成完成态并从列表移除（应用落库后会写回真快照）。
        val items = prefs.getString(KEY_ITEMS, null)
            ?.let { runCatching { json.decodeFromString(WidgetSnapshot.serializer(), it) }.getOrNull() }
            ?: return
        val filtered = items.items.filterNot { it.id == taskId }
        val snapshot = items.copy(items = filtered, count = (items.count - 1).coerceAtLeast(0))
        prefs.edit()
            .putInt(KEY_COUNT, snapshot.count)
            .putString(KEY_ITEMS, json.encodeToString(WidgetSnapshot.serializer(), snapshot))
            .apply()
        OrbitWidgetProvider.renderAll(context)
    }
}

/** 小组件勾选广播：入队 + 立即重渲染；不直接改加密库。 */
class OrbitWidgetToggleReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val taskId = intent.getLongExtra(OrbitWidgetProvider.EXTRA_TASK_ID, -1L)
        if (taskId <= 0) return
        val done = intent.getBooleanExtra(OrbitWidgetProvider.EXTRA_DONE, true)
        WidgetPlatform.enqueueToggle(context, taskId, done)
    }
}

/** 待办小组件：今日截止 + 逾期（最多 5 行），行点击进详情，勾选框即时入队。 */
class OrbitWidgetProvider : AppWidgetProvider() {

    override fun onUpdate(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetIds: IntArray,
    ) {
        appWidgetIds.forEach { render(context, appWidgetManager, it) }
    }

    companion object {
        const val EXTRA_TASK_ID = "widget.task.id"
        const val EXTRA_DONE = "widget.task.done"

        private val PRIORITY_COLORS = intArrayOf(
            Color.parseColor("#D1D5DB"),
            Color.parseColor("#60A5FA"),
            Color.parseColor("#34D399"),
            Color.parseColor("#FBBF24"),
            Color.parseColor("#F87171"),
            Color.parseColor("#DC2626"),
        )

        private fun id(context: Context, name: String, type: String = "id"): Int =
            context.resources.getIdentifier(name, type, context.packageName)

        fun renderAll(context: Context) {
            val manager = AppWidgetManager.getInstance(context) ?: return
            val ids = manager.getAppWidgetIds(ComponentName(context, OrbitWidgetProvider::class.java))
            ids.forEach { render(context, manager, it) }
        }

        fun render(context: Context, manager: AppWidgetManager, widgetId: Int) {
            val layout = id(context, "orbit_widget", "layout")
            if (layout == 0) return
            val views = RemoteViews(context.packageName, layout)
            val prefs = context.getSharedPreferences(WidgetPlatform.PREFS, Context.MODE_PRIVATE)
            val count = prefs.getInt(WidgetPlatform.KEY_COUNT, 0)
            val snapshot = prefs.getString(WidgetPlatform.KEY_ITEMS, null)
                ?.let {
                    runCatching {
                        Json { ignoreUnknownKeys = true }.decodeFromString(WidgetSnapshot.serializer(), it)
                    }.getOrNull()
                }

            views.setTextViewText(id(context, "widget_header"), "循迹 · $count")
            views.setViewVisibility(id(context, "widget_list"), if (count > 0) View.VISIBLE else View.GONE)
            views.setViewVisibility(id(context, "widget_empty"), if (count > 0) View.GONE else View.VISIBLE)

            snapshot?.items?.take(WidgetSnapshotBuilder.LIMIT)?.forEachIndexed { index, item ->
                val row = id(context, "widget_row_$index")
                val title = id(context, "widget_title_$index")
                val check = id(context, "widget_check_$index")
                val bar = id(context, "widget_bar_$index")
                views.setViewVisibility(row, View.VISIBLE)
                views.setTextViewText(title, item.title)
                views.setTextViewText(check, if (item.done) "✓" else "○")
                views.setInt(
                    bar,
                    "setBackgroundColor",
                    PRIORITY_COLORS[item.priority.coerceIn(0, PRIORITY_COLORS.size - 1)],
                )

                // 行点击 → 任务详情（MainActivity 用字符串组件名引用，库不依赖 app 类）。
                val open = Intent().apply {
                    component = ComponentName(context.packageName, "cn.wait.orbit.cmp.MainActivity")
                    putExtra("task_id", item.id)
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
                }
                views.setOnClickPendingIntent(
                    title,
                    PendingIntent.getActivity(
                        context,
                        (item.id * 10 + 1).toInt(),
                        open,
                        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
                    ),
                )
                // 整行可点进详情（勾选区仍有独立广播 PendingIntent 覆盖）。
                views.setOnClickPendingIntent(
                    row,
                    PendingIntent.getActivity(
                        context,
                        (item.id * 10 + 3).toInt(),
                        open,
                        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
                    ),
                )

                // 勾选 → 广播入队（不拉起 Activity）。
                val toggle = Intent(context, OrbitWidgetToggleReceiver::class.java).apply {
                    action = "cn.wait.orbit.cmp.WIDGET_TOGGLE"
                    putExtra(EXTRA_TASK_ID, item.id)
                    putExtra(EXTRA_DONE, !item.done)
                    setPackage(context.packageName)
                }
                views.setOnClickPendingIntent(
                    check,
                    PendingIntent.getBroadcast(
                        context,
                        (item.id * 10 + 2).toInt(),
                        toggle,
                        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
                    ),
                )
            }
            // 行数不足时隐藏多余行。
            for (index in (snapshot?.items?.size ?: 0) until 5) {
                val row = id(context, "widget_row_$index")
                if (row != 0) views.setViewVisibility(row, View.GONE)
            }

            manager.updateAppWidget(widgetId, views)
        }
    }
}

/** 快捷设置磁贴：副标题显示今日截止/逾期数；点击进应用「今天」。 */
class OrbitTileService : TileService() {

    override fun onStartListening() {
        super.onStartListening()
        val tile = qsTile ?: return
        // TileService 可被系统在 Activity 未启动时拉起：不能依赖 AndroidAppContext.context
        // （Activity 才有机会注入，lateinit 直接读会崩）；直接用服务自身 applicationContext。
        val context = applicationContext
        val count = context.getSharedPreferences(WidgetPlatform.PREFS, Context.MODE_PRIVATE)
            .getInt(WidgetPlatform.KEY_COUNT, 0)
        tile.subtitle = if (count > 0) "$count" else "无待办"
        tile.state = Tile.STATE_ACTIVE
        tile.updateTile()
    }

    override fun onClick() {
        super.onClick()
        val intent = Intent().apply {
            component = ComponentName(packageName, "cn.wait.orbit.cmp.MainActivity")
            putExtra("orbit_shortcut", "today")
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
        }
        if (android.os.Build.VERSION.SDK_INT >= 34) {
            startActivityAndCollapse(
                PendingIntent.getActivity(
                    this,
                    0,
                    intent,
                    PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
                ),
            )
        } else {
            @Suppress("DEPRECATION")
            startActivityAndCollapse(intent)
        }
    }
}
