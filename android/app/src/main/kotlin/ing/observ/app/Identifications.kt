package ing.observ.app

import androidx.compose.animation.animateContentSize
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Undo
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.outlined.AccountCircle
import androidx.compose.material.icons.outlined.EditNote
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import ing.observ.app.types.Event
import ing.observ.app.types.IdentificationAction
import ing.observ.app.types.IdentificationView
import ing.observ.app.types.IdentificationsView
import ing.observ.app.types.OccurrenceView

/**
 * What people have identified an occurrence as, and what the user can add:
 * agree with its name, suggest another with [onSuggest], or, on their own
 * identification, withdraw it or say it still stands.
 */
@Composable
fun IdentificationsCard(core: Core, occurrence: OccurrenceView, onSuggest: () -> Unit) {
    val uri = occurrence.uri
    fun load() = core.update(Event.LoadIdentifications(uri))
    // Each time it comes back into view, as others may have added some.
    LaunchedEffect(uri) { load() }
    val shown = core.view.identifications.firstOrNull { it.uri == uri } ?: return
    var signingIn by remember { mutableStateOf(false) }
    var confirmWithdraw by remember { mutableStateOf(false) }
    SectionCard(Modifier.padding(16.dp).animateContentSize(), Arrangement.spacedBy(16.dp)) {
        Text(
            "Identifications",
            Modifier.semantics { heading() },
            style = MaterialTheme.typography.titleMedium,
        )
        val error = shown.error
        when {
            error != null -> LoadError(error, ::load)
            shown.loading -> Loading()
            shown.identifications.isEmpty() -> Text(
                "No identifications yet. Be the first to suggest an ID!",
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
        for (identification in shown.identifications) {
            Identification(
                identification,
                shown.acting,
                onConfirm = { core.update(Event.ConfirmIdentification(uri)) },
                onWithdraw = { confirmWithdraw = true },
            )
        }
        shown.actionError?.let { Problem(it, MaterialTheme.colorScheme.error) }
        Actions(
            core,
            occurrence,
            shown,
            onSuggest = onSuggest,
            onSignIn = { signingIn = true },
        )
    }
    if (signingIn) AccountSheet(core) { signingIn = false }
    if (confirmWithdraw) {
        WithdrawDialog(onDismiss = { confirmWithdraw = false }) {
            core.update(Event.WithdrawIdentification(uri))
        }
    }
}

@Composable
private fun ColumnScope.LoadError(message: String, onRetry: () -> Unit) {
    Problem(message, MaterialTheme.colorScheme.onSurfaceVariant)
    TextButton(onRetry, Modifier.align(Alignment.Start)) {
        ButtonIcon(Icons.Filled.Refresh, busy = false)
        Text("Try again")
    }
}

@Composable
private fun Problem(message: String, color: Color) {
    Row(
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(Icons.Outlined.ErrorOutline, null, Modifier.size(20.dp), tint = color)
        Text(message, color = color, style = MaterialTheme.typography.bodyMedium)
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Loading() {
    Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
        LoadingIndicator(
            Modifier.semantics { contentDescription = "Loading identifications" },
        )
    }
}

/** The card's buttons, which wrap rather than squeeze when the text is large. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Actions(
    core: Core,
    occurrence: OccurrenceView,
    shown: IdentificationsView,
    onSuggest: () -> Unit,
    onSignIn: () -> Unit,
) {
    val idle = shown.acting == null
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        if (shown.canAgree) {
            Button(
                onClick = { core.update(Event.Agree(occurrence.uri)) },
                shapes = ButtonDefaults.shapes(),
                enabled = idle,
            ) {
                ButtonIcon(Icons.Filled.Check, busy = shown.acting == IdentificationAction.AGREE)
                // Says with what, since the identifications above can differ.
                Text("Agree with ${occurrence.title}")
            }
        }
        if (core.view.signedIn) {
            FilledTonalButton(onSuggest, ButtonDefaults.shapes(), enabled = idle) {
                ButtonIcon(
                    Icons.Filled.Search,
                    busy = shown.acting == IdentificationAction.IDENTIFY,
                )
                Text("Suggest an ID")
            }
        } else {
            FilledTonalButton(onSignIn, ButtonDefaults.shapes()) {
                ButtonIcon(Icons.Outlined.AccountCircle, busy = false)
                Text("Sign in to suggest an ID")
            }
        }
    }
}

/** A button's icon, which moves while the server hasn't answered. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun ButtonIcon(icon: ImageVector, busy: Boolean) {
    val modifier = Modifier.padding(end = ButtonDefaults.IconSpacing)
    if (busy) {
        LoadingIndicator(
            modifier.size(24.dp).semantics { contentDescription = "Sending" },
            color = LocalContentColor.current,
        )
    } else {
        Icon(icon, null, modifier.size(ButtonDefaults.IconSize))
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Identification(
    identification: IdentificationView,
    acting: IdentificationAction?,
    onConfirm: () -> Unit,
    onWithdraw: () -> Unit,
) {
    val faint = MaterialTheme.colorScheme.onSurfaceVariant
    Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        Avatar(
            identification.identifier,
            identification.identifierAvatar,
            40.dp,
            MaterialTheme.typography.titleMedium,
        )
        Column(Modifier.weight(1f)) {
            // Read out as one, apart from the buttons.
            Column(
                Modifier.semantics(mergeDescendants = true) {},
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                TaxonName(
                    identification.nameParts,
                    style = MaterialTheme.typography.bodyLarge.copy(
                        textDecoration = TextDecoration.LineThrough
                            .takeIf { identification.isSuperseded },
                    ),
                    color = if (identification.isSuperseded) faint else Color.Unspecified,
                )
                Text(
                    listOfNotNull(
                        identification.identifier,
                        identification.rank,
                        identification.date?.let { Dates.display(it.take(10)) } ?: "just now",
                    ).joinToString(" · "),
                    color = faint,
                    style = MaterialTheme.typography.bodyMedium,
                )
                if (identification.isObservers || identification.isSuperseded) {
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        val colors = MaterialTheme.colorScheme
                        if (identification.isObservers) {
                            Tag(
                                "Observer's ID",
                                colors.secondaryContainer,
                                colors.onSecondaryContainer,
                            )
                        }
                        if (identification.isSuperseded) {
                            Tag("Superseded", colors.surfaceContainerHighest, faint)
                        }
                    }
                }
                identification.changed?.let {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Icon(Icons.Outlined.EditNote, null, Modifier.size(20.dp), tint = faint)
                        Text(it, style = MaterialTheme.typography.bodyMedium)
                    }
                }
            }
            // The user's own that stands.
            if (identification.isMine && !identification.isSuperseded) {
                FlowRow(
                    Modifier.padding(top = 4.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    if (identification.canConfirm) {
                        FilledTonalButton(
                            onConfirm,
                            ButtonDefaults.shapes(),
                            enabled = acting == null,
                        ) {
                            ButtonIcon(
                                Icons.Filled.Check,
                                busy = acting == IdentificationAction.CONFIRM,
                            )
                            Text("Still agree")
                        }
                    }
                    TextButton(
                        onWithdraw,
                        ButtonDefaults.shapes(),
                        enabled = acting == null,
                        contentPadding = ButtonDefaults.TextButtonWithIconContentPadding,
                    ) {
                        ButtonIcon(
                            Icons.AutoMirrored.Filled.Undo,
                            busy = acting == IdentificationAction.WITHDRAW,
                        )
                        Text("Withdraw")
                    }
                }
            }
        }
    }
}

/** A word or two about an identification, which can't be tapped. */
@Composable
private fun Tag(text: String, color: Color, contentColor: Color) {
    Surface(shape = MaterialTheme.shapes.small, color = color, contentColor = contentColor) {
        Text(
            text,
            Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
            style = MaterialTheme.typography.labelMedium,
        )
    }
}

@Composable
private fun WithdrawDialog(onDismiss: () -> Unit, onWithdraw: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Withdraw your identification?") },
        text = { Text("It's removed from this observation and from your account.") },
        confirmButton = {
            TextButton(
                onClick = {
                    onDismiss()
                    onWithdraw()
                },
                colors = ButtonDefaults.textButtonColors(
                    contentColor = MaterialTheme.colorScheme.error,
                ),
            ) { Text("Withdraw") }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Cancel") } },
    )
}
