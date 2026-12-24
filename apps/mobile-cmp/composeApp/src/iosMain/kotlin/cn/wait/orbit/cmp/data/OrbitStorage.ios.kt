package cn.wait.orbit.cmp.data

import platform.Foundation.NSUserDefaults

private class IosOrbitStorage : OrbitStorage {
    private val defaults = NSUserDefaults.standardUserDefaults
    private val journalKey = "orbit_cmp_journal"

    override val supportsJournal: Boolean get() = true

    override fun read(): String? = defaults.stringForKey("orbit_cmp_data")

    override fun write(text: String) {
        defaults.setObject(text, forKey = "orbit_cmp_data")
    }

    override fun readJournal(): String? = defaults.stringForKey(journalKey)

    override fun appendJournal(line: String) {
        val existing = defaults.stringForKey(journalKey) ?: ""
        defaults.setObject(existing + line + "\n", forKey = journalKey)
    }

    override fun writeJournal(text: String) {
        defaults.setObject(text, forKey = journalKey)
    }

    override fun clearJournal() {
        defaults.removeObjectForKey(journalKey)
    }
}

actual fun createOrbitStorage(): OrbitStorage = IosOrbitStorage()
