package ing.observ.app

import android.provider.Settings
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.scrollBy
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
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.GridView
import androidx.compose.material.icons.outlined.PhotoLibrary
import androidx.compose.material.icons.outlined.Spa
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.lerp
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.util.lerp
import androidx.navigation.NavHostController
import coil3.compose.AsyncImage
import coil3.compose.LocalPlatformContext
import coil3.request.ImageRequest
import coil3.size.Size as CoilSize
import ing.observ.app.types.Event
import ing.observ.app.types.GridSize
import ing.observ.app.types.OccurrenceView
import kotlin.math.abs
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
fun ExploreGrid(
    core: Core,
    navigation: NavHostController,
    contentPadding: PaddingValues,
    grid: LazyGridState,
) {
    val view = core.view
    val context = LocalContext.current
    val haptics = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val size = view.gridSize.resolved(maxWidth)
        val bigger = steps.getOrNull(steps.indexOf(size) + 1)
        val smaller = steps.getOrNull(steps.indexOf(size) - 1)
        // How far the current pinch has gone: 1 is no change.
        var zoom by remember { mutableFloatStateOf(1f) }
        // What's drawn: the grid scaled about its top left corner, then
        // moved. A pinch scales around the fingers.
        var scale by remember { mutableFloatStateOf(1f) }
        var shift by remember { mutableStateOf(Offset.Zero) }
        // Each card's coordinates, which stay the same object as it moves,
        // so where it is in the grid can be read when it's needed: when a
        // pinch ends, and as a moving card is drawn. Kept outside Compose
        // state, since they're only read then.
        val cards = remember { HashMap<String, LayoutCoordinates>() }
        val gridCoordinates = remember { arrayOfNulls<LayoutCoordinates>(1) }
        // Where a card is in the grid, unscaled, if it's laid out.
        fun cardRect(key: String): Rect? {
            val parent = gridCoordinates[0] ?: return null
            val card = cards[key] ?: return null
            if (!parent.isAttached || !card.isAttached) return null
            return parent.localBoundingBoxOf(card)
        }
        // Where the cards were on screen when a pinch changed the size, and
        // how far each has moved from there to its new place: 0 is still
        // where it was, 1 is in its new place.
        var morph by remember { mutableStateOf<Morph?>(null) }
        var progress by remember { mutableFloatStateOf(1f) }
        val target = when {
            zoom >= GROW -> bigger
            zoom <= SHRINK -> smaller
            else -> null
        }
        LaunchedEffect(target) {
            if (target != null) haptics.performHapticFeedback(HapticFeedbackType.SegmentTick)
        }
        LaunchedEffect(size) {
            val from = morph ?: return@LaunchedEffect
            val card = awaitResized(::cardRect, from)
            if (card != null) {
                // Bring the card that was under the fingers to the middle of
                // the screen. The cards stay drawn where they were meanwhile.
                grid.scrollBy(card.center.y - constraints.maxHeight / 2f)
                withFrameNanos {}
            }
            // Then move every card to its new place.
            val settle = spring<Float>(dampingRatio = 0.85f, stiffness = 300f)
            animate(0f, 1f, animationSpec = settle) { p, _ -> progress = p }
            morph = null
            progress = 1f
        }
        val pinch = Modifier.pointerInput(size) {
            awaitEachGesture {
                // Read each time, so turning animations off takes effect at once.
                val animations = Settings.Global.getFloat(
                    context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f,
                ) != 0f
                // The Initial pass sees the fingers before the grid does, so a
                // two-finger gesture zooms instead of scrolling.
                awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
                var pinching = false
                var origin = Offset.Zero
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
                        if (animations) {
                            scale = zoom
                            shift = origin * (1 - zoom)
                        }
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
                if (chosen == null) {
                    val fromScale = scale
                    val fromShift = shift
                    scope.launch {
                        animate(0f, 1f, animationSpec = spring(stiffness = 400f)) { p, _ ->
                            scale = lerp(fromScale, 1f, p)
                            shift = lerp(fromShift, Offset.Zero, p)
                        }
                    }
                    return@awaitEachGesture
                }
                // The fingers' point in the grid's own, unscaled space.
                val point = (origin - shift) / scale
                val rects = cards.keys.mapNotNull { key ->
                    cardRect(key)?.let { key to it }
                }.toMap()
                val under = rects.entries.firstOrNull { it.value.contains(point) }
                if (under != null) {
                    // Keep the card that was under the fingers in view.
                    grid.layoutInfo.visibleItemsInfo.firstOrNull { it.key == under.key }?.let {
                        grid.requestScrollToItem(it.index)
                    }
                    if (animations) {
                        // Every card on screen, where the pinch left it.
                        morph = Morph(
                            from = rects.mapValues { (_, r) ->
                                Rect(r.topLeft * scale + shift, r.size * scale)
                            },
                            key = under.key,
                            width = under.value.width,
                        )
                        progress = 0f
                    }
                }
                scale = 1f
                shift = Offset.Zero
                core.update(Event.SetGridSize(chosen))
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
                    translationX = shift.x
                    translationY = shift.y
                    transformOrigin = TransformOrigin(0f, 0f)
                }.onPlaced { gridCoordinates[0] = it },
            ) {
                item(span = { GridItemSpan(maxLineSpan) }) { ExploreNotices(core) }
                items(view.explore, key = { it.uri }) { occurrence ->
                    val key = occurrence.uri
                    DisposableEffect(key) { onDispose { cards.remove(key) } }
                    Box(
                        // Placed before the morph's layer, so its drawing
                        // offset doesn't count as where the card is.
                        Modifier.onPlaced { cards[key] = it }.graphicsLayer {
                            val m = morph ?: return@graphicsLayer
                            val p = progress
                            // Read so every layout, including the new size's
                            // first and each scroll, redraws the card where it
                            // was: the new size lays out a few frames before
                            // the cards start to move.
                            grid.layoutInfo
                            val from = m.from[key]
                            val to = cardRect(key)
                            if (from == null || to == null || to.width <= 0f) {
                                // Not on screen before: fade in.
                                alpha = p
                                return@graphicsLayer
                            }
                            val start = from.width / to.width
                            scaleX = lerp(start, 1f, p)
                            scaleY = scaleX
                            translationX = lerp(from.left - to.left, 0f, p)
                            translationY = lerp(from.top - to.top, 0f, p)
                            transformOrigin = TransformOrigin(0f, 0f)
                        },
                    ) {
                        OccurrenceCard(occurrence, size) {
                            navigation.openOccurrence(occurrence.uri)
                        }
                    }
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

/**
 * The cards on screen when a pinch changed the grid's size, where they were
 * then, and the one under the fingers, with its width before the change.
 */
private class Morph(val from: Map<String, Rect>, val key: String, val width: Float)

/**
 * Where the card that was under the fingers is once the new size has laid it
 * out, or null if it doesn't show up within a few frames.
 */
private suspend fun awaitResized(cardRect: (String) -> Rect?, morph: Morph): Rect? {
    repeat(10) {
        withFrameNanos {}
        val card = cardRect(morph.key)
        if (card != null && abs(card.width - morph.width) > 0.5f) return card
    }
    return null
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
    // Large and Extra large sit on a raised card with the details under the
    // photo. Medium isn't clipped: rounded corners would cut into the first
    // and last letters of its name.
    val isCard = size == GridSize.LARGE || size == GridSize.EXTRALARGE
    val outline = when (size) {
        GridSize.SMALL -> RoundedCornerShape(8.dp)
        GridSize.MEDIUM -> RectangleShape
        else -> RoundedCornerShape(12.dp)
    }
    // One structure for every size, so the photo stays the same composable as
    // the size changes, keeping its image, while the details around it come
    // and go.
    Column(
        Modifier.then(if (isCard) Modifier.shadow(1.dp, outline) else Modifier)
            .clip(outline)
            .background(
                if (isCard) MaterialTheme.colorScheme.surfaceContainerLowest else Color.Transparent,
            )
            .clickable(onClick = onClick)
            .then(describe),
    ) {
        // A full-width square would fill most of a phone screen, so a single
        // column shows its photos 4:3.
        val ratio = if (size == GridSize.EXTRALARGE) 4f / 3f else 1f
        val photoShape = if (size == GridSize.MEDIUM) RoundedCornerShape(12.dp) else RectangleShape
        Box(Modifier.fillMaxWidth().aspectRatio(ratio).clip(photoShape)) {
            CardPhoto(
                occurrence,
                iconSize = when (size) {
                    GridSize.SMALL -> 24.dp
                    GridSize.MEDIUM -> 32.dp
                    else -> 40.dp
                },
            )
            if (size != GridSize.SMALL) {
                PhotoCount(
                    photos,
                    Modifier.align(Alignment.TopEnd).padding(if (isCard) 8.dp else 6.dp),
                )
            }
        }
        if (size == GridSize.MEDIUM) {
            CardTitle(
                occurrence,
                MaterialTheme.typography.bodySmall.copy(fontWeight = FontWeight.SemiBold),
                Modifier.padding(top = 6.dp),
            )
        }
        if (isCard) {
            CardDetails(occurrence, date, showObserver = size == GridSize.EXTRALARGE)
        }
    }
}

/** Both names, the observer's avatar and the date, under a Large photo. */
@Composable
private fun CardDetails(occurrence: OccurrenceView, date: String?, showObserver: Boolean) {
    Column(Modifier.padding(start = 12.dp, end = 12.dp, top = 10.dp, bottom = 12.dp)) {
        CardTitle(occurrence, MaterialTheme.typography.titleMedium)
        Text(
            subtitle(occurrence),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Row(
            Modifier.padding(top = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Avatar(
                occurrence.observer,
                occurrence.observerAvatar,
                20.dp,
                MaterialTheme.typography.labelSmall,
            )
            // A single column has room for whose it is.
            val meta = if (showObserver) {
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
        val url = occurrence.thumbUrl
        if (url != null) {
            val context = LocalPlatformContext.current
            // Cached under its URL at its own size, rather than once per size
            // it's shown at, so a card made for a new grid size finds it, and
            // shows it from memory on its first frame instead of the leaf.
            val request = remember(url) {
                ImageRequest.Builder(context)
                    .data(url)
                    .size(CoilSize.ORIGINAL)
                    .memoryCacheKey(url)
                    .placeholderMemoryCacheKey(url)
                    .build()
            }
            AsyncImage(
                model = request,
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
    TaxonName(
        occurrence.titleParts,
        modifier,
        style = style,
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
private fun subtitle(occurrence: OccurrenceView): AnnotatedString = when {
    occurrence.scientificName == null -> AnnotatedString("Needs ID")
    hasBothNames(occurrence) -> occurrence.scientificNameParts.styled()
    else -> AnnotatedString(occurrence.rank?.replaceFirstChar { it.uppercase() }.orEmpty())
}

/** Someone's avatar, with their initial underneath until it loads. */
@Composable
fun Avatar(name: String, avatar: String?, size: Dp, initialStyle: TextStyle) {
    Box(
        Modifier.size(size).clip(CircleShape)
            .background(MaterialTheme.colorScheme.secondaryContainer)
            // Who it is gets read out from the text around it, not the initial.
            .clearAndSetSemantics {},
        contentAlignment = Alignment.Center,
    ) {
        Text(
            name.take(1).uppercase(),
            style = initialStyle,
            color = MaterialTheme.colorScheme.onSecondaryContainer,
        )
        if (avatar != null) {
            AsyncImage(
                model = avatar,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        }
    }
}
