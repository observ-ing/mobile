package ing.observ.app

import android.os.Bundle
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import org.maplibre.android.maps.MapLibreMap
import org.maplibre.android.maps.MapLibreMapOptions
import org.maplibre.android.maps.MapView

/** The same basemaps the observ.ing website uses. */
fun mapStyle(dark: Boolean): String {
    val name = if (dark) "dark-matter" else "voyager"
    return "https://basemaps.cartocdn.com/gl/$name-gl-style/style.json"
}

/**
 * A map's camera and settings, saved from its live view when the screen
 * is saved, as for a rotation or a switch to another tab.
 */
private class MapState(val restored: Bundle) {
    lateinit var view: MapView

    /**
     * Taken just before the view is destroyed, since a destroyed view no
     * longer knows its camera and the screen may be saved after that.
     */
    var final: Bundle? = null

    fun save(): Bundle = final ?: Bundle().also { view.onSaveInstanceState(it) }

    companion object {
        val saver = Saver<MapState, Bundle>(save = { it.save() }, restore = { MapState(it) })
    }
}

/**
 * A MapLibre map that follows the composition's lifecycle. [onReady] runs
 * once with the loaded map; [update] runs on every recomposition after that.
 * The map keeps its camera when its screen is recreated, so [onReady] should
 * not move the camera on a map that has already been shown.
 */
@Composable
fun MapLibreView(
    modifier: Modifier = Modifier,
    onReady: (MapLibreMap) -> Unit,
    update: (MapLibreMap) -> Unit = {},
) {
    val context = LocalContext.current
    val dark = isSystemInDarkTheme()
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val holder = remember { arrayOfNulls<MapLibreMap>(1) }
    val currentUpdate by rememberUpdatedState(update)
    val state = rememberSaveable(saver = MapState.saver) { MapState(Bundle()) }
    val mapView = remember {
        // Draw into a TextureView. The default SurfaceView sits in its own
        // window layer, so it ignores the alpha of navigation transitions:
        // the map would cover the outgoing screen at once on the way in and
        // linger over the incoming one on the way out. Every map here sits on
        // a navigation destination, so all of them need it. The cost is an
        // extra GPU copy per frame and more buffer memory, which can make
        // panning and zooming less smooth on low-end devices.
        val options = MapLibreMapOptions.createFromAttributes(context).textureMode(true)
        MapView(context, options).apply {
            state.view = this
            onCreate(state.restored)
            getMapAsync { map ->
                map.setStyle(mapStyle(dark)) {
                    holder[0] = map
                    onReady(map)
                    // Nothing recomposes when the style loads, so bring the
                    // map up to date with what the caller has now.
                    currentUpdate(map)
                }
            }
        }
    }
    // Destroy the map only when it leaves composition. Compose disposes
    // effects in the reverse of the order they were created, so the
    // lifecycle effect below has already stopped the map by then.
    DisposableEffect(Unit) {
        onDispose {
            state.final = state.save()
            mapView.onDestroy()
        }
    }
    // A new lifecycle owner stops the map under the old one and starts it
    // again under the new one, keeping the same MapView.
    DisposableEffect(lifecycle) {
        val observer = LifecycleEventObserver { _, event ->
            when (event) {
                Lifecycle.Event.ON_START -> mapView.onStart()
                Lifecycle.Event.ON_RESUME -> mapView.onResume()
                Lifecycle.Event.ON_PAUSE -> mapView.onPause()
                Lifecycle.Event.ON_STOP -> mapView.onStop()
                else -> {}
            }
        }
        lifecycle.addObserver(observer)
        onDispose {
            lifecycle.removeObserver(observer)
            // The map can leave composition while its screen is still
            // started, as when Explore switches to its list. Only onStop
            // releases what onStart took hold of, so bring the map down
            // step by step before it is destroyed.
            val state = lifecycle.currentState
            if (state.isAtLeast(Lifecycle.State.RESUMED)) mapView.onPause()
            if (state.isAtLeast(Lifecycle.State.STARTED)) mapView.onStop()
        }
    }
    AndroidView(factory = { mapView }, modifier = modifier, update = { holder[0]?.let(update) })
}
