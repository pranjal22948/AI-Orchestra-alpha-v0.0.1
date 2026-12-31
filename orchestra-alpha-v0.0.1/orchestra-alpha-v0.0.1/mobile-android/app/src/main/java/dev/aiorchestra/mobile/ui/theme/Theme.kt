package dev.aiorchestra.mobile.ui.theme

import android.os.Build
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext

/**
 * V17 Android Material 3 Theme Presets & Adaptive Graphics Quality.
 * Includes Orchestra Omega, True-Black Midnight AMOLED, Obsidian Glass,
 * Catppuccin Mocha (MIT), Nord (MIT), Minimal Light, and Android 12+ Material You Dynamic.
 */
enum class OrchestraThemePreset {
    ORCHESTRA_OMEGA,
    MIDNIGHT_AMOLED,
    OBSIDIAN_GLASS,
    CATPPUCCIN_MOCHA,
    NORD,
    MINIMAL_LIGHT,
    DYNAMIC_SYSTEM
}

enum class GraphicsQuality {
    ECO,
    BALANCED,
    ULTRA
}

val OrchestraDarkScheme = darkColorScheme(
    primary = Color(0xFFA78BFA),
    onPrimary = Color(0xFF0C0D10),
    primaryContainer = Color(0xFF2B2446),
    onPrimaryContainer = Color(0xFFE7E0FF),
    secondary = Color(0xFF34D399),
    background = Color(0xFF0C0D10),
    onBackground = Color(0xFFE7E9EE),
    surface = Color(0xFF14161B),
    onSurface = Color(0xFFE7E9EE),
    surfaceVariant = Color(0xFF1C1F26),
    onSurfaceVariant = Color(0xFF9297A3),
    outline = Color(0xFF30343D),
    error = Color(0xFFF87171)
)

val MidnightAmoledScheme = darkColorScheme(
    primary = Color(0xFFC084FC),
    onPrimary = Color(0xFF000000),
    primaryContainer = Color(0xFF231636),
    onPrimaryContainer = Color(0xFFF3E8FF),
    secondary = Color(0xFF4ADE80),
    background = Color(0xFF000000),
    onBackground = Color(0xFFFFFFFF),
    surface = Color(0xFF0A0B0E),
    onSurface = Color(0xFFFFFFFF),
    surfaceVariant = Color(0xFF12141A),
    onSurfaceVariant = Color(0xFFB8BECA),
    outline = Color(0xFF232733),
    error = Color(0xFFF87171)
)

val ObsidianGlassScheme = darkColorScheme(
    primary = Color(0xFF8B5CF6),
    onPrimary = Color.White,
    primaryContainer = Color(0xFF261D42),
    onPrimaryContainer = Color(0xFFEDE9FE),
    secondary = Color(0xFF2DD4BF),
    background = Color(0xFF0E0F12),
    onBackground = Color(0xFFECEEF2),
    surface = Color(0xFF181A20),
    onSurface = Color(0xFFECEEF2),
    surfaceVariant = Color(0xFF20232B),
    onSurfaceVariant = Color(0xFFAEB5C2),
    outline = Color(0xFF323642),
    error = Color(0xFFEF4444)
)

val CatppuccinMochaScheme = darkColorScheme(
    primary = Color(0xFFCBA6F7),
    onPrimary = Color(0xFF11111B),
    primaryContainer = Color(0xFF313244),
    onPrimaryContainer = Color(0xFFCDD6F4),
    secondary = Color(0xFFA6E3A1),
    background = Color(0xFF1E1E2E),
    onBackground = Color(0xFFCDD6F4),
    surface = Color(0xFF242437),
    onSurface = Color(0xFFCDD6F4),
    surfaceVariant = Color(0xFF313244),
    onSurfaceVariant = Color(0xFFBAC2DE),
    outline = Color(0xFF45475A),
    error = Color(0xFFF38BA8)
)

val NordScheme = darkColorScheme(
    primary = Color(0xFF88C0D0),
    onPrimary = Color(0xFF1F242E),
    primaryContainer = Color(0xFF434C5E),
    onPrimaryContainer = Color(0xFFECEFF4),
    secondary = Color(0xFFA3BE8C),
    background = Color(0xFF2E3440),
    onBackground = Color(0xFFECEFF4),
    surface = Color(0xFF3B4252),
    onSurface = Color(0xFFECEFF4),
    surfaceVariant = Color(0xFF434C5E),
    onSurfaceVariant = Color(0xFFD8DEE9),
    outline = Color(0xFF556075),
    error = Color(0xFFBF616A)
)

val OrchestraLightScheme = lightColorScheme(
    primary = Color(0xFF6D28D9),
    onPrimary = Color.White,
    primaryContainer = Color(0xFFEDE9FE),
    onPrimaryContainer = Color(0xFF2E1065),
    secondary = Color(0xFF059669),
    background = Color(0xFFF6F7F9),
    onBackground = Color(0xFF111318),
    surface = Color.White,
    onSurface = Color(0xFF111318),
    surfaceVariant = Color(0xFFECEEF3),
    onSurfaceVariant = Color(0xFF525866),
    outline = Color(0xFFD4D8E1)
)

fun resolveStaticColorScheme(preset: OrchestraThemePreset, darkTheme: Boolean = true): ColorScheme =
    when (preset) {
        OrchestraThemePreset.ORCHESTRA_OMEGA -> OrchestraDarkScheme
        OrchestraThemePreset.MIDNIGHT_AMOLED -> MidnightAmoledScheme
        OrchestraThemePreset.OBSIDIAN_GLASS -> ObsidianGlassScheme
        OrchestraThemePreset.CATPPUCCIN_MOCHA -> CatppuccinMochaScheme
        OrchestraThemePreset.NORD -> NordScheme
        OrchestraThemePreset.MINIMAL_LIGHT -> OrchestraLightScheme
        OrchestraThemePreset.DYNAMIC_SYSTEM -> if (darkTheme) OrchestraDarkScheme else OrchestraLightScheme
    }

@Composable
fun OrchestraTheme(
    darkTheme: Boolean = true,
    dynamicColor: Boolean = true,
    preset: OrchestraThemePreset = OrchestraThemePreset.DYNAMIC_SYSTEM,
    content: @Composable () -> Unit
) {
    val context = LocalContext.current
    val scheme = when {
        preset == OrchestraThemePreset.DYNAMIC_SYSTEM && dynamicColor && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> {
            if (darkTheme) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
        }
        else -> resolveStaticColorScheme(preset, darkTheme)
    }
    MaterialTheme(colorScheme = scheme, content = content)
}
