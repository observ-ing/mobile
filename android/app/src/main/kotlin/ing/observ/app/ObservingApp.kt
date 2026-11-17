package ing.observ.app

import android.app.Application
import coil3.ImageLoader
import coil3.PlatformContext
import coil3.SingletonImageLoader
import coil3.network.okhttp.OkHttpNetworkFetcherFactory
import okhttp3.OkHttpClient

/** Holds the one [Core] for the process, outliving any activity. */
class ObservingApp : Application(), SingletonImageLoader.Factory {
    val core by lazy { Core(this) }

    /**
     * Images load with a User-Agent naming the app: Wikimedia, where taxon
     * photos come from, refuses OkHttp's default one.
     */
    override fun newImageLoader(context: PlatformContext): ImageLoader {
        val userAgent = "Observing/${BuildConfig.VERSION_NAME} (Android; https://observ.ing)"
        return ImageLoader.Builder(context)
            .components {
                add(
                    OkHttpNetworkFetcherFactory(
                        callFactory = {
                            OkHttpClient.Builder()
                                .addNetworkInterceptor { chain ->
                                    chain.proceed(
                                        chain.request().newBuilder()
                                            .header("User-Agent", userAgent)
                                            .build()
                                    )
                                }
                                .build()
                        }
                    )
                )
            }
            .build()
    }
}
