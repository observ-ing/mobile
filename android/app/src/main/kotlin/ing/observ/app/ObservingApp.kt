package ing.observ.app

import android.app.Application

/** Holds the one [Core] for the process, outliving any activity. */
class ObservingApp : Application() {
    val core by lazy { Core(this) }
}
