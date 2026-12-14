package cn.wait.orbit.cmp.data

/**
 * 本机持久化端口（单文件 JSON）。
 *
 * 实现契约：`write` 必须原子落盘（临时文件 + fsync + rename），并把上一份
 * 可读内容留作备份；`readBackup` / `quarantine` 用于主文件损坏时的恢复与
 * 留档。仓库在解析失败时**不得**静默用种子覆盖用户数据（见 `load()`）。
 */
interface OrbitStorage {
    fun read(): String?
    fun write(text: String)

    /** 主文件不可解析时的回退内容（实现可返回 null）。 */
    fun readBackup(): String? = null

    /** 把不可解析的原文留存为独立文件；返回留档位置，失败返回 null。 */
    fun quarantine(text: String): String? = null
}

expect fun createOrbitStorage(): OrbitStorage
