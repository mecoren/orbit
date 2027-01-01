package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.crypto.OrbitCrypto
import cn.wait.orbit.cmp.data.CloudSyncService
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.SyncConfig
import cn.wait.orbit.cmp.data.model.TaskDraft
import com.sun.net.httpserver.HttpServer
import java.net.InetSocketAddress
import java.util.Base64
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

private class SyncHardeningStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/** 零依赖 WebDAV 假服务：可注入 PUT 失败、响应延迟与并发活跃度观测。 */
private class FakeWebDavServer57 {
    private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
    @Volatile var stored: ByteArray? = null
    @Volatile var failNextPut = false
    @Volatile var failAllPuts = false
    @Volatile var delayMillis = 0L
    private val active = AtomicInteger(0)
    val maxActive = AtomicInteger(0)
    val port: Int get() = server.address.port

    init {
        server.executor = Executors.newFixedThreadPool(4)
        server.createContext("/") { exchange ->
            val current = active.incrementAndGet()
            maxActive.updateAndGet { previous -> maxOf(previous, current) }
            try {
                if (delayMillis > 0) Thread.sleep(delayMillis)
                val expected = "Basic " + Base64.getEncoder().encodeToString("user:pass".encodeToByteArray())
                if (exchange.requestHeaders.getFirst("Authorization") != expected) {
                    exchange.sendResponseHeaders(401, -1)
                    return@createContext
                }
                when (exchange.requestMethod) {
                    "MKCOL" -> exchange.sendResponseHeaders(201, -1)
                    "GET" -> {
                        val data = stored
                        if (data == null) {
                            exchange.sendResponseHeaders(404, -1)
                        } else {
                            exchange.sendResponseHeaders(200, data.size.toLong())
                            exchange.responseBody.write(data)
                        }
                    }
                    "PUT" -> {
                        val body = exchange.requestBody.readBytes()
                        when {
                            failAllPuts -> exchange.sendResponseHeaders(500, -1)
                            failNextPut -> {
                                failNextPut = false
                                exchange.sendResponseHeaders(500, -1)
                            }
                            else -> {
                                stored = body
                                exchange.sendResponseHeaders(201, -1)
                            }
                        }
                    }
                    "DELETE" -> {
                        stored = null
                        exchange.sendResponseHeaders(204, -1)
                    }
                    else -> exchange.sendResponseHeaders(405, -1)
                }
            } finally {
                active.decrementAndGet()
                exchange.close()
            }
        }
        server.start()
    }

    fun stop() = server.stop(0)

    fun config(): SyncConfig = SyncConfig(
        enabled = true,
        serverUrl = "http://127.0.0.1:$port",
        username = "user",
        password = "pass",
        remotePath = "orbit/orbit-sync.enc",
    )
}

/** 第五十七轮：云同步一致性与容错（全局串行闸、改密备份回滚、失败错误留档）。 */
class Round57CloudSyncTest {

    @Test
    fun concurrentSyncOperationsSerializeThroughSharedGate() = runBlocking {
        val fake = FakeWebDavServer57().apply { delayMillis = 80 }
        try {
            val repoA = OrbitRepository(SyncHardeningStorage()).apply { setSyncPassword("sync-pass") }
            val repoB = OrbitRepository(SyncHardeningStorage()).apply { setSyncPassword("sync-pass") }
            repoA.createTask(TaskDraft(title = "A 端任务"))
            repoB.createTask(TaskDraft(title = "B 端任务"))
            val config = fake.config()
            coroutineScope {
                listOf(
                    async(Dispatchers.Default) { CloudSyncService(repoA).sync(config) },
                    async(Dispatchers.Default) { CloudSyncService(repoB).sync(config) },
                ).awaitAll()
            }
            assertEquals(1, fake.maxActive.get(), "自动调度/设置页/同步面板必须共用串行闸，不得并发读写云端")
        } finally {
            fake.stop()
        }
    }

    @Test
    fun rekeyFailureRestoresLocalPasswordAndRemoteCiphertext() = runBlocking {
        val fake = FakeWebDavServer57()
        try {
            val repo = OrbitRepository(SyncHardeningStorage())
            repo.setSyncPassword("old-pass-123")
            repo.createTask(TaskDraft(title = "改密任务"))
            val service = CloudSyncService(repo)
            val config = fake.config()
            service.sync(config)
            val original = assertNotNull(fake.stored).copyOf()

            fake.failNextPut = true
            val error = assertFailsWith<IllegalStateException> {
                service.changePasswordAndRekey("old-pass-123", "new-pass-456")
            }
            assertTrue(error.message.orEmpty().contains("已恢复原同步密码"), "应提示本机已回滚：${error.message}")

            repo.lockSyncPassword()
            assertFalse(repo.unlockSyncPassword("new-pass-456"), "失败改密不应留下新密码")
            assertTrue(repo.unlockSyncPassword("old-pass-123"), "本机应回滚为原同步密码")

            assertContentEquals(original, assertNotNull(fake.stored), "云端应回滚为覆盖前的旧密文字节")
            val plain = OrbitCrypto.decrypt(OrbitCrypto.syncKey("old-pass-123"), fake.stored!!).decodeToString()
            assertTrue(plain.contains("改密任务"))
        } finally {
            fake.stop()
        }
    }

    @Test
    fun rekeyFailureOnEmptyRemoteCleansResidualObject() = runBlocking {
        val fake = FakeWebDavServer57()
        try {
            val repo = OrbitRepository(SyncHardeningStorage())
            repo.setSyncPassword("old-pass-123")
            repo.createTask(TaskDraft(title = "空远端"))
            val service = CloudSyncService(repo)
            val config = fake.config()
            repo.updateSettings { it.copy(syncConfig = config) }
            assertNull(fake.stored)

            fake.failNextPut = true
            assertFailsWith<IllegalStateException> {
                service.changePasswordAndRekey("old-pass-123", "new-pass-456")
            }

            repo.lockSyncPassword()
            assertTrue(repo.unlockSyncPassword("old-pass-123"))
            assertNull(fake.stored, "改密前云端为空且重传失败时应清理残留，保持远端无数据")
        } finally {
            fake.stop()
        }
    }

    @Test
    fun rekeyRejectsShortNewPasswordWithoutTouchingCloud() = runBlocking {
        val fake = FakeWebDavServer57()
        try {
            val repo = OrbitRepository(SyncHardeningStorage())
            repo.setSyncPassword("old-pass-123")
            repo.createTask(TaskDraft(title = "短密码"))
            val config = fake.config()
            repo.updateSettings { it.copy(syncConfig = config) }
            val service = CloudSyncService(repo)

            val error = assertFailsWith<IllegalStateException> {
                service.changePasswordAndRekey("old-pass-123", "123")
            }
            assertTrue(error.message.orEmpty().contains("至少 6 位"), "应给出新密码长度提示：${error.message}")
            assertNull(fake.stored, "校验失败不应触碰云端")
            repo.lockSyncPassword()
            assertTrue(repo.unlockSyncPassword("old-pass-123"), "本机原密码应保持不变")
        } finally {
            fake.stop()
        }
    }

    @Test
    fun rekeySuccessUploadsCiphertextForNewPassword() = runBlocking {
        val fake = FakeWebDavServer57()
        try {
            val repo = OrbitRepository(SyncHardeningStorage())
            repo.setSyncPassword("old-pass-123")
            repo.createTask(TaskDraft(title = "成功改密"))
            val service = CloudSyncService(repo)
            val config = fake.config()
            service.sync(config)

            val message = service.changePasswordAndRekey("old-pass-123", "new-pass-456")
            assertTrue(message.contains("新密钥"))

            val cipher = assertNotNull(fake.stored)
            val plain = OrbitCrypto.decrypt(OrbitCrypto.syncKey("new-pass-456"), cipher).decodeToString()
            assertTrue(plain.contains("成功改密"))
            assertTrue(
                runCatching { OrbitCrypto.decrypt(OrbitCrypto.syncKey("old-pass-123"), cipher) }.isFailure,
                "旧密钥不应再解开新密文",
            )

            val other = OrbitRepository(SyncHardeningStorage()).apply { setSyncPassword("new-pass-456") }
            CloudSyncService(other).pullOnly(config)
            assertTrue(other.activeTasks.any { it.title == "成功改密" })
        } finally {
            fake.stop()
        }
    }

    @Test
    fun pushFailureRecordsLastErrorAndSuccessClearsIt() = runBlocking {
        val fake = FakeWebDavServer57()
        try {
            val repo = OrbitRepository(SyncHardeningStorage())
            repo.setSyncPassword("sync-pass")
            repo.createTask(TaskDraft(title = "x"))
            val service = CloudSyncService(repo)
            val config = fake.config()

            fake.failAllPuts = true
            assertFailsWith<IllegalStateException> { service.pushOnly(config) }
            assertTrue(repo.settings.syncConfig.lastError.orEmpty().contains("上传失败"), "推送失败应写入上次错误")

            fake.failAllPuts = false
            service.pushOnly(config)
            assertNull(repo.settings.syncConfig.lastError, "推送成功后应清除上次错误")
        } finally {
            fake.stop()
        }
    }
}
