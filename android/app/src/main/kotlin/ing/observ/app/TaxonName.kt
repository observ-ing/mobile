package ing.observ.app

import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import ing.observ.app.types.NamePart

/** A name in the parts the core split it into, each in italics or upright as it says. */
fun List<NamePart>.styled(): AnnotatedString = buildAnnotatedString {
    for (part in this@styled) {
        if (part.italic) {
            withStyle(SpanStyle(fontStyle = FontStyle.Italic)) { append(part.text) }
        } else {
            append(part.text)
        }
    }
}

/** A taxon's name, or a title that may be one, set as [NamePart]s say. */
@Composable
fun TaxonName(
    parts: List<NamePart>,
    modifier: Modifier = Modifier,
    style: TextStyle = LocalTextStyle.current,
    color: Color = Color.Unspecified,
    maxLines: Int = Int.MAX_VALUE,
    overflow: TextOverflow = TextOverflow.Clip,
) {
    Text(
        parts.styled(),
        modifier,
        color = color,
        style = style,
        maxLines = maxLines,
        overflow = overflow,
    )
}
