package ing.observ.app

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.isSpecified
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.input.pointer.util.addPointerInputChange
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.DialogWindowProvider
import coil3.compose.AsyncImage
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sign
import kotlinx.coroutines.launch

private const val MAX_SCALE = 5f
private const val DOUBLE_TAP_SCALE = 3f
/** How far a photo is dragged, or how fast it's flung, to close the viewer. */
private val DISMISS_DISTANCE = 120.dp
private val DISMISS_VELOCITY = 1000.dp

/**
 * An occurrence's photos full screen, starting at [initialPage], a swipe
 * apart, each zoomed by pinching or double-tapping and panned once zoomed.
 * Dragging an unzoomed photo up or down closes it. [onDismiss] gets the page
 * shown last.
 */
@Composable
fun PhotoViewer(urls: List<String>, initialPage: Int, onDismiss: (Int) -> Unit) {
    val pager = rememberPagerState(initialPage) { urls.size }
    val scope = rememberCoroutineScope()
    // How far the photo has been dragged toward closing, in pixels.
    val drag = remember { Animatable(0f) }
    var height by remember { mutableIntStateOf(0) }
    val density = LocalDensity.current
    // The screen behind shows through as the photo is dragged away.
    val opacity = if (height > 0) 1f - (abs(drag.value) / (height / 2f)).coerceIn(0f, 1f) else 1f

    fun release(velocity: Float) = scope.launch {
        val distance = with(density) { DISMISS_DISTANCE.toPx() }
        val fling = with(density) { DISMISS_VELOCITY.toPx() }
        if (abs(drag.value) > distance || abs(velocity) > fling) {
            val direction = if (drag.value != 0f) sign(drag.value) else sign(velocity)
            drag.animateTo(direction * height, tween(200))
            onDismiss(pager.currentPage)
        } else {
            drag.animateTo(0f, spring(), velocity)
        }
    }

    Dialog(
        onDismissRequest = { onDismiss(pager.currentPage) },
        properties = DialogProperties(
            usePlatformDefaultWidth = false,
            decorFitsSystemWindows = false,
        ),
    ) {
        // Without the dialog's dimming, so the screen behind shows through
        // undimmed when the photo is dragged away.
        val window = (LocalView.current.parent as? DialogWindowProvider)?.window
        SideEffect { window?.setDimAmount(0f) }
        Box(
            Modifier
                .fillMaxSize()
                .onSizeChanged { height = it.height }
                .background(Color.Black.copy(alpha = opacity)),
        ) {
            HorizontalPager(
                pager,
                Modifier.fillMaxSize().graphicsLayer { translationY = drag.value },
            ) { page ->
                ZoomableImage(
                    urls[page],
                    "Photo ${page + 1} of ${urls.size}",
                    isShown = page == pager.currentPage,
                    onDismissDrag = { delta -> scope.launch { drag.snapTo(drag.value + delta) } },
                    onDismissRelease = ::release,
                )
            }
            // A scrim, so the controls stand out from a zoomed-in photo.
            Row(
                Modifier
                    .fillMaxWidth()
                    .graphicsLayer { alpha = opacity }
                    .background(
                        Brush.verticalGradient(
                            listOf(Color.Black.copy(alpha = 0.6f), Color.Transparent),
                        ),
                    )
                    .safeDrawingPadding()
                    .padding(4.dp, 4.dp, 4.dp, 24.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                IconButton(onClick = { onDismiss(pager.currentPage) }) {
                    Icon(Icons.Filled.Close, "Close", tint = Color.White)
                }
                Spacer(Modifier.weight(1f))
                if (urls.size > 1) {
                    Text(
                        "${pager.currentPage + 1} of ${urls.size}",
                        Modifier.padding(horizontal = 12.dp),
                        color = Color.White,
                        style = MaterialTheme.typography.titleSmall,
                    )
                }
            }
        }
    }
}

/**
 * One photo, fitted to the screen. Zoomed in, a drag pans it until its edge
 * comes into view, after which a sideways drag goes to the pager. Unzoomed,
 * a vertical drag goes to [onDismissDrag] as it moves, then to
 * [onDismissRelease] with its velocity, both in pixels.
 */
@Composable
private fun ZoomableImage(
    url: String,
    description: String,
    isShown: Boolean,
    onDismissDrag: (Float) -> Unit,
    onDismissRelease: (Float) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var scale by remember { mutableFloatStateOf(1f) }
    // From the centered position, in pixels.
    var offset by remember { mutableStateOf(Offset.Zero) }
    var bounds by remember { mutableStateOf(IntSize.Zero) }
    var intrinsic by remember { mutableStateOf(Size.Unspecified) }

    // Zoom back out when swiped away.
    LaunchedEffect(isShown) {
        if (!isShown) {
            scale = 1f
            offset = Offset.Zero
        }
    }

    /** As far as [offset] can go at [scale] without showing past the image. */
    fun clamp(offset: Offset, scale: Float): Offset {
        val width = bounds.width.toFloat()
        val height = bounds.height.toFloat()
        val fit = if (intrinsic.isSpecified && intrinsic.width > 0 && intrinsic.height > 0) {
            min(width / intrinsic.width, height / intrinsic.height)
        } else {
            0f
        }
        val shownWidth = if (fit > 0) intrinsic.width * fit else width
        val shownHeight = if (fit > 0) intrinsic.height * fit else height
        val maxX = max(0f, (shownWidth * scale - width) / 2)
        val maxY = max(0f, (shownHeight * scale - height) / 2)
        return Offset(offset.x.coerceIn(-maxX, maxX), offset.y.coerceIn(-maxY, maxY))
    }

    /** Where [offset] goes for the point at [focus] to stay put from [from] to [to]. */
    fun zoomed(focus: Offset, from: Float, to: Float): Offset {
        val point = focus - Offset(bounds.width / 2f, bounds.height / 2f)
        return point - (point - offset) * (to / from)
    }

    Box(
        Modifier
            .fillMaxSize()
            .onSizeChanged { bounds = it }
            .pointerInput(Unit) {
                detectTapGestures(onDoubleTap = { tap ->
                    val fromScale = scale
                    val fromOffset = offset
                    val toScale = if (scale > 1f) 1f else DOUBLE_TAP_SCALE
                    val toOffset = clamp(zoomed(tap, fromScale, toScale), toScale)
                    scope.launch {
                        animate(0f, 1f) { t, _ ->
                            scale = fromScale + (toScale - fromScale) * t
                            offset = fromOffset + (toOffset - fromOffset) * t
                        }
                    }
                })
            }
            .pointerInput(Unit) {
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    val velocity = VelocityTracker()
                    velocity.addPointerInputChange(down)
                    // Unzoomed, how far one finger has gone, until it's far
                    // enough to tell whether it's dragging to close.
                    var travel = Offset.Zero
                    var dismissing = false
                    do {
                        val event = awaitPointerEvent()
                        val pressed = event.changes.count { it.pressed }
                        event.changes.firstOrNull { it.id == down.id }
                            ?.let(velocity::addPointerInputChange)
                        if (dismissing) {
                            onDismissDrag(event.calculatePan().y)
                            event.changes.forEach { if (it.positionChanged()) it.consume() }
                        } else if (pressed == 1 && scale == 1f) {
                            // A sideways drag is for the pager.
                            travel += event.calculatePan()
                            if (abs(travel.y) > viewConfiguration.touchSlop &&
                                abs(travel.y) > abs(travel.x)
                            ) {
                                dismissing = true
                                onDismissDrag(travel.y)
                                event.changes.forEach { it.consume() }
                            }
                        } else if (pressed > 1 || (pressed == 1 && scale > 1f)) {
                            val pan = event.calculatePan()
                            val toScale = (scale * event.calculateZoom()).coerceIn(1f, MAX_SCALE)
                            val focus = event.calculateCentroid()
                            val toOffset = clamp(zoomed(focus, scale, toScale) + pan, toScale)
                            val atEdge = pressed == 1 && toOffset.x == offset.x &&
                                abs(pan.x) > abs(pan.y)
                            scale = toScale
                            offset = toOffset
                            if (!atEdge) {
                                event.changes.forEach { if (it.positionChanged()) it.consume() }
                            }
                        }
                    } while (event.changes.any { it.pressed })
                    if (dismissing) onDismissRelease(velocity.calculateVelocity().y)
                }
            },
    ) {
        AsyncImage(
            url, description,
            Modifier.fillMaxSize().graphicsLayer {
                scaleX = scale
                scaleY = scale
                translationX = offset.x
                translationY = offset.y
            },
            contentScale = ContentScale.Fit,
            onSuccess = { intrinsic = it.painter.intrinsicSize },
        )
    }
}
