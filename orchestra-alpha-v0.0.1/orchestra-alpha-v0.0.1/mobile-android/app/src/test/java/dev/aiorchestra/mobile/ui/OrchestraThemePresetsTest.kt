package dev.aiorchestra.mobile.ui

import androidx.compose.ui.graphics.Color
import dev.aiorchestra.mobile.ui.theme.GraphicsQuality
import dev.aiorchestra.mobile.ui.theme.OrchestraThemePreset
import dev.aiorchestra.mobile.ui.theme.resolveStaticColorScheme
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test

class OrchestraThemePresetsTest {
    @Test
    fun allSevenThemePresetsResolveWithDistinctValidSchemes() {
        assertEquals(7, OrchestraThemePreset.values().size)
        assertEquals(3, GraphicsQuality.values().size)

        val amoled = resolveStaticColorScheme(OrchestraThemePreset.MIDNIGHT_AMOLED)
        assertEquals(Color(0xFF000000), amoled.background)
        assertEquals(Color(0xFFFFFFFF), amoled.onBackground)

        val mocha = resolveStaticColorScheme(OrchestraThemePreset.CATPPUCCIN_MOCHA)
        assertEquals(Color(0xFF1E1E2E), mocha.background)

        val nord = resolveStaticColorScheme(OrchestraThemePreset.NORD)
        assertEquals(Color(0xFF2E3440), nord.background)

        val light = resolveStaticColorScheme(OrchestraThemePreset.MINIMAL_LIGHT, darkTheme = false)
        assertNotEquals(amoled.background, light.background)
    }

    @Test
    fun allTenJarvisVisualPresetsExistWithValidColors() {
        assertEquals(10, JarvisVisualPreset.values().size)
        assertEquals(0xFF38BDF8L, JarvisVisualPreset.CINEMATIC_JARVIS.primaryHex)
        assertEquals(0xFFA78BFAL, JarvisVisualPreset.ORCHESTRA_OMEGA.primaryHex)
    }
}
