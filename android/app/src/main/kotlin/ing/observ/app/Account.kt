package ing.observ.app

import android.annotation.SuppressLint
import android.net.Uri
import android.webkit.CookieManager
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Logout
import androidx.compose.material.icons.automirrored.filled.OpenInNew
import androidx.compose.material.icons.filled.ArrowDropDown
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.outlined.BugReport
import androidx.compose.material.icons.outlined.CloudUpload
import androidx.compose.material.icons.outlined.GridView
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenuGroup
import androidx.compose.material3.DropdownMenuPopup
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.ListItemShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MenuDefaults
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.SelectableDropdownMenuItem
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import ing.observ.app.types.DraftStatus
import ing.observ.app.types.Event
import ing.observ.app.types.GridSize
import ing.observ.app.types.User
import ing.observ.app.types.ViewModel
import java.net.HttpURLConnection
import java.net.URL
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

private const val SESSION_COOKIE = "session"

/** Shown as a sheet from the account button on Explore. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AccountSheet(core: Core, onDismiss: () -> Unit) {
    val view = core.view
    val scope = rememberCoroutineScope()
    var handle by remember { mutableStateOf("") }
    var starting by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var authorizeUrl by remember { mutableStateOf<String?>(null) }

    fun signIn() {
        val name = handle.trim().trimStart('@')
        if (name.isEmpty() || starting) return
        starting = true
        error = null
        scope.launch {
            val result = withContext(Dispatchers.IO) { runCatching { authorizationUrl(name) } }
            starting = false
            result.onSuccess {
                // A cookie left from an earlier session would be taken for
                // the new one as soon as the web view is back on observ.ing,
                // before the callback replaces it.
                forgetSessionCookie()
                authorizeUrl = it
            }
                .onFailure { error = it.message ?: "Couldn't start the sign-in." }
        }
    }

    // Fully open, so signing out at the bottom is in view.
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
    ) {
        Column(
            Modifier.verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp)
                .padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            // Lines up with the text in the rows.
            Text(
                "Account",
                Modifier.padding(horizontal = 16.dp),
                style = MaterialTheme.typography.titleLarge,
            )
            if (!view.signedIn) {
                OutlinedTextField(
                    value = handle,
                    onValueChange = { handle = it },
                    label = { Text("Atmosphere handle") },
                    placeholder = { Text("alice.bsky.social") },
                    singleLine = true,
                    isError = error != null,
                    supportingText = {
                        Text(
                            error ?: if (view.online) {
                                "You'll approve the sign-in with your account provider."
                            } else {
                                "Signing in needs a connection. You can still record " +
                                    "observations."
                            },
                        )
                    },
                    keyboardOptions = KeyboardOptions(
                        capitalization = KeyboardCapitalization.None,
                        autoCorrectEnabled = false,
                        keyboardType = KeyboardType.Uri,
                        imeAction = ImeAction.Go,
                    ),
                    keyboardActions = KeyboardActions(onGo = { signIn() }),
                    modifier = Modifier.fillMaxWidth(),
                )
                Button(
                    onClick = ::signIn,
                    enabled = handle.isNotBlank() && !starting && view.online,
                    modifier = Modifier.fillMaxWidth(),
                ) { Text("Sign in") }
            }
            RowGroup(
                buildList {
                    if (view.signedIn) add { shapes -> ProfileRow(view.user, shapes) }
                    if (view.drafts.isNotEmpty()) add { shapes -> UploadsRow(view, shapes) }
                },
            )
            val links = LocalUriHandler.current
            RowGroup(
                listOf(
                    { shapes ->
                        GridSizeSetting(view.gridSize, shapes) {
                            core.update(Event.SetGridSize(it))
                        }
                    },
                    { shapes ->
                        SegmentedListItem(
                            onClick = { links.openUri(NEW_ISSUE_URL) },
                            shapes = shapes,
                            colors = rowColors(),
                            verticalAlignment = Alignment.CenterVertically,
                            leadingContent = { RowIcon(Icons.Outlined.BugReport) },
                            trailingContent = { Icon(Icons.AutoMirrored.Filled.OpenInNew, null) },
                            supportingContent = { Text("Opens a new issue on GitHub") },
                        ) { Text("Report a bug or idea") }
                    },
                ),
            )
            if (view.signedIn) {
                RowGroup(
                    listOf { shapes ->
                        SegmentedListItem(
                            onClick = {
                                forgetSessionCookie()
                                core.signOut()
                            },
                            shapes = shapes,
                            colors = rowColors(),
                            verticalAlignment = Alignment.CenterVertically,
                            leadingContent = { RowIcon(Icons.AutoMirrored.Filled.Logout) },
                            supportingContent = {
                                Text("Keeps observations that haven't uploaded")
                            },
                        ) { Text("Sign out") }
                    },
                )
            }
        }
    }
    authorizeUrl?.let { url ->
        SignInDialog(
            url,
            onToken = {
                authorizeUrl = null
                core.signedIn(it)
            },
            onCancel = { authorizeUrl = null },
        )
    }
}

/** Where bugs and ideas for the app are reported. */
private const val NEW_ISSUE_URL = "https://github.com/observ-ing/mobile/issues/new"

/** Rows set close together, with the group's outer corners rounded. Nothing when empty. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun RowGroup(rows: List<@Composable (ListItemShapes) -> Unit>) {
    if (rows.isEmpty()) return
    Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
        rows.forEachIndexed { index, row ->
            row(ListItemDefaults.segmentedShapes(index, rows.size))
        }
    }
}

/**
 * Brighter than the sheet in every theme. The default, `surface`, is the
 * sheet's own color in the brand's dark theme, which would hide the groups.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun rowColors() =
    ListItemDefaults.segmentedColors(containerColor = MaterialTheme.colorScheme.surfaceBright)

/** The avatar's width, which the icons are centered in so every row's text lines up. */
private val leadingWidth = 40.dp

@Composable
private fun RowIcon(icon: ImageVector) {
    Box(Modifier.width(leadingWidth), contentAlignment = Alignment.Center) { Icon(icon, null) }
}

/** Who's signed in. [user] is null until the server has answered. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun ProfileRow(user: User?, shapes: ListItemShapes) {
    // The appview sends "" for an account with no display name.
    val displayName = user?.displayName?.takeIf(String::isNotBlank)
    val name = displayName ?: user?.handle ?: "Signed in"
    SegmentedListItem(
        shapes = shapes,
        colors = rowColors(),
        verticalAlignment = Alignment.CenterVertically,
        leadingContent = {
            Avatar(name, user?.avatar, leadingWidth, MaterialTheme.typography.titleMedium)
        },
        supportingContent = displayName?.let { { Text("@${user.handle}") } },
    ) { Text(name) }
}

/** How many observations haven't uploaded, and what they're waiting for. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun UploadsRow(view: ViewModel, shapes: ListItemShapes) {
    val uploading = view.drafts.any { it.status is DraftStatus.Uploading }
    val queued = view.drafts.any { it.status is DraftStatus.Queued }
    SegmentedListItem(
        shapes = shapes,
        colors = rowColors(),
        verticalAlignment = Alignment.CenterVertically,
        leadingContent = { RowIcon(Icons.Outlined.CloudUpload) },
        supportingContent = {
            Text(
                when {
                    uploading -> "Uploading"
                    // Only ones the user hasn't uploaded, or that failed.
                    !queued -> "Kept on this device until you upload"
                    !view.online -> "Waiting for a connection"
                    !view.signedIn -> "Waiting for you to sign in"
                    else -> "Waiting to upload"
                },
            )
        },
    ) { Text("${view.drafts.size} not yet uploaded") }
}

/**
 * Explore's grid size, as a list item that opens a menu of the sizes, the
 * same kind of menu as Explore's All / Yours button. Pinching the grid
 * changes the same setting.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun GridSizeSetting(
    size: GridSize,
    shapes: ListItemShapes,
    onSelect: (GridSize) -> Unit,
) {
    var expanded by remember { mutableStateOf(false) }
    val choices = listOf(
        GridSize.AUTOMATIC,
        GridSize.SMALL,
        GridSize.MEDIUM,
        GridSize.LARGE,
        GridSize.EXTRALARGE,
    )
    val current = if (size == GridSize.AUTOMATIC) {
        val width = LocalConfiguration.current.screenWidthDp.dp
        "Automatic (${size.resolved(width).label})"
    } else {
        size.label
    }
    Box(Modifier.fillMaxWidth()) {
        SegmentedListItem(
            onClick = { expanded = true },
            shapes = shapes,
            modifier = Modifier.semantics {
                role = Role.DropdownList
                stateDescription = current
            },
            colors = rowColors(),
            verticalAlignment = Alignment.CenterVertically,
            leadingContent = { RowIcon(Icons.Outlined.GridView) },
            trailingContent = { Icon(Icons.Filled.ArrowDropDown, null) },
            supportingContent = { Text(current) },
        ) { Text("Grid size") }
        Box(Modifier.align(Alignment.BottomEnd).padding(end = 16.dp)) {
            DropdownMenuPopup(expanded, onDismissRequest = { expanded = false }) {
                DropdownMenuGroup(shapes = MenuDefaults.groupShape(0, 1)) {
                    choices.forEachIndexed { index, choice ->
                        SelectableDropdownMenuItem(
                            selected = size == choice,
                            onClick = {
                                expanded = false
                                onSelect(choice)
                            },
                            text = { Text(choice.label) },
                            shapes = MenuDefaults.itemShape(index, choices.size),
                            selectedLeadingIcon = { Icon(Icons.Filled.Check, null) },
                        )
                    }
                }
            }
        }
    }
}

/** Ask observ.ing where to send the user to approve the sign-in. */
private fun authorizationUrl(handle: String): String {
    val url = URL("$BASE_URL/oauth/login?handle=${Uri.encode(handle)}")
    val connection = url.openConnection() as HttpURLConnection
    val status = connection.responseCode
    val body = connection.responseBody()
    val json = runCatching { JSONObject(body.decodeToString()) }.getOrNull()
    if (status == 200) json?.optString("url")?.takeIf(String::isNotEmpty)?.let { return it }
    error(json?.optString("error")?.takeIf(String::isNotEmpty) ?: "Couldn't start the sign-in.")
}

private fun sessionCookie(): String? =
    CookieManager.getInstance().getCookie(BASE_URL)?.split(";")
        ?.map { it.trim().split("=", limit = 2) }
        ?.firstOrNull { it.size == 2 && it[0] == SESSION_COOKIE }?.get(1)

private fun forgetSessionCookie() {
    CookieManager.getInstance().setCookie(BASE_URL, "$SESSION_COOKIE=; Max-Age=0; Path=/")
}

/**
 * Shows the account provider's approval page. observ.ing finishes the sign-in
 * by setting a `session` cookie and redirecting to its home page; that
 * cookie's value is the token this app sends as a Bearer header.
 */
@SuppressLint("SetJavaScriptEnabled")
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SignInDialog(url: String, onToken: (String) -> Unit, onCancel: () -> Unit) {
    Dialog(onDismissRequest = onCancel, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Scaffold(
            topBar = {
                TopAppBar(
                    title = { Text("Sign in") },
                    navigationIcon = {
                        IconButton(onClick = onCancel) { Icon(Icons.Filled.Close, "Cancel") }
                    },
                )
            },
        ) { padding ->
            AndroidView(
                modifier = Modifier.padding(padding).fillMaxSize(),
                factory = { context ->
                    WebView(context).apply {
                        settings.javaScriptEnabled = true
                        settings.domStorageEnabled = true
                        var done = false
                        webViewClient = object : WebViewClient() {
                            // Once the web view is back on observ.ing, the callback has run.
                            override fun onPageStarted(
                                view: WebView, pageUrl: String, favicon: android.graphics.Bitmap?,
                            ) {
                                if (done || Uri.parse(pageUrl).host != Uri.parse(BASE_URL).host) return
                                sessionCookie()?.let {
                                    done = true
                                    view.stopLoading()
                                    onToken(it)
                                }
                            }
                        }
                        loadUrl(url)
                    }
                },
            )
        }
    }
}
