// SPDX-License-Identifier: Apache-2.0
package dev.aiorchestra.mobile.data

import java.util.Locale
import java.util.UUID
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Narrow runtime backend boundary used by [ChatInferenceCoordinator] so every
 * routing, privacy-gating, cancellation, and streaming contract can be verified
 * directly on the JVM without Android UI or live hardware dependencies.
 */
interface ChatBackends {
    val jniLibrariesLoaded: Boolean
    val jniVulkanLoaded: Boolean
    fun isJniModelLoaded(): Boolean
    suspend fun loadJniModel(path: String, nCtx: Int, nThreads: Int, nGpuLayers: Int): Boolean
    suspend fun streamJni(
        userPrompt: String,
        systemPrompt: String,
        maxTokens: Int,
        onPartial: suspend (String) -> Unit
    ): LlamaNativeResult
    fun cancelJni()

    suspend fun streamQwenLoopback(
        prompt: String,
        maxTokens: Int,
        cancelled: AtomicBoolean,
        onPartial: suspend (String) -> Unit
    ): QwenLocalResult

    suspend fun streamGeminiNano(
        prompt: String,
        onPartial: suspend (String) -> Unit
    ): GeminiNanoStreamResult

    suspend fun runCooperation(
        mode: CooperationMode,
        prompt: String,
        onProgress: suspend (String) -> Unit
    ): CooperationResult

    suspend fun searchWeb(query: String): WebSearchResponse

    suspend fun streamLaptop(
        token: String,
        prompt: String,
        model: String,
        cancelled: AtomicBoolean,
        onToken: suspend (String) -> Unit
    ): RemoteChatResult

    suspend fun cancelLaptop(token: String): Boolean
}

object LiveChatBackends : ChatBackends {
    override val jniLibrariesLoaded: Boolean get() = LlamaNativeEngine.librariesLoaded
    override val jniVulkanLoaded: Boolean get() = LlamaNativeEngine.vulkanLoaded
    override fun isJniModelLoaded(): Boolean = LlamaNativeEngine.isLoaded()

    override suspend fun loadJniModel(path: String, nCtx: Int, nThreads: Int, nGpuLayers: Int): Boolean =
        LlamaNativeEngine.loadModel(path = path, nCtx = nCtx, nThreads = nThreads, nGpuLayers = nGpuLayers)

    override suspend fun streamJni(
        userPrompt: String,
        systemPrompt: String,
        maxTokens: Int,
        onPartial: suspend (String) -> Unit
    ): LlamaNativeResult = LlamaNativeEngine.generateStream(
        userPrompt = userPrompt,
        systemPrompt = systemPrompt,
        maxTokens = maxTokens,
        onPartial = onPartial
    )

    override fun cancelJni() = LlamaNativeEngine.cancel()

    override suspend fun streamQwenLoopback(
        prompt: String,
        maxTokens: Int,
        cancelled: AtomicBoolean,
        onPartial: suspend (String) -> Unit
    ): QwenLocalResult = QwenLocalProvider.streamChat(
        prompt = prompt,
        maxTokens = maxTokens,
        cancelled = cancelled,
        onPartial = onPartial
    )

    override suspend fun streamGeminiNano(
        prompt: String,
        onPartial: suspend (String) -> Unit
    ): GeminiNanoStreamResult = GeminiNanoProvider.generateStream(prompt = prompt, onPartial = onPartial)

    override suspend fun runCooperation(
        mode: CooperationMode,
        prompt: String,
        onProgress: suspend (String) -> Unit
    ): CooperationResult = CooperationEngine.run(mode = mode, prompt = prompt, onProgress = onProgress)

    override suspend fun searchWeb(query: String): WebSearchResponse = WebSearchProvider.search(query)

    override suspend fun streamLaptop(
        token: String,
        prompt: String,
        model: String,
        cancelled: AtomicBoolean,
        onToken: suspend (String) -> Unit
    ): RemoteChatResult = OrchestraClient.streamLaptopChat(
        token = token,
        prompt = prompt,
        model = model,
        cancelled = cancelled,
        onToken = onToken
    )

    override suspend fun cancelLaptop(token: String): Boolean = OrchestraClient.cancelServerActive(token)
}

data class ChatDispatchRequest(
    val prompt: String,
    val routingMode: String,
    val coopMode: CooperationMode,
    val jarvisSettings: JarvisSettings,
    val nanoConfig: NanoLabConfig,
    val hwSnapshot: MobileHardwareSnapshot,
    val cpuTopology: CpuTopology,
    val qwenLoopbackOnline: Boolean,
    val geminiAvailable: Boolean,
    val laptopOnline: Boolean,
    val pairingToken: String,
    val scopedModels: List<GgufInspection>,
    val cancelFlag: AtomicBoolean
)

interface ChatMessageSink {
    fun append(entry: ChatEntry)
    fun update(id: String, transform: (ChatEntry) -> ChatEntry)
    fun onPerfSummary(summary: String)
}

/**
 * Coordinates Chat inference dispatch, privacy-policy enforcement, streaming
 * updates, and cancellation outside [dev.aiorchestra.mobile.MainActivity].
 */
class ChatInferenceCoordinator(
    private val backends: ChatBackends = LiveChatBackends,
    private val idGenerator: () -> String = { UUID.randomUUID().toString() }
) {
    /**
     * Cancels active local generation immediately and only signals remote
     * Laptop Bridge cancellation when permitted by [privacyMode].
     */
    suspend fun stopActive(
        cancelFlag: AtomicBoolean,
        privacyMode: OperatingPrivacyMode,
        pairingToken: String
    ) {
        cancelFlag.set(true)
        backends.cancelJni()
        if (privacyMode.allowLaptop) {
            backends.cancelLaptop(pairingToken)
        }
    }

    suspend fun dispatch(req: ChatDispatchRequest, sink: ChatMessageSink) {
        val clean = req.prompt.trim()
        if (clean.isEmpty()) return

        val local = if (req.routingMode == "Auto" || req.routingMode == "Reflex") {
            ReflexEngine.trySolve(clean)
        } else null
        if (local != null) {
            sink.onPerfSummary("Reflex · ${local.durationMs}ms · 0 tok")
            sink.append(
                ChatEntry(
                    id = idGenerator(),
                    role = "assistant",
                    content = local.answer,
                    backend = "on_device_reflex",
                    verification = local.method,
                    tokensUsed = 0,
                    durationMs = local.durationMs
                )
            )
            return
        }

        when (req.routingMode) {
            "Reflex" -> {
                sink.append(
                    ChatEntry(
                        id = idGenerator(),
                        role = "assistant",
                        content = "Phone-Only Privacy mode: deterministic Reflex handles arithmetic, percentages, and unit conversions offline.",
                        backend = "on_device_reflex",
                        verification = "not performed"
                    )
                )
            }

            "Web" -> dispatchWeb(clean, req, sink)
            "Qwen" -> dispatchQwen(clean, req, sink)
            "Coop" -> dispatchCoop(clean, req, sink)
            "Nano" -> dispatchNano(clean, sink)
            else -> dispatchAutoOrLaptop(clean, req, sink)
        }
    }

    private suspend fun dispatchWeb(clean: String, req: ChatDispatchRequest, sink: ChatMessageSink) {
        if (req.jarvisSettings.privacyMode == OperatingPrivacyMode.STRICT_OFFLINE ||
            req.jarvisSettings.privacyMode == OperatingPrivacyMode.PHONE_ONLY
        ) {
            sink.append(
                ChatEntry(
                    id = idGenerator(),
                    role = "assistant",
                    content = "Web lookup blocked by ${req.jarvisSettings.privacyMode.label} mode. Switch to Phone First or Automatic in the Jarvis tab to allow privacy-gated HTTPS lookups.",
                    backend = "privacy_gate",
                    verification = "blocked (fail-closed)"
                )
            )
            return
        }

        val streamId = idGenerator()
        sink.append(
            ChatEntry(
                id = streamId,
                role = "assistant",
                content = "Searching DuckDuckGo / Wikipedia / Open-Meteo…",
                backend = "web_search_https",
                verification = "fetching"
            )
        )
        val web = backends.searchWeb(clean)
        val sourcesBlock = if (web.ok) {
            web.snippets.joinToString("\n") { s -> "• [${s.provider}] ${s.sourceUrl}" }
        } else ""
        val synth = if (web.ok && req.geminiAvailable) {
            val synthPrompt = WebSearchProvider.buildUntrustedSynthesisPrompt(clean, web)
            val n = backends.streamGeminiNano(synthPrompt) {}
            if (n.ok && n.text.isNotBlank()) n.text.trim() else null
        } else null
        val formatted = if (web.ok) {
            if (synth != null) {
                "$synth\n\nSources (${web.retrievedAt}):\n$sourcesBlock"
            } else {
                web.snippets.joinToString("\n\n") { s ->
                    "${s.title}\n${s.summary}\nSource (${s.provider}): ${s.sourceUrl}"
                }
            }
        } else {
            web.error ?: "No web results found."
        }
        val label = if (synth != null) "web+gemini_nano_synthesis" else "web_search_https"
        sink.onPerfSummary(
            if (web.ok) "$label (${web.snippets.size} src) · ${web.durationMs}ms"
            else "Web miss · ${web.durationMs}ms"
        )
        sink.update(streamId) { m ->
            m.copy(
                content = formatted,
                backend = label,
                verification = if (web.ok) {
                    if (synth != null) "cited synthesis · untrusted evidence isolated · ${web.retrievedAt}"
                    else "live web · ${web.snippets.size} source(s) · ${web.retrievedAt}"
                } else "no match",
                tokensUsed = 0,
                durationMs = web.durationMs
            )
        }
    }

    private suspend fun dispatchQwen(clean: String, req: ChatDispatchRequest, sink: ChatMessageSink) {
        val streamId = idGenerator()
        val modelFile = req.scopedModels.firstOrNull { it.validHeader }
        if (backends.jniLibrariesLoaded && modelFile != null) {
            sink.append(
                ChatEntry(
                    id = streamId,
                    role = "assistant",
                    content = "Loading ${modelFile.fileName} via in-process JNI…",
                    backend = "llamacpp_jni_arm64",
                    verification = "loading (gpuLayers=${req.nanoConfig.gpuLayers}, threads=${req.nanoConfig.cpuThreads})"
                )
            )
            val effectiveThreads = AdaptiveCpuScheduler.selectThreads(
                topology = req.cpuTopology,
                manualOverride = req.nanoConfig.cpuThreads,
                thermalStatus = req.hwSnapshot.thermalStatus,
                batteryPct = req.hwSnapshot.batteryPct,
                isCharging = req.hwSnapshot.isCharging,
                profile = req.nanoConfig.profile
            )
            val effectiveGpuLayers = if (backends.jniVulkanLoaded) req.nanoConfig.gpuLayers else 0
            val loaded = if (backends.isJniModelLoaded()) true else {
                backends.loadJniModel(
                    path = modelFile.absolutePath,
                    nCtx = req.nanoConfig.contextLength,
                    nThreads = effectiveThreads,
                    nGpuLayers = effectiveGpuLayers
                )
            }
            if (!loaded) {
                sink.update(streamId) { m ->
                    m.copy(
                        content = "Failed to load ${modelFile.fileName} in native JNI.",
                        verification = "load error"
                    )
                }
            } else {
                val res = backends.streamJni(
                    userPrompt = clean,
                    systemPrompt = req.jarvisSettings.buildSystemPrompt(),
                    maxTokens = 128,
                    onPartial = { partial -> sink.update(streamId) { m -> m.copy(content = partial) } }
                )
                sink.onPerfSummary(
                    if (res.ok) "JNI Qwen · ttft=${res.ttftMs}ms · ${res.durationMs}ms · ${res.chunkCount} tok"
                    else "JNI error: ${res.error}"
                )
                sink.update(streamId) { m ->
                    m.copy(
                        content = if (res.ok) res.text else (res.error ?: "JNI generation error"),
                        backend = if (backends.jniVulkanLoaded && req.nanoConfig.gpuLayers > 0) "llamacpp_jni_vulkan_hybrid" else "llamacpp_jni_cpu",
                        verification = if (res.ok) "in-process JNI · ttft=${res.ttftMs}ms · gpuLayers=$effectiveGpuLayers · ${effectiveThreads}t" else "error",
                        tokensUsed = res.chunkCount.toLong(),
                        durationMs = res.durationMs
                    )
                }
            }
        } else {
            sink.append(
                ChatEntry(
                    id = streamId,
                    role = "assistant",
                    content = "…",
                    backend = "qwen2.5_0.5b_local_cpu",
                    verification = "streaming (ChatML · 127.0.0.1:8080)"
                )
            )
            val res = backends.streamQwenLoopback(
                prompt = clean,
                maxTokens = 128,
                cancelled = req.cancelFlag,
                onPartial = { partial -> sink.update(streamId) { m -> m.copy(content = partial) } }
            )
            val tg = String.format(Locale.US, "%.1f", res.genTokPerSec)
            val pp = String.format(Locale.US, "%.1f", res.promptTokPerSec)
            sink.onPerfSummary(
                if (res.ok) "Qwen · ttft=${res.ttftMs}ms · pp=${pp} t/s · tg=${tg} t/s"
                else "Qwen error: ${res.error}"
            )
            sink.update(streamId) { m ->
                m.copy(
                    content = if (res.ok) res.text else (res.error ?: "Local llama-server unavailable"),
                    backend = "qwen2.5_0.5b_local_cpu",
                    verification = if (res.ok) "completed · ttft=${res.ttftMs}ms · pp=${pp} t/s · tg=${tg} t/s" else "error",
                    tokensUsed = res.completionTokens,
                    durationMs = res.durationMs
                )
            }
        }
    }

    private suspend fun dispatchCoop(clean: String, req: ChatDispatchRequest, sink: ChatMessageSink) {
        val streamId = idGenerator()
        sink.append(
            ChatEntry(
                id = streamId,
                role = "assistant",
                content = "Starting ${req.coopMode.label}…",
                backend = "coop_${req.coopMode.name.lowercase()}",
                verification = "running"
            )
        )
        val res = backends.runCooperation(
            mode = req.coopMode,
            prompt = clean,
            onProgress = { status -> sink.update(streamId) { m -> m.copy(content = status) } }
        )
        sink.onPerfSummary("Coop (${req.coopMode.label}) · wall=${res.wallMs}ms · qwen=${res.qwenMs}ms · nano=${res.nanoMs}ms")
        sink.update(streamId) { m ->
            m.copy(
                content = res.combinedText,
                backend = "coop_${req.coopMode.name.lowercase()}",
                verification = res.verificationNote,
                tokensUsed = 0,
                durationMs = res.wallMs
            )
        }
    }

    private suspend fun dispatchNano(clean: String, sink: ChatMessageSink) {
        val streamId = idGenerator()
        sink.append(
            ChatEntry(
                id = streamId,
                role = "assistant",
                content = "…",
                backend = "gemini_nano_aicore",
                verification = "streaming (on-device AICore)"
            )
        )
        val res = backends.streamGeminiNano(clean) { partial ->
            sink.update(streamId) { m -> m.copy(content = partial) }
        }
        sink.onPerfSummary(
            if (res.ok) "Nano · ttft=${res.ttftMs}ms · total=${res.durationMs}ms · ${res.chunkCount} chunks"
            else "Nano unavailable"
        )
        sink.update(streamId) { m ->
            m.copy(
                content = if (res.ok) res.text else (res.error ?: "Gemini Nano unavailable"),
                backend = "gemini_nano_aicore",
                verification = if (res.ok)
                    "completed · ttft=${res.ttftMs}ms · ${res.chunkCount} chunks (AICore system-managed)"
                else "unavailable",
                tokensUsed = res.chunkCount.toLong(),
                durationMs = res.durationMs
            )
        }
    }

    private suspend fun dispatchAutoOrLaptop(clean: String, req: ChatDispatchRequest, sink: ChatMessageSink) {
        val rawDecision = if (req.routingMode == "Laptop") {
            if (!req.jarvisSettings.privacyMode.allowLaptop) {
                RoutingDecision(
                    "privacy_blocked",
                    "Laptop Bridge blocked by ${req.jarvisSettings.privacyMode.label} privacy policy."
                )
            } else {
                RoutingDecision("laptop_ollama_stream", "Pinned to laptop bridge.")
            }
        } else {
            NanoFusionEngine.decideRoute(
                cfg = req.nanoConfig,
                hw = req.hwSnapshot,
                topology = req.cpuTopology,
                qwenLocalOnline = req.qwenLoopbackOnline,
                geminiAvailable = req.geminiAvailable,
                laptopOnline = req.laptopOnline && req.jarvisSettings.privacyMode.allowLaptop,
                isDeterministic = false
            )
        }
        val decision = NanoFusionEngine.enforcePrivacyPolicy(rawDecision, req.jarvisSettings.privacyMode)
        when (decision.selectedBackend) {
            "qwen_local_cpu" -> {
                val streamId = idGenerator()
                sink.append(ChatEntry(streamId, "assistant", "…", "qwen2.5_0.5b_local_cpu", decision.reason))
                val res = backends.streamQwenLoopback(clean, maxTokens = 128, cancelled = req.cancelFlag) { partial ->
                    sink.update(streamId) { m -> m.copy(content = partial) }
                }
                val tg = String.format(Locale.US, "%.1f", res.genTokPerSec)
                sink.onPerfSummary("Auto→Qwen · ttft=${res.ttftMs}ms · tg=${tg} t/s")
                sink.update(streamId) { m ->
                    m.copy(
                        content = if (res.ok) res.text else (res.error ?: "Qwen error"),
                        verification = "${decision.reason} · tg=${tg} t/s",
                        tokensUsed = res.completionTokens,
                        durationMs = res.durationMs
                    )
                }
            }

            "gemini_nano_aicore" -> {
                val streamId = idGenerator()
                sink.append(ChatEntry(streamId, "assistant", "…", "gemini_nano_aicore", decision.reason))
                val res = backends.streamGeminiNano(clean) { partial ->
                    sink.update(streamId) { m -> m.copy(content = partial) }
                }
                sink.onPerfSummary("Auto→Nano · ttft=${res.ttftMs}ms · total=${res.durationMs}ms")
                sink.update(streamId) { m ->
                    m.copy(
                        content = if (res.ok) res.text else (res.error ?: "Gemini Nano unavailable"),
                        verification = "${decision.reason} · ttft=${res.ttftMs}ms",
                        tokensUsed = res.chunkCount.toLong(),
                        durationMs = res.durationMs
                    )
                }
            }

            "coop_parallel" -> {
                val streamId = idGenerator()
                sink.append(ChatEntry(streamId, "assistant", "Running parallel Qwen + Nano…", "coop_parallel", decision.reason))
                val res = backends.runCooperation(CooperationMode.PARALLEL, clean) {}
                sink.onPerfSummary("Auto→Parallel · wall=${res.wallMs}ms")
                sink.update(streamId) { m ->
                    m.copy(content = res.combinedText, verification = res.verificationNote, durationMs = res.wallMs)
                }
            }

            "laptop_ollama_stream" -> {
                if (!NanoFusionEngine.isRemoteExecutionPermitted(decision, req.jarvisSettings.privacyMode)) {
                    sink.append(
                        ChatEntry(
                            id = idGenerator(),
                            role = "assistant",
                            content = "Remote Laptop Bridge blocked by ${req.jarvisSettings.privacyMode.label} mode.",
                            backend = "privacy_gate",
                            verification = "blocked (fail-closed)"
                        )
                    )
                } else {
                    val streamId = idGenerator()
                    sink.append(ChatEntry(streamId, "assistant", "…", "laptop_ollama_stream:qwen2.5:0.5b", "streaming"))
                    val res = backends.streamLaptop(
                        token = req.pairingToken,
                        prompt = clean,
                        model = "qwen2.5:0.5b",
                        cancelled = req.cancelFlag,
                        onToken = { partial -> sink.update(streamId) { m -> m.copy(content = partial) } }
                    )
                    sink.update(streamId) { m ->
                        m.copy(
                            content = res.answer,
                            backend = res.backend,
                            verification = "${res.status} · ${res.verification}",
                            tokensUsed = res.tokensUsed,
                            durationMs = res.durationMs
                        )
                    }
                }
            }

            else -> {
                sink.append(
                    ChatEntry(
                        id = idGenerator(),
                        role = "assistant",
                        content = decision.reason.ifBlank { "No permitted local backend available (fail-closed)." },
                        backend = if (decision.selectedBackend == "on_device_reflex") "on_device_reflex" else "privacy_gate",
                        verification = "blocked (fail-closed)"
                    )
                )
            }
        }
    }
}
