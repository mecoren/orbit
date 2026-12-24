package cn.wait.orbit.cmp.data

/**
 * 本机持久化端口（快照 JSON + 可选增量日志）。
 *
 * 实现契约：`write` 必须原子落盘（临时文件 + fsync + rename），并把上一份
 * 可读内容留作备份；`readBackup` / `quarantine` 用于主文件损坏时的恢复与
 * 留档。仓库在解析失败时**不得**静默用种子覆盖用户数据（见 `load()`）。
 *
 * 增量日志端口默认关闭：未实现平台/测试内存存储继续走整库快照（行为不变）；
 * 支持日志的平台实现按行追加（每帧一行）、原子重写与清理。
 */
interface OrbitStorage {
    fun read(): String?

    fun write(text: String)

    /** 主文件不可解析时的回退内容（实现可返回 null）。 */
    fun readBackup(): String? = null

    /** 把不可解析的原文留存为独立文件；返回留档位置，失败返回 null。 */
    fun quarantine(text: String): String? = null

    /** 是否支持快照旁边的增量日志。 */
    val supportsJournal: Boolean get() = false

    /** 读取日志全文（每帧一行）；无日志返回 null。 */
    fun readJournal(): String? = null

    /** 追加一帧（不带换行符），实现负责换行与落盘。 */
    fun appendJournal(line: String) {}

    /** 原子重写日志（崩溃后的有效前缀修复）。 */
    fun writeJournal(text: String) {}

    /** 清空日志（完整快照落盘后调用）。 */
    fun clearJournal() {}
}

expect fun createOrbitStorage(): OrbitStorage
