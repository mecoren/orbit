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
        val info = UpdateService.parseManifest(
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
}
