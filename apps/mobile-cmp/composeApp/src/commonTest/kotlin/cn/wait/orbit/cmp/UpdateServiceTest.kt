package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.UpdateService
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class UpdateServiceTest {
    @Test
    fun versionComparisonIsNumericNotLexicographic() {
        assertTrue(UpdateService.isNewerVersion("0.10.0", "0.9.9"))
        assertTrue(UpdateService.isNewerVersion("v0.1.5", "0.1.4"))
        assertFalse(UpdateService.isNewerVersion("0.1.4", "0.1.4"))
        assertFalse(UpdateService.isNewerVersion("0.1.3", "0.1.4"))
        assertTrue(UpdateService.isNewerVersion("1.0.0-beta.1", "0.9.0"))
    }

    @Test
    fun apkUrlMatchesCmpReleaseAssetNaming() {
        assertEquals(
            "https://github.com/mecoren/orbit/releases/download/v0.1.5/Orbit-CMP_0.1.5.apk",
            UpdateService.apkDownloadUrl("0.1.5"),
        )
        assertEquals(
            UpdateService.apkDownloadUrl("0.1.5"),
            UpdateService.apkDownloadUrl(" v0.1.5 "),
        )
    }

    @Test
    fun manifestRequiresVersionApkAndSha256() {
        val sha = "0123456789abcdef".repeat(4)
        val info =
            UpdateService.parseManifest(
                """{"version":"0.1.5","pub_date":"2026-12-19T00:00:00Z","notes":"n","apk":"Orbit-CMP_0.1.5.apk","sha256":"${sha.uppercase()}"}""",
            )
        assertEquals("0.1.5", info.version)
        assertEquals("Orbit-CMP_0.1.5.apk", info.apkName)
        assertEquals(sha, info.sha256)
        assertEquals(UpdateService.apkDownloadUrl("0.1.5"), info.apkUrl)
        assertFailsWith<IllegalStateException> {
            UpdateService.parseManifest("""{"version":"0.1.5"}""")
        }
        assertFailsWith<IllegalStateException> {
            UpdateService.parseManifest("""{"version":"0.1.5","apk":"../evil.apk","sha256":"$sha"}""")
        }
        assertFailsWith<IllegalStateException> {
            UpdateService.parseManifest("""{"version":"0.1.5","apk":"Orbit-CMP_0.1.5.apk","sha256":"not-a-hash"}""")
        }
    }

    @Test
    fun semverPrereleaseAndVersionCodeComparison() {
        assertTrue(UpdateService.isNewerVersion("0.1.6-beta.2", "0.1.5"))
        assertTrue(UpdateService.isNewerVersion("0.1.6-beta.3", "0.1.6-beta.2"))
        assertFalse(UpdateService.isNewerVersion("0.1.6-beta.2", "0.1.6-beta.10"))
        assertTrue(UpdateService.isNewerVersion("0.1.6", "0.1.6-beta.9"))
        assertFalse(UpdateService.isNewerVersion("0.1.6-beta.9", "0.1.6"))
        assertTrue(UpdateService.isNewerVersion("0.1.6-beta.2", "0.1.5", 11, 11))
        assertTrue(UpdateService.isNewerVersion("0.1.5", "0.1.5", 12, 11))
        assertFalse(UpdateService.isNewerVersion("0.1.5", "0.1.5", 11, 11))
        assertEquals(listOf(0, 1, 5), UpdateService.versionParts("v0.1.5-beta.7+11"))
    }

    @Test
    fun betaChannelManifestAndUrls() {
        val sha = "fedcba9876543210".repeat(4)
        assertEquals(UpdateService.LATEST_JSON_URL, UpdateService.manifestUrl(cn.wait.orbit.cmp.data.UpdateChannel.STABLE))
        assertEquals(UpdateService.BETA_MANIFEST_URL, UpdateService.manifestUrl(cn.wait.orbit.cmp.data.UpdateChannel.BETA))
        assertEquals(
            "https://github.com/mecoren/orbit/releases/tag/cmp-beta",
            UpdateService.releasePageUrl("cmp-beta"),
        )
        assertEquals(
            "https://github.com/mecoren/orbit/releases/download/cmp-beta/Orbit-CMP_0.1.6-beta.7.apk",
            UpdateService.apkDownloadUrl("0.1.6-beta.7", "Orbit-CMP_0.1.6-beta.7.apk", "cmp-beta"),
        )
        val info =
            UpdateService.parseManifest(
                """{"version":"0.1.6-beta.7","version_code":11,"tag":"cmp-beta","apk":"Orbit-CMP_0.1.6-beta.7.apk","sha256":"$sha"}""",
            )
        assertEquals("0.1.6-beta.7", info.version)
        assertEquals(11, info.versionCode)
        assertEquals("cmp-beta", info.tag)
        assertEquals("https://github.com/mecoren/orbit/releases/tag/cmp-beta", info.downloadUrl)
        assertEquals(
            "https://github.com/mecoren/orbit/releases/download/cmp-beta/Orbit-CMP_0.1.6-beta.7.apk",
            info.apkUrl,
        )
        // 旧稳定清单（无 version_code/tag）继续可解析且默认直链不变。
        val stable =
            UpdateService.parseManifest(
                """{"version":"0.1.5","apk":"Orbit-CMP_0.1.5.apk","sha256":"$sha"}""",
            )
        assertEquals(null, stable.versionCode)
        assertEquals(null, stable.tag)
        assertEquals(UpdateService.RELEASES_PAGE_URL, stable.downloadUrl)
        assertFailsWith<IllegalStateException> {
            UpdateService.parseManifest("""{"version":"0.1.5","version_code":"abc","apk":"Orbit-CMP_0.1.5.apk","sha256":"$sha"}""")
        }
        assertFailsWith<IllegalStateException> {
            UpdateService.parseManifest("""{"version":"0.1.5","tag":"../evil","apk":"Orbit-CMP_0.1.5.apk","sha256":"$sha"}""")
        }
    }
}
