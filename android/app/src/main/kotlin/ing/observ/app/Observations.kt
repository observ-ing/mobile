package ing.observ.app

import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.core.animate
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyItemScope
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Spa
import androidx.compose.material.icons.filled.Event
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.AddAPhoto
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Undo
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.MyLocation
import androidx.compose.material.icons.filled.PhotoCamera
import androidx.compose.material.icons.filled.PhotoLibrary
import androidx.compose.material.icons.filled.Place
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Upload
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ElevatedButton
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.Switch
import androidx.compose.material3.ListItemColors
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.material3.TimePicker
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import androidx.core.content.FileProvider
import androidx.navigation.NavHostController
import androidx.photopicker.activity.PickMultipleVisualMedia
import androidx.photopicker.activity.PickVisualMedia
import androidx.photopicker.activity.PickVisualMediaRequest
import coil3.compose.AsyncImage
import ing.observ.app.types.DraftStatus
import ing.observ.app.types.DraftView
import ing.observ.app.types.Event
import ing.observ.app.types.Fix
import ing.observ.app.types.NewPhoto
import ing.observ.app.types.Photo
import ing.observ.app.types.TaxonPick
import java.io.File
import java.time.Instant
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.maplibre.android.annotations.Polygon
import org.maplibre.android.camera.CameraUpdateFactory
import org.maplibre.android.geometry.LatLng
import org.maplibre.android.maps.MapLibreMap

/**
 * The system camera and photo picker. [onPhotos] gets the photos once they
 * are saved in the photo store; `fromCamera` says which of the two it was.
 */
class PhotoSources(val takePhoto: () -> Unit, val choosePhotos: () -> Unit)

@Composable
fun rememberPhotoSources(core: Core, onPhotos: (List<NewPhoto>, fromCamera: Boolean) -> Unit): PhotoSources {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    // The camera file's path is saved with the screen: the system can
    // recreate the activity, or end the app's process, while the camera is
    // open, and the result still has to find the photo.
    var pending by rememberSaveable { mutableStateOf<String?>(null) }
    fun save(uris: List<Uri>, fromCamera: Boolean, done: () -> Unit = {}) {
        scope.launch {
            val photos = withContext(Dispatchers.IO) { uris.mapNotNull(core.photos::save) }
            done()
            if (photos.isNotEmpty()) onPhotos(photos, fromCamera)
        }
    }
    val camera = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { taken ->
        val file = pending?.let(::File) ?: return@rememberLauncherForActivityResult
        pending = null
        if (taken) save(listOf(Uri.fromFile(file)), true) { file.delete() } else file.delete()
    }
    val picker = rememberLauncherForActivityResult(
        PickMultipleVisualMedia(10),
    ) { uris -> save(uris, false) }
    return PhotoSources(
        takePhoto = {
            val file = core.photos.cameraFile().also { pending = it.path }
            camera.launch(FileProvider.getUriForFile(context, "${context.packageName}.files", file))
        },
        choosePhotos = {
            // The picker strips photo location metadata unless the app asks
            // for it, and the user allows it when the picker asks.
            picker.launch(
                PickVisualMediaRequest.Builder()
                    .setMediaType(PickVisualMedia.ImageOnly)
                    .setLocationMetadataAccessRequested(true)
                    .build(),
            )
        },
    )
}

/**
 * Observations on this device that haven't uploaded yet, shown as a sheet
 * over Explore. Closes itself once the last one is gone.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun QueueSheet(core: Core, navigation: NavHostController, onDismiss: () -> Unit) {
    val view = core.view
    LaunchedEffect(view.drafts.isEmpty()) { if (view.drafts.isEmpty()) onDismiss() }
    // Ones that upload on their own, and ones that wait for the user.
    val (willUpload, saved) = view.drafts.partition {
        it.status is DraftStatus.Queued || it.status is DraftStatus.Uploading
    }
    val canUploadSaved = saved.any { it.status is DraftStatus.Editing && it.canSubmit }
    // Fully open, so the section actions at the bottom are in view.
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
    ) {
        Text(
            "Upload queue",
            Modifier.padding(horizontal = 24.dp).padding(bottom = 8.dp),
            style = MaterialTheme.typography.titleLarge,
        )
        LazyColumn(
            Modifier.weight(1f, fill = false),
            contentPadding = PaddingValues(bottom = 24.dp),
        ) {
            fun section(
                title: String,
                drafts: List<DraftView>,
                footer: String,
                action: (@Composable () -> Unit)?,
            ) {
                item(key = title) {
                    Text(
                        title,
                        Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
                        style = MaterialTheme.typography.titleSmall,
                        color = MaterialTheme.colorScheme.primary,
                    )
                }
                items(drafts, key = { it.id }) { draft ->
                    DraftItem(
                        core, draft,
                        Modifier.clickable {
                            onDismiss()
                            navigation.openDraft(draft.id)
                        },
                    )
                }
                item(key = "$title footer") {
                    Text(
                        footer,
                        Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                if (action != null) {
                    item(key = "$title action") {
                        Box(
                            Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 8.dp),
                            contentAlignment = Alignment.CenterEnd,
                        ) { action() }
                    }
                }
            }
            if (willUpload.isNotEmpty()) {
                section(
                    "Will upload",
                    willUpload,
                    when {
                        !view.online -> "These will upload when you're back online."
                        !view.signedIn -> "These will upload after you sign in."
                        else -> "Uploading ${willUpload.size}."
                    },
                    // Uploads start on their own; this retries when none is under way.
                    if (
                        view.online && view.signedIn &&
                            willUpload.none { it.status is DraftStatus.Uploading }
                    ) {
                        {
                            OutlinedButton(onClick = { core.update(Event.SyncNow) }) {
                                Icon(Icons.Filled.Refresh, null)
                                Text("Try uploading now", Modifier.padding(start = 8.dp))
                            }
                        }
                    } else {
                        null
                    },
                )
            }
            if (saved.isNotEmpty()) {
                section(
                    "Saved",
                    saved,
                    "These stay on this device until you upload them.",
                    if (canUploadSaved) {
                        {
                            Button(onClick = { core.update(Event.SubmitSaved) }) {
                                Icon(Icons.Filled.Upload, null)
                                Text("Upload all", Modifier.padding(start = 8.dp))
                            }
                        }
                    } else {
                        null
                    },
                )
            }
        }
    }
}

@Composable
private fun DraftItem(
    core: Core,
    draft: DraftView,
    modifier: Modifier,
    colors: ListItemColors = ListItemDefaults.colors(),
) {
    val status = draft.status
    ListItem(
        modifier = modifier,
        colors = colors,
        // Square, since the rows' color differs from the drafts sheet's:
        // rounded corners would leave notches of the sheet where rows meet.
        shapes = ListItemDefaults.shapes(shape = RectangleShape),
        leadingContent = {
            Thumbnail(draft.photos.firstOrNull()?.let(core::image))
        },
        supportingContent = {
            Column {
                Dates.display(draft.eventDate)?.let { Text(it) }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    if (status is DraftStatus.Uploading) {
                        CircularProgressIndicator(
                            Modifier.padding(end = 6.dp).size(12.dp),
                            strokeWidth = 2.dp,
                        )
                    }
                    Text(
                        when (status) {
                            is DraftStatus.Editing ->
                                if (draft.isEdit) "Changes not uploaded" else "Not uploaded"
                            is DraftStatus.Queued ->
                                if (draft.deleting) "Waiting to delete" else "Waiting to upload"
                            is DraftStatus.Uploading ->
                                if (draft.deleting) "Deleting" else "Uploading"
                            is DraftStatus.Failed -> status.value
                        },
                        color = if (status is DraftStatus.Failed) {
                            MaterialTheme.colorScheme.error
                        } else {
                            Color.Unspecified
                        },
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
            }
        },
    ) {
        DraftTaxonName(draft)
    }
}

/** The draft's taxon by its common name, else its scientific name, else "Unknown". */
@Composable
private fun DraftTaxonName(draft: DraftView) {
    val taxon = draft.taxon
    val common = taxon?.commonName
    when {
        common != null -> Text(common)
        taxon != null -> TaxonName(draft.taxonNameParts)
        else -> Text("Unknown")
    }
}

private class LastSeen<T>(var value: T)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DraftScreen(
    core: Core,
    navigation: NavHostController,
    id: String,
    isNew: Boolean = false,
) {
    val current = core.view.drafts.firstOrNull { it.id == id }
    if (current == null) {
        // Uploaded or deleted while this screen was open.
        LaunchedEffect(Unit) { navigation.closeDraft() }
    }
    // Once the draft is gone, as when it's discarded, the screen still shows
    // it while closing, so a new observation can shrink back into the add
    // button rather than vanish. Plain, not state: keeping it needn't
    // recompose anything.
    val last = remember { LastSeen(current) }
    if (current != null) last.value = current
    val draft = current ?: last.value ?: return
    if (draft.deleting) {
        DeletionScreen(core, navigation, draft)
        return
    }
    val uploading = draft.status is DraftStatus.Uploading
    var remarks by remember { mutableStateOf(draft.remarks) }
    var showMenu by remember { mutableStateOf(false) }
    // The photo open full screen, by its place among all the draft's photos.
    var viewingPhoto by rememberSaveable { mutableStateOf<Int?>(null) }
    var pickDate by remember { mutableStateOf(false) }
    var pickTime by remember { mutableStateOf(false) }
    var confirmDiscard by remember { mutableStateOf(false) }
    var confirmDelete by remember { mutableStateOf(false) }
    var confirmReset by remember { mutableStateOf(false) }
    var confirmDeleteOccurrence by remember { mutableStateOf(false) }
    // Set once Upload was tapped without a location, to point at it.
    var locationWanted by remember { mutableStateOf(false) }
    val snackbars = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    fun discard() {
        core.update(Event.DiscardChanges(id))
        navigation.closeDraft()
    }
    // Only Save and Upload keep what was changed here, so leaving any other
    // way discards it, back to the last save, or the whole draft if it was
    // never saved. Ask first unless there is nothing to lose.
    fun leave() {
        if (draft.hasUnsavedChanges) confirmDiscard = true else discard()
    }
    // Upload stays available without a location, so tapping it can say
    // what's missing rather than leaving the button to look broken.
    fun upload() {
        if (draft.canSubmit) {
            core.update(Event.SubmitDraft(id))
            navigation.popBackStack()
        } else {
            locationWanted = true
            scope.launch { snackbars.showSnackbar("Add a location to upload this observation.") }
        }
    }
    BackHandler { leave() }
    val sources = rememberPhotoSources(core) { photos, _ -> core.update(Event.AddPhotos(id, photos)) }
    val observed = (Dates.parse(draft.eventDate) ?: OffsetDateTime.now())
        .atZoneSameInstant(ZoneId.systemDefault())
    fun setObserved(moment: java.time.ZonedDateTime) = core.update(
        Event.SetEventDate(id, moment.toOffsetDateTime().format(DateTimeFormatter.ISO_OFFSET_DATE_TIME)),
    )
    // A new observation is a full-screen dialog, whose close already
    // deletes it; an edit, or a draft saved before, is a screen.
    val isNewDialog = isNew && !draft.isEdit
    val scrolling = TopAppBarDefaults.pinnedScrollBehavior()
    Scaffold(
        Modifier
            .then(if (isNewDialog) Modifier.newObservationEditorBounds() else Modifier)
            .nestedScroll(scrolling.nestedScrollConnection),
        containerColor = Sections.background,
        snackbarHost = { SnackbarHost(snackbars) },
        topBar = {
            TopAppBar(
                colors = Sections.appBarColors(),
                scrollBehavior = scrolling,
                title = { Text(if (draft.isEdit) "Edit observation" else "New observation") },
                navigationIcon = {
                    IconButton(onClick = { leave() }) {
                        if (isNewDialog) {
                            Icon(Icons.Filled.Close, "Close")
                        } else {
                            Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back")
                        }
                    }
                },
                actions = {
                    // Up here, away from Save and Upload, where it's harder
                    // to tap by accident. A new observation's close does the
                    // same, so it has none.
                    if (!isNewDialog) {
                        IconButton(
                            onClick = {
                                if (draft.isEdit) {
                                    confirmDeleteOccurrence = true
                                } else {
                                    confirmDelete = true
                                }
                            },
                            enabled = !uploading,
                        ) {
                            Icon(
                                Icons.Filled.Delete,
                                if (draft.isEdit) "Delete" else "Delete draft",
                            )
                        }
                    }
                },
            )
        },
    ) { padding ->
        // Rows in a card sit on the card's color rather than their own.
        val rowColors = ListItemDefaults.colors(containerColor = Color.Transparent)
        // Above the keyboard while it's open, so Save and Upload stay within
        // reach while typing notes. The scaffold's padding already covers
        // the navigation bar, which the keyboard's inset includes too.
        Column(
            Modifier.padding(padding).consumeWindowInsets(padding).imePadding().fillMaxSize(),
        ) {
            // The fields scroll above the buttons rather than under them, so
            // the buttons never cover the notes being typed.
            Column(
                Modifier.weight(1f).verticalScroll(rememberScrollState())
                    .padding(top = 16.dp, bottom = 16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                SectionCard {
                    val photoStrip = rememberLazyListState()
                    fun movePhoto(photo: Photo, to: Int) {
                        // A list keeps its first item in view, even as it moves
                        // away, so the strip would scroll after a photo moved
                        // from or to the start.
                        val first = photoStrip.firstVisibleItemIndex
                        val scrolled = photoStrip.firstVisibleItemScrollOffset
                        core.update(Event.MovePhoto(id, photo, to.toUInt()))
                        photoStrip.requestScrollToItem(first, scrolled)
                    }
                    // The draft's photos as they are now, which each move
                    // changes before the strip recomposes.
                    val photoDrag = rememberPhotoDrag(
                        { core.view.drafts.firstOrNull { it.id == id }?.photos.orEmpty() },
                        ::movePhoto,
                    )
                    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
                    val photoUrls = draft.photos.map {
                        when (it) {
                            is Photo.Local -> Uri.fromFile(core.photos.file(it.value)).toString()
                            is Photo.Remote -> it.value.url
                        }
                    }
                    fun description(index: Int) = "Photo ${index + 1} of ${photoUrls.size}"
                    LazyRow(
                        state = photoStrip,
                        contentPadding = PaddingValues(16.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        // Those from the server move among those added here,
                        // as an edit can put them in any order.
                        itemsIndexed(
                            draft.photos,
                            key = { _, photo -> photo.key },
                        ) { index, photo ->
                            fun move(to: Int) = movePhoto(photo, to)
                            // The strip runs right to left in a language
                            // that does, so left is later there.
                            val left = if (rtl) index + 1 else index - 1
                            val right = if (rtl) index - 1 else index + 1
                            RemovablePhoto(
                                core.image(photo),
                                description(index),
                                // Neither this nor removing it, for a long
                                // press that picked it up and let go without
                                // moving, which reaches the taps too.
                                onView = { if (photoDrag.dragged == null) viewingPhoto = index },
                                modifier = Modifier.reorderable(
                                    this, photo, photoDrag, enabled = !uploading,
                                ),
                                actions = listOfNotNull(
                                    CustomAccessibilityAction("Move left") {
                                        move(left)
                                        true
                                    }.takeIf { left in draft.photos.indices && !uploading },
                                    CustomAccessibilityAction("Move right") {
                                        move(right)
                                        true
                                    }.takeIf { right in draft.photos.indices && !uploading },
                                ),
                            ) {
                                if (photoDrag.dragged == null) {
                                    core.update(
                                        when (photo) {
                                            is Photo.Local -> Event.RemovePhoto(id, photo.value)
                                            is Photo.Remote ->
                                                Event.RemoveRetainedImage(id, photo.value.cid)
                                        },
                                    )
                                }
                            }
                        }
                        item {
                            Box {
                                // Shaped like the photos it sits beside.
                                Surface(
                                    onClick = { showMenu = true },
                                    enabled = !uploading,
                                    shape = RoundedCornerShape(8.dp),
                                    color = MaterialTheme.colorScheme.secondaryContainer,
                                    modifier = Modifier.size(88.dp),
                                ) {
                                    Column(
                                        horizontalAlignment = Alignment.CenterHorizontally,
                                        verticalArrangement = Arrangement.Center,
                                    ) {
                                        Icon(Icons.Filled.AddAPhoto, null)
                                        Text(
                                            "Add photo",
                                            Modifier.padding(top = 4.dp),
                                            style = MaterialTheme.typography.labelMedium,
                                        )
                                    }
                                }
                                DropdownMenu(showMenu, onDismissRequest = { showMenu = false }) {
                                    DropdownMenuItem(
                                        text = { Text("Take photo") },
                                        leadingIcon = { Icon(Icons.Filled.PhotoCamera, null) },
                                        onClick = {
                                            showMenu = false
                                            sources.takePhoto()
                                        },
                                    )
                                    DropdownMenuItem(
                                        text = { Text("Choose photos") },
                                        leadingIcon = { Icon(Icons.Filled.PhotoLibrary, null) },
                                        onClick = {
                                            showMenu = false
                                            sources.choosePhotos()
                                        },
                                    )
                                }
                            }
                        }
                    }
                    viewingPhoto?.takeIf { photoUrls.isNotEmpty() }?.let { page ->
                        PhotoViewer(photoUrls, page.coerceAtMost(photoUrls.lastIndex)) {
                            viewingPhoto = null
                        }
                    }
                }
                SectionCard {
                    ListItem(
                        leadingContent = { Icon(Icons.Outlined.Spa, null) },
                        overlineContent = { Text("Species") },
                        // None rather than an empty one, which the row would
                        // make room for.
                        supportingContent = draft.taxon?.takeIf { it.commonName != null }
                            ?.let { { TaxonName(draft.taxonNameParts) } },
                        colors = rowColors,
                        modifier = Modifier.clickable(!uploading) {
                            navigation.navigate("draft/$id/taxon")
                        },
                    ) {
                        DraftTaxonName(draft)
                    }
                    ListItem(
                        leadingContent = { Icon(Icons.Filled.Event, null) },
                        overlineContent = { Text("Observed") },
                        colors = rowColors,
                        modifier = Modifier.clickable(!uploading) { pickDate = true },
                    ) { Text(Dates.display(draft.eventDate) ?: "Not set") }
                }
                val latitude = draft.latitude
                val longitude = draft.longitude
                SectionCard {
                    ListItem(
                        leadingContent = { Icon(Icons.Filled.Place, null) },
                        overlineContent = { Text("Location") },
                        // None rather than an empty one, which the row would
                        // make room for.
                        supportingContent = if (
                            draft.uncertaintyMeters == null && draft.canSubmit
                        ) {
                            null
                        } else {
                            {
                                draft.uncertaintyMeters?.let { Text(Accuracy.display(it)) }
                                if (!draft.canSubmit) {
                                    Text(
                                        "Needed before this can be uploaded.",
                                        color = if (locationWanted) {
                                            MaterialTheme.colorScheme.error
                                        } else {
                                            Color.Unspecified
                                        },
                                    )
                                }
                            }
                        },
                        trailingContent = {
                            IconButton(
                                onClick = { core.update(Event.UseDeviceLocation(id)) },
                                enabled = !draft.locating && !uploading,
                            ) {
                                if (draft.locating) {
                                    CircularProgressIndicator(
                                        Modifier.size(24.dp).semantics {
                                            contentDescription = "Finding current location"
                                        },
                                        strokeWidth = 2.dp,
                                    )
                                } else {
                                    Icon(Icons.Filled.MyLocation, "Use current location")
                                }
                            }
                        },
                        colors = rowColors,
                        modifier = Modifier.clickable(!uploading) {
                            navigation.navigate("draft/$id/location")
                        },
                    ) {
                        Text(
                            if (latitude != null && longitude != null) {
                                "%.5f, %.5f".format(latitude, longitude)
                            } else {
                                "None"
                            },
                        )
                    }
                }
                SectionCard {
                    // The card is the field's boundary, so the field draws no
                    // container or underline of its own.
                    TextField(
                        value = remarks,
                        onValueChange = {
                            remarks = it
                            core.update(Event.SetRemarks(id, it))
                        },
                        label = { Text("Notes") },
                        // Sentences, as on iOS, where it's the default.
                        keyboardOptions = KeyboardOptions(
                            capitalization = KeyboardCapitalization.Sentences,
                        ),
                        minLines = 3,
                        enabled = !uploading,
                        colors = TextFieldDefaults.colors(
                            focusedContainerColor = Color.Transparent,
                            unfocusedContainerColor = Color.Transparent,
                            disabledContainerColor = Color.Transparent,
                            focusedIndicatorColor = Color.Transparent,
                            unfocusedIndicatorColor = Color.Transparent,
                            disabledIndicatorColor = Color.Transparent,
                        ),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                if (draft.offersCrosspost) {
                    SectionCard {
                        ListItem(
                            trailingContent = {
                                Switch(checked = draft.crosspost, onCheckedChange = null)
                            },
                            colors = rowColors,
                            modifier = Modifier.toggleable(
                                value = draft.crosspost,
                                enabled = !uploading,
                                role = Role.Switch,
                                onValueChange = { core.update(Event.SetCrosspost(id, it)) },
                            ),
                        ) { Text("Also post to iNaturalist") }
                    }
                }
                (draft.status as? DraftStatus.Failed)?.let {
                    SectionCard(Modifier.padding(16.dp)) {
                        Text(it.value, color = MaterialTheme.colorScheme.error)
                    }
                }
            }
            // Save, Upload, and Discard where it applies act on the whole
            // observation, so they stay at the bottom, within reach, rather
            // than end the fields. Like Explore's floating buttons, each
            // casts the FAB's shadow and stands 48 dp tall.
            val floating = 6.dp
            val height = Modifier.height(48.dp)
            // Expressive's padding for buttons, narrower than the default,
            // so all three fit across a phone.
            val padding = PaddingValues(horizontal = 16.dp)
            Row(
                Modifier.align(Alignment.End).padding(16.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                // Leaving already discards what changed here. Reset goes
                // further, back to the observation as uploaded.
                if (draft.isEdit) {
                    ElevatedButton(
                        onClick = { confirmReset = true },
                        enabled = !uploading && draft.hasChanges,
                        modifier = height,
                        contentPadding = padding,
                        elevation = ButtonDefaults.elevatedButtonElevation(
                            defaultElevation = floating,
                            focusedElevation = floating,
                            hoveredElevation = floating,
                        ),
                    ) {
                        Icon(
                            Icons.AutoMirrored.Filled.Undo,
                            null,
                            Modifier.size(ButtonDefaults.IconSize),
                        )
                        // Short, so Save keeps its label beside it.
                        Text("Reset", Modifier.padding(start = ButtonDefaults.IconSpacing))
                    }
                }
                FilledTonalButton(
                    onClick = { upload() },
                    enabled = !uploading,
                    modifier = height,
                    contentPadding = padding,
                    elevation = ButtonDefaults.filledTonalButtonElevation(
                        defaultElevation = floating,
                        focusedElevation = floating,
                        hoveredElevation = floating,
                    ),
                ) {
                    Icon(Icons.Filled.Upload, null, Modifier.size(ButtonDefaults.IconSize))
                    Text("Upload", Modifier.padding(start = ButtonDefaults.IconSpacing))
                }
                // Every change is already kept on the device; saving marks
                // what leaving without saving goes back to. It's the usual
                // way out, so it's the one filled button, nearest the edge.
                Button(
                    onClick = {
                        core.update(Event.SaveDraft(id))
                        navigation.popBackStack()
                    },
                    enabled = !uploading,
                    modifier = height,
                    contentPadding = padding,
                    elevation = ButtonDefaults.buttonElevation(
                        defaultElevation = floating,
                        focusedElevation = floating,
                        hoveredElevation = floating,
                    ),
                ) {
                    Icon(Icons.Filled.Check, null, Modifier.size(ButtonDefaults.IconSize))
                    Text("Save", Modifier.padding(start = ButtonDefaults.IconSpacing))
                }
            }
        }
    }
    if (pickDate) {
        val state = rememberDatePickerState(
            observed.toLocalDate().atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli(),
        )
        DatePickerDialog(
            onDismissRequest = { pickDate = false },
            confirmButton = {
                TextButton(onClick = {
                    state.selectedDateMillis?.let { millis ->
                        val day = Instant.ofEpochMilli(millis).atZone(ZoneOffset.UTC).toLocalDate()
                        setObserved(observed.with(day))
                    }
                    pickDate = false
                    pickTime = true
                }) { Text("Next") }
            },
            dismissButton = { TextButton(onClick = { pickDate = false }) { Text("Cancel") } },
        ) { DatePicker(state) }
    }
    if (pickTime) {
        val state = rememberTimePickerState(observed.hour, observed.minute)
        AlertDialog(
            onDismissRequest = { pickTime = false },
            confirmButton = {
                TextButton(onClick = {
                    setObserved(observed.withHour(state.hour).withMinute(state.minute))
                    pickTime = false
                }) { Text("OK") }
            },
            dismissButton = { TextButton(onClick = { pickTime = false }) { Text("Cancel") } },
            text = { TimePicker(state) },
        )
    }
    if (confirmDiscard) {
        // A new observation never saved goes entirely.
        val deletes = !draft.isEdit && !draft.saved
        AlertDialog(
            onDismissRequest = { confirmDiscard = false },
            title = {
                Text(if (deletes) "Delete this draft and its photos?" else "Discard your changes?")
            },
            text = if (draft.saved) {
                { Text("Changes made since you last saved are discarded.") }
            } else {
                null
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmDiscard = false
                        discard()
                    },
                    // Discarding changes loses nothing on the server.
                    colors = if (deletes) {
                        ButtonDefaults.textButtonColors(
                            contentColor = MaterialTheme.colorScheme.error,
                        )
                    } else {
                        ButtonDefaults.textButtonColors()
                    },
                ) { Text(if (deletes) "Delete" else "Discard") }
            },
            dismissButton = { TextButton(onClick = { confirmDiscard = false }) { Text("Cancel") } },
        )
    }
    if (confirmDelete) {
        AlertDialog(
            onDismissRequest = { confirmDelete = false },
            title = { Text("Delete this draft and its photos?") },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmDelete = false
                        core.update(Event.DeleteDraft(id))
                    },
                    colors = ButtonDefaults.textButtonColors(
                        contentColor = MaterialTheme.colorScheme.error,
                    ),
                ) { Text("Delete") }
            },
            dismissButton = { TextButton(onClick = { confirmDelete = false }) { Text("Cancel") } },
        )
    }
    if (confirmReset) {
        AlertDialog(
            onDismissRequest = { confirmReset = false },
            title = { Text("Reset to the uploaded version?") },
            text = {
                Text(
                    "Every change to this observation that hasn't been uploaded is " +
                        "discarded, including changes you saved.",
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmReset = false
                        // The screen closes itself once the draft is gone.
                        core.update(Event.DeleteDraft(id))
                    },
                ) { Text("Reset") }
            },
            dismissButton = { TextButton(onClick = { confirmReset = false }) { Text("Cancel") } },
        )
    }
    if (confirmDeleteOccurrence) {
        AlertDialog(
            onDismissRequest = { confirmDeleteOccurrence = false },
            title = { Text("Delete this observation from observ.ing?") },
            text = {
                Text(
                    "Changes made here are discarded. If you're offline, it's deleted " +
                        "once you're back online.",
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmDeleteOccurrence = false
                        core.update(Event.DeleteOccurrence(id))
                        navigation.popBackStack()
                    },
                    colors = ButtonDefaults.textButtonColors(
                        contentColor = MaterialTheme.colorScheme.error,
                    ),
                ) { Text("Delete") }
            },
            dismissButton = {
                TextButton(onClick = { confirmDeleteOccurrence = false }) { Text("Cancel") }
            },
        )
    }
}

/**
 * A deletion waiting in the queue: which observation it deletes, how it's
 * going, and a way to keep the observation after all.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DeletionScreen(core: Core, navigation: NavHostController, draft: DraftView) {
    val uploading = draft.status is DraftStatus.Uploading
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("Delete observation") },
                navigationIcon = {
                    IconButton(onClick = { navigation.popBackStack() }) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back")
                    }
                },
            )
        },
    ) { padding ->
        Column(
            Modifier.padding(padding).padding(vertical = 16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            SectionCard {
                DraftItem(
                    core, draft,
                    Modifier,
                    ListItemDefaults.colors(containerColor = Color.Transparent),
                )
            }
            if (draft.status !is DraftStatus.Failed) {
                Text(
                    "This observation will be deleted from observ.ing.",
                    Modifier.padding(horizontal = 16.dp),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Row(
                Modifier.fillMaxWidth().padding(horizontal = 16.dp),
                Arrangement.spacedBy(8.dp, Alignment.End),
            ) {
                TextButton(
                    enabled = !uploading,
                    onClick = {
                        core.update(Event.DeleteDraft(draft.id))
                        navigation.popBackStack()
                    },
                ) { Text("Keep observation") }
                if (draft.status is DraftStatus.Failed) {
                    Button(onClick = { core.update(Event.SubmitDraft(draft.id)) }) {
                        Icon(Icons.Filled.Refresh, null)
                        Text("Try deleting again", Modifier.padding(start = 8.dp))
                    }
                }
            }
        }
    }
}

/** What [Thumbnail] loads for [photo]: its file on the device, or its URL on the server. */
private fun Core.image(photo: Photo): Any = when (photo) {
    is Photo.Local -> photos.file(photo.value)
    is Photo.Remote -> photo.value.url
}

/** Tells a draft's photos apart in a list: a file by its path, the server's by blob CID. */
private val Photo.key: String
    get() = when (this) {
        is Photo.Local -> "local:$value"
        is Photo.Remote -> "remote:${value.cid}"
    }

/** A photo in the editor, opening full screen when tapped, with its remove button. */
@Composable
private fun RemovablePhoto(
    model: Any,
    description: String,
    onView: () -> Unit,
    modifier: Modifier = Modifier,
    actions: List<CustomAccessibilityAction> = emptyList(),
    onRemove: () -> Unit,
) {
    Box(modifier) {
        Box(
            Modifier
                .clip(RoundedCornerShape(8.dp))
                .clickable(onClickLabel = "View full screen", onClick = onView)
                .semantics {
                    contentDescription = description
                    customActions = actions
                },
        ) {
            Thumbnail(model, 88.dp)
        }
        // A full-size target, with a dark backing so the icon shows on any
        // photo. Nudged toward the corner, since in the corner itself the
        // target reaches the photo's middle, where a tap to view it lands.
        IconButton(
            onClick = onRemove,
            Modifier.align(Alignment.TopEnd).offset(8.dp, (-8).dp),
        ) {
            Icon(
                Icons.Filled.Close,
                "Remove photo",
                Modifier.background(Color.Black.copy(alpha = 0.6f), CircleShape)
                    .padding(4.dp).size(16.dp),
                tint = Color.White,
            )
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TaxonScreen(core: Core, navigation: NavHostController, draftId: String) {
    var query by remember { mutableStateOf("") }
    val focus = remember { FocusRequester() }
    DisposableEffect(Unit) { onDispose { core.update(Event.SearchTaxa("")) } }
    // Picking a species means typing its name, so start there.
    LaunchedEffect(Unit) { focus.requestFocus() }
    Scaffold(
        topBar = {
            TopAppBar(
                title = {
                    OutlinedTextField(
                        value = query,
                        onValueChange = {
                            query = it
                            core.update(Event.SearchTaxa(it))
                        },
                        placeholder = { Text("Species name") },
                        singleLine = true,
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(end = 16.dp)
                            .focusRequester(focus),
                    )
                },
                navigationIcon = {
                    IconButton(onClick = { navigation.popBackStack() }) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back")
                    }
                },
            )
        },
    ) { padding ->
        LazyColumn(Modifier.padding(padding).fillMaxSize()) {
            if (!core.view.online) {
                item {
                    Text(
                        "Searching for species needs a connection. You can add it later.",
                        Modifier.padding(16.dp),
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            // Different taxa can share a scientific name, so the whole
            // record identifies a result. Keys must be Bundle-friendly,
            // so use the data class's string form, which covers every field.
            items(core.view.taxonResults, key = { it.taxon.toString() }) { result ->
                val taxon = result.taxon
                ListItem(
                    leadingContent = { TaxonThumbnail(taxon) },
                    supportingContent = {
                        Text(
                            if (taxon.commonName == null) AnnotatedString(taxon.rank)
                            else buildAnnotatedString {
                                append(result.nameParts.styled())
                                append(" · ${taxon.rank}")
                            },
                        )
                    },
                    modifier = Modifier.clickable {
                        core.update(Event.SetTaxon(draftId, taxon))
                        navigation.popBackStack()
                    },
                ) {
                    taxon.commonName?.let { Text(it) } ?: TaxonName(result.nameParts)
                }
            }
            item {
                ListItem(
                    supportingContent = { Text("Leave the species for later") },
                    modifier = Modifier.clickable {
                        core.update(Event.SetTaxon(draftId, null))
                        navigation.popBackStack()
                    },
                ) { Text("Unknown") }
            }
        }
    }
}

/**
 * A taxon's photo from the search, cropped square. The square stays tinted
 * while it loads or when there is no photo, so the names in a list line up.
 */
@Composable
fun TaxonThumbnail(taxon: TaxonPick) {
    val shape = RoundedCornerShape(4.dp)
    Box(
        Modifier.size(40.dp)
            .clip(shape)
            .background(MaterialTheme.colorScheme.surfaceVariant, shape)
    ) {
        taxon.photoUrl?.let {
            AsyncImage(
                model = it,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        }
    }
}

/** Pick a location by moving the map under a fixed pin. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LocationScreen(core: Core, navigation: NavHostController, draftId: String) {
    val draft = core.view.drafts.firstOrNull { it.id == draftId }
    // Saved so a recreated map keeps the camera the user moved it to.
    var center by rememberSaveable { mutableStateOf<LatLng?>(null) }
    // A draft with no location opens on the whole world, and its center
    // is no answer until the user has moved the map.
    var moved by rememberSaveable { mutableStateOf(false) }
    // The device's position, found with the locate button, which stands
    // with its accuracy until the user moves the map.
    var located by remember { mutableStateOf<Fix?>(null) }
    val context = LocalContext.current
    val shownMap = remember { arrayOfNulls<MapLibreMap>(1) }
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("Location") },
                navigationIcon = {
                    IconButton(onClick = { navigation.popBackStack() }) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back")
                    }
                },
                actions = {
                    TextButton(
                        enabled = center != null || located != null,
                        onClick = {
                            val fix = located
                            if (fix != null) {
                                core.update(
                                    Event.SetLocation(
                                        draftId, fix.latitude, fix.longitude, fix.accuracyMeters,
                                    ),
                                )
                            } else {
                                // Unmoved, the location and its accuracy stand.
                                center?.takeIf { moved }?.let {
                                    core.update(
                                        Event.SetLocation(draftId, it.latitude, it.longitude, null),
                                    )
                                }
                            }
                            navigation.popBackStack()
                        },
                    ) { Text("Done") }
                },
            )
        },
    ) { padding ->
        val circleColor = MaterialTheme.colorScheme.primary.toArgb()
        // The accuracy of the location as it was, which no longer applies
        // once the user moves the map.
        val shownAccuracy = remember { arrayOfNulls<Polygon>(1) }
        Box(Modifier.padding(padding).fillMaxSize()) {
            MapLibreView(
                Modifier.fillMaxSize(),
                onReady = { map ->
                    shownMap[0] = map
                    map.showDeviceLocation(context)
                    val latitude = draft?.latitude
                    val longitude = draft?.longitude
                    if (latitude != null && longitude != null) {
                        val position = LatLng(latitude, longitude)
                        if (center == null) map.frame(position, draft.uncertaintyMeters, 14.0)
                        if (!moved) {
                            draft.uncertaintyMeters?.let {
                                shownAccuracy[0] = map.addAccuracyCircle(position, it, circleColor)
                            }
                        }
                    }
                    map.addOnCameraMoveStartedListener { reason ->
                        if (reason == MapLibreMap.OnCameraMoveStartedListener.REASON_API_GESTURE) {
                            moved = true
                            located = null
                            shownAccuracy[0]?.let(map::removeAnnotation)
                            shownAccuracy[0] = null
                        }
                    }
                    map.addOnCameraIdleListener {
                        if (moved || draft?.latitude != null) center = map.cameraPosition.target
                    }
                },
            )
            Icon(
                Icons.Filled.Place, null,
                Modifier.align(Alignment.Center).size(48.dp).padding(bottom = 24.dp),
                tint = MaterialTheme.colorScheme.error,
            )
            Column(Modifier.align(Alignment.BottomEnd), horizontalAlignment = Alignment.End) {
                LocateButton(core, Modifier.padding(end = 16.dp, bottom = 8.dp)) { fix ->
                    val map = shownMap[0] ?: return@LocateButton
                    map.showDeviceLocation(context)
                    located = fix
                    val position = LatLng(fix.latitude, fix.longitude)
                    shownAccuracy[0]?.let(map::removeAnnotation)
                    shownAccuracy[0] = fix.accuracyMeters?.let {
                        map.addAccuracyCircle(position, it, circleColor)
                    }
                    map.frame(position, fix.accuracyMeters, 16.0)
                    center = position
                }
                MapCredit()
            }
        }
    }
}

/** The editor photo a long press picked up, as it's dragged to a new place. */
@Stable
private class PhotoDrag(
    /**
     * How far the next photo's place is along the screen: a photo's width
     * and the gap after it, negative where the strip runs right to left.
     */
    private val step: Float,
    private val scope: CoroutineScope,
    private val haptics: HapticFeedback,
    private val photos: State<() -> List<Photo>>,
    private val onMove: State<(Photo, Int) -> Unit>,
) {
    /** The photo picked up, until it has settled into its place. */
    var dragged by mutableStateOf<Photo?>(null)
        private set
    /** How far it is from its place in the strip, in pixels. */
    var offset by mutableFloatStateOf(0f)
        private set
    private var settling: Job? = null

    fun start(photo: Photo) {
        haptics.performHapticFeedback(HapticFeedbackType.LongPress)
        settling?.cancel()
        dragged = photo
        offset = 0f
    }

    /**
     * Follow the finger, and once the photo is over the middle of the next
     * one, move it there, so the others make room where it would land.
     */
    fun drag(photo: Photo, by: Float) {
        // Not once another finger has picked up another photo.
        if (dragged != photo) return
        offset += by
        val order = photos.value()
        val from = order.indexOf(photo)
        if (from < 0) return
        // How many of its places it has gone toward the end of the strip.
        val places = offset / step
        val to = when {
            places > 0.5f && from < order.lastIndex -> from + 1
            places < -0.5f && from > 0 -> from - 1
            else -> return
        }
        onMove.value(photo, to)
        // Where it went, which is nowhere if the draft started uploading.
        val moved = photos.value().indexOf(photo)
        if (moved < 0 || moved == from) return
        offset -= (moved - from) * step
    }

    /** Let go: the photo eases into the place it was moved to. */
    fun end(photo: Photo) {
        // Every photo's gesture ends this way when it's cancelled, whether
        // or not it picked its photo up.
        if (dragged != photo) return
        settling?.cancel()
        settling = scope.launch {
            animate(offset, 0f) { value, _ -> offset = value }
            dragged = null
        }
    }
}

/** A drag for reordering [photos], each step [onMove] of a photo to a new index. */
@Composable
private fun rememberPhotoDrag(
    photos: () -> List<Photo>,
    onMove: (Photo, Int) -> Unit,
): PhotoDrag {
    // A photo's width and the gap after it in the strip, which runs right to
    // left in a language that does.
    val width = with(LocalDensity.current) { (88.dp + 8.dp).toPx() }
    val step = if (LocalLayoutDirection.current == LayoutDirection.Rtl) -width else width
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current
    val currentPhotos = rememberUpdatedState(photos)
    val currentOnMove = rememberUpdatedState(onMove)
    return remember(step, scope, haptics) {
        PhotoDrag(step, scope, haptics, currentPhotos, currentOnMove)
    }
}

/**
 * Picked up by a long press, [photo], an item of [item], lifts and follows
 * the finger along the strip; the others slide aside to show where it lands.
 */
private fun Modifier.reorderable(
    item: LazyItemScope,
    photo: Photo,
    drag: PhotoDrag,
    enabled: Boolean,
): Modifier {
    val lifted = drag.dragged == photo
    return this
        .then(if (lifted) Modifier.zIndex(1f) else with(item) { Modifier.animateItem() })
        // Outside the lift, whose scale would shrink how far the finger seems
        // to move, leaving the photo behind it.
        .pointerInput(photo, enabled) {
            if (!enabled) return@pointerInput
            detectDragGesturesAfterLongPress(
                onDragStart = { drag.start(photo) },
                onDrag = { change, amount ->
                    change.consume()
                    drag.drag(photo, amount.x)
                },
                onDragEnd = { drag.end(photo) },
                onDragCancel = { drag.end(photo) },
            )
        }
        .then(
            if (lifted) {
                Modifier.graphicsLayer {
                    translationX = drag.offset
                    scaleX = 1.08f
                    scaleY = 1.08f
                    shadowElevation = 8.dp.toPx()
                    shape = RoundedCornerShape(8.dp)
                }
            } else {
                Modifier
            },
        )
}
