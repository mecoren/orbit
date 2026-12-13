package cn.wait.orbit.cmp

import android.Manifest
import android.content.Intent
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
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
        AndroidFileIO.attach(exportLauncher, importLauncher)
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

    private fun handleIntent(intent: Intent?) {
        val taskId = intent?.getLongExtra("task_id", 0L)?.takeIf { it > 0 }
        val action = intent?.getStringExtra("notification_action")
        val reminderId = intent?.getLongExtra("reminder_id", 0L)?.takeIf { it > 0 }
        when {
            taskId != null && action != null ->
                PendingNavigation.emit(NavIntent.ReminderAction(taskId, action, reminderId))
            taskId != null -> PendingNavigation.emit(NavIntent.OpenTask(taskId))
        }
    }
}
