package dev.aiorchestra.mobile.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class JarvisPersonalityAndLlamaTest {

    @Test
    fun operatingPrivacyMode_failClosedAllowMatrixForAllSixModes() {
        val expected = mapOf(
            OperatingPrivacyMode.STRICT_OFFLINE to (false to false),
            OperatingPrivacyMode.PHONE_ONLY to (false to false),
            OperatingPrivacyMode.PHONE_FIRST to (true to false),
            OperatingPrivacyMode.AUTOMATIC to (true to false),
            OperatingPrivacyMode.LAPTOP_ASSISTED to (true to false),
            OperatingPrivacyMode.CLOUD_ASSISTED to (true to true)
        )
        assertEquals(6, OperatingPrivacyMode.values().size)
        for (mode in OperatingPrivacyMode.values()) {
            assertEquals(
                "Unexpected allow flags for $mode",
                expected[mode],
                mode.allowLaptop to mode.allowCloud
            )
        }
    }

    @Test
    fun buildSystemPrompt_usesPresetDirectiveByDefault() {
        val settings = JarvisSettings(
            assistantName = "Jarvis",
            preset = PersonalityPreset.CONCISE
        )
        val prompt = settings.buildSystemPrompt()
        assertTrue(prompt.startsWith("You are Jarvis,"))
        assertTrue(prompt.endsWith(PersonalityPreset.CONCISE.systemDirective))
    }

    @Test
    fun buildSystemPrompt_trimsAndTruncatesCustomDirectiveTo240Chars() {
        val trimmed = JarvisSettings(
            assistantName = "Omega",
            preset = PersonalityPreset.CUSTOM,
            customDirective = "   Answer in haiku format.   "
        ).buildSystemPrompt()
        assertTrue(trimmed.endsWith("Answer in haiku format."))

        val longDirective = "a".repeat(300)
        val truncated = JarvisSettings(
            assistantName = "Omega",
            preset = PersonalityPreset.CUSTOM,
            customDirective = "  $longDirective  "
        ).buildSystemPrompt()
        val prefix = "You are Omega, a private on-device assistant running on Pixel 10 Tensor G5. "
        assertTrue(truncated.startsWith(prefix))
        assertEquals(240, truncated.removePrefix(prefix).length)
    }

    @Test
    fun buildSystemPrompt_blankCustomDirectiveFallsBackSafely() {
        val prompt = JarvisSettings(
            assistantName = "Orchestra",
            preset = PersonalityPreset.CUSTOM,
            customDirective = "   \n\t  "
        ).buildSystemPrompt()
        val prefix = "You are Orchestra, a private on-device assistant running on Pixel 10 Tensor G5. "
        assertEquals(prefix + PersonalityPreset.CUSTOM.systemDirective, prompt)
    }

    @Test
    fun llamaNativeEngine_formatChatMlMatchesQwenTemplate() {
        val formatted = LlamaNativeEngine.formatChatMl(
            systemPrompt = "You are concise.",
            userPrompt = "Ping"
        )
        assertEquals(
            "<|im_start|>system\nYou are concise.<|im_end|>\n<|im_start|>user\nPing<|im_end|>\n<|im_start|>assistant\n",
            formatted
        )
    }

    @Test
    fun llamaNativeEngine_safeHostJvmFallbackWhenNativeLibsAbsent() {
        assertFalse(LlamaNativeEngine.librariesLoaded)
        assertFalse(LlamaNativeEngine.vulkanLoaded)
        assertFalse(LlamaNativeEngine.isLoaded())
        assertNotNull(LlamaNativeEngine.loadError)
        assertTrue(LlamaNativeEngine.systemInfo().startsWith("JNI unavailable:"))

        // Lifecycle guards must be safe no-ops on host JVM.
        LlamaNativeEngine.unload()
        LlamaNativeEngine.cancel()
    }
}
