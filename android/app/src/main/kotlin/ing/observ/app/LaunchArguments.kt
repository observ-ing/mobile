package ing.observ.app

import android.content.Intent

/**
 * Debug builds only: a server and session token given as the launch intent's
 * `observingUrl` and `observingToken` extras, as the end-to-end tests in e2e/
 * do. Neither is saved.
 */
object LaunchArguments {
    var url: String? = null
        private set
    var token: String? = null
        private set
    private var hasRead = false

    /**
     * Read the first activity's launch intent. Later ones are ignored: the
     * core has started by then, and [BASE_URL] has to agree with it.
     */
    fun read(intent: Intent) {
        if (!BuildConfig.DEBUG || hasRead) return
        hasRead = true
        intent.getStringExtra("observingUrl")?.trim()?.trimEnd('/')
            ?.takeIf { it.isNotEmpty() }?.let { url = it }
        intent.getStringExtra("observingToken")?.takeIf { it.isNotEmpty() }?.let { token = it }
    }
}
