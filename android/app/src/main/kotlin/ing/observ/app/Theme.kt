package ing.observ.app

import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.ui.graphics.Color

// The style guide's tokens (docs/design/tokens.json) as Material 3 color roles.
// Each role is named for the token it takes its value from.

/** Used in light mode where the device has no colors of its own to offer. */
val BrandLightColors = lightColorScheme(
    primary = Color(0xFF29A049), // primary-main
    onPrimary = Color(0xFF0E1A11), // primary-contrastText
    primaryContainer = Color(0xFFDCEFD9), // primary-soft
    onPrimaryContainer = Color(0xFF1E5631), // primary-text
    inversePrimary = Color(0xFF5FD27A), // primary-main, dark
    secondary = Color(0xFF1E5631), // primary-text
    onSecondary = Color(0xFFFFFFFF),
    secondaryContainer = Color(0xFFDCEFD9), // primary-soft
    onSecondaryContainer = Color(0xFF0E1A11), // text-primary
    tertiary = Color(0xFFF5B82E), // accent-main
    onTertiary = Color(0xFF0E1A11), // accent-contrastText
    tertiaryContainer = Color(0xFFF5B82E), // accent-main
    onTertiaryContainer = Color(0xFF0E1A11), // accent-contrastText
    background = Color(0xFFFFFFFF), // background-default
    onBackground = Color(0xFF0E1A11), // text-primary
    surface = Color(0xFFFFFFFF), // background-default
    onSurface = Color(0xFF0E1A11), // text-primary
    surfaceVariant = Color(0xFFE4EDE5), // placeholder
    onSurfaceVariant = Color(0xFF4A5A4F), // text-secondary
    surfaceTint = Color(0xFF29A049), // primary-main
    inverseSurface = Color(0xFF0E1A11), // text-primary
    inverseOnSurface = Color(0xFFF3F8F3), // text-primary, dark
    error = Color(0xFFB91C1C), // error-main
    onError = Color(0xFFFFFFFF),
    outline = Color(0xFF7D8A80), // text-disabled
    outlineVariant = Color(0xFFD5E2D6), // divider
    surfaceBright = Color(0xFFFFFFFF), // background-default
    surfaceDim = Color(0xFFE4EDE5), // placeholder
    surfaceContainerLowest = Color(0xFFFFFFFF), // background-paper
    surfaceContainerLow = Color(0xFFEEF5EE), // background-sunken
    surfaceContainer = Color(0xFFEEF5EE), // background-sunken
    surfaceContainerHigh = Color(0xFFE4EDE5), // placeholder
    surfaceContainerHighest = Color(0xFFD5E2D6), // divider
)

/** Used in dark mode where the device has no colors of its own to offer. */
val BrandDarkColors = darkColorScheme(
    primary = Color(0xFF5FD27A), // primary-main
    onPrimary = Color(0xFF0B120D), // primary-contrastText
    primaryContainer = Color(0xFF1C3D26), // primary-soft
    onPrimaryContainer = Color(0xFF7AD88A), // primary-text
    inversePrimary = Color(0xFF29A049), // primary-main, light
    secondary = Color(0xFF7AD88A), // primary-text
    onSecondary = Color(0xFF0B120D), // primary-contrastText
    secondaryContainer = Color(0xFF1C3D26), // primary-soft
    onSecondaryContainer = Color(0xFFF3F8F3), // text-primary
    tertiary = Color(0xFFF7C948), // accent-main
    onTertiary = Color(0xFF0E1A11), // accent-contrastText
    tertiaryContainer = Color(0xFFF7C948), // accent-main
    onTertiaryContainer = Color(0xFF0E1A11), // accent-contrastText
    background = Color(0xFF0B120D), // background-default
    onBackground = Color(0xFFF3F8F3), // text-primary
    surface = Color(0xFF0B120D), // background-default
    onSurface = Color(0xFFF3F8F3), // text-primary
    surfaceVariant = Color(0xFF1C2A20), // placeholder
    onSurfaceVariant = Color(0xFF9DB0A1), // text-secondary
    surfaceTint = Color(0xFF5FD27A), // primary-main
    inverseSurface = Color(0xFFF3F8F3), // text-primary
    inverseOnSurface = Color(0xFF0E1A11), // text-primary, light
    error = Color(0xFFF35B5B), // error-main
    onError = Color(0xFF0B120D), // primary-contrastText
    outline = Color(0xFF627067), // text-disabled
    outlineVariant = Color(0xFF2A3A2E), // divider
    surfaceBright = Color(0xFF2A3A2E), // divider
    surfaceDim = Color(0xFF0B120D), // background-default
    surfaceContainerLowest = Color(0xFF060A07), // background-sunken
    surfaceContainerLow = Color(0xFF0B120D), // background-default
    surfaceContainer = Color(0xFF152019), // background-paper
    surfaceContainerHigh = Color(0xFF1C2A20), // placeholder
    surfaceContainerHighest = Color(0xFF2A3A2E), // divider
)
