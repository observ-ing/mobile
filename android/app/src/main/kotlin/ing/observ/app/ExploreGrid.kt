package ing.observ.app

import android.provider.Settings
import androidx.compose.animation.core.animate
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.GridView
import androidx.compose.material.icons.outlined.PhotoLibrary
import androidx.compose.material.icons.outlined.Spa
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.navigation.NavHostController
import coil3.compose.AsyncImage
import ing.observ.app.types.Event
import ing.observ.app.types.GridSize
import ing.observ.app.types.OccurrenceView
import kotlinx.coroutines.launch

/** The sizes a pinch steps through, smallest first. Automatic isn't one. */
private val steps =
    listOf(GridSize.SMALL, GridSize.MEDIUM, GridSize.LARGE, GridSize.EXTRALARGE)

/** How far a pinch has to scale the grid before letting go changes the size. */
private const val GROW = 1.25f
private const val SHRINK = 0.8f

/**
 * The size Automatic stands for at this width: Medium on a phone, Large from
 * 600 dp (tablets, landscape, unfolded foldables). Small and Extra large are
 * only ever chosen.
 */
fun GridSize.resolved(width: Dp): GridSize = when {
    this != GridSize.AUTOMATIC -> this
    width >= 600.dp -> GridSize.LARGE
    else -> GridSize.MEDIUM
}

val GridSize.label: String
    get() = when (this) {
        GridSize.AUTOMATIC -> "Automatic"
        GridSize.SMALL -> "Small"
        GridSize.MEDIUM -> "Medium"
        GridSize.LARGE -> "Large"
        GridSize.EXTRALARGE -> "Extra large"
    }

/**
 * The narrowest a card may be; the grid fits as many columns as it can. These
 * give 4, 3 and 2 across on phones from 360 to 412 dp wide.
 */
private val GridSize.minWidth: Dp
    get() = when (this) {
        GridSize.SMALL -> 72.dp
        GridSize.LARGE -> 150.dp
        else -> 96.dp
    }

private val GridSize.gap: Dp
    get() = when (this) {
        GridSize.SMALL -> 4.dp
        GridSize.LARGE, GridSize.EXTRALARGE -> 16.dp
        else -> 8.dp
    }

/**
 * Explore as a grid of photo cards. Pinching steps the card size up or down
 * one size and saves it as the Grid size setting; the card under the fingers
 * stays in view.
 */
@Composable
fun ExploreGrid(core: Core, navigation: NavHostController, contentPadding: PaddingValues) {
    val view = core.view
    val context = LocalContext.current
    val haptics = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    val grid = rememberLazyGridState()
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val size = view.gridSize.resolved(maxWidth)
        val bigger = steps.getOrNull(steps.indexOf(size) + 1)
        val smaller = steps.getOrNull(steps.indexOf(size) - 1)
        // The grid's scale while pinching, and the point it scales around.
        var scale by remember { mutableFloatStateOf(1f) }
        var origin by remember { mutableStateOf(Offset.Zero) }
        var zoom by remember { mutableFloatStateOf(1f) }
        // The card to bring back into view once the new size has laid out.
        var anchor by remember { mutableStateOf<Int?>(null) }
        val target = when {
            zoom >= GROW -> bigger
            zoom <= SHRINK -> smaller
            else -> null
        }
        LaunchedEffect(target) {
            if (target != null) haptics.performHapticFeedback(HapticFeedbackType.SegmentTick)
        }
        LaunchedEffect(size) {
            scale = 1f
            anchor?.let { grid.scrollToItem(it) }
            anchor = null
        }
        val pinch = Modifier.pointerInput(size) {
            awaitEachGesture {
                // Read each time, so turning animations off takes effect at once.
                val animate = Settings.Global.getFloat(
                    context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f,
                ) != 0f
                // The Initial pass sees the fingers before the grid does, so a
                // two-finger gesture zooms instead of scrolling.
                awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
                var pinching = false
                do {
                    val event = awaitPointerEvent(PointerEventPass.Initial)
                    if (event.changes.count { it.pressed } >= 2) {
                        if (!pinching) {
                            pinching = true
                            origin = event.calculateCentroid()
                        }
                        // Past the smallest or largest size the grid only
                        // gives a little, so it reads as an end stop.
                        zoom = (zoom * event.calculateZoom()).coerceIn(
                            if (smaller == null) 0.95f else 0.6f,
                            if (bigger == null) 1.05f else 1.8f,
                        )
                        if (animate) scale = zoom
                        event.changes.forEach { it.consume() }
                    }
                } while (event.changes.any { it.pressed })
                if (!pinching) return@awaitEachGesture
                val chosen = when {
                    zoom >= GROW -> bigger
                    zoom <= SHRINK -> smaller
                    else -> null
                }
                zoom = 1f
                if (chosen != null) {
                    anchor = grid.layoutInfo.visibleItemsInfo.firstOrNull {
                        origin.x >= it.offset.x && origin.x < it.offset.x + it.size.width &&
                            origin.y >= it.offset.y && origin.y < it.offset.y + it.size.height
                    }?.index
                    core.update(Event.SetGridSize(chosen))
                } else {
                    scope.launch { animate(scale, 1f) { value, _ -> scale = value } }
                }
            }
        }
        // A single column stops widening at 600 dp, centered, so a tablet
        // doesn't get one card the width of the screen.
        val inset = if (size == GridSize.EXTRALARGE) {
            ((maxWidth - 600.dp) / 2).coerceAtLeast(16.dp)
        } else {
            16.dp
        }
        val background = if (size == GridSize.LARGE || size == GridSize.EXTRALARGE) {
            MaterialTheme.colorScheme.surfaceContainerLow
        } else {
            MaterialTheme.colorScheme.background
        }
        ExploreFeed(core, contentPadding, Modifier.background(background)) {
            LazyVerticalGrid(
                columns = if (size == GridSize.EXTRALARGE) {
                    GridCells.Fixed(1)
                } else {
                    GridCells.Adaptive(size.minWidth)
                },
                state = grid,
                contentPadding = PaddingValues(
                    start = inset,
                    end = inset,
                    top = contentPadding.calculateTopPadding(),
                    bottom = contentPadding.calculateBottomPadding(),
                ),
                horizontalArrangement = Arrangement.spacedBy(size.gap),
                // Medium cards have a name under the photo, which needs room
                // between rows.
                verticalArrangement = Arrangement.spacedBy(
                    if (size == GridSize.MEDIUM) 16.dp else size.gap,
                ),
                modifier = Modifier.fillMaxSize().then(pinch).graphicsLayer {
                    scaleX = scale
                    scaleY = scale
                    transformOrigin = TransformOrigin(
                        origin.x / this.size.width.coerceAtLeast(1f),
                        origin.y / this.size.height.coerceAtLeast(1f),
                    )
                },
            ) {
                item(span = { GridItemSpan(maxLineSpan) }) { ExploreNotices(core) }
                items(view.explore, key = { it.uri }) { occurrence ->
                    OccurrenceCard(occurrence, size) { navigation.openOccurrence(occurrence.uri) }
                }
                if (view.canLoadMore) {
                    item(span = { GridItemSpan(maxLineSpan) }) {
                        LaunchedEffect(view.explore.size) { core.update(Event.LoadMoreExplore) }
                        Box(Modifier.fillMaxWidth().padding(16.dp), Alignment.Center) {
                            CircularProgressIndicator()
                        }
                    }
                }
            }
        }
        if (target != null) {
            Row(
                Modifier.align(Alignment.TopCenter)
                    .padding(top = contentPadding.calculateTopPadding())
                    .background(Color.Black.copy(alpha = 0.7f), CircleShape)
                    .padding(start = 10.dp, end = 12.dp, top = 6.dp, bottom = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(Icons.Filled.GridView, null, Modifier.size(18.dp), tint = Color.White)
                Text(
                    target.label,
                    color = Color.White,
                    style = MaterialTheme.typography.labelLarge,
                )
            }
        }
    }
}

/** One occurrence in the grid, with more detail the bigger the size. */
@Composable
private fun OccurrenceCard(occurrence: OccurrenceView, size: GridSize, onClick: () -> Unit) {
    val date = Dates.short(occurrence.eventDate)
    val photos = occurrence.imageUrls.size
    val summary = listOfNotNull(
        occurrence.title,
        date,
        "by ${occurrence.observer}",
        when (photos) {
            0 -> "no photos"
            1 -> "1 photo"
            else -> "$photos photos"
        },
    ).joinToString(", ")
    val describe = Modifier.semantics(mergeDescendants = true) { contentDescription = summary }
    when (size) {
        GridSize.SMALL -> Box(
            Modifier.aspectRatio(1f).clip(RoundedCornerShape(8.dp)).clickable(onClick = onClick)
                .then(describe),
        ) {
            CardPhoto(occurrence, iconSize = 24.dp)
        }
        GridSize.LARGE, GridSize.EXTRALARGE -> ElevatedCard(
            onClick = onClick,
            modifier = describe,
            shape = RoundedCornerShape(12.dp),
            colors = CardDefaults.elevatedCardColors(
                containerColor = MaterialTheme.colorScheme.surfaceContainerLowest,
            ),
        ) {
            // A full-width square would fill most of a phone screen, so
            // a single column shows its photos 4:3.
            val ratio = if (size == GridSize.EXTRALARGE) 4f / 3f else 1f
            Box(Modifier.fillMaxWidth().aspectRatio(ratio)) {
                CardPhoto(occurrence, iconSize = 40.dp)
                PhotoCount(photos, Modifier.align(Alignment.TopEnd).padding(8.dp))
            }
            Column(Modifier.padding(start = 12.dp, end = 12.dp, top = 10.dp, bottom = 12.dp)) {
                CardTitle(occurrence, MaterialTheme.typography.titleMedium)
                Text(
                    subtitle(occurrence),
                    style = MaterialTheme.typography.bodyMedium,
                    fontStyle = if (hasBothNames(occurrence)) FontStyle.Italic else FontStyle.Normal,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Row(
                    Modifier.padding(top = 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Avatar(occurrence)
                    // A single column has room for whose it is.
                    val meta = if (size == GridSize.EXTRALARGE) {
                        listOfNotNull(occurrence.observer, date).joinToString(" · ")
                    } else {
                        date
                    }
                    if (meta != null) {
                        Text(
                            meta,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
        }
        // Not clipped to the photo's rounded corners: they would cut into the
        // first and last letters of the name.
        else -> Column(Modifier.clickable(onClick = onClick).then(describe)) {
            Box(Modifier.fillMaxWidth().aspectRatio(1f).clip(RoundedCornerShape(12.dp))) {
                CardPhoto(occurrence, iconSize = 32.dp)
                PhotoCount(photos, Modifier.align(Alignment.TopEnd).padding(6.dp))
            }
            CardTitle(
                occurrence,
                MaterialTheme.typography.bodySmall.copy(fontWeight = FontWeight.SemiBold),
                Modifier.padding(top = 6.dp),
            )
        }
    }
}

/** The first photo, or a leaf on the placeholder color when there is none. */
@Composable
private fun CardPhoto(occurrence: OccurrenceView, iconSize: Dp) {
    Box(
        Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surfaceContainerHigh),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            Icons.Outlined.Spa,
            null,
            Modifier.size(iconSize),
            tint = MaterialTheme.colorScheme.outline,
        )
        if (occurrence.thumbUrl != null) {
            AsyncImage(
                model = occurrence.thumbUrl,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        }
    }
}

/** How many photos there are, shown only when there's more than one. */
@Composable
private fun PhotoCount(count: Int, modifier: Modifier) {
    if (count < 2) return
    Row(
        modifier.background(Color.Black.copy(alpha = 0.7f), CircleShape)
            .padding(start = 4.dp, end = 6.dp, top = 2.dp, bottom = 2.dp),
        horizontalArrangement = Arrangement.spacedBy(2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(Icons.Outlined.PhotoLibrary, null, Modifier.size(14.dp), tint = Color.White)
        Text(
            "$count",
            color = Color.White,
            style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
        )
    }
}

/**
 * The common name, else the scientific name in italics, else "Unidentified"
 * in the secondary color.
 */
@Composable
private fun CardTitle(
    occurrence: OccurrenceView,
    style: androidx.compose.ui.text.TextStyle,
    modifier: Modifier = Modifier,
) {
    val scientific = occurrence.scientificName
    Text(
        occurrence.title,
        modifier,
        style = style,
        fontStyle = if (occurrence.title == scientific) FontStyle.Italic else FontStyle.Normal,
        color = if (scientific == null) {
            MaterialTheme.colorScheme.onSurfaceVariant
        } else {
            MaterialTheme.colorScheme.onSurface
        },
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
    )
}

private fun hasBothNames(occurrence: OccurrenceView) =
    occurrence.scientificName != null && occurrence.title != occurrence.scientificName

/** The scientific name under a common one, the rank under a scientific one. */
private fun subtitle(occurrence: OccurrenceView): String = when {
    occurrence.scientificName == null -> "Needs ID"
    hasBothNames(occurrence) -> occurrence.scientificName!!
    else -> occurrence.rank?.replaceFirstChar { it.uppercase() }.orEmpty()
}

/** The observer's avatar, with their initial underneath until it loads. */
@Composable
private fun Avatar(occurrence: OccurrenceView) {
    Box(
        Modifier.size(20.dp).clip(CircleShape)
            .background(MaterialTheme.colorScheme.secondaryContainer),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            occurrence.observer.take(1).uppercase(),
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSecondaryContainer,
        )
        if (occurrence.observerAvatar != null) {
            AsyncImage(
                model = occurrence.observerAvatar,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        }
    }
}
