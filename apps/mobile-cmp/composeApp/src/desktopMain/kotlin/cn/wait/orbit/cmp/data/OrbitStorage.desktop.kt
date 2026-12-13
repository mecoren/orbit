package cn.wait.orbit.cmp.data

import java.io.File

/** 桌面/测试环境：用户目录下 `~/.orbit-mobile-cmp/data.json`。 */
private class DesktopOrbitStorage : OrbitStorage {
    private val file = File(System.getProperty("user.home"), ".orbit-mobile-cmp/data.json")

    override fun read(): String? = runCatching {
        if (file.isFile) file.readText() else null
    }.getOrNull()

    override fun write(text: String) {
        runCatching {
            file.parentFile?.mkdirs()
            file.writeText(text)
        }
    }
}

actual fun createOrbitStorage(): OrbitStorage = DesktopOrbitStorage()
