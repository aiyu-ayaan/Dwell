package io.github.aiyuayaan.dwell.example

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

private val ink = Color(0xFF15161A)
private val paper = Color(0xFFF4F4F2)

// The colours of the admin app. Everything is named, because what is left out would be purple.
private val light = lightColorScheme(
    primary = ink, onPrimary = Color.White, primaryContainer = Color(0xFFE1E4EA), onPrimaryContainer = ink,
    secondary = Color(0xFF5B606E), onSecondary = Color.White, secondaryContainer = Color(0xFFE1E4EA), onSecondaryContainer = ink,
    tertiary = Color(0xFF008A70), onTertiary = Color.White, tertiaryContainer = Color(0xFFE1E4EA), onTertiaryContainer = ink,
    error = Color(0xFFB3261E), background = Color(0xFFF5F6F8), onBackground = ink, surface = Color.White, onSurface = ink,
    surfaceVariant = Color(0xFFECEEF2), onSurfaceVariant = Color(0xFF5B606E), surfaceTint = ink, outline = Color(0xFF7A7F8C), outlineVariant = Color(0xFFCFD3DC),
    surfaceContainerLowest = Color.White, surfaceContainerLow = Color.White, surfaceContainer = Color.White, surfaceContainerHigh = Color.White, surfaceContainerHighest = Color(0xFFECEEF2),
)
private val dark = darkColorScheme(
    primary = paper, onPrimary = ink, primaryContainer = Color(0xFF34363E), onPrimaryContainer = paper,
    secondary = Color(0xFFA9ACB8), onSecondary = ink, secondaryContainer = Color(0xFF34363E), onSecondaryContainer = paper,
    tertiary = Color(0xFF00A888), onTertiary = ink, tertiaryContainer = Color(0xFF34363E), onTertiaryContainer = paper,
    error = Color(0xFFFF9A94), onError = ink, background = ink, onBackground = paper, surface = Color(0xFF1D1E22), onSurface = paper,
    surfaceVariant = Color(0xFF282A30), onSurfaceVariant = Color(0xFFA9ACB8), surfaceTint = paper, outline = Color(0xFF777B88), outlineVariant = Color(0xFF3A3D46),
    surfaceContainerLowest = ink, surfaceContainerLow = Color(0xFF1D1E22), surfaceContainer = Color(0xFF1D1E22), surfaceContainerHigh = Color(0xFF1D1E22), surfaceContainerHighest = Color(0xFF282A30),
)

@Composable
fun ExampleTheme(content: @Composable () -> Unit) = MaterialTheme(if (isSystemInDarkTheme()) dark else light, content = content)
