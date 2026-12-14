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
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

private class S3Mem : OrbitStorage {
    var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String? = text
    override fun write(text: String) { this.text = text }
}

/** S3 兼容假服务：验证 SigV4 头、path-style URL、PUT/GET 与 E2E 加密合并。 */
class S3SyncTest {

    @Test
    fun s3SyncEncryptsAndMergesBothWays() = runBlocking {
        var stored: ByteArray? = null
        val authorizations = mutableListOf<String>()
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/") { exchange ->
            val auth = exchange.requestHeaders.getFirst("Authorization").orEmpty()
            authorizations += auth
            if (!auth.startsWith("AWS4-HMAC-SHA256 Credential=AK/")) {
                exchange.sendResponseHeaders(403, -1)
                exchange.close()
                return@createContext
            }
            when (exchange.requestMethod) {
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
                    exchange.sendResponseHeaders(200, -1)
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
                protocol = "s3",
                serverUrl = "http://127.0.0.1:$port",
                bucket = "orbit",
                region = "us-east-1",
                accessKey = "AK",
                secretKey = "SK",
            )
            val a = OrbitRepository(S3Mem())
            a.setSyncPassword("sync-pass")
            a.createTask(TaskDraft(title = "S3 A 端任务"))
            val serviceA = CloudSyncService(a)
            assertEquals("连接成功 · 远端尚无同步数据", serviceA.testConnection(config))

            val message = serviceA.sync(config)
            assertTrue(message.contains("上传"))
            val raw = assertNotNull(stored)
            assertFalse(raw.decodeToString().contains("S3 A 端任务"), "远端必须是密文")

            val b = OrbitRepository(S3Mem())
            b.setSyncPassword("sync-pass")
            b.createTask(TaskDraft(title = "S3 B 端任务"))
            CloudSyncService(b).sync(config)
            assertEquals(2, b.activeTasks.size)
            assertTrue(b.activeTasks.any { it.title == "S3 A 端任务" })

            CloudSyncService(a).pullOnly(config)
            assertEquals(2, a.activeTasks.size)
            assertTrue(a.activeTasks.any { it.title == "S3 B 端任务" })

            assertTrue(authorizations.isNotEmpty(), "必须带 SigV4 Authorization")
            assertTrue(
                authorizations.all { it.contains("/us-east-1/s3/aws4_request") },
                authorizations.first(),
            )
            assertTrue(authorizations.all { it.contains("SignedHeaders=host;x-amz-content-sha256;x-amz-date") })
        } finally {
            server.stop(0)
        }
    }
}
