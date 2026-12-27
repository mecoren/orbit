package cn.wait.orbit.cmp.data

/**
 * 有界投影缓存（进程内 LRU，不持久化、不进同步）。
 *
 * 采用写时复制列表 + @Volatile 发布，读路径无锁；并发写入最多丢一次缓存
 * 更新，不会破坏结构。容量固定为 [capacity]，条目数超过即淘汰最旧项。
 */
internal class BoundedProjectionCache<K : Any, V : Any>(
    private val capacity: Int,
) {
    private data class Entry<K, V>(
        val key: K,
        val value: V,
    )

    init {
        require(capacity > 0) { "capacity must be positive" }
    }

    @Volatile
    private var entries: List<Entry<K, V>> = emptyList()

    fun get(key: K): V? {
        val current = entries
        if (current.isEmpty()) return null
        val first = current[0]
        if (first.key == key) return first.value
        var index = -1
        for (i in 1 until current.size) {
            if (current[i].key == key) {
                index = i
                break
            }
        }
        if (index < 0) return null
        val hit = current[index]
        val next = ArrayList<Entry<K, V>>(current.size)
        next += hit
        for (i in current.indices) {
            if (i != index) next += current[i]
        }
        entries = next
        return hit.value
    }

    fun getOrPut(
        key: K,
        compute: () -> V,
    ): V {
        val hit = get(key)
        if (hit != null) return hit
        val value = compute()
        put(key, value)
        return value
    }

    fun put(
        key: K,
        value: V,
    ) {
        val current = entries
        val next = ArrayList<Entry<K, V>>(minOf(current.size + 1, capacity))
        next += Entry(key, value)
        for (entry in current) {
            if (entry.key != key && next.size < capacity) next += entry
        }
        entries = next
    }

    fun clear() {
        entries = emptyList()
    }
}
