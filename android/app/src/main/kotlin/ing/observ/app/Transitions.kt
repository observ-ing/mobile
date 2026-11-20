package ing.observ.app

import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.animation.BoundsTransform
import androidx.compose.animation.EnterExitState
import androidx.compose.animation.ExperimentalSharedTransitionApi
import androidx.compose.animation.SharedTransitionScope
import androidx.compose.animation.SharedTransitionScope.OverlayClip
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateDp
import androidx.compose.animation.core.tween
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** The shared transitions around the navigation host, for screens to join. */
@OptIn(ExperimentalSharedTransitionApi::class)
val LocalSharedTransitions = compositionLocalOf<SharedTransitionScope?> { null }

/** The navigation transition the current screen is entering or leaving by. */
val LocalNavigationTransition = compositionLocalOf<AnimatedVisibilityScope?> { null }

const val TRANSITION_MILLIS = 300

/** A FAB's corners, which a new observation's editor grows from. */
private val FAB_CORNER = 16.dp

private const val NEW_OBSERVATION = "new observation"

/**
 * The container transform between Explore's add button and a new
 * observation's editor, a full-screen dialog: the button grows into the
 * editor, and the editor shrinks back into it when it closes. Each side has
 * `corner` while it is the one shown, and takes the other's as it turns
 * into it. Compose scales the animation by the system's animator duration
 * scale, so it is instant when animations are off.
 */
@OptIn(ExperimentalSharedTransitionApi::class)
@Composable
private fun Modifier.newObservationBounds(corner: Dp, otherCorner: Dp): Modifier {
    val shared = LocalSharedTransitions.current ?: return this
    val navigation = LocalNavigationTransition.current ?: return this
    val radius by navigation.transition.animateDp(
        { tween(TRANSITION_MILLIS, easing = FastOutSlowInEasing) },
        label = "corner",
    ) { if (it == EnterExitState.Visible) corner else otherCorner }
    return with(shared) {
        sharedBounds(
            rememberSharedContentState(NEW_OBSERVATION),
            navigation,
            boundsTransform = BoundsTransform { _, _ ->
                tween(TRANSITION_MILLIS, easing = FastOutSlowInEasing)
            },
            clipInOverlayDuringTransition = OverlayClip(RoundedCornerShape(radius)),
        )
    }
}

/** Explore's add button's side of [newObservationBounds]. */
@Composable
fun Modifier.addButtonBounds(): Modifier = newObservationBounds(FAB_CORNER, 0.dp)

/** A new observation's editor's side of [newObservationBounds]. */
@Composable
fun Modifier.newObservationEditorBounds(): Modifier = newObservationBounds(0.dp, FAB_CORNER)
