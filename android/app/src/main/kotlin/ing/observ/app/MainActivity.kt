package ing.observ.app

import android.Manifest
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.ExperimentalSharedTransitionApi
import androidx.compose.animation.SharedTransitionLayout
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Spa
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.core.content.IntentCompat
import androidx.core.view.WindowCompat
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavHostController
import androidx.navigation.NavType
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import androidx.navigation.navArgument
import coil3.compose.AsyncImage
import ing.observ.app.types.OccurrenceView
import org.maplibre.android.MapLibre
import org.maplibre.android.offline.OfflineManager

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        MapLibre.getInstance(this)
        // Let maps keep more of the tiles they have shown, so places already
        // looked at still draw offline.
        OfflineManager.getInstance(this).setMaximumAmbientCacheSize(256L shl 20, null)
        WindowCompat.enableEdgeToEdge(window)
        // Unlike ComponentActivity.enableEdgeToEdge, which this replaces, it
        // doesn't set the bars' icons to suit a light or dark screen, and it
        // drops the scrim behind three-button navigation, so both are set here.
        val dark = resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK ==
            Configuration.UI_MODE_NIGHT_YES
        WindowCompat.getInsetsController(window, window.decorView).apply {
            isAppearanceLightStatusBars = !dark
            isAppearanceLightNavigationBars = !dark
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            window.isNavigationBarContrastEnforced = true
        } else {
            // Android 9 can't enforce the bar's contrast, so draw the scrim
            // ComponentActivity.enableEdgeToEdge drew there.
            @Suppress("DEPRECATION")
            window.navigationBarColor = if (dark) {
                Color.argb(0x80, 0x1b, 0x1b, 0x1b)
            } else {
                Color.argb(0xe6, 0xff, 0xff, 0xff)
            }
        }
        // Before the core starts, which the first activity of a process does.
        LaunchArguments.read(intent)
        val core = (application as ObservingApp).core
        // A recreated activity has handled its photos already.
        val shared = if (savedInstanceState == null) sharedPhotos(intent) else emptyList()
        setContent { ObservingTheme { App(core, shared) } }
    }
}

/** The photos another app shared into this one, if it was opened that way. */
private fun sharedPhotos(intent: Intent): List<Uri> = when (intent.action) {
    Intent.ACTION_SEND -> listOfNotNull(
        IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri::class.java),
    )
    Intent.ACTION_SEND_MULTIPLE ->
        IntentCompat.getParcelableArrayListExtra(intent, Intent.EXTRA_STREAM, Uri::class.java)
            .orEmpty()
    else -> emptyList()
}

@Composable
fun ObservingTheme(content: @Composable () -> Unit) {
    val dark = isSystemInDarkTheme()
    val context = LocalContext.current
    // Follow the device's own colors where the system provides them.
    val colors = when {
        android.os.Build.VERSION.SDK_INT >= 31 ->
            if (dark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
        dark -> BrandDarkColors
        else -> BrandLightColors
    }
    MaterialTheme(colorScheme = colors, content = content)
}

private const val EXPLORE_ROUTE = "explore"
private const val OCCURRENCE_ROUTE = "occurrence?uri={uri}"
private const val IDENTIFY_ROUTE = "identify?uri={uri}"
/** `new` marks a new observation just started, shown as a full-screen dialog. */
private const val DRAFT_ROUTE = "draft/{id}?new={new}"
/** Coordinates as text, since a float argument would round them. */
private const val MAP_ROUTE = "map?latitude={latitude}&longitude={longitude}&accuracy={accuracy}"

/** The app's screens. [shared] photos, from another app, start a new observation. */
@OptIn(ExperimentalSharedTransitionApi::class)
@Composable
fun App(core: Core, shared: List<Uri>) {
    val navigation = rememberNavController()
    SharedPhotos(core, shared, navigation::openNewDraft)
    val permission = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions(),
    ) { core.locationPermissionAnswered() }
    LaunchedEffect(core.locationPermissionNeeded) {
        if (core.locationPermissionNeeded) {
            permission.launch(
                arrayOf(
                    Manifest.permission.ACCESS_FINE_LOCATION,
                    Manifest.permission.ACCESS_COARSE_LOCATION,
                ),
            )
        }
    }
    // Explore is the only root screen; the upload queue and account are
    // sheets over it. Each screen's own Scaffold handles the system bars.
    // NavHost's own crossfade takes 700 ms, which feels sluggish next to the
    // roughly 300 ms of system and Material transitions. Within it, Explore's
    // add button grows into a new observation's editor.
    SharedTransitionLayout {
        CompositionLocalProvider(LocalSharedTransitions provides this) {
            Screens(core, navigation)
        }
    }
}

@Composable
private fun Screens(core: Core, navigation: NavHostController) {
    NavHost(
        navigation,
        startDestination = EXPLORE_ROUTE,
        enterTransition = { fadeIn(tween(TRANSITION_MILLIS)) },
        exitTransition = { fadeOut(tween(TRANSITION_MILLIS)) },
    ) {
        composable(
            EXPLORE_ROUTE,
            // A new observation's editor grows out of the add button over
            // Explore and shrinks back into it, while Explore stays as it is
            // underneath rather than fading through the window's background,
            // which would flash white in dark mode.
            exitTransition = {
                if (targetState.isNewDraft()) {
                    ExitTransition.KeepUntilTransitionsFinished
                } else {
                    fadeOut(tween(TRANSITION_MILLIS))
                }
            },
            popEnterTransition = {
                if (initialState.isNewDraft()) {
                    EnterTransition.None
                } else {
                    fadeIn(tween(TRANSITION_MILLIS))
                }
            },
        ) { Transitioning { ExploreScreen(core, navigation) } }
        composable(
            OCCURRENCE_ROUTE,
            arguments = listOf(navArgument("uri") { type = NavType.StringType }),
        ) { entry ->
            OccurrenceScreen(core, navigation, entry.arguments?.getString("uri").orEmpty())
        }
        composable(
            DRAFT_ROUTE,
            // Growing out of the add button and shrinking back into it fade
            // the editor in and out.
            enterTransition = {
                if (targetState.isNewDraft()) {
                    EnterTransition.None
                } else {
                    fadeIn(tween(TRANSITION_MILLIS))
                }
            },
            popExitTransition = {
                if (initialState.isNewDraft()) {
                    ExitTransition.KeepUntilTransitionsFinished
                } else {
                    fadeOut(tween(TRANSITION_MILLIS))
                }
            },
            arguments = listOf(
                navArgument("new") {
                    type = NavType.BoolType
                    defaultValue = false
                },
            ),
        ) { entry ->
            Transitioning {
                DraftScreen(
                    core,
                    navigation,
                    entry.arguments?.getString("id").orEmpty(),
                    isNew = entry.arguments?.getBoolean("new") == true,
                )
            }
        }
        composable(
            IDENTIFY_ROUTE,
            arguments = listOf(navArgument("uri") { type = NavType.StringType }),
        ) { entry ->
            IdentifyScreen(core, navigation, entry.arguments?.getString("uri").orEmpty())
        }
        composable("draft/{id}/taxon") { entry ->
            TaxonScreen(core, navigation, entry.arguments?.getString("id").orEmpty())
        }
        composable("draft/{id}/location") { entry ->
            LocationScreen(core, navigation, entry.arguments?.getString("id").orEmpty())
        }
        composable(
            MAP_ROUTE,
            arguments = listOf("latitude", "longitude", "accuracy").map {
                navArgument(it) {
                    type = NavType.StringType
                    nullable = true
                }
            },
        ) { entry ->
            val arguments = entry.arguments
            LocationMapScreen(
                navigation,
                arguments?.getString("latitude")?.toDoubleOrNull() ?: 0.0,
                arguments?.getString("longitude")?.toDoubleOrNull() ?: 0.0,
                arguments?.getString("accuracy")?.toIntOrNull(),
            )
        }
    }
}

/** Lets the screen join shared transitions as it enters or leaves. */
@Composable
private fun AnimatedVisibilityScope.Transitioning(content: @Composable () -> Unit) =
    CompositionLocalProvider(LocalNavigationTransition provides this, content = content)

fun NavHostController.openOccurrence(uri: String) = navigate("occurrence?uri=${Uri.encode(uri)}")

/** Suggest what the occurrence at [uri] is. */
fun NavHostController.openIdentify(uri: String) =
    navigate("identify?uri=${Uri.encode(uri)}") { launchSingleTop = true }

fun NavHostController.openDraft(id: String) = navigate("draft/$id")

/** Show a location, and how accurate it is if known, on a full-screen map. */
fun NavHostController.openMap(latitude: Double, longitude: Double, accuracyMeters: Int?) {
    val accuracy = accuracyMeters?.let { "&accuracy=$it" }.orEmpty()
    // Once, however many times the map is tapped before it opens.
    navigate("map?latitude=$latitude&longitude=$longitude$accuracy") { launchSingleTop = true }
}

/** Open a new observation just started, as a full-screen dialog. */
fun NavHostController.openNewDraft(id: String) = navigate("draft/$id?new=true")

// A screen that closes itself when what it shows goes away can still be
// composed while it fades out after being closed, and a plain pop then would
// close the screen under it too. These pop only a screen still open.

fun NavHostController.closeOccurrence() = popBackStack(OCCURRENCE_ROUTE, inclusive = true)

fun NavHostController.closeDraft() = popBackStack(DRAFT_ROUTE, inclusive = true)

fun NavHostController.closeMap() = popBackStack(MAP_ROUTE, inclusive = true)

private fun NavBackStackEntry.isNewDraft() =
    destination.route == DRAFT_ROUTE && arguments?.getBoolean("new") == true

@Composable
fun Thumbnail(model: Any?, size: Dp = 56.dp) {
    Box(
        Modifier.size(size).clip(RoundedCornerShape(8.dp)),
        contentAlignment = Alignment.Center,
    ) {
        Box(Modifier.fillMaxSize().clip(RoundedCornerShape(8.dp))) {
            androidx.compose.material3.Surface(
                color = MaterialTheme.colorScheme.surfaceVariant,
                modifier = Modifier.fillMaxSize(),
            ) {}
        }
        Icon(Icons.Outlined.Spa, null, tint = MaterialTheme.colorScheme.outline)
        if (model != null) {
            AsyncImage(
                model = model,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        }
    }
}

@Composable
fun OccurrenceItem(occurrence: OccurrenceView, modifier: Modifier = Modifier) {
    ListItem(
        modifier = modifier,
        leadingContent = { Thumbnail(occurrence.thumbUrl) },
        supportingContent = {
            Column {
                occurrence.scientificName?.takeIf { it != occurrence.title }?.let {
                    TaxonName(occurrence.scientificNameParts)
                }
                Text(
                    listOfNotNull(occurrence.observer, Dates.display(occurrence.eventDate))
                        .joinToString(" · "),
                    style = MaterialTheme.typography.bodySmall,
                )
            }
        },
    ) { TaxonName(occurrence.titleParts) }
}
