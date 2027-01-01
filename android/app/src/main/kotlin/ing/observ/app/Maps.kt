package ing.observ.app

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.graphics.Color
import android.os.Bundle
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.MyLocation
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SmallFloatingActionButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.fromHtml
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import ing.observ.app.types.Fix
import kotlinx.coroutines.launch
import org.maplibre.android.annotations.Polygon
import org.maplibre.android.annotations.PolygonOptions
import org.maplibre.android.camera.CameraUpdateFactory
import org.maplibre.android.geometry.LatLng
import org.maplibre.android.geometry.LatLngBounds
import org.maplibre.android.location.LocationComponentActivationOptions
import org.maplibre.android.maps.MapLibreMap
import org.maplibre.android.maps.MapLibreMapOptions
import org.maplibre.android.maps.MapView
import org.maplibre.android.maps.Style
import org.maplibre.android.style.layers.LineLayer
import org.maplibre.android.style.layers.Property
import org.maplibre.android.style.layers.PropertyFactory
import org.maplibre.android.style.sources.GeoJsonSource
import org.maplibre.geojson.LineString
import org.maplibre.geojson.Point

/** The same basemaps the observ.ing website uses. */
fun mapStyle(dark: Boolean): String {
    val name = if (dark) "dark-matter" else "voyager"
    return "https://basemaps.cartocdn.com/gl/$name-gl-style/style.json"
}

/** Esri's World Imagery, shipped with the app in the top-level maps folder. */
const val SATELLITE_STYLE = "asset://satellite.json"

/** As https://carto.com/attribution asks. */
private const val BASEMAP_CREDIT =
    "© <a href=\"https://www.openstreetmap.org/copyright\">OpenStreetMap</a> contributors, " +
        "© <a href=\"https://carto.com/attribution/\">CARTO</a>"

/** The source is the World Imagery service's copyrightText. */
private const val IMAGERY_CREDIT =
    "Powered by <a href=\"https://www.esri.com\">Esri</a>. Source: Esri, Vantor, " +
        "Earthstar Geographics, and the GIS User Community"

/**
 * Who a map's tiles come from, for the lower right corner of every
 * [MapLibreView]. CARTO wants its credit on the map itself, not behind a
 * button, and the dialog MapLibre's own button opens leaves out whatever
 * isn't a link.
 */
@Composable
fun MapCredit(satellite: Boolean = false, modifier: Modifier = Modifier) {
    Surface(
        // Clear of the map's logo in the other corner.
        modifier.padding(start = 104.dp, end = 8.dp, bottom = 8.dp),
        shape = MaterialTheme.shapes.extraSmall,
    ) {
        Text(
            AnnotatedString.fromHtml(
                if (satellite) IMAGERY_CREDIT else BASEMAP_CREDIT,
                TextLinkStyles(
                    SpanStyle(
                        color = MaterialTheme.colorScheme.primary,
                        textDecoration = TextDecoration.Underline,
                    ),
                ),
            ),
            Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
            style = MaterialTheme.typography.labelSmall,
        )
    }
}

/** Mean radius of the Earth, in meters. */
private const val EARTH_RADIUS = 6_371_000.0

/**
 * Points around a circle of [meters] about [center], close enough for the
 * distances a location's accuracy spans.
 */
private fun circle(center: LatLng, meters: Double, points: Int = 64): List<LatLng> {
    val latitude = Math.toDegrees(meters / EARTH_RADIUS)
    val longitude = latitude / Math.cos(Math.toRadians(center.latitude))
    return (0..points).map {
        val angle = 2 * Math.PI * it / points
        LatLng(
            center.latitude + latitude * Math.sin(angle),
            center.longitude + longitude * Math.cos(angle),
        )
    }
}

/**
 * Draw how far from [center] a location may be, as a translucent circle of
 * [meters] in [color] (an ARGB color, such as the theme's primary).
 */
fun MapLibreMap.addAccuracyCircle(center: LatLng, meters: Int, color: Int): Polygon =
    addPolygon(
        PolygonOptions()
            .addAll(circle(center, meters.toDouble()))
            // The fill's opacity is set apart from its color, whose own
            // alpha the map ignores; it doesn't apply to the outline.
            .fillColor(color)
            .alpha(0.2f)
            .strokeColor(color),
    )

/** The accuracy outline's source and layer. */
private const val ACCURACY_OUTLINE = "accuracy-outline"

/** The layer MapLibre draws markers in. */
private const val MARKER_LAYER = "org.maplibre.annotations.points"

/**
 * Outline an accuracy circle in white dots, which stand out from imagery where
 * the circle alone doesn't. It belongs to the style, so each one loaded needs
 * its own; one that has it keeps it.
 */
fun Style.addAccuracyOutline(center: LatLng, meters: Int) {
    if (getSource(ACCURACY_OUTLINE) != null) return
    val points = circle(center, meters.toDouble())
        .map { Point.fromLngLat(it.longitude, it.latitude) }
    addSource(GeoJsonSource(ACCURACY_OUTLINE, LineString.fromLngLats(points)))
    val layer = LineLayer(ACCURACY_OUTLINE, ACCURACY_OUTLINE).withProperties(
        PropertyFactory.lineColor(Color.WHITE),
        PropertyFactory.lineWidth(3f),
        // Dashes of no length with round ends are dots.
        PropertyFactory.lineCap(Property.LINE_CAP_ROUND),
        PropertyFactory.lineDasharray(arrayOf(0f, 2f)),
    )
    if (getLayer(MARKER_LAYER) != null) addLayerBelow(layer, MARKER_LAYER) else addLayer(layer)
}

/**
 * Center the camera on [center] at [zoom], or further out if needed to show
 * all of an accuracy circle of [meters].
 */
fun MapLibreMap.frame(center: LatLng, meters: Int?, zoom: Double, padding: Int = 48) {
    val fitted = meters?.let {
        val bounds = LatLngBounds.Builder().includes(circle(center, it.toDouble())).build()
        getCameraForLatLngBounds(bounds, intArrayOf(padding, padding, padding, padding))?.zoom
    }
    moveCamera(CameraUpdateFactory.newLatLngZoom(center, minOf(zoom, fitted ?: zoom)))
}

/** Show the device's position on the map, once the app may know it. */
@SuppressLint("MissingPermission")
fun MapLibreMap.showDeviceLocation(context: Context) {
    val style = style ?: return
    val granted = ContextCompat.checkSelfPermission(
        context, Manifest.permission.ACCESS_COARSE_LOCATION,
    ) == PackageManager.PERMISSION_GRANTED
    if (!granted) return
    if (!locationComponent.isLocationComponentActivated) {
        locationComponent.activateLocationComponent(
            LocationComponentActivationOptions.builder(context, style).build(),
        )
    }
    locationComponent.isLocationComponentEnabled = true
}

/**
 * A button for a map that finds the device's position, asking for
 * permission first if need be, and hands it to [onLocated].
 */
@Composable
fun LocateButton(core: Core, modifier: Modifier = Modifier, onLocated: (Fix) -> Unit) {
    val scope = rememberCoroutineScope()
    var locating by remember { mutableStateOf(false) }
    SmallFloatingActionButton(
        onClick = {
            if (!locating) {
                scope.launch {
                    locating = true
                    core.locate()?.let(onLocated)
                    locating = false
                }
            }
        },
        modifier = modifier,
    ) {
        if (locating) {
            CircularProgressIndicator(Modifier.size(24.dp), strokeWidth = 2.dp)
        } else {
            Icon(Icons.Filled.MyLocation, "Go to current location")
        }
    }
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
 * not move the camera on a map that has already been shown. [style] is a
 * style's URL, the basemap for the system's theme if null; the map switches
 * to another one given later, keeping what has been added to it. Put a
 * [MapCredit] over it.
 */
@Composable
fun MapLibreView(
    modifier: Modifier = Modifier,
    style: String? = null,
    onReady: (MapLibreMap) -> Unit,
    update: (MapLibreMap) -> Unit = {},
) {
    val context = LocalContext.current
    val dark = isSystemInDarkTheme()
    val wanted = style ?: mapStyle(dark)
    // The style the map was last given.
    val shown = remember { arrayOf(wanted) }
    val currentStyle by rememberUpdatedState(wanted)
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    // The map as soon as there is one, and once a style has loaded into it.
    val created = remember { arrayOfNulls<MapLibreMap>(1) }
    val holder = remember { arrayOfNulls<MapLibreMap>(1) }
    val currentUpdate by rememberUpdatedState(update)
    // Whichever style loads first readies the map, so one that fails to
    // load, as when its server can't be reached, leaves the map ready for
    // another chosen later. A style replaced before it loads never does.
    val load = remember {
        { map: MapLibreMap, url: String ->
            shown[0] = url
            map.setStyle(url) {
                if (holder[0] == null) {
                    holder[0] = map
                    onReady(map)
                }
                // Nothing recomposes when the style loads, so bring the map
                // up to date with what the caller has now.
                currentUpdate(map)
            }
        }
    }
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
                created[0] = map
                // MapCredit stands in for it.
                map.uiSettings.isAttributionEnabled = false
                load(map, currentStyle)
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
    AndroidView(
        factory = { mapView },
        modifier = modifier,
        update = {
            created[0]?.let { map -> if (shown[0] != wanted) load(map, wanted) }
            holder[0]?.let(update)
        },
    )
}
