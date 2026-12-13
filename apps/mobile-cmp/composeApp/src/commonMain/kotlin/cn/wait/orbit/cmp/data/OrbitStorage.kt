package cn.wait.orbit.cmp.data

/**
 * 本机持久化端口（单文件 JSON）。
 *
 * 桌面写用户目录，Android 写 SharedPreferences。仓库只在主线程同步读写，
 * 数据量量级为百 KB，首版以确定性与可测试性优先；后续可替换为
 * SQLCipher/FRB 桥而不影响页面层（仓库 API 已按域收口）。
 */
interface OrbitStorage {
    fun read(): String?
    fun write(text: String)
}

expect fun createOrbitStorage(): OrbitStorage
