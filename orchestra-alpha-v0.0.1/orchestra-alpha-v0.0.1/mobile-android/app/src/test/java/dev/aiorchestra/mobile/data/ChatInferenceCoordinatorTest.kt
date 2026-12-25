// SPDX-License-Identifier: Apache-2.0
package dev.aiorchestra.mobile.data

import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.atomic.AtomicBoolean

class ChatInferenceCoordinatorTest {

    private class FakeBackends(
        override val jniLibrariesLoaded: Boolean = false,
        override val jniVulkanLoaded: Boolean = false,
        var jniLoaded: Boolean = false,
        var jniLoadSucceeds: Boolean = true
    ) : ChatBackends {
        var jniCancelCount = 0
        var laptopCancelCount = 0
        var laptopStreamCount = 0
        var webSearchCount = 0
        var lastJniGpuLayers = -1

        override fun isJniModelLoaded(): Boolean = jniLoaded

        override suspend fun loadJniModel(path: String, nCtx: Int, nThreads: Int, nGpuLayers: Int): Boolean {
            lastJniGpuLayers = nGpuLayers
            if (jniLoadSucceeds) jniLoaded = true
            return jniLoadSucceeds
        }

        override suspend fun streamJni(
            userPrompt: String,
            systemPrompt: String,
            maxTokens: Int,
            onPartial: suspend (String) -> Unit
        ): LlamaNativeResult {
            onPartial("Hello ")
            onPartial("Hello JNI")
            return LlamaNativeResult(ok = true, text = "Hello JNI", ttftMs = 12, durationMs = 45, chunkCount = 2)
        }

        override fun cancelJni() {
            jniCancelCount++
        }

        override suspend fun streamQwenLoopback(
            prompt: String,
            maxTokens: Int,
            cancelled: AtomicBoolean,
            onPartial: suspend (String) -> Unit
        ): QwenLocalResult = QwenLocalResult(
            ok = true,
            text = "Loopback Qwen",
            ttftMs = 20,
            durationMs = 80,
            promptTokens = 5,
            completionTokens = 3,
            promptTokPerSec = 100.0,
            genTokPerSec = 50.0
        )

        override suspend fun streamGeminiNano(
            prompt: String,
            onPartial: suspend (String) -> Unit
        ): GeminiNanoStreamResult = GeminiNanoStreamResult(
            ok = true,
            text = "Gemini Nano Reply",
            ttftMs = 15,
            durationMs = 40,
            chunkCount = 2
        )

        override suspend fun runCooperation(
            mode: CooperationMode,
            prompt: String,
            onProgress: suspend (String) -> Unit
        ): CooperationResult = CooperationResult(
            mode = mode,
            combinedText = "Coop Answer",
            qwenMs = 30,
            nanoMs = 25,
            wallMs = 35,
            qwenTokPerSec = 50.0,
            verificationNote = "coop ok"
        )

        override suspend fun searchWeb(query: String): WebSearchResponse {
            webSearchCount++
            return WebSearchResponse(
                ok = true,
                query = query,
                snippets = listOf(WebSnippet("Wikipedia", "Title", "Summary", "https://example.invalid/wiki")),
                retrievedAt = "2026-12-26T00:00:00Z",
                durationMs = 50
            )
        }

        override suspend fun streamLaptop(
            token: String,
            prompt: String,
            model: String,
            cancelled: AtomicBoolean,
            onToken: suspend (String) -> Unit
        ): RemoteChatResult {
            laptopStreamCount++
            onToken("Laptop ")
            return RemoteChatResult(
                ok = true,
                status = "completed",
                answer = "Laptop Reply",
                backend = "laptop_ollama_stream:qwen2.5:0.5b",
                verification = "verified",
                tokensUsed = 4,
                durationMs = 90
            )
        }

        override suspend fun cancelLaptop(token: String): Boolean {
            laptopCancelCount++
            return true
        }
    }

    private class RecordingSink : ChatMessageSink {
        val entries = mutableListOf<ChatEntry>()
        val perfSummaries = mutableListOf<String>()

        override fun append(entry: ChatEntry) {
            entries.add(entry)
        }

        override fun update(id: String, transform: (ChatEntry) -> ChatEntry) {
            val idx = entries.indexOfFirst { it.id == id }
            if (idx >= 0) entries[idx] = transform(entries[idx])
        }

        override fun onPerfSummary(summary: String) {
            perfSummaries.add(summary)
        }
    }

    private val topology = CpuTopology(8, 1, 5, 2, listOf(3780, 3050, 3050, 3050, 3050, 3050, 2000, 2000), 6, "1P+5M+2E")
    private val hw = MobileHardwareSnapshot(
        deviceName = "Pixel 10",
        soc = "Tensor G5",
        cpuCores = 8,
        isaHighlights = listOf("dotprod", "fp16", "i8mm"),
        vulkanVersion = "1.4.0",
        vulkanCompute = true,
        aiCoreInstalled = true,
        aiCoreVersion = "test",
        memTotalMib = 11544,
        memAvailableMib = 4096,
        lowMemory = false,
        storageFreeGib = 56.0,
        batteryPct = 80,
        isCharging = false,
        thermalStatus = "Nominal",
        thermalHeadroom = 0.2f,
        memoryPressure = "Normal",
        displayRefreshHz = 120
    )

    private fun baseReq(
        prompt: String,
        routingMode: String,
        privacyMode: OperatingPrivacyMode = OperatingPrivacyMode.PHONE_FIRST,
        laptopOnline: Boolean = true,
        geminiAvailable: Boolean = false,
        qwenLoopbackOnline: Boolean = false,
        scopedModels: List<GgufInspection> = emptyList()
    ) = ChatDispatchRequest(
        prompt = prompt,
        routingMode = routingMode,
        coopMode = CooperationMode.PARALLEL,
        jarvisSettings = JarvisSettings(privacyMode = privacyMode),
        nanoConfig = NanoLabConfig(gpuLayers = 8),
        hwSnapshot = hw,
        cpuTopology = topology,
        qwenLoopbackOnline = qwenLoopbackOnline,
        geminiAvailable = geminiAvailable,
        laptopOnline = laptopOnline,
        pairingToken = "synthetic-token",
        scopedModels = scopedModels,
        cancelFlag = AtomicBoolean(false)
    )

    @Test
    fun stopActive_cancelsJniAlwaysAndGatesLaptopCancelByPrivacyMode() = runBlocking {
        val backends = FakeBackends()
        val coordinator = ChatInferenceCoordinator(backends)
        val flag1 = AtomicBoolean(false)

        coordinator.stopActive(flag1, OperatingPrivacyMode.STRICT_OFFLINE, "tok")
        assertTrue(flag1.get())
        assertEquals(1, backends.jniCancelCount)
        assertEquals(0, backends.laptopCancelCount)

        val flag2 = AtomicBoolean(false)
        coordinator.stopActive(flag2, OperatingPrivacyMode.PHONE_FIRST, "tok")
        assertTrue(flag2.get())
        assertEquals(2, backends.jniCancelCount)
        assertEquals(1, backends.laptopCancelCount)
    }

    @Test
    fun webAndLaptopModes_failClosedUnderPhoneOnlyAndStrictOffline() = runBlocking {
        val backends = FakeBackends()
        val coordinator = ChatInferenceCoordinator(backends)

        for (mode in listOf(OperatingPrivacyMode.PHONE_ONLY, OperatingPrivacyMode.STRICT_OFFLINE)) {
            val webSink = RecordingSink()
            coordinator.dispatch(baseReq("latest news", "Web", privacyMode = mode), webSink)
            assertEquals("privacy_gate", webSink.entries.single().backend)

            val laptopSink = RecordingSink()
            coordinator.dispatch(baseReq("explain rust", "Laptop", privacyMode = mode), laptopSink)
            assertEquals("privacy_gate", laptopSink.entries.single().backend)
        }
        assertEquals(0, backends.webSearchCount)
        assertEquals(0, backends.laptopStreamCount)
    }

    @Test
    fun autoMode_solvesDeterministicLocallyWithZeroNetworkCalls() = runBlocking {
        val backends = FakeBackends()
        val coordinator = ChatInferenceCoordinator(backends)
        val sink = RecordingSink()

        coordinator.dispatch(baseReq("42 * 13", "Auto", privacyMode = OperatingPrivacyMode.PHONE_ONLY), sink)
        assertEquals(1, sink.entries.size)
        assertEquals("on_device_reflex", sink.entries.single().backend)
        assertTrue(sink.entries.single().content.contains("546"))
        assertEquals(0L, sink.entries.single().tokensUsed)
        assertEquals(0, backends.laptopStreamCount)
    }

    @Test
    fun qwenJniMode_forcesZeroGpuLayersWhenVulkanDisabledAndStreamsAnswer() = runBlocking {
        val backends = FakeBackends(jniLibrariesLoaded = true, jniVulkanLoaded = false)
        val coordinator = ChatInferenceCoordinator(backends)
        val sink = RecordingSink()
        val model = GgufInspection(
            fileName = "qwen2.5-0.5b-q4.gguf",
            absolutePath = "/app/models/qwen2.5-0.5b-q4.gguf",
            sizeBytes = 397_807_936L,
            validHeader = true,
            version = 3,
            tensorCount = 290,
            kvCount = 24,
            estimatedRamMib = 512L,
            reason = "valid"
        )

        coordinator.dispatch(baseReq("hi", "Qwen", scopedModels = listOf(model)), sink)
        assertEquals(0, backends.lastJniGpuLayers)
        assertEquals("llamacpp_jni_cpu", sink.entries.single().backend)
        assertEquals("Hello JNI", sink.entries.single().content)
        assertFalse(sink.perfSummaries.isEmpty())
    }

    @Test
    fun laptopMode_dispatchesOnlyWhenPrivacyModeAllowsLaptop() = runBlocking {
        val backends = FakeBackends()
        val coordinator = ChatInferenceCoordinator(backends)
        val sink = RecordingSink()

        coordinator.dispatch(baseReq("explain ownership", "Laptop", privacyMode = OperatingPrivacyMode.PHONE_FIRST), sink)
        assertEquals(1, backends.laptopStreamCount)
        assertEquals("Laptop Reply", sink.entries.single().content)
    }
}
