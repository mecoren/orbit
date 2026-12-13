package cn.wait.orbit.cmp.data

import platform.Foundation.NSUserDefaults

private class IosOrbitStorage : OrbitStorage {
    private val defaults = NSUserDefaults.standardUserDefaults

    override fun read(): String? = defaults.stringForKey("orbit_cmp_data")

    override fun write(text: String) {
        defaults.setObject(text, forKey = "orbit_cmp_data")
    }
}

actual fun createOrbitStorage(): OrbitStorage = IosOrbitStorage()
