package dev.aiorchestra.mobile.data

enum class AdapterStatus(val label: String) {
    LIVE("LIVE"),
    AICORE_PRESENT("AICORE PRESENT"),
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
    val cpuThreads: Int = 4,
    val contextLength: Int = 2048,
    val batteryFloorPct: Int = 20,
    val thermalAutoThrottle: Boolean = true,
    val gpuEnabled: Boolean = true,
    val geminiNanoEnabled: Boolean = true
)

data class RoutingDecision(
    val selectedBackend: String,
    val reason: String
)

/**
 * Common heterogeneous inference backend registry & adaptive Mobile Governor
 * (Project Nano Fusion). Never fabricates TPU utilization or claims unverified
 * backend execution.
 */
object NanoFusionEngine {
    val executionProfiles = listOf(
        "Automatic",
        "Max Performance",
        "Balanced",
        "Battery Saver",
        "Privacy First",
        "CPU Only",
        "GPU First",
        "TPU First",
        "Gemini Nano First",
        "Phone Only",
        "Laptop Only",
        "Phone First",
        "Custom"
    )

    fun buildAdapterMatrix(hw: MobileHardwareSnapshot, laptopOnline: Boolean): List<InferenceAdapterSpec> = listOf(
        InferenceAdapterSpec(
            id = "reflex",
            name = "On-Device Reflex",
            hardwareClass = "CPU Deterministic",
            status = AdapterStatus.LIVE,
            detail = "Zero-LLM arithmetic, percentages, and units (1 ms, 0 tok, verified).",
            supportsDirectControl = true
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
            id = "gemini_nano",
            name = "Gemini Nano (AICore)",
            hardwareClass = "System-Managed AICore",
            status = if (hw.aiCoreInstalled) AdapterStatus.AICORE_PRESENT else AdapterStatus.UNSUPPORTED,
            detail = if (hw.aiCoreInstalled) "AICore ${hw.aiCoreVersion.take(18)} installed; ML Kit GenAI AAR requires approval." else "AICore package not present.",
            supportsDirectControl = false
        ),
        InferenceAdapterSpec(
            id = "llamacpp_cpu",
            name = "llama.cpp CPU (ARM64)",
            hardwareClass = "CPU (${hw.isaHighlights.take(3).joinToString("/")})",
            status = AdapterStatus.PENDING_APPROVAL,
            detail = "Android NDK (~600 MB) + GGUF transfer approval required for qwen2.5:0.5b.",
            supportsDirectControl = true
        ),
        InferenceAdapterSpec(
            id = "llamacpp_vulkan",
            name = "llama.cpp Vulkan GPU",
            hardwareClass = "GPU (Vulkan ${hw.vulkanVersion})",
            status = if (hw.vulkanCompute) AdapterStatus.PENDING_APPROVAL else AdapterStatus.UNSUPPORTED,
            detail = "Vulkan compute detected; NDK + PowerVR driver benchmark approval required.",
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
        laptopOnline: Boolean,
        isDeterministic: Boolean
    ): RoutingDecision {
        if (isDeterministic) {
            return RoutingDecision("on_device_reflex", "Bounded deterministic task verified locally with 0 tokens.")
        }
        if (cfg.thermalAutoThrottle && (hw.thermalStatus == "Severe" || hw.thermalStatus == "Critical")) {
            return RoutingDecision("on_device_reflex", "Thermal status ${hw.thermalStatus}: heavy inference throttled for safety.")
        }
        return when (cfg.profile) {
            "Privacy First", "Phone Only" ->
                RoutingDecision("on_device_reflex", "${cfg.profile}: data kept strictly on-device (no laptop/cloud transmission).")
            "Battery Saver" ->
                if (!hw.isCharging && hw.batteryPct in 0..cfg.batteryFloorPct)
                    RoutingDecision("on_device_reflex", "Battery ${hw.batteryPct}% ≤ floor ${cfg.batteryFloorPct}%: on-device only.")
                else if (laptopOnline)
                    RoutingDecision("laptop_ollama_stream", "Offloading to laptop to preserve phone battery (${hw.batteryPct}%).")
                else
                    RoutingDecision("on_device_reflex", "Offline battery-saver mode.")
            "Laptop Only" ->
                if (laptopOnline) RoutingDecision("laptop_ollama_stream", "Pinned to laptop bridge.")
                else RoutingDecision("offline_blocked", "Laptop Only requested, but bridge is offline.")
            else ->
                if (laptopOnline)
                    RoutingDecision("laptop_ollama_stream", "${cfg.profile}: routed to live laptop qwen2.5:0.5b (Nano NDK pending).")
                else
                    RoutingDecision("on_device_reflex", "Bridge offline; on-device deterministic Reflex active.")
        }
    }
}
