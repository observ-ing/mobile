package ing.observ.app

import android.provider.Settings
import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.ViewList
import androidx.compose.material.icons.automirrored.outlined.ViewList
import androidx.compose.material.icons.outlined.GridView
import androidx.compose.material.icons.outlined.Map
import androidx.compose.material.icons.filled.AccountCircle
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.ArrowDropDown
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.DateRange
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.FilterList
import androidx.compose.material.icons.filled.GridView
import androidx.compose.material.icons.filled.Map
import androidx.compose.material.icons.filled.PhotoCamera
import androidx.compose.material.icons.filled.PhotoLibrary
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Upload
import androidx.compose.material.icons.outlined.CloudOff
import androidx.compose.material.icons.outlined.CloudUpload
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.DateRangePicker
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.FloatingActionButtonMenu
import androidx.compose.material3.FloatingActionButtonMenuItem
import androidx.compose.material3.FloatingToolbarDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.HorizontalFloatingToolbar
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.IconToggleButton
import androidx.compose.material3.IconToggleButtonColors
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.ToggleFloatingActionButton
import androidx.compose.material3.ToggleFloatingActionButtonDefaults.animateIcon
import androidx.compose.material3.DropdownMenuGroup
import androidx.compose.material3.DropdownMenuPopup
import androidx.compose.material3.ElevatedButton
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MenuDefaults
import androidx.compose.material3.SelectableDropdownMenuItem
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.material3.rememberDateRangePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.rememberVectorPainter
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.navigation.NavHostController
import coil3.compose.AsyncImage
import ing.observ.app.types.Bbox
import ing.observ.app.types.Event
import ing.observ.app.types.ExploreMode
import ing.observ.app.types.Filters
import ing.observ.app.types.OccurrenceView
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset
import java.util.UUID
import kotlinx.coroutines.launch
import org.maplibre.android.annotations.MarkerOptions
import org.maplibre.android.camera.CameraUpdateFactory
import org.maplibre.android.geometry.LatLng
import org.maplibre.android.geometry.LatLngBounds
import org.maplibre.android.maps.MapLibreMap

/**
 * The app's root screen. Buttons float over the list or map: the upload
 * queue, filters and account along the top, and a floating toolbar with the
 * view switch, "Yours" and an add button along the bottom.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ExploreScreen(core: Core, navigation: NavHostController) {
    var showFilters by remember { mutableStateOf(false) }
    var showQueue by remember { mutableStateOf(false) }
    var showAccount by remember { mutableStateOf(false) }
    var showAddMenu by remember { mutableStateOf(false) }
    val view = core.view
    val scroll = rememberExploreScroll()
    LaunchedEffect(view.exploreMode) { scroll.show(view.exploreMode) }
    // "Yours" has its own menu, so it doesn't count here.
    val filtered = view.filters.run { taxon != null || startDate != null || endDate != null }
    val sources = rememberPhotoSources(core) { photos, fromCamera ->
        navigation.openNewDraft(core.newDraft(photos, useDeviceLocation = fromCamera))
    }
    // The user's own occurrences, which editing starts from and which
    // refresh older copies in explore.
    LaunchedEffect(view.user?.did) { core.update(Event.LoadMine) }
    // Room for the floating buttons, so content can scroll clear of them.
    val bars = WindowInsets.systemBars.asPaddingValues()
    val contentPadding = PaddingValues(
        top = bars.calculateTopPadding() + 72.dp,
        bottom = bars.calculateBottomPadding() + 104.dp,
    )
    // No Scaffold here, so the theme's background is set directly; without
    // it the window's default white shows wherever the list doesn't draw.
    Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background)) {
        when (view.exploreMode) {
            ExploreMode.GRID -> ExploreGrid(core, navigation, contentPadding, scroll.grid)
            ExploreMode.LIST -> ExploreList(core, navigation, contentPadding, scroll.list)
            ExploreMode.MAP -> ExploreMap(core, navigation, contentPadding)
        }
        // One shadow for everything floating over the content. Their defaults
        // differ (tonal buttons and toolbar 0 dp, elevated button 1 dp, FAB
        // 6 dp); the FAB's is the one meant for floating over scrolling content.
        // Android lights shadows from above the top of the screen, so the top
        // row's shadows look fainter than the bottom row's at the same
        // elevation, and raising it further barely changes that.
        val floating = 6.dp
        // Tonal icon buttons take no elevation, so they get a shadow in their
        // own circular shape instead. Their circle is normally 40 dp inside a
        // 48 dp touch area, and a shadow on that area would ring the circle,
        // so the circle fills all 48 dp. The queue button matches the height.
        val topHeight = 48.dp
        val floatingCircle = Modifier.size(topHeight).shadow(floating, CircleShape)
        // Equal-weight sides keep the mark centered on the screen, and keep
        // a wide queue button from running under it.
        Row(
            Modifier.align(Alignment.TopStart).fillMaxWidth()
                .windowInsetsPadding(WindowInsets.statusBars)
                .padding(horizontal = 16.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
                if (view.drafts.isNotEmpty()) {
                    FilledTonalButton(
                        onClick = { showQueue = true },
                        modifier = Modifier.height(topHeight),
                        elevation = ButtonDefaults.filledTonalButtonElevation(
                            defaultElevation = floating,
                            focusedElevation = floating,
                            hoveredElevation = floating,
                        ),
                    ) {
                        Icon(Icons.Filled.Upload, null)
                        Text(
                            "${view.drafts.size} to upload",
                            Modifier.padding(start = 8.dp),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
            // The mark in place of a title, as the design system asks for app
            // bars. It sits on a solid circle, so the list doesn't show
            // through the magnifier's ring, with the design system's clear
            // space of half the mark's width around it. No shadow: it's a
            // label, not a button.
            Surface(Modifier.size(topHeight), shape = CircleShape) {
                Box(contentAlignment = Alignment.Center) {
                    Image(painterResource(R.drawable.mark), "Observ.ing", Modifier.size(24.dp))
                }
            }
            Row(
                Modifier.weight(1f),
                horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
            ) {
                FilledTonalIconButton(onClick = { showFilters = true }, modifier = floatingCircle) {
                    BadgedBox(badge = { if (filtered) Badge() }) {
                        Icon(Icons.Filled.FilterList, "Filters")
                    }
                }
                FilledTonalIconButton(onClick = { showAccount = true }, modifier = floatingCircle) {
                    // The signed-in user's avatar once it loads, and a person
                    // symbol until then, when they have none, or if it fails.
                    val avatar = view.user?.avatar
                    var failed by remember(avatar) { mutableStateOf(false) }
                    if (avatar != null && !failed) {
                        AsyncImage(
                            model = avatar,
                            contentDescription = "Account",
                            contentScale = ContentScale.Crop,
                            onError = { failed = true },
                            modifier = Modifier.fillMaxSize().clip(CircleShape),
                        )
                    } else {
                        Icon(Icons.Filled.AccountCircle, "Account")
                    }
                }
            }
        }
        // One height for the bottom row, so the row's centers line up: the FAB's and the
        // menu button's 56 dp, below the toolbar's 64 dp default.
        val barHeight = 56.dp
        // The active view gets a filled background, not just a tinted icon.
        // The toolbar's own content color for the unselected view: these
        // colors are built outside the toolbar, where the default is black.
        val viewColors = IconButtonDefaults.iconToggleButtonColors(
            contentColor =
                FloatingToolbarDefaults.standardFloatingToolbarColors().toolbarContentColor,
            checkedContainerColor = MaterialTheme.colorScheme.secondaryContainer,
            checkedContentColor = MaterialTheme.colorScheme.onSecondaryContainer,
        )
        // "Yours" floats beside the view switch rather than inside it, since
        // it filters what's shown instead of choosing how to show it. The row
        // reserves the add button's space at its end, where the FAB menu below
        // anchors to the same corner; the reservation keeps a wide "Yours"
        // from running under it.
        Row(
            Modifier.align(Alignment.BottomStart).fillMaxWidth()
                .windowInsetsPadding(WindowInsets.navigationBars)
                .padding(horizontal = 16.dp).padding(end = 64.dp, bottom = 16.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            HorizontalFloatingToolbar(
                expanded = true,
                modifier = Modifier.height(barHeight),
                // Half the default vertical padding, so 48 dp buttons fit.
                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp),
                expandedShadowElevation = floating,
            ) {
                ViewToggle(
                    selected = view.exploreMode == ExploreMode.GRID,
                    onSelect = { core.update(Event.SetExploreMode(ExploreMode.GRID)) },
                    filled = Icons.Filled.GridView,
                    outlined = Icons.Outlined.GridView,
                    label = "Grid",
                    colors = viewColors,
                )
                ViewToggle(
                    selected = view.exploreMode == ExploreMode.LIST,
                    onSelect = { core.update(Event.SetExploreMode(ExploreMode.LIST)) },
                    filled = Icons.AutoMirrored.Filled.ViewList,
                    outlined = Icons.AutoMirrored.Outlined.ViewList,
                    label = "List",
                    colors = viewColors,
                )
                ViewToggle(
                    selected = view.exploreMode == ExploreMode.MAP,
                    onSelect = { core.update(Event.SetExploreMode(ExploreMode.MAP)) },
                    filled = Icons.Filled.Map,
                    outlined = Icons.Outlined.Map,
                    label = "Map",
                    colors = viewColors,
                )
            }
            if (view.signedIn) {
                ObserverMenu(
                    mine = view.filters.mine,
                    onSelect = { core.update(Event.SetFilters(view.filters.copy(mine = it))) },
                    height = barHeight,
                    elevation = floating,
                )
            }
        }
        // The add button and its choices, as a FAB menu per the design
        // system: the FAB morphs into the menu's close button and the items
        // unfold from it over the content, instead of a dropdown. The menu
        // pads itself 16 dp around the button, so anchored to the bottom end
        // corner the button sits right where the row reserved for it.
        BackHandler(showAddMenu) { showAddMenu = false }
        FloatingActionButtonMenu(
            expanded = showAddMenu,
            modifier = Modifier.align(Alignment.BottomEnd)
                .windowInsetsPadding(WindowInsets.navigationBars),
            button = {
                ToggleFloatingActionButton(
                    checked = showAddMenu,
                    onCheckedChange = { showAddMenu = it },
                    // Grows into the new observation's editor.
                    modifier = Modifier.addButtonBounds().semantics {
                        contentDescription = "Add observation"
                        stateDescription = if (showAddMenu) "Expanded" else "Collapsed"
                    },
                ) {
                    val imageVector by remember {
                        derivedStateOf {
                            if (checkedProgress > 0.5f) Icons.Filled.Close else Icons.Filled.Add
                        }
                    }
                    Icon(
                        painter = rememberVectorPainter(imageVector),
                        contentDescription = null,
                        modifier = Modifier.animateIcon(checkedProgress = { checkedProgress }),
                    )
                }
            },
        ) {
            FloatingActionButtonMenuItem(
                onClick = {
                    showAddMenu = false
                    sources.takePhoto()
                },
                icon = { Icon(Icons.Filled.PhotoCamera, null) },
                text = { Text("Take photo") },
            )
            FloatingActionButtonMenuItem(
                onClick = {
                    showAddMenu = false
                    sources.choosePhotos()
                },
                icon = { Icon(Icons.Filled.PhotoLibrary, null) },
                text = { Text("Choose photos") },
            )
            FloatingActionButtonMenuItem(
                onClick = {
                    showAddMenu = false
                    navigation.openNewDraft(
                        core.newDraft(emptyList(), useDeviceLocation = true),
                    )
                },
                icon = { Icon(Icons.Filled.Edit, null) },
                text = { Text("No photo") },
            )
        }
    }
    if (showFilters) FiltersSheet(core) { showFilters = false }
    if (showQueue) QueueSheet(core, navigation) { showQueue = false }
    if (showAccount) AccountSheet(core) { showAccount = false }
}

/**
 * One option of Explore's view switch: an outlined icon while inactive, a
 * filled one while active. Becoming active, the icon swells briefly and
 * fills at the peak. The motion is skipped when the device's animations are
 * off, and for the selection already showing when the screen appears.
 */
@Composable
private fun ViewToggle(
    selected: Boolean,
    onSelect: () -> Unit,
    filled: ImageVector,
    outlined: ImageVector,
    label: String,
    colors: IconToggleButtonColors,
) {
    val context = LocalContext.current
    val scale = remember { Animatable(1f) }
    var showFilled by remember { mutableStateOf(selected) }
    LaunchedEffect(selected) {
        // Read each time, so turning animations off takes effect at once.
        val animate = Settings.Global.getFloat(
            context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f,
        ) != 0f
        if (selected && !showFilled && animate) {
            scale.animateTo(1.2f, tween(90))
            showFilled = true
            scale.animateTo(1f, spring(dampingRatio = Spring.DampingRatioMediumBouncy))
        } else {
            // A selection change cancels a bounce in progress, wherever its
            // scale had got to.
            scale.snapTo(1f)
            showFilled = selected
        }
    }
    IconToggleButton(checked = selected, onCheckedChange = { onSelect() }, colors = colors) {
        Icon(
            if (showFilled) filled else outlined,
            label,
            Modifier.graphicsLayer {
                scaleX = scale.value
                scaleY = scale.value
            },
        )
    }
}

/**
 * Whose observations Explore shows, as a button naming the current choice
 * that opens a menu of both, like iOS's pop-up menu. A toggle only said
 * "Yours" and left "off" to be inferred. Filled with the primary color while
 * "Yours" is chosen, so a filtered Explore stands out at a glance.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun ObserverMenu(
    mine: Boolean,
    onSelect: (Boolean) -> Unit,
    height: Dp,
    elevation: Dp,
) {
    var expanded by remember { mutableStateOf(false) }
    val choices = listOf(false to "All observations", true to "Yours")
    Box {
        ElevatedButton(
            onClick = { expanded = true },
            modifier = Modifier.height(height).semantics {
                role = Role.DropdownList
                contentDescription = "Show"
                stateDescription = if (mine) "Yours" else "All observations"
            },
            colors = if (mine) ButtonDefaults.buttonColors() else ButtonDefaults.elevatedButtonColors(),
            elevation = ButtonDefaults.elevatedButtonElevation(
                defaultElevation = elevation,
                pressedElevation = elevation,
                focusedElevation = elevation,
                hoveredElevation = elevation,
            ),
            contentPadding = PaddingValues(start = 24.dp, end = 16.dp),
        ) {
            Text(if (mine) "Yours" else "All")
            Icon(Icons.Filled.ArrowDropDown, null)
        }
        DropdownMenuPopup(expanded, onDismissRequest = { expanded = false }) {
            DropdownMenuGroup(shapes = MenuDefaults.groupShape(0, 1)) {
                choices.forEachIndexed { index, (value, label) ->
                    SelectableDropdownMenuItem(
                        selected = mine == value,
                        onClick = {
                            expanded = false
                            onSelect(value)
                        },
                        text = { Text(label) },
                        shapes = MenuDefaults.itemShape(index, choices.size),
                        selectedLeadingIcon = { Icon(Icons.Filled.Check, null) },
                    )
                }
            }
        }
    }
}

/**
 * Pull to refresh and the empty state around Explore's list or grid. The
 * refresh indicator sits below the floating buttons rather than among them.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ExploreFeed(
    core: Core,
    contentPadding: PaddingValues,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    val view = core.view
    val refreshing = view.exploreLoading && view.explore.isNotEmpty()
    val refresh = rememberPullToRefreshState()
    PullToRefreshBox(
        isRefreshing = refreshing,
        onRefresh = { core.update(Event.RefreshExplore) },
        modifier = modifier.fillMaxSize(),
        state = refresh,
        indicator = {
            PullToRefreshDefaults.Indicator(
                state = refresh,
                isRefreshing = refreshing,
                modifier = Modifier.align(Alignment.TopCenter)
                    .padding(top = contentPadding.calculateTopPadding()),
            )
        },
    ) {
        content()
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

/** Offline or error status, and the chip that clears a map area search. */
@Composable
fun ExploreNotices(core: Core) {
    val view = core.view
    val status = when {
        !view.online && view.exploreFromCache -> "Offline. Showing occurrences saved earlier."
        !view.online -> "Offline."
        else -> view.exploreError
    }
    Column {
        if (status != null) {
            ListItem(
                leadingContent = { Icon(Icons.Outlined.CloudOff, null) },
                colors = ListItemDefaults.colors(containerColor = Color.Transparent),
            ) { Text(status, style = MaterialTheme.typography.bodyMedium) }
        }
        if (view.area != null) {
            AssistChip(
                onClick = { core.update(Event.SearchArea(null)) },
                label = { Text("Map area") },
                trailingIcon = { Icon(Icons.Filled.Close, "Clear map area") },
                modifier = Modifier.padding(horizontal = 16.dp),
            )
        }
    }
}

@Composable
private fun ExploreList(
    core: Core,
    navigation: NavHostController,
    contentPadding: PaddingValues,
    state: LazyListState,
) {
    val view = core.view
    ExploreFeed(core, contentPadding) {
        LazyColumn(Modifier.fillMaxSize(), state, contentPadding) {
            item { ExploreNotices(core) }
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
    }
}

@Composable
private fun ExploreMap(core: Core, navigation: NavHostController, contentPadding: PaddingValues) {
    val view = core.view
    var visible by remember { mutableStateOf<Bbox?>(null) }
    val shown = remember { arrayOf<List<OccurrenceView>?>(null) }
    // Saved with the map's own camera, so a restored map keeps its framing.
    var framed by rememberSaveable { mutableStateOf(false) }
    val byMarker = remember { mutableMapOf<Long, String>() }
    val context = LocalContext.current
    val shownMap = remember { arrayOfNulls<MapLibreMap>(1) }
    Box(Modifier.fillMaxSize()) {
        MapLibreView(
            Modifier.fillMaxSize(),
            onReady = { map ->
                shownMap[0] = map
                map.showDeviceLocation(context)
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
            modifier = Modifier.align(Alignment.TopCenter)
                .padding(top = contentPadding.calculateTopPadding()),
        )
        // Above the bottom row of floating buttons, at its end.
        Column(
            Modifier.align(Alignment.BottomEnd)
                .padding(bottom = contentPadding.calculateBottomPadding() - 32.dp),
            horizontalAlignment = Alignment.End,
        ) {
            LocateButton(core, Modifier.padding(end = 16.dp, bottom = 8.dp)) { fix ->
                val map = shownMap[0] ?: return@LocateButton
                map.showDeviceLocation(context)
                map.animateCamera(
                    CameraUpdateFactory.newLatLngZoom(
                        LatLng(fix.latitude, fix.longitude),
                        maxOf(map.cameraPosition.zoom, 13.0),
                    ),
                )
            }
            MapCredit()
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun FiltersSheet(core: Core, onDismiss: () -> Unit) {
    val current = core.view.filters
    var taxon by remember { mutableStateOf(current.taxon.orEmpty()) }
    var start by remember { mutableStateOf(current.startDate) }
    var end by remember { mutableStateOf(current.endDate) }
    var mine by remember { mutableStateOf(current.mine) }
    var pickDates by remember { mutableStateOf(false) }
    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            Modifier.padding(horizontal = 24.dp).padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Text("Filters", style = MaterialTheme.typography.titleLarge)
            if (core.view.signedIn) {
                // The same setting as the Yours button on Explore.
                SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
                    listOf("All", "Yours").forEachIndexed { index, label ->
                        SegmentedButton(
                            selected = mine == (index == 1),
                            onClick = { mine = index == 1 },
                            shape = SegmentedButtonDefaults.itemShape(index, 2),
                        ) { Text(label) }
                    }
                }
            }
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
            for (result in core.view.taxonResults.filter { it.taxon.scientificName != taxon }.take(5)) {
                val pick = result.taxon
                ListItem(
                    leadingContent = { TaxonThumbnail(pick) },
                    supportingContent = {
                        Text(buildAnnotatedString {
                            append(result.nameParts.styled())
                            append(" · ${pick.rank}")
                        })
                    },
                    modifier = Modifier.clickable { taxon = pick.scientificName },
                ) {
                    pick.commonName?.let { Text(it) } ?: TaxonName(result.nameParts)
                }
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
    val explore = core.view.explore
    // The one shown, which starts as the one opened and changes with a swipe.
    var shownUri by rememberSaveable(uri) { mutableStateOf(uri) }
    // Deleted in the editor, so there's nothing left to show.
    if (shownUri in core.view.deleted) {
        LaunchedEffect(Unit) { navigation.closeOccurrence() }
    }
    // The core's current copy, which changes when an edit is saved, else the
    // one shown if it has since left both lists.
    val current = (explore + core.view.mine).firstOrNull { it.uri == shownUri }
    val remembered = remember(shownUri) { current }
    val occurrence = current ?: remembered
    // Explore's occurrences a swipe apart, like cards, or only the one shown
    // once it has left Explore.
    val inExplore = explore.any { it.uri == shownUri }
    val pages = if (inExplore) explore else listOfNotNull(occurrence)
    // The page count, the keys, and the pages all read this one state, so
    // they agree. The pager reads its keys from the Scaffold's content,
    // which is composed later than this screen: given the list directly,
    // it could pair a longer list's count with a shorter one's keys and
    // read past the end when the next page of results arrives.
    val latestPages by rememberUpdatedState(pages)
    val pager = rememberPagerState(pages.indexOfFirst { it.uri == shownUri }.coerceAtLeast(0)) {
        latestPages.size
    }
    LaunchedEffect(pager) {
        snapshotFlow { pager.currentPage }.collect { page ->
            latestPages.getOrNull(page)?.let { shownUri = it.uri }
        }
    }
    // Load more before the swiping runs out, as the list does at its end.
    if (inExplore && core.view.canLoadMore && pager.currentPage >= pages.size - 3) {
        LaunchedEffect(pages.size) { core.update(Event.LoadMoreExplore) }
    }
    val scrolling = TopAppBarDefaults.pinnedScrollBehavior()
    Scaffold(
        Modifier.nestedScroll(scrolling.nestedScrollConnection),
        containerColor = Sections.background,
        topBar = {
            TopAppBar(
                colors = Sections.appBarColors(),
                scrollBehavior = scrolling,
                title = { TaxonName(occurrence?.titleParts.orEmpty()) },
                navigationIcon = {
                    IconButton(onClick = { navigation.popBackStack() }) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back")
                    }
                },
                actions = {
                    if (occurrence?.isMine == true) {
                        IconButton(onClick = {
                            val id = UUID.randomUUID().toString()
                            core.update(Event.EditOccurrence(id, occurrence.uri))
                            navigation.openDraft(id)
                        }) { Icon(Icons.Filled.Edit, "Edit") }
                    }
                },
            )
        },
    ) { padding ->
        HorizontalPager(
            pager,
            Modifier.padding(padding).fillMaxSize(),
            pageSpacing = 16.dp,
            // An index past the end only while the pager catches up.
            key = { latestPages.getOrNull(it)?.uri ?: it },
        ) { page -> latestPages.getOrNull(page)?.let { OccurrenceDetails(core, it, navigation) } }
    }
}

/** An occurrence's photos and details, scrolling down the screen. */
@Composable
private fun OccurrenceDetails(
    core: Core,
    occurrence: OccurrenceView,
    navigation: NavHostController,
) {
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState())
            .padding(bottom = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (occurrence.imageUrls.isNotEmpty()) {
            val urls = occurrence.imageUrls
            val pager = rememberPagerState { urls.size }
            var viewing by remember { mutableStateOf(false) }
            val scope = rememberCoroutineScope()
            Box(Modifier.fillMaxWidth().height(320.dp)) {
                HorizontalPager(pager, Modifier.fillMaxSize()) { page ->
                    AsyncImage(
                        urls[page], "Photo ${page + 1} of ${urls.size}",
                        Modifier.fillMaxSize().clickable(onClickLabel = "View full screen") {
                            viewing = true
                        },
                        contentScale = ContentScale.Fit,
                    )
                }
                if (urls.size > 1) {
                    PageIndicator(
                        pager.currentPage, urls.size,
                        Modifier.align(Alignment.BottomCenter).padding(bottom = 8.dp),
                    )
                }
            }
            if (viewing) {
                PhotoViewer(urls, pager.currentPage) { page ->
                    viewing = false
                    scope.launch { pager.scrollToPage(page) }
                }
            }
        }
        SectionCard(Modifier.padding(16.dp), Arrangement.spacedBy(12.dp)) {
            Column {
                TaxonName(occurrence.titleParts, style = MaterialTheme.typography.headlineSmall)
                occurrence.scientificName?.takeIf { it != occurrence.title }?.let {
                    TaxonName(
                        occurrence.scientificNameParts,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            Detail("Observer", occurrence.observer)
            Dates.display(occurrence.eventDate)?.let { Detail("Observed", it) }
        }
        if (occurrence.hasUnsentChanges) {
            SectionCard(Modifier.padding(16.dp)) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(Icons.Outlined.CloudUpload, null)
                    Text(
                        "Your changes haven't been uploaded yet, so only you can see them.",
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
            }
        }
        occurrence.remarks?.takeIf(String::isNotBlank)?.let {
            SectionCard(Modifier.padding(16.dp)) { Detail("Notes", it) }
        }
        IdentificationsCard(core, occurrence) { navigation.openIdentify(occurrence.uri) }
        val latitude = occurrence.latitude
        val longitude = occurrence.longitude
        if (latitude != null && longitude != null) {
            val uncertainty = occurrence.uncertaintyMeters
            val circleColor = MaterialTheme.colorScheme.primary.toArgb()
            SectionCard {
                Box(Modifier.fillMaxWidth().height(220.dp)) {
                    MapLibreView(
                        Modifier.fillMaxSize(),
                        onReady = { map ->
                            val position = LatLng(latitude, longitude)
                            map.uiSettings.setAllGesturesEnabled(false)
                            map.frame(position, uncertainty, 12.0)
                            uncertainty?.let { map.addAccuracyCircle(position, it, circleColor) }
                            map.addMarker(MarkerOptions().position(position))
                        },
                    )
                    // Over the map, which would take the tap for itself.
                    Box(
                        Modifier.matchParentSize()
                            .semantics { contentDescription = "Location map" }
                            .clickable(onClickLabel = "View full screen") {
                                navigation.openMap(latitude, longitude, uncertainty)
                            },
                    )
                    // Over that, so its links can be tapped.
                    MapCredit(modifier = Modifier.align(Alignment.BottomEnd))
                }
                Detail(
                    "Location",
                    "%.5f, %.5f".format(latitude, longitude) +
                        uncertainty?.let { "\n" + Accuracy.display(it) }.orEmpty(),
                    Modifier.padding(16.dp),
                )
            }
        }
    }
}

/** One of an occurrence's details, [value] under its [label]. */
@Composable
private fun Detail(label: String, value: String, modifier: Modifier = Modifier) {
    Column(modifier) {
        Text(
            label,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            style = MaterialTheme.typography.labelMedium,
        )
        Text(value, style = MaterialTheme.typography.bodyLarge)
    }
}

/** Dots for [count] pages, [current] filled, over a photo. */
@Composable
private fun PageIndicator(current: Int, count: Int, modifier: Modifier = Modifier) {
    Row(
        modifier
            .clip(CircleShape)
            .background(Color.Black.copy(alpha = 0.35f))
            .padding(horizontal = 8.dp, vertical = 6.dp)
            .clearAndSetSemantics {},
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        repeat(count) { page ->
            Box(
                Modifier
                    .size(7.dp)
                    .clip(CircleShape)
                    .background(Color.White.copy(alpha = if (page == current) 1f else 0.5f)),
            )
        }
    }
}
