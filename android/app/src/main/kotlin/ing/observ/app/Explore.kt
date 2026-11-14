package ing.observ.app

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.DateRange
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.FilterList
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.outlined.CloudOff
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.DateRangePicker
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.rememberDateRangePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.unit.dp
import androidx.navigation.NavHostController
import coil3.compose.AsyncImage
import ing.observ.app.types.Bbox
import ing.observ.app.types.Event
import ing.observ.app.types.Filters
import ing.observ.app.types.OccurrenceView
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset
import java.util.UUID
import org.maplibre.android.annotations.MarkerOptions
import org.maplibre.android.camera.CameraUpdateFactory
import org.maplibre.android.geometry.LatLng
import org.maplibre.android.geometry.LatLngBounds

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ExploreScreen(core: Core, navigation: NavHostController) {
    var showMap by rememberSaveable { mutableStateOf(false) }
    var showFilters by remember { mutableStateOf(false) }
    val view = core.view
    val filtered = view.filters.run { taxon != null || startDate != null || endDate != null }
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("Explore") },
                actions = {
                    SingleChoiceSegmentedButtonRow {
                        listOf("List", "Map").forEachIndexed { index, label ->
                            SegmentedButton(
                                selected = showMap == (index == 1),
                                onClick = { showMap = index == 1 },
                                shape = SegmentedButtonDefaults.itemShape(index, 2),
                            ) { Text(label) }
                        }
                    }
                    IconButton(onClick = { showFilters = true }) {
                        BadgedBox(badge = { if (filtered) Badge() }) {
                            Icon(Icons.Filled.FilterList, "Filters")
                        }
                    }
                },
            )
        },
    ) { padding ->
        Box(Modifier.padding(padding).fillMaxSize()) {
            if (showMap) ExploreMap(core, navigation) else ExploreList(core, navigation)
        }
    }
    if (showFilters) FiltersSheet(core) { showFilters = false }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ExploreList(core: Core, navigation: NavHostController) {
    val view = core.view
    PullToRefreshBox(
        isRefreshing = view.exploreLoading && view.explore.isNotEmpty(),
        onRefresh = { core.update(Event.RefreshExplore) },
        modifier = Modifier.fillMaxSize(),
    ) {
        LazyColumn(Modifier.fillMaxSize()) {
            val status = when {
                !view.online && view.exploreFromCache ->
                    "Offline. Showing occurrences saved earlier."
                !view.online -> "Offline."
                else -> view.exploreError
            }
            if (status != null) {
                item {
                    ListItem(
                        leadingContent = { Icon(Icons.Outlined.CloudOff, null) },
                        headlineContent = { Text(status, style = MaterialTheme.typography.bodyMedium) },
                    )
                }
            }
            if (view.area != null) {
                item {
                    AssistChip(
                        onClick = { core.update(Event.SearchArea(null)) },
                        label = { Text("Map area") },
                        trailingIcon = { Icon(Icons.Filled.Close, "Clear map area") },
                        modifier = Modifier.padding(horizontal = 16.dp),
                    )
                }
            }
            items(view.explore, key = { it.uri }) { occurrence ->
                OccurrenceItem(
                    occurrence,
                    Modifier.clickable { navigation.openOccurrence(occurrence.uri) },
                )
                HorizontalDivider()
            }
            if (view.canLoadMore) {
                item {
                    LaunchedEffect(view.explore.size) { core.update(Event.LoadMoreExplore) }
                    Box(Modifier.fillMaxWidth().padding(16.dp), Alignment.Center) {
                        CircularProgressIndicator()
                    }
                }
            }
        }
        if (view.explore.isEmpty()) {
            Box(Modifier.fillMaxSize(), Alignment.Center) {
                if (view.exploreLoading) {
                    CircularProgressIndicator()
                } else {
                    Text("No occurrences", color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
    }
}

@Composable
private fun ExploreMap(core: Core, navigation: NavHostController) {
    val view = core.view
    var visible by remember { mutableStateOf<Bbox?>(null) }
    val shown = remember { arrayOf<List<OccurrenceView>?>(null) }
    // Saved with the map's own camera, so a restored map keeps its framing.
    var framed by rememberSaveable { mutableStateOf(false) }
    val byMarker = remember { mutableMapOf<Long, String>() }
    Box(Modifier.fillMaxSize()) {
        MapLibreView(
            Modifier.fillMaxSize(),
            onReady = { map ->
                map.addOnCameraIdleListener {
                    val bounds = map.projection.visibleRegion.latLngBounds
                    visible = Bbox(
                        bounds.latitudeSouth, bounds.longitudeWest,
                        bounds.latitudeNorth, bounds.longitudeEast,
                    )
                }
                map.setOnInfoWindowClickListener { marker ->
                    byMarker[marker.id]?.let(navigation::openOccurrence)
                    true
                }
            },
            update = { map ->
                if (shown[0] != view.explore) {
                    shown[0] = view.explore
                    map.clear()
                    byMarker.clear()
                    val points = mutableListOf<LatLng>()
                    for (occurrence in view.explore) {
                        val position = LatLng(
                            occurrence.latitude ?: continue, occurrence.longitude ?: continue,
                        )
                        points.add(position)
                        val marker = map.addMarker(
                            MarkerOptions().position(position).title(occurrence.title)
                                .snippet(occurrence.observer),
                        )
                        byMarker[marker.id] = occurrence.uri
                    }
                    // Frame the results the first time there are some.
                    if (!framed && points.size > 1) {
                        val bounds = LatLngBounds.Builder().includes(points).build()
                        map.moveCamera(CameraUpdateFactory.newLatLngBounds(bounds, 96))
                        framed = true
                    } else if (!framed && points.size == 1) {
                        map.moveCamera(CameraUpdateFactory.newLatLngZoom(points[0], 10.0))
                        framed = true
                    }
                }
            },
        )
        ExtendedFloatingActionButton(
            onClick = { visible?.let { core.update(Event.SearchArea(it)) } },
            icon = {
                if (view.exploreLoading) {
                    CircularProgressIndicator(Modifier.height(24.dp), strokeWidth = 2.dp)
                } else {
                    Icon(Icons.Filled.Refresh, null)
                }
            },
            text = { Text("Search this area") },
            modifier = Modifier.align(Alignment.TopCenter).padding(top = 12.dp),
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun FiltersSheet(core: Core, onDismiss: () -> Unit) {
    val current = core.view.filters
    var taxon by remember { mutableStateOf(current.taxon.orEmpty()) }
    var start by remember { mutableStateOf(current.startDate) }
    var end by remember { mutableStateOf(current.endDate) }
    var pickDates by remember { mutableStateOf(false) }
    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            Modifier.padding(horizontal = 24.dp).padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Text("Filters", style = MaterialTheme.typography.titleLarge)
            OutlinedTextField(
                value = taxon,
                onValueChange = {
                    taxon = it
                    core.update(Event.SearchTaxa(it))
                },
                label = { Text("Taxon") },
                supportingText = { Text("Matches scientific names that start with this text.") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            for (result in core.view.taxonResults.filter { it.scientificName != taxon }.take(5)) {
                ListItem(
                    headlineContent = { Text(result.commonName ?: result.scientificName) },
                    supportingContent = { Text("${result.scientificName} · ${result.rank}") },
                    modifier = Modifier.clickable { taxon = result.scientificName },
                )
            }
            OutlinedButton(onClick = { pickDates = true }, Modifier.fillMaxWidth()) {
                Icon(Icons.Filled.DateRange, null)
                Text(
                    if (start == null && end == null) "Any date" else "${start ?: "…"} to ${end ?: "…"}",
                    Modifier.padding(start = 8.dp),
                )
            }
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp, Alignment.End)) {
                TextButton(onClick = {
                    core.update(Event.SetFilters(Filters(null, null, null, false)))
                    onDismiss()
                }) { Text("Clear") }
                Button(onClick = {
                    // "Yours" isn't in this sheet yet, so keep whatever it was.
                    val mine = core.view.filters.mine
                    core.update(
                        Event.SetFilters(Filters(taxon.trim().ifEmpty { null }, start, end, mine))
                    )
                    onDismiss()
                }) { Text("Apply") }
            }
        }
    }
    if (pickDates) {
        fun millis(day: String?) = day?.let {
            LocalDate.parse(it).atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli()
        }
        fun day(millis: Long?) =
            millis?.let { Instant.ofEpochMilli(it).atZone(ZoneOffset.UTC).toLocalDate().toString() }
        val range = rememberDateRangePickerState(millis(start), millis(end))
        DatePickerDialog(
            onDismissRequest = { pickDates = false },
            confirmButton = {
                TextButton(onClick = {
                    start = day(range.selectedStartDateMillis)
                    end = day(range.selectedEndDateMillis)
                    pickDates = false
                }) { Text("OK") }
            },
            dismissButton = {
                TextButton(onClick = {
                    start = null
                    end = null
                    pickDates = false
                }) { Text("Any date") }
            },
        ) { DateRangePicker(range, Modifier.height(480.dp)) }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun OccurrenceScreen(core: Core, navigation: NavHostController, uri: String) {
    val occurrence = remember(uri) {
        (core.view.explore + core.view.mine).firstOrNull { it.uri == uri }
    }
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(occurrence?.title.orEmpty()) },
                navigationIcon = {
                    IconButton(onClick = { navigation.popBackStack() }) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back")
                    }
                },
                actions = {
                    if (occurrence?.isMine == true) {
                        IconButton(onClick = {
                            val id = UUID.randomUUID().toString()
                            core.update(Event.EditOccurrence(id, uri))
                            navigation.openDraft(id)
                        }) { Icon(Icons.Filled.Edit, "Edit") }
                    }
                },
            )
        },
    ) { padding ->
        occurrence ?: return@Scaffold
        Column(Modifier.padding(padding).verticalScroll(rememberScrollState())) {
            if (occurrence.imageUrls.isNotEmpty()) {
                val pager = rememberPagerState { occurrence.imageUrls.size }
                HorizontalPager(pager, Modifier.fillMaxWidth().height(320.dp)) { page ->
                    AsyncImage(
                        occurrence.imageUrls[page], null,
                        Modifier.fillMaxSize(), contentScale = ContentScale.Fit,
                    )
                }
            }
            ListItem(
                headlineContent = { Text(occurrence.title, style = MaterialTheme.typography.headlineSmall) },
                supportingContent = {
                    occurrence.scientificName?.takeIf { it != occurrence.title }
                        ?.let { Text(it, fontStyle = FontStyle.Italic) }
                },
            )
            ListItem(
                overlineContent = { Text("Observer") },
                headlineContent = { Text(occurrence.observer) },
            )
            Dates.display(occurrence.eventDate)?.let {
                ListItem(overlineContent = { Text("Observed") }, headlineContent = { Text(it) })
            }
            occurrence.remarks?.takeIf(String::isNotBlank)?.let {
                ListItem(overlineContent = { Text("Notes") }, headlineContent = { Text(it) })
            }
            val latitude = occurrence.latitude
            val longitude = occurrence.longitude
            if (latitude != null && longitude != null) {
                ListItem(
                    overlineContent = { Text("Location") },
                    headlineContent = { Text("%.5f, %.5f".format(latitude, longitude)) },
                )
                MapLibreView(
                    Modifier.fillMaxWidth().height(220.dp),
                    onReady = { map ->
                        val position = LatLng(latitude, longitude)
                        map.uiSettings.setAllGesturesEnabled(false)
                        map.moveCamera(CameraUpdateFactory.newLatLngZoom(position, 12.0))
                        map.addMarker(MarkerOptions().position(position))
                    },
                )
            }
        }
    }
}
