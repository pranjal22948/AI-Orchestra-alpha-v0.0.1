package dev.aiorchestra.mobile.data

enum class AdapterStatus(val label: String) {
    LIVE("LIVE"),
    AICORE_READY("AICORE READY"),
    UNBUILT("UNBUILT"),
    PENDING_APPROVAL("PENDING APPROVAL"),
    UNSUPPORTED("UNSUPPORTED")
}

data class InferenceAdapterSpec(
    val id: String,
    val name: String,
    val hardwareClass: String,
    val status: AdapterStatus,
    val detail: String,
    val supportsDirectControl: Boolean
)

data class NanoLabConfig(
    val profile: String = "Automatic",
    val cpuThreads: Int = 6,
    val gpuLayers: Int = 0,
    val contextLength: Int = 2048,
    val batchSize: Int = 512,
    val batteryFloorPct: Int = 20,
    val thermalAutoThrottle: Boolean = true,
    val gpuEnabled: Boolean = false,
    val geminiNanoEnabled: Boolean = true
)

data class RoutingDecision(
    val selectedBackend: String,
    val reason: String,
    val effectiveThreads: Int = 0
)

/**
 * Common heterogeneous inference backend registry & adaptive Mobile Governor
 * (Project Nano Fusion Phase IV). Never fabricates TPU utilization or claims
 * unverified Vulkan GPU execution.
 */
object NanoFusionEngine {
    val executionProfiles = listOf(
        "Automatic",
        "Maximum Performance",
        "Balanced",
        "Battery Saver",
        "Phone Only",
        "Privacy First",
        "CPU Only",
        "GPU First",
        "Gemini Nano First",
        "Parallel Intelligence",
        "Custom"
    )

    fun buildAdapterMatrix(
        hw: MobileHardwareSnapshot,
        topology: CpuTopology,
        qwenLocalOnline: Boolean,
        geminiAvailable: Boolean,
        laptopOnline: Boolean
    ): List<InferenceAdapterSpec> = listOf(
        InferenceAdapterSpec(
            id = "reflex",
            name = "On-Device Reflex",
            hardwareClass = "CPU Deterministic",
            status = AdapterStatus.LIVE,
            detail = "Zero-LLM arithmetic, percentages, and units (1 ms, 0 tok, verified).",
            supportsDirectControl = true
        ),
        InferenceAdapterSpec(
            id = "gemini_nano",
            name = "Gemini Nano (AICore)",
            hardwareClass = "System-Managed AICore",
            status = if (geminiAvailable) AdapterStatus.LIVE else if (hw.aiCoreInstalled) AdapterStatus.AICORE_READY else AdapterStatus.UNSUPPORTED,
            detail = if (geminiAvailable) "ML Kit GenAI Prompt API 1.0.0 ready (offline). Accelerator placement is AICore system-managed."
            else "AICore ${hw.aiCoreVersion.take(18)}; tap Re-probe to check model availability.",
            supportsDirectControl = false
        ),
        InferenceAdapterSpec(
            id = "llamacpp_cpu",
            name = "llama.cpp CPU (JNI ARM64)",
            hardwareClass = "CPU (${topology.summary})",
            status = if (LlamaNativeEngine.librariesLoaded || qwenLocalOnline) AdapterStatus.LIVE else AdapterStatus.PENDING_APPROVAL,
            detail = if (LlamaNativeEngine.librariesLoaded) "Self-contained in-process libllama.so bundled (armv8.2+dotprod+fp16+i8mm). Zero ADB required."
            else if (qwenLocalOnline) "Loopback llama-server online (ChatML SSE)." else "JNI libs missing.",
            supportsDirectControl = true
        ),
        InferenceAdapterSpec(
            id = "llamacpp_vulkan",
            name = "llama.cpp Vulkan GPU",
            hardwareClass = "GPU (Vulkan ${hw.vulkanVersion})",
            status = if (LlamaNativeEngine.vulkanLoaded && hw.vulkanCompute) AdapterStatus.LIVE else AdapterStatus.UNSUPPORTED,
            detail = if (LlamaNativeEngine.vulkanLoaded) "PowerVR Vulkan active."
            else "Disabled for stability: PowerVR DXT-48-1536 threw vk::Device::createComputePipeline: ErrorUnknown on live omega.3 test. CPU fallback active.",
            supportsDirectControl = LlamaNativeEngine.vulkanLoaded && hw.vulkanCompute
        ),
        InferenceAdapterSpec(
            id = "laptop_ollama",
            name = "Laptop Bridge (qwen2.5:0.5b)",
            hardwareClass = "Remote Loopback",
            status = if (laptopOnline) AdapterStatus.LIVE else AdapterStatus.PENDING_APPROVAL,
            detail = if (laptopOnline) "Live NDJSON streaming over authenticated ADB reverse." else "Start laptop bridge + adb reverse tcp:8787 tcp:8787.",
            supportsDirectControl = true
        ),
        InferenceAdapterSpec(
            id = "litert_lm",
            name = "LiteRT / LiteRT-LM",
            hardwareClass = "Delegate Runtime",
            status = AdapterStatus.PENDING_APPROVAL,
            detail = "Only metadata JAR cached locally; runtime AAR requires approval.",
            supportsDirectControl = false
        ),
        InferenceAdapterSpec(
            id = "direct_tpu",
            name = "Direct TPU Delegate",
            hardwareClass = "Tensor G5 TPU",
            status = AdapterStatus.UNSUPPORTED,
            detail = "No public API for arbitrary custom GGUF execution on Tensor G5 TPU.",
            supportsDirectControl = false
        )
    )

    fun decideRoute(
        cfg: NanoLabConfig,
        hw: MobileHardwareSnapshot,
        topology: CpuTopology,
        qwenLocalOnline: Boolean,
        geminiAvailable: Boolean,
        laptopOnline: Boolean,
        isDeterministic: Boolean
    ): RoutingDecision {
        val threads = AdaptiveCpuScheduler.selectThreads(
            topology = topology,
            manualOverride = cfg.cpuThreads,
            thermalStatus = hw.thermalStatus,
            batteryPct = hw.batteryPct,
            isCharging = hw.isCharging,
            profile = cfg.profile
        )
        if (isDeterministic) {
            return RoutingDecision("on_device_reflex", "Bounded deterministic task verified locally with 0 tokens.", threads)
        }
        if (cfg.thermalAutoThrottle && (hw.thermalStatus == "Severe" || hw.thermalStatus == "Critical")) {
            return RoutingDecision("on_device_reflex", "Thermal status ${hw.thermalStatus}: heavy inference throttled for safety.", threads)
        }
        return when (cfg.profile) {
            "Parallel Intelligence" ->
                if (qwenLocalOnline && geminiAvailable)
                    RoutingDecision("coop_parallel", "Concurrent Qwen2.5 0.5B (${threads}t) + Gemini Nano (AICore).", threads)
                else if (geminiAvailable)
                    RoutingDecision("gemini_nano_aicore", "Qwen offline; falling back to Gemini Nano.", threads)
                else if (qwenLocalOnline)
                    RoutingDecision("qwen_local_cpu", "Gemini Nano unavailable; using Qwen CPU (${threads}t).", threads)
                else
                    RoutingDecision("on_device_reflex", "No LLM backend ready; Reflex active.", threads)
            "CPU Only" ->
                if (qwenLocalOnline) RoutingDecision("qwen_local_cpu", "CPU Only: Qwen2.5 0.5B ARMv9 (${threads}t).", threads)
                else RoutingDecision("on_device_reflex", "CPU Only requested; local llama-server offline.", threads)
            "GPU First" ->
                RoutingDecision(
                    if (qwenLocalOnline) "qwen_local_cpu" else if (geminiAvailable) "gemini_nano_aicore" else "on_device_reflex",
                    "Vulkan libggml-vulkan.so unbuilt; safely downgraded from GPU First.",
                    threads
                )
            "Gemini Nano First" ->
                if (geminiAvailable) RoutingDecision("gemini_nano_aicore", "Gemini Nano First (AICore system-managed).", threads)
                else if (qwenLocalOnline) RoutingDecision("qwen_local_cpu", "Gemini Nano unavailable; fallback to Qwen (${threads}t).", threads)
                else RoutingDecision("on_device_reflex", "No on-device LLM ready; Reflex active.", threads)
            "Privacy First", "Phone Only" ->
                if (geminiAvailable) RoutingDecision("gemini_nano_aicore", "${cfg.profile}: kept strictly on-device via Gemini Nano.", threads)
                else if (qwenLocalOnline) RoutingDecision("qwen_local_cpu", "${cfg.profile}: kept strictly on-device via Qwen (${threads}t).", threads)
                else RoutingDecision("on_device_reflex", "${cfg.profile}: deterministic Reflex only.", threads)
            "Battery Saver" ->
                if (!hw.isCharging && hw.batteryPct in 0..cfg.batteryFloorPct)
                    RoutingDecision("on_device_reflex", "Battery ${hw.batteryPct}% ≤ floor ${cfg.batteryFloorPct}%: Reflex only.", threads)
                else if (geminiAvailable)
                    RoutingDecision("gemini_nano_aicore", "Battery Saver: AICore Gemini Nano preferred.", threads)
                else if (laptopOnline)
                    RoutingDecision("laptop_ollama_stream", "Offloading to laptop to preserve battery (${hw.batteryPct}%).", threads)
                else
                    RoutingDecision("on_device_reflex", "Offline battery-saver mode.", threads)
            else -> // Automatic, Maximum Performance, Balanced, Custom
                if (qwenLocalOnline && cfg.profile == "Maximum Performance")
                    RoutingDecision("qwen_local_cpu", "Max Performance: Qwen2.5 0.5B ARMv9 (${threads}t).", threads)
                else if (geminiAvailable)
                    RoutingDecision("gemini_nano_aicore", "${cfg.profile}: Gemini Nano on-device.", threads)
                else if (qwenLocalOnline)
                    RoutingDecision("qwen_local_cpu", "${cfg.profile}: Qwen2.5 0.5B (${threads}t).", threads)
                else if (laptopOnline)
                    RoutingDecision("laptop_ollama_stream", "${cfg.profile}: routed to laptop bridge.", threads)
                else
                    RoutingDecision("on_device_reflex", "Offline; deterministic Reflex active.", threads)
        }
    }

    private val knownBackends = setOf(
        "on_device_reflex",
        "qwen_local_cpu",
        "gemini_nano_aicore",
        "coop_parallel",
        "laptop_ollama_stream",
        "privacy_blocked"
    )

    /**
     * Final privacy-gate boundary before any inference dispatch:
     * - Blocks remote Laptop Bridge transmission when [privacyMode.allowLaptop] is false
     *   (STRICT_OFFLINE, PHONE_ONLY).
     * - Fails closed on any unknown backend identifier.
     */
    fun enforcePrivacyPolicy(
        decision: RoutingDecision,
        privacyMode: OperatingPrivacyMode
    ): RoutingDecision {
        if (decision.selectedBackend !in knownBackends) {
            return RoutingDecision(
                selectedBackend = "privacy_blocked",
                reason = "Unknown backend '${decision.selectedBackend}' blocked (fail-closed).",
                effectiveThreads = 0
            )
        }
        if (decision.selectedBackend == "laptop_ollama_stream" && !privacyMode.allowLaptop) {
            return RoutingDecision(
                selectedBackend = "privacy_blocked",
                reason = "Remote Laptop Bridge blocked by ${privacyMode.label} privacy policy.",
                effectiveThreads = 0
            )
        }
        return decision
    }

    fun isRemoteExecutionPermitted(
        decision: RoutingDecision,
        privacyMode: OperatingPrivacyMode
    ): Boolean = enforcePrivacyPolicy(decision, privacyMode).selectedBackend == "laptop_ollama_stream"
}
