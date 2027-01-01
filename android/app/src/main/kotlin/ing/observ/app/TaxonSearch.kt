package ing.observ.app

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.ImageSearch
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.ListItemShapes
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.navigation.NavHostController
import coil3.compose.AsyncImage
import ing.observ.app.types.Event
import ing.observ.app.types.NamePart
import ing.observ.app.types.TaxonPick
import ing.observ.app.types.TaxonSuggestion
import ing.observ.app.types.VisualIdSubject
import ing.observ.app.types.VisualIdView

/** Choose a draft's species, or leave it for later. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun TaxonScreen(core: Core, navigation: NavHostController, draftId: String) {
    val photo = core.view.drafts.firstOrNull { it.id == draftId }?.photos?.firstOrNull()
    fun set(taxon: TaxonPick?) {
        core.update(Event.SetTaxon(draftId, taxon))
        navigation.popBackStack()
    }
    TaxonSearch(
        core,
        placeholder = "Species name",
        photo = photo?.let { SubjectPhoto(VisualIdSubject.Draft(draftId), core.image(it)) },
        onBack = { navigation.popBackStack() },
        onPick = ::set,
    ) {
        item {
            SegmentedListItem(
                onClick = { set(null) },
                shapes = ListItemDefaults.segmentedShapes(0, 1),
                colors = rowColors(),
                modifier = Modifier.padding(top = 12.dp),
                supportingContent = { Text("Leave the species for later") },
            ) { Text("Unknown") }
        }
    }
}

/** Suggest what the occurrence at [uri] is. */
@Composable
fun IdentifyScreen(core: Core, navigation: NavHostController, uri: String) {
    val current = (core.view.explore + core.view.mine).firstOrNull { it.uri == uri }
    // It can leave both lists while this is open.
    val occurrence = current ?: remember { current }
    TaxonSearch(
        core,
        placeholder = "Suggest an ID",
        photo = occurrence?.thumbUrl?.let { SubjectPhoto(VisualIdSubject.Occurrence(uri), it) },
        onBack = { navigation.popBackStack() },
        onPick = {
            core.update(Event.Identify(uri, it))
            navigation.popBackStack()
        },
    )
}

/** What Visual ID can look at, and the image to show of it. */
private class SubjectPhoto(val subject: VisualIdSubject, val image: Any)

/**
 * Finds a taxon by name, or by what Visual ID makes of [photo], if there is
 * one. [footer] follows whatever is found.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun TaxonSearch(
    core: Core,
    placeholder: String,
    photo: SubjectPhoto?,
    onBack: () -> Unit,
    onPick: (TaxonPick) -> Unit,
    footer: LazyListScope.() -> Unit = {},
) {
    var query by rememberSaveable { mutableStateOf("") }
    val field = remember { FocusRequester() }
    val focus = LocalFocusManager.current
    fun search(text: String) {
        query = text
        core.update(Event.SearchTaxa(text))
    }
    DisposableEffect(Unit) {
        onDispose {
            core.update(Event.SearchTaxa(""))
            core.update(Event.IdentifyPhoto(null))
        }
    }
    // Picking a species means typing its name, so start there.
    LaunchedEffect(Unit) { field.requestFocus() }
    Scaffold(
        containerColor = Sections.background,
        topBar = {
            SearchField(
                query,
                ::search,
                placeholder,
                onBack,
                onDone = { focus.clearFocus() },
                Modifier.focusRequester(field),
            )
        },
    ) { padding ->
        LazyColumn(
            Modifier.padding(padding).consumeWindowInsets(padding).imePadding().fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, top = 8.dp, end = 16.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap),
        ) {
            if (!core.view.online) {
                item {
                    Text(
                        "Finding species needs a connection. You can do it later.",
                        Modifier.padding(16.dp),
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            // The core searches from two characters on.
            if (query.trim().length >= 2) {
                val results = core.view.taxonResults
                // Different taxa can share a scientific name, so the whole
                // record identifies a result. Keys must be Bundle-friendly,
                // so use the data class's string form, which covers every field.
                itemsIndexed(results, key = { _, it -> it.taxon.toString() }) { index, result ->
                    TaxonRow(result.taxon, result.nameParts, null, index, results.size, onPick)
                }
            } else if (photo != null && core.view.signedIn) {
                visualId(core.view.visualId, photo.image, core.view.online, onPick) {
                    // The keyboard would cover the suggestions.
                    focus.clearFocus()
                    core.update(Event.IdentifyPhoto(photo.subject))
                }
            }
            footer()
        }
    }
}

/** A search bar across the top of the screen, with the way back in it. */
@Composable
private fun SearchField(
    query: String,
    onQueryChange: (String) -> Unit,
    placeholder: String,
    onBack: () -> Unit,
    onDone: () -> Unit,
    modifier: Modifier,
) {
    TextField(
        value = query,
        onValueChange = onQueryChange,
        modifier = modifier.statusBarsPadding().padding(horizontal = 16.dp, vertical = 8.dp)
            .fillMaxWidth(),
        placeholder = { Text(placeholder) },
        leadingIcon = {
            IconButton(onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back") }
        },
        trailingIcon = if (query.isEmpty()) {
            null
        } else {
            { IconButton({ onQueryChange("") }) { Icon(Icons.Filled.Close, "Clear") } }
        },
        singleLine = true,
        // Names of species, which it would "correct".
        keyboardOptions = KeyboardOptions(
            autoCorrectEnabled = false,
            imeAction = ImeAction.Search,
        ),
        keyboardActions = KeyboardActions(onSearch = { onDone() }),
        shape = CircleShape,
        colors = TextFieldDefaults.colors(
            focusedContainerColor = Sections.card,
            unfocusedContainerColor = Sections.card,
            focusedIndicatorColor = Color.Transparent,
            unfocusedIndicatorColor = Color.Transparent,
        ),
    )
}

/** What Visual ID makes of a photo, or, until it is asked, the offer to ask. */
private fun LazyListScope.visualId(
    answer: VisualIdView?,
    image: Any,
    online: Boolean,
    onPick: (TaxonPick) -> Unit,
    onAsk: () -> Unit,
) {
    item { VisualIdCard(answer, image, online, onAsk) }
    answer ?: return
    answer.broader?.let { broader ->
        item { SuggestionRow(broader, 0, 1, Modifier.padding(top = 12.dp), onPick) }
        if (answer.suggestions.isNotEmpty()) {
            item {
                Text(
                    "If you can tell which species",
                    Modifier.padding(start = 16.dp, top = 20.dp, bottom = 8.dp)
                        .semantics { heading() },
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    style = MaterialTheme.typography.titleSmall,
                )
            }
        }
    }
    val suggestions = answer.suggestions
    itemsIndexed(suggestions) { index, suggestion ->
        val first = index == 0 && answer.broader == null
        SuggestionRow(
            suggestion,
            index,
            suggestions.size,
            Modifier.padding(top = if (first) 12.dp else 0.dp),
            onPick,
        )
    }
}

/** The photo beside what Visual ID is doing with it. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun VisualIdCard(answer: VisualIdView?, image: Any, online: Boolean, onAsk: () -> Unit) {
    val error = answer?.error
    Surface(shape = MaterialTheme.shapes.extraLarge, color = Sections.card) {
        Row(
            Modifier.fillMaxWidth().padding(16.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            AsyncImage(
                model = image,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.size(96.dp).clip(MaterialTheme.shapes.large)
                    .background(MaterialTheme.colorScheme.surfaceVariant),
            )
            Column(Modifier.weight(1f)) {
                Text("Visual ID", style = MaterialTheme.typography.titleMedium)
                Text(
                    when {
                        answer == null -> "See what's in the observation's first photo."
                        answer.loading -> "Looking at the photo…"
                        error != null -> error
                        answer.broader == null && answer.suggestions.isEmpty() ->
                            "No suggestions for this photo."
                        else -> "Suggestions from the observation's first photo."
                    },
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    style = MaterialTheme.typography.bodyMedium,
                )
                if (answer?.loading == true) {
                    LoadingIndicator(Modifier.padding(top = 8.dp))
                } else if (answer == null || error != null) {
                    Spacer(Modifier.height(8.dp))
                    Button(onAsk, ButtonDefaults.shapes(), enabled = online) {
                        Icon(
                            if (error == null) Icons.Filled.ImageSearch else Icons.Filled.Refresh,
                            null,
                            Modifier.padding(end = ButtonDefaults.IconSpacing)
                                .size(ButtonDefaults.IconSize),
                        )
                        Text(if (error == null) "Identify photo" else "Try again")
                    }
                }
            }
        }
    }
}

@Composable
private fun SuggestionRow(
    suggestion: TaxonSuggestion,
    index: Int,
    count: Int,
    modifier: Modifier,
    onPick: (TaxonPick) -> Unit,
) = TaxonRow(
    suggestion.taxon, suggestion.nameParts, suggestion.score, index, count, onPick, modifier,
)

/** A taxon to pick, the [index]th of a group of [count]. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun TaxonRow(
    taxon: TaxonPick,
    nameParts: List<NamePart>,
    score: String?,
    index: Int,
    count: Int,
    onPick: (TaxonPick) -> Unit,
    modifier: Modifier = Modifier,
) {
    val shapes: ListItemShapes = ListItemDefaults.segmentedShapes(index, count)
    SegmentedListItem(
        onClick = { onPick(taxon) },
        shapes = shapes,
        modifier = modifier,
        colors = rowColors(),
        verticalAlignment = Alignment.CenterVertically,
        leadingContent = { TaxonThumbnail(taxon) },
        supportingContent = {
            Column {
                Text(
                    if (taxon.commonName == null) AnnotatedString(taxon.rank)
                    else buildAnnotatedString {
                        append(nameParts.styled())
                        append(" · ${taxon.rank}")
                    },
                )
                score?.let { Text(it) }
            }
        },
    ) {
        taxon.commonName?.let { Text(it) } ?: TaxonName(nameParts)
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun rowColors() = ListItemDefaults.segmentedColors(containerColor = Sections.card)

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
