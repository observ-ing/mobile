package ing.observ.app

import android.Manifest
import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AccountCircle
import androidx.compose.material.icons.filled.Explore
import androidx.compose.material.icons.filled.PhotoLibrary
import androidx.compose.material.icons.outlined.Spa
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavHostController
import androidx.navigation.NavType
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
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
        enableEdgeToEdge()
        setContent { ObservingTheme { App() } }
    }
}

@Composable
fun ObservingTheme(content: @Composable () -> Unit) {
    val dark = isSystemInDarkTheme()
    val context = LocalContext.current
    // Follow the device's own colors where the system provides them.
    val colors = when {
        android.os.Build.VERSION.SDK_INT >= 31 ->
            if (dark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
        dark -> darkColorScheme()
        else -> lightColorScheme()
    }
    MaterialTheme(colorScheme = colors, content = content)
}

private enum class Tab(val route: String, val label: String) {
    Explore("explore", "Explore"),
    Observations("observations", "Observations"),
    Account("account", "Account"),
}

private const val TRANSITION_MILLIS = 300

@Composable
fun App(core: Core = viewModel()) {
    val navigation = rememberNavController()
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
    val current by navigation.currentBackStackEntryAsState()
    val onTab = Tab.entries.any { it.route == current?.destination?.route }
    // One tab bar for every tab, outside the NavHost, so it stays put while
    // tabs fade into each other and slides away for other screens.
    Scaffold(
        bottomBar = {
            AnimatedVisibility(
                onTab,
                enter = slideInVertically(tween(TRANSITION_MILLIS)) { it },
                exit = slideOutVertically(tween(TRANSITION_MILLIS)) { it },
            ) { TabBar(core, navigation) }
        },
        // Each screen's own Scaffold handles the system bars.
        contentWindowInsets = WindowInsets(0),
    ) { padding ->
        // NavHost's own crossfade takes 700 ms, which feels sluggish next to the
        // roughly 300 ms of system and Material transitions.
        NavHost(
            navigation,
            startDestination = Tab.Explore.route,
            modifier = Modifier.padding(padding).consumeWindowInsets(padding),
            enterTransition = { fadeIn(tween(TRANSITION_MILLIS)) },
            exitTransition = { fadeOut(tween(TRANSITION_MILLIS)) },
        ) {
            composable(Tab.Explore.route) { ExploreScreen(core, navigation) }
            composable(Tab.Observations.route) { ObservationsScreen(core, navigation) }
            composable(Tab.Account.route) { AccountScreen(core, navigation) }
            composable(
                "occurrence?uri={uri}",
                arguments = listOf(navArgument("uri") { type = NavType.StringType }),
            ) { entry ->
                OccurrenceScreen(core, navigation, entry.arguments?.getString("uri").orEmpty())
            }
            composable("draft/{id}") { entry ->
                DraftScreen(core, navigation, entry.arguments?.getString("id").orEmpty())
            }
            composable("draft/{id}/taxon") { entry ->
                TaxonScreen(core, navigation, entry.arguments?.getString("id").orEmpty())
            }
            composable("draft/{id}/location") { entry ->
                LocationScreen(core, navigation, entry.arguments?.getString("id").orEmpty())
            }
        }
    }
}

fun NavHostController.openOccurrence(uri: String) = navigate("occurrence?uri=${Uri.encode(uri)}")

fun NavHostController.openDraft(id: String) = navigate("draft/$id")

@Composable
fun TabBar(core: Core, navigation: NavHostController) {
    val current by navigation.currentBackStackEntryAsState()
    NavigationBar {
        for (tab in Tab.entries) {
            NavigationBarItem(
                selected = current?.destination?.route == tab.route,
                onClick = {
                    navigation.navigate(tab.route) {
                        popUpTo(Tab.Explore.route) { saveState = true }
                        launchSingleTop = true
                        restoreState = true
                    }
                },
                icon = {
                    val icon = when (tab) {
                        Tab.Explore -> Icons.Filled.Explore
                        Tab.Observations -> Icons.Filled.PhotoLibrary
                        Tab.Account -> Icons.Filled.AccountCircle
                    }
                    val waiting = core.view.drafts.size
                    if (tab == Tab.Observations && waiting > 0) {
                        BadgedBox(badge = { Badge { Text("$waiting") } }) { Icon(icon, null) }
                    } else {
                        Icon(icon, null)
                    }
                },
                label = { Text(tab.label) },
            )
        }
    }
}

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
        headlineContent = { Text(occurrence.title) },
        supportingContent = {
            Column {
                occurrence.scientificName?.takeIf { it != occurrence.title }?.let {
                    Text(it, fontStyle = FontStyle.Italic)
                }
                Text(
                    listOfNotNull(occurrence.observer, Dates.display(occurrence.eventDate))
                        .joinToString(" · "),
                    style = MaterialTheme.typography.bodySmall,
                )
            }
        },
    )
}
