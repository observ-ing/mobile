package ing.observ.app

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import androidx.navigation.NavHostController
import org.maplibre.android.annotations.MarkerOptions
import org.maplibre.android.geometry.LatLng

/**
 * Where an occurrence was, with how accurate that is, on a map that fills
 * the screen and shows the basemap or satellite imagery.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LocationMapScreen(
    navigation: NavHostController,
    latitude: Double,
    longitude: Double,
    accuracyMeters: Int?,
) {
    var satellite by rememberSaveable { mutableStateOf(false) }
    // Saved with the map's own camera, so a restored map keeps where the
    // user moved it.
    var framed by rememberSaveable { mutableStateOf(false) }
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("Location") },
                navigationIcon = {
                    IconButton(onClick = { navigation.closeMap() }) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back")
                    }
                },
            )
        },
    ) { padding ->
        val circleColor = MaterialTheme.colorScheme.primary.toArgb()
        Box(Modifier.padding(padding).fillMaxSize()) {
            val position = LatLng(latitude, longitude)
            MapLibreView(
                Modifier.fillMaxSize(),
                style = if (satellite) SATELLITE_STYLE else null,
                onReady = { map ->
                    if (!framed) {
                        map.frame(position, accuracyMeters, 15.0)
                        framed = true
                    }
                    accuracyMeters?.let { map.addAccuracyCircle(position, it, circleColor) }
                    map.addMarker(MarkerOptions().position(position))
                },
                update = { map ->
                    val style = map.style
                    if (style?.uri == SATELLITE_STYLE) {
                        accuracyMeters?.let { style.addAccuracyOutline(position, it) }
                    }
                },
            )
            Column(Modifier.align(Alignment.BottomCenter).fillMaxWidth()) {
                // Opaque, so the unselected one reads over the map.
                val colors = SegmentedButtonDefaults.colors(
                    inactiveContainerColor = MaterialTheme.colorScheme.surface,
                )
                SingleChoiceSegmentedButtonRow(Modifier.align(Alignment.CenterHorizontally)) {
                    SegmentedButton(
                        selected = !satellite,
                        onClick = { satellite = false },
                        shape = SegmentedButtonDefaults.itemShape(0, 2),
                        colors = colors,
                    ) { Text("Map") }
                    SegmentedButton(
                        selected = satellite,
                        onClick = { satellite = true },
                        shape = SegmentedButtonDefaults.itemShape(1, 2),
                        colors = colors,
                    ) { Text("Satellite") }
                }
                // Room for two lines even under one, so that switching to a
                // longer credit doesn't move the buttons.
                val lines = with(LocalDensity.current) {
                    MaterialTheme.typography.labelSmall.lineHeight.toDp() * 2
                }
                Box(
                    Modifier.fillMaxWidth().heightIn(min = lines + 20.dp),
                    Alignment.BottomEnd,
                ) { MapCredit(satellite) }
            }
        }
    }
}
