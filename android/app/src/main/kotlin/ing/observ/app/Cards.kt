package ing.observ.app

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

/**
 * A group of related content, like the grouped sections on iOS, inset from
 * the screen's edges, raised above the screen so its content stands out:
 * lighter than the background in both themes, since a shadow barely shows
 * against a dark one. [padding] insets the content, which [arrangement]
 * spaces apart.
 */
@Composable
fun SectionCard(
    padding: Modifier = Modifier,
    arrangement: Arrangement.Vertical = Arrangement.Top,
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = MaterialTheme.colorScheme
    ElevatedCard(
        Modifier.fillMaxWidth().padding(horizontal = 16.dp),
        colors = CardDefaults.elevatedCardColors(
            containerColor = if (isSystemInDarkTheme()) {
                colors.surfaceContainerHigh
            } else {
                colors.surfaceContainerLowest
            },
        ),
    ) {
        Column(padding, arrangement, content = content)
    }
}
