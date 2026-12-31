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

    @Test
    fun llamaStreamingSession_deliversThrottledPartialsWithoutDuplicatingFinal() {
        val partials = mutableListOf<String>()
        var fakeClock = 1_000_000_000L // 1s
        val result = kotlinx.coroutines.runBlocking {
            LlamaNativeEngine.runStreamingSession(
                formattedPrompt = "test",
                maxTokens = 16,
                onPartial = { partials.add(it) },
                clockNs = { fakeClock }
            ) { _, _, cb ->
                fakeClock += 10_000_000L // +10ms (chunk 1 -> always emitted)
                cb.onToken("Hel")
                fakeClock += 10_000_000L // +10ms (throttled)
                cb.onToken("lo ")
                fakeClock += 60_000_000L // +60ms (>=50ms -> emitted)
                cb.onToken("world")
                fakeClock += 10_000_000L // +10ms (throttled, flushed once at end)
                cb.onToken("!")
                "Hello world!"
            }
        }
        assertTrue(result.ok)
        assertEquals("Hello world!", result.text)
        assertEquals(4, result.chunkCount)
        assertEquals(listOf("Hel", "Hello world", "Hello world!"), partials)
    }

    @Test
    fun llamaStreamingSession_surfacesNativeErrorsAndPreservesPartialOnException() {
        val errResult = kotlinx.coroutines.runBlocking {
            LlamaNativeEngine.runStreamingSession(
                formattedPrompt = "overflow",
                maxTokens = 16,
                onPartial = {}
            ) { _, _, _ -> "[error: prompt exceeds context length]" }
        }
        assertFalse(errResult.ok)
        assertEquals("", errResult.text)
        assertEquals("[error: prompt exceeds context length]", errResult.error)

        val exResult = kotlinx.coroutines.runBlocking {
            LlamaNativeEngine.runStreamingSession(
                formattedPrompt = "boom",
                maxTokens = 16,
                onPartial = {}
            ) { _, _, cb ->
                cb.onToken("partial ")
                throw IllegalStateException("native fault")
            }
        }
        assertFalse(exResult.ok)
        assertEquals("partial ", exResult.text)
        assertEquals("native fault", exResult.error)
    }

    @Test
    fun llamaStreamingSession_preservesPartialOutputOnCancellation() {
        val partials = mutableListOf<String>()
        val result = kotlinx.coroutines.runBlocking {
            LlamaNativeEngine.runStreamingSession(
                formattedPrompt = "cancel-me",
                maxTokens = 64,
                onPartial = { partials.add(it) }
            ) { _, _, cb ->
                cb.onToken("First ")
                cb.onToken("part")
                // Simulate native loop breaking early on cancellation and returning partial text
                "First part"
            }
        }
        assertTrue(result.ok)
        assertEquals("First part", result.text)
        assertEquals("First part", partials.last())
    }
}
