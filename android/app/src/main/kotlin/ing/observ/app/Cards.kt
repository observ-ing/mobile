package ing.observ.app

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.TopAppBarColors
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

/**
 * A group of related content, like the grouped sections on iOS, inset from
 * the screen's edges. It stands out from the [Sections.background] behind it
 * by tone alone, lighter in both themes, rather than by a shadow, which
 * Material keeps for surfaces that need protecting from a busy background.
 * [padding] insets the content, which [arrangement] spaces apart.
 */
@Composable
fun SectionCard(
    padding: Modifier = Modifier,
    arrangement: Arrangement.Vertical = Arrangement.Top,
    content: @Composable ColumnScope.() -> Unit,
) {
    Card(
        Modifier.fillMaxWidth().padding(horizontal = 16.dp),
        colors = CardDefaults.cardColors(containerColor = Sections.card),
    ) {
        Column(padding, arrangement, content = content)
    }
}

/** The screen behind [SectionCard]s and its app bar. */
object Sections {
    /**
     * A tint in light mode, under white cards. In dark mode, where lighter
     * reads as raised, the darkest surface, so the cards lift off it.
     */
    val background: Color
        @Composable get() = if (isSystemInDarkTheme()) {
            MaterialTheme.colorScheme.surface
        } else {
            MaterialTheme.colorScheme.surfaceContainer
        }

    /** What stands out from the [background]: a card, or a row in a group. */
    val card: Color
        @Composable get() = if (isSystemInDarkTheme()) {
            MaterialTheme.colorScheme.surfaceContainerHigh
        } else {
            MaterialTheme.colorScheme.surfaceContainerLowest
        }

    /**
     * The app bar takes the screen's color until content scrolls under it,
     * then fills in to set itself apart.
     */
    @OptIn(ExperimentalMaterial3Api::class)
    @Composable
    fun appBarColors(): TopAppBarColors = TopAppBarDefaults.topAppBarColors(
        containerColor = background,
        scrolledContainerColor = MaterialTheme.colorScheme.surfaceContainerHighest,
    )
}
