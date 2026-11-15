package ing.observ.app

import android.annotation.SuppressLint
import android.net.Uri
import android.webkit.CookieManager
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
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

    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(Modifier.padding(bottom = 24.dp)) {
            Text(
                "Account",
                Modifier.padding(horizontal = 24.dp),
                style = MaterialTheme.typography.titleLarge,
            )
            if (view.signedIn) {
                val user = view.user
                ListItem(
                    overlineContent = { Text("Signed in as") },
                    headlineContent = { Text(user?.displayName ?: user?.handle ?: "…") },
                    supportingContent = { user?.let { Text("@${it.handle}") } },
                )
                OutlinedButton(
                    onClick = {
                        forgetSessionCookie()
                        core.signOut()
                    },
                    modifier = Modifier.padding(16.dp),
                ) { Text("Sign out") }
                Text(
                    "Observations on this device that haven't uploaded are kept.",
                    Modifier.padding(horizontal = 16.dp),
                    style = MaterialTheme.typography.bodySmall,
                )
            } else {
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
                                "Signing in needs a connection. You can still record observations."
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
                    modifier = Modifier.fillMaxWidth().padding(16.dp),
                )
                Button(
                    onClick = ::signIn,
                    enabled = handle.isNotBlank() && !starting && view.online,
                    modifier = Modifier.padding(horizontal = 16.dp),
                ) { Text("Sign in") }
            }
            ListItem(
                overlineContent = { Text("Connection") },
                headlineContent = { Text(if (view.online) "Online" else "Offline") },
            )
            ListItem(
                overlineContent = { Text("Not yet uploaded") },
                headlineContent = { Text("${view.drafts.size}") },
            )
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
