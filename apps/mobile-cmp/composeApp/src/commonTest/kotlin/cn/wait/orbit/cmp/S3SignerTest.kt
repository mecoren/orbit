package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.net.S3Signer
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue
import kotlin.time.Instant

/** SigV4：AWS 官方 GET 向量 + virtual-host/path-style 与 OSS service 推断。 */
class S3SignerTest {

    private val emptyHash = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"

    @Test
    fun matchesAwsPublishedGetExample() {
        val auth = S3Signer.authorization(
            method = "GET",
            canonicalUri = "/test.txt",
            canonicalQuery = "",
            headers = mapOf(
                "host" to "examplebucket.s3.amazonaws.com",
                "range" to "bytes=0-9",
                "x-amz-content-sha256" to emptyHash,
                "x-amz-date" to "20130524T000000Z",
            ),
            payloadHash = emptyHash,
            amzDate = "20130524T000000Z",
            dateStamp = "20130524",
            region = "us-east-1",
            service = "s3",
            accessKey = "AKIAIOSFODNN7EXAMPLE",
            secretKey = "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
        )
        assertTrue(
            auth.endsWith(
                "Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41",
            ),
            auth,
        )
        assertTrue(auth.contains("SignedHeaders=host;range;x-amz-content-sha256;x-amz-date"))
    }

    @Test
    fun virtualHostedAwsAndOssService() {
        val now = Instant.parse("2013-05-24T00:00:00Z")
        val aws = S3Signer.build(
            method = "GET",
            endpoint = "https://s3.us-east-1.amazonaws.com",
            bucket = "orbit",
            region = "us-east-1",
            accessKey = "AK",
            secretKey = "SK",
            sessionToken = null,
            key = "orbit/orbit-sync.enc",
            payload = ByteArray(0),
            now = now,
        )
        assertEquals("https://orbit.s3.us-east-1.amazonaws.com/orbit/orbit-sync.enc", aws.url)
        assertEquals("s3", aws.service)

        val oss = S3Signer.build(
            method = "GET",
            endpoint = "https://oss-cn-hangzhou.aliyuncs.com",
            bucket = "orbit",
            region = "oss-cn-hangzhou",
            accessKey = "AK",
            secretKey = "SK",
            sessionToken = null,
            key = "orbit/orbit-sync.enc",
            payload = ByteArray(0),
            now = now,
        )
        assertEquals("https://orbit.oss-cn-hangzhou.aliyuncs.com/orbit/orbit-sync.enc", oss.url)
        assertEquals("oss", oss.service, "OSS 的 credential scope 必须用 oss")
        assertTrue(oss.headers.getValue("Authorization").contains("/oss/aws4_request"))
    }

    @Test
    fun pathStyleEndpointKeepsBucketInPathAndPortInHost() {
        val req = S3Signer.build(
            method = "PUT",
            endpoint = "http://127.0.0.1:9000",
            bucket = "orbit",
            region = "us-east-1",
            accessKey = "AK",
            secretKey = "SK",
            sessionToken = "token",
            key = "orbit/orbit-sync.enc",
            payload = "hello".encodeToByteArray(),
            now = Instant.parse("2013-05-24T00:00:00Z"),
        )
        assertEquals("http://127.0.0.1:9000/orbit/orbit/orbit-sync.enc", req.url)
        assertEquals("token", req.headers["x-amz-security-token"])
        assertTrue(req.headers.getValue("Authorization").contains("x-amz-security-token"))
        assertEquals(S3Signer.sha256Hex("hello".encodeToByteArray()), req.headers["x-amz-content-sha256"])
    }

    @Test
    fun listObjectsQueryIsCanonicalSortedAndSigned() {
        val now = Instant.parse("2013-05-24T00:00:00Z")
        val withQuery = S3Signer.build(
            method = "GET",
            endpoint = "https://s3.us-east-1.amazonaws.com",
            bucket = "orbit",
            region = "us-east-1",
            accessKey = "AK",
            secretKey = "SK",
            sessionToken = null,
            key = "",
            payload = ByteArray(0),
            query = linkedMapOf(
                "prefix" to "orbit/backups/",
                "max-keys" to "100",
                "list-type" to "2",
            ),
            now = now,
        )
        assertEquals(
            "https://orbit.s3.us-east-1.amazonaws.com/?list-type=2&max-keys=100&prefix=orbit%2Fbackups%2F",
            withQuery.url,
        )
        val withoutQuery = S3Signer.build(
            method = "GET",
            endpoint = "https://s3.us-east-1.amazonaws.com",
            bucket = "orbit",
            region = "us-east-1",
            accessKey = "AK",
            secretKey = "SK",
            sessionToken = null,
            key = "",
            payload = ByteArray(0),
            now = now,
        )
        assertNotEquals(
            withoutQuery.headers["Authorization"],
            withQuery.headers["Authorization"],
            "query 必须进入 canonical request 签名",
        )
    }
}
