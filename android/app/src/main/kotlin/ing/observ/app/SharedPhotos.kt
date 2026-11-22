package ing.observ.app

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import androidx.core.content.edit
import androidx.core.net.toUri
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private enum class Sharing { Checking, Explaining, Asking, Saving, Done }

private const val MEDIA_LOCATION_ASKED = "mediaLocationAsked"

/**
 * Turns [shared] photos, from another app, into a new observation opened with
 * [open]. Android hides where a shared photo was taken unless the app may
 * access photo locations, so first ask for that if it would help.
 */
@Composable
fun SharedPhotos(core: Core, shared: List<Uri>, open: (String) -> Unit) {
    val activity = LocalActivity.current ?: return
    // Kept, as strings, in case the activity is recreated while the user answers.
    var pending by rememberSaveable { mutableStateOf(shared.map(Uri::toString)) }
    var step by rememberSaveable {
        mutableStateOf(if (shared.isEmpty()) Sharing.Done else Sharing.Checking)
    }
    val permission = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { step = Sharing.Saving }
    LaunchedEffect(step) {
        when (step) {
            Sharing.Checking -> {
                val hidden = withContext(Dispatchers.IO) {
                    pending.any { core.photos.locationHidden(it.toUri()) }
                }
                step = if (hidden && canAskForMediaLocation(activity)) {
                    Sharing.Explaining
                } else {
                    Sharing.Saving
                }
            }
            Sharing.Saving -> {
                val photos = withContext(Dispatchers.IO) {
                    pending.mapNotNull { core.photos.save(it.toUri()) }
                }
                pending = emptyList()
                step = Sharing.Done
                // Like photos chosen in the app: their own location, if any,
                // rather than where the device is now.
                if (photos.isNotEmpty()) open(core.newDraft(photos, useDeviceLocation = false))
            }
            else -> Unit
        }
    }
    if (step == Sharing.Explaining) {
        AlertDialog(
            onDismissRequest = { step = Sharing.Saving },
            title = { Text("Use where your photos were taken?") },
            text = {
                Text(
                    "Android hides the location of shared photos unless you allow access " +
                        "to photo locations. Android asks this as access to your photos.",
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    activity.getPreferences(Context.MODE_PRIVATE)
                        .edit { putBoolean(MEDIA_LOCATION_ASKED, true) }
                    step = Sharing.Asking
                    permission.launch(Manifest.permission.ACCESS_MEDIA_LOCATION)
                }) { Text("Continue") }
            },
            dismissButton = {
                TextButton(onClick = { step = Sharing.Saving }) { Text("Not now") }
            },
        )
    }
}

/**
 * Whether asking for photo locations can show the user a prompt. Android
 * stops showing it after the user declines twice.
 */
private fun canAskForMediaLocation(activity: Activity): Boolean {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return false
    val name = Manifest.permission.ACCESS_MEDIA_LOCATION
    if (ContextCompat.checkSelfPermission(activity, name) == PackageManager.PERMISSION_GRANTED) {
        return false
    }
    // Android only says whether to explain after a first decline, so remember
    // whether the app has asked at all.
    val asked = activity.getPreferences(Context.MODE_PRIVATE)
        .getBoolean(MEDIA_LOCATION_ASKED, false)
    return !asked || ActivityCompat.shouldShowRequestPermissionRationale(activity, name)
}
