package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.AboutContent
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class AboutContentTest {

    @Test
    fun currentVersionHeadsChangelog() {
        assertEquals(BuildInfo.VERSION, AboutContent.changelog.first().version)
        assertTrue(AboutContent.changelog.all { it.version.isNotBlank() && it.date.isNotBlank() })
        assertTrue(AboutContent.changelog.first().changes.isNotEmpty())
    }

    @Test
    fun componentsAndLicensesCovered() {
        assertTrue(AboutContent.components.size >= 10)
        val licenses = AboutContent.licenses.map { it.spdx }.toSet()
        assertTrue(AboutContent.components.all { it.license in licenses }, "每个组件都要有可查看的许可全文")
        assertTrue(AboutContent.components.all { it.version.isNotBlank() && it.homepage.isNotBlank() })
    }
}
