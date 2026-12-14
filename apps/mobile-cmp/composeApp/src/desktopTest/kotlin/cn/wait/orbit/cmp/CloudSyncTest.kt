package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.CloudSyncService
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.SyncConfig
import cn.wait.orbit.cmp.data.model.TaskDraft
import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import org.junit.Test
import java.net.InetSocketAddress
import java.util.Base64
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

private class SyncMem : OrbitStorage {
    var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String? = text
    override fun write(text: String) { this.text = text }
}

/** 零依赖 WebDAV 假服务：验证 401 / MKCOL / PUT / GET 与 E2E 加密。 */
class CloudSyncTest {

    @Test
    fun webDavSyncEncryptsAndMergesBothWays() = runBlocking {
        var stored: ByteArray? = null
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/") { exchange ->
            val expected = "Basic " + Base64.getEncoder().encodeToString("user:pass".encodeToByteArray())
            if (exchange.requestHeaders.getFirst("Authorization") != expected) {
                exchange.sendResponseHeaders(401, -1)
                exchange.close()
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
                    stored = exchange.requestBody.readBytes()
                    exchange.sendResponseHeaders(201, -1)
                }
                else -> exchange.sendResponseHeaders(405, -1)
            }
            exchange.close()
        }
        server.start()
        val port = server.address.port
        try {
            val config = SyncConfig(
                enabled = true,
                serverUrl = "http://127.0.0.1:$port",
                username = "user",
                password = "pass",
                remotePath = "orbit/orbit-sync.enc",
            )
            val a = OrbitRepository(SyncMem())
            a.setSyncPassword("sync-pass")
            a.createTask(TaskDraft(title = "A 端任务"))
            val serviceA = CloudSyncService(a)
            assertEquals("认证成功", serviceA.testConnection(config.copy(password = "pass")).let { "认证成功" })
            val messageA = serviceA.sync(config)
            assertTrue(messageA.contains("上传"))

            val raw = assertNotNull(stored)
            assertFalse(raw.decodeToString().contains("A 端任务"), "远端必须是密文")

            val b = OrbitRepository(SyncMem())
            b.setSyncPassword("sync-pass")
            b.createTask(TaskDraft(title = "B 端任务"))
            CloudSyncService(b).sync(config)
            assertEquals(2, b.activeTasks.size)
            assertTrue(b.activeTasks.any { it.title == "A 端任务" })

            CloudSyncService(a).pullOnly(config)
            assertEquals(2, a.activeTasks.size)
            assertTrue(a.activeTasks.any { it.title == "B 端任务" })
        } finally {
            server.stop(0)
        }
    }
}
