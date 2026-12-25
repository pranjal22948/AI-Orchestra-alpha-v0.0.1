package dev.aiorchestra.mobile.ui.theme

import android.os.Build
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext

private val OrchestraDarkScheme = darkColorScheme(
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

private val OrchestraLightScheme = lightColorScheme(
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

@Composable
fun OrchestraTheme(
    darkTheme: Boolean = true,
    dynamicColor: Boolean = true,
    content: @Composable () -> Unit
) {
    val context = LocalContext.current
    val scheme = when {
        dynamicColor && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> {
            if (darkTheme) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
        }
        darkTheme -> OrchestraDarkScheme
        else -> OrchestraLightScheme
    }
    MaterialTheme(colorScheme = scheme, content = content)
}
