package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.crypto.EncryptedPayload
import cn.wait.orbit.cmp.core.crypto.OrbitCrypto
import cn.wait.orbit.cmp.core.crypto.unb64
import cn.wait.orbit.cmp.core.io.BackupFileInfo
import cn.wait.orbit.cmp.core.io.BackupStore
import cn.wait.orbit.cmp.core.time.number
import kotlinx.datetime.TimeZoneContext
import kotlinx.datetime.toLocalDateTime
import kotlin.time.Clock
import kotlin.time.Instant

/**
 * 自动备份：进程内 60s tick（对齐 Flutter 的「应用未运行不执行，下次
 * 打开补做」语义）。
 *
 * 备份为整份 JSON：本机加密开启时写加密信封（主密码可恢复），否则明文。
 * 目标双档：本机文件（默认）与云端加密副本（.orfullsync，需同步密码解锁）。
 * 保留策略：keepLatest 只留 1 份，否则保留最近 10 份；只清理自动备份，
 * 不动用户手动导出的文件。
 */
object AutoBackupService {

    const val MAX_AUTO_BACKUPS = 10
    private const val PREFIX = "orbit-auto-"
    private const val SUFFIX = ".orbitbak"

    /**
     * 一轮自动备份结果：message 用于轻提示；cloud 非空表示需调用方上传云端
     * （上传是 suspend，tick 本身保持同步以便测试与调度共用）。
     */
    data class Outcome(val message: String?, val cloudPayload: ByteArray? = null)

    fun autoFiles(): List<BackupFileInfo> =
        BackupStore.list().filter { it.name.startsWith(PREFIX) && it.name.endsWith(SUFFIX) }

    /** 每 60s 调用；message 非空表示本轮真的产出了备份（用于轻提示）。 */
    fun tick(repo: OrbitRepository, now: Long = Clock.System.now().toEpochMilliseconds()): Outcome {
        val prefs = repo.settings.backup
        if (!prefs.enabled || prefs.scheduleType.equals("off", ignoreCase = true)) return Outcome(null)
        if (!prefs.targetLocal && !prefs.targetCloud) return Outcome(null)
        if (prefs.targetLocal && BackupStore.dir().isEmpty()) return Outcome(null)
        if (prefs.nextBackupAt <= 0L) {
            repo.updateSettings {
                it.copy(backup = prefs.copy(nextBackupAt = nextBackupAt(prefs, now)))
            }
            return Outcome(null)
        }
        if (now < prefs.nextBackupAt) return Outcome(null)
        val outcome = runOnce(repo, prefs, now)
        val next = nextBackupAt(prefs.copy(lastBackupAt = now), now)
        repo.updateSettings {
            it.copy(backup = prefs.copy(lastBackupAt = now, nextBackupAt = next))
        }
        return outcome
    }

    /** 立即备份一次（不改变排期，只更新 lastBackupAt）。 */
    fun backupNow(repo: OrbitRepository, now: Long = Clock.System.now().toEpochMilliseconds()): Outcome {
        val prefs = repo.settings.backup
        val outcome = runOnce(repo, prefs, now)
        repo.updateSettings {
            it.copy(backup = prefs.copy(lastBackupAt = now, nextBackupAt = nextBackupAt(prefs, now)))
        }
        return outcome
    }

    private fun runOnce(repo: OrbitRepository, prefs: cn.wait.orbit.cmp.data.model.BackupPrefs, now: Long): Outcome {
        val parts = mutableListOf<String>()
        if (prefs.targetLocal) {
            parts += "本机已备份：${writeBackup(repo, now)}"
        }
        var payload: ByteArray? = null
        if (prefs.targetCloud) {
            if (repo.syncCryptoConfigured && repo.syncCryptoUnlocked) {
                payload = runCatching { FullBackupService(repo).exportBytes() }.getOrNull()
                parts += if (payload != null) "云端备份就绪" else "云端备份失败（同步密码/导出异常）"
            } else {
                parts += "云端跳过：同步密码未解锁"
            }
        }
        return Outcome(parts.joinToString(" · ").ifBlank { null }, payload)
    }

    /** 恢复自动备份：加密信封需要主密码；返回导入任务数。 */
    fun restore(repo: OrbitRepository, content: String, masterPassword: String?): Int {
        val plain = if (EncryptedPayload.isEncrypted(content)) {
            val password = masterPassword?.takeIf { it.isNotBlank() }
                ?: error("该备份已加密，请输入备份时使用的主密码")
            val envelope = EncryptedPayload.decode(content)
            val key = OrbitCrypto.deriveKey(password, envelope.salt.unb64(), envelope.iterations)
            runCatching { OrbitCrypto.decrypt(key, envelope.payload.unb64()).decodeToString() }
                .getOrElse { error("主密码错误或备份损坏") }
        } else {
            content
        }
        // 本机凭据/加密状态/排期不随备份覆盖（备份只恢复业务数据）。
        val localSettings = repo.settings
        val count = repo.importJson(plain)
        repo.updateSettings {
            it.copy(
                masterAuth = localSettings.masterAuth,
                syncConfig = localSettings.syncConfig,
                backup = localSettings.backup,
            )
        }
        return count
    }

    private fun writeBackup(repo: OrbitRepository, now: Long): String {
        val name = PREFIX + timestamp(now) + SUFFIX
        val content = repo.exportEncryptedJson() ?: repo.exportJson()
        BackupStore.write(name, content)
        prune(repo.settings.backup.keepLatest)
        return name
    }

    private fun prune(keepLatest: Boolean) {
        val keep = if (keepLatest) 1 else MAX_AUTO_BACKUPS
        autoFiles().drop(keep).forEach { BackupStore.delete(it.path) }
    }

    private fun timestamp(now: Long): String {
        val dt = Instant.fromEpochMilliseconds(now).toLocalDateTime(TimeZoneContext.System.currentTimeZone())
        fun pad(v: Int) = v.toString().padStart(2, '0')
        return "${dt.year}${pad(dt.month.number)}${pad(dt.day)}-${pad(dt.hour)}${pad(dt.minute)}${pad(dt.second)}"
    }
}
