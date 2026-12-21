package cn.wait.orbit.cmp

import android.Manifest
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import cn.wait.orbit.cmp.core.crypto.b64
import cn.wait.orbit.cmp.navigation.NavIntent
import cn.wait.orbit.cmp.navigation.PendingNavigation
import cn.wait.orbit.cmp.core.io.AndroidFileIO
import cn.wait.orbit.cmp.data.AndroidAppContext

/**
 * Android 承载 Activity（在共享库内，便于 androidApp 用 Java 一行继承）。
 * androidApp 只保留 manifest/资源/签名，不参与 Kotlin/Compose 编译。
 */
open class OrbitActivity : androidx.fragment.app.FragmentActivity() {
    private lateinit var exportLauncher: ActivityResultLauncher<String>
    private lateinit var importLauncher: ActivityResultLauncher<Array<String>>
    private lateinit var cameraLauncher: ActivityResultLauncher<Uri>

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        AndroidAppContext.context = applicationContext
        AndroidAppContext.activity = this
        exportLauncher = registerForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) {
            AndroidFileIO.onExportResult(it)
        }
        importLauncher = registerForActivityResult(ActivityResultContracts.OpenDocument()) {
            AndroidFileIO.onImportResult(it)
        }
        cameraLauncher = registerForActivityResult(ActivityResultContracts.TakePicture()) { ok ->
            AndroidFileIO.onCameraResult(ok)
        }
        AndroidFileIO.attach(exportLauncher, importLauncher, cameraLauncher)
        if (Build.VERSION.SDK_INT >= 33) {
            registerForActivityResult(ActivityResultContracts.RequestPermission()) {}
                .launch(Manifest.permission.POST_NOTIFICATIONS)
        }
        handleIntent(intent)
        setContent {
            OrbitApp()
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIntent(intent)
    }

    override fun onResume() {
        super.onResume()
        // 小组件勾选队列 / 通知动作队列：广播只入 SharedPreferences，回到前台再落库。
        cn.wait.orbit.cmp.core.platform.WidgetEvents.notifyResume()
        cn.wait.orbit.cmp.core.platform.ReminderActionEvents.notifyResume()
        // 进前台强制同步（先拉后推；未配置/未解锁时根装配静默跳过）。
        cn.wait.orbit.cmp.core.platform.SyncLifecycleEvents.notifyForceSync()
    }

    override fun onStop() {
        super.onStop()
        // 退后台尽力同步一次（对齐 Flutter paused 钩子；被系统冻结则放弃）。
        cn.wait.orbit.cmp.core.platform.SyncLifecycleEvents.notifyForceSync()
        // 后台合批窗内可能还有未落盘的快照：退后台时用独立线程 flush（不阻塞主线程）。
        val repo = cn.wait.orbit.cmp.data.OrbitRepository.active ?: return
        Thread {
            kotlinx.coroutines.runBlocking { repo.flush() }
        }.start()
    }

    private fun handleIntent(intent: Intent?) {
        if (intent == null) return
        if (intent.action == Intent.ACTION_SEND) {
            handleShare(intent)
            return
        }
        val taskId = intent.getLongExtra("task_id", 0L).takeIf { it > 0 }
        val action = intent.getStringExtra("notification_action")
        val reminderId = intent.getLongExtra("reminder_id", 0L).takeIf { it > 0 }
        when {
            taskId != null && action != null ->
                PendingNavigation.emit(NavIntent.ReminderAction(taskId, action, reminderId))
            taskId != null -> PendingNavigation.emit(NavIntent.OpenTask(taskId))
        }
        intent.getStringExtra("orbit_shortcut")?.let { PendingNavigation.emit(NavIntent.Shortcut(it)) }
    }

    /** 分享入口：文本 → 直接 NLP 建任务；图片 ≤50MB → 待挂附件（图文并存保留文本）。 */
    @Suppress("DEPRECATION")
    private fun handleShare(intent: Intent) {
        val text = intent.getStringExtra(Intent.EXTRA_TEXT)
        val uri = intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)
        if (uri != null) {
            runCatching {
                val bytes = contentResolver.openInputStream(uri)?.use { it.readBytes() } ?: return
                if (bytes.size > cn.wait.orbit.cmp.data.AttachmentLimits.MAX_SINGLE_BYTES) {
                    if (!text.isNullOrBlank()) PendingNavigation.emit(NavIntent.ShareText(text))
                    return
                }
                val mime = contentResolver.getType(uri) ?: "image/*"
                val ext = mime.substringAfterLast('/').ifBlank { "jpg" }
                PendingNavigation.emit(
                    NavIntent.ShareImage(
                        fileName = "分享图片-${System.currentTimeMillis()}.$ext",
                        mimeType = mime,
                        base64 = bytes.b64(),
                        text = text?.takeIf { it.isNotBlank() },
                    ),
                )
            }.onFailure {
                if (!text.isNullOrBlank()) PendingNavigation.emit(NavIntent.ShareText(text))
            }
        } else if (!text.isNullOrBlank()) {
            PendingNavigation.emit(NavIntent.ShareText(text))
        }
    }
}
