package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.AboutContent
import cn.wait.orbit.cmp.data.OssSort
import cn.wait.orbit.cmp.data.OssSource
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class AboutContentTest {
    @Test
    fun currentVersionHeadsChangelogAndMatchesCoreFullLog() {
        assertEquals(BuildInfo.VERSION, AboutContent.changelog.first().version)
        assertEquals(listOf("0.1.5", "0.1.4", "0.1.3", "0.1.2", "0.1.1", "0.1.0"), AboutContent.changelog.map { it.version })
        assertEquals("2026-11-20", AboutContent.changelog.first { it.version == "0.1.2" }.date)
        assertEquals(71, AboutContent.changelog.sumOf { it.changes.size }, "更新日志应与 core data.rs 全量 71 条一致")
        assertTrue(
            AboutContent.changelog.all { it.version.isNotBlank() && it.date.isNotBlank() && it.changes.isNotEmpty() },
        )
        assertTrue(
            AboutContent.changelog.all { it.categories.size == it.changes.size },
            "每条变更都要有对应类别徽标",
        )
    }

    @Test
    fun componentsAndLicensesCoverActualDependenciesWithFullText() {
        assertTrue(AboutContent.components.size >= 25, "开源组件应覆盖实际直接依赖与主要运行时传递依赖")
        val licenses = AboutContent.licenses.associateBy { it.spdx }
        assertTrue(AboutContent.components.all { it.license in licenses }, "每个组件都要有可查看的许可全文")
        assertTrue(AboutContent.components.all { it.version.isNotBlank() && it.homepage.isNotBlank() })
        assertTrue(licenses.getValue("Apache-2.0").text.length > 10_000)
        assertTrue(licenses.getValue("Apache-2.0").text.contains("TERMS AND CONDITIONS FOR USE"))
        assertTrue(licenses.getValue("MIT").text.contains("Permission is hereby granted"))
        assertTrue(licenses.getValue("ISC").text.contains("Permission to use, copy"))

        val ktor = AboutContent.filteredComponents(null, "ktor", OssSort.DEFAULT)
        assertTrue(ktor.size >= 4 && ktor.any { it.name == "Ktor Client Core" })
        val lifecycle = AboutContent.filteredComponents(OssSource.ANDROIDX, "Lifecycle", OssSort.DEFAULT)
        assertEquals(1, lifecycle.size)
    }
}
