package cn.wait.orbit.cmp.data

import android.content.Context

/** Application context 由 MainActivity 在 setContent 之前注入。 */
object AndroidAppContext {
    lateinit var context: Context
    /** 当前 Activity（BiometricPrompt 需要 FragmentActivity）；无界面场景为 null。 */
    var activity: androidx.fragment.app.FragmentActivity? = null
    fun isInitialized(): Boolean = this::context.isInitialized
}

private class AndroidOrbitStorage : OrbitStorage {
    private val prefs by lazy {
        AndroidAppContext.context.getSharedPreferences("orbit_cmp", Context.MODE_PRIVATE)
    }

    override fun read(): String? = prefs.getString("data", null)
    override fun write(text: String) {
        prefs.edit().putString("data", text).apply()
    }
}

actual fun createOrbitStorage(): OrbitStorage = AndroidOrbitStorage()
