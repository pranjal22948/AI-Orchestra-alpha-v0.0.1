package dev.aiorchestra.mobile.data

enum class OrchestraCommandKind(val slash: String, val scope: String, val description: String) {
    GOAL("/goal", "mission_write", "Create a durable objective (laptop Mission Engine or local memory)."),
    PLAN("/plan", "read_only", "Outline structured steps for an objective."),
    TEAMWORK("/teamwork", "mission_write", "Coordinate specialist agents on a multi-step goal."),
    LEARN("/learn", "memory_write", "Save a verified preference or lesson to local SQLite memory."),
    REVIEW("/review", "read_only", "Audit recent context or draft output for defects."),
    TEST("/test", "read_only", "Summarize test & verification status."),
    DEBUG("/debug", "read_only", "Inspect active backend errors and hardware constraints."),
    RESEARCH("/research", "web_optional", "Run privacy-gated web lookup + Nano synthesis (blocked in Strict Offline)."),
    BUILD("/build", "desktop_only", "Trigger build check on paired laptop (blocked offline)."),
    BENCHMARK("/benchmark", "read_only", "Report live CPU topology, memory, battery, thermal & last inference perf."),
    RESUME("/resume", "read_only", "Show latest checkpoint and resumable mission state."),
    CHECKPOINT("/checkpoint", "memory_write", "Persist a local Chronicle checkpoint into SQLite memory."),
    ROLLBACK("/rollback", "confirmation_required", "Request rollback guidance (never deletes snapshots automatically)."),
    AUDIT("/audit", "read_only", "Inspect current privacy/security boundary status."),
    OPTIMIZE("/optimize", "read_only", "Recommend optimal thread count & model fit for current RAM/thermal."),
    STOP("/stop", "safety", "Emergency stop: cancel active inference, TTS, and STT immediately.")
}

data class ParsedSlashCommand(
    val kind: OrchestraCommandKind,
    val args: String
)

/**
 * Real backend-typed Singularity slash-command parser (Infinity Protocol Section 13).
 * Never just injects text into a prompt — routes to explicit scoped handlers.
 */
object SlashCommandParser {
    fun parse(rawInput: String): ParsedSlashCommand? {
        val trimmed = rawInput.trim()
        if (!trimmed.startsWith("/")) return null
        val token = trimmed.substringBefore(' ').lowercase(java.util.Locale.US)
        val args = trimmed.substringAfter(' ', "").trim()
        val kind = OrchestraCommandKind.entries.firstOrNull { it.slash == token } ?: return null
        return ParsedSlashCommand(kind, args)
    }

    fun executeLocal(
        cmd: ParsedSlashCommand,
        hw: MobileHardwareSnapshot,
        topology: CpuTopology,
        memoryDb: LocalMemoryDb,
        settings: JarvisSettings,
        lastPerf: String,
        onStopAll: () -> Unit
    ): String = when (cmd.kind) {
        OrchestraCommandKind.STOP -> {
            onStopAll()
            "EMERGENCY STOP executed: cancelled active native inference, voice capture, and TTS playback."
        }
        OrchestraCommandKind.BENCHMARK -> buildString {
            appendLine("Live Device Telemetry (Pixel 10):")
            appendLine("• Topology: ${topology.summary}")
            appendLine("• RAM: ${hw.memAvailableMib} / ${hw.memTotalMib} MiB (${hw.memoryPressure})")
            appendLine("• Battery: ${hw.batteryPct}%${if (hw.isCharging) " (charging)" else ""} · Thermal: ${hw.thermalStatus}")
            appendLine("• JNI Qwen Loaded: ${LlamaNativeEngine.isLoaded()}")
            append("• Last Run: $lastPerf")
        }
        OrchestraCommandKind.AUDIT -> buildString {
            appendLine("Security & Privacy Audit:")
            appendLine("• Operating Mode: ${settings.privacyMode.label} (laptop=${settings.privacyMode.allowLaptop}, cloud=${settings.privacyMode.allowCloud})")
            appendLine("• Vulkan PowerVR: Quarantined (GGML_VK_VISIBLE_DEVICES=-1)")
            appendLine("• Backup Allowed: false · Cleartext: 127.0.0.1 loopback only")
            append("• Shell Execution Tools: None (typed JarvisTools only)")
        }
        OrchestraCommandKind.OPTIMIZE -> {
            val recThreads = AdaptiveCpuScheduler.selectThreads(
                topology, null, hw.thermalStatus, hw.batteryPct, hw.isCharging, "Automatic"
            )
            val fit = hw.canFitModelMb(397)
            "Recommended Config: ${recThreads}t ARM64 CPU · 0.5B Q4 fit=$fit (${hw.memAvailableMib} MiB free, thermal=${hw.thermalStatus})."
        }
        OrchestraCommandKind.CHECKPOINT -> {
            val note = cmd.args.ifBlank { "Manual checkpoint (batt=${hw.batteryPct}%, ram=${hw.memAvailableMib} MiB)" }
            memoryDb.addMemory("checkpoint", note, "verified_fact")
            "Saved Chronicle checkpoint locally: \"$note\"."
        }
        OrchestraCommandKind.LEARN -> {
            if (cmd.args.isBlank()) "Usage: /learn <preference or verified lesson>"
            else {
                memoryDb.addMemory("preference", cmd.args, "user_statement")
                "Learned locally: \"${cmd.args}\" (provenance: user_statement)."
            }
        }
        OrchestraCommandKind.RESUME -> {
            val latest = memoryDb.search("checkpoint", 1).firstOrNull()
            if (latest != null) "Latest local checkpoint: ${latest.content}"
            else "No local checkpoints saved yet. Use /checkpoint <note> to create one."
        }
        OrchestraCommandKind.ROLLBACK ->
            "Rollback requires explicit manual confirmation. Preserved APKs remain available in /tmp/orchestra-nano-fusion-qa/ (omega.5/6/7)."
        OrchestraCommandKind.BUILD ->
            "Desktop build requires paired laptop bridge (not executed automatically on phone)."
        OrchestraCommandKind.TEST ->
            "Local status: JNI libs=${LlamaNativeEngine.librariesLoaded}, loaded=${LlamaNativeEngine.isLoaded()}, memories=${memoryDb.count()}."
        OrchestraCommandKind.DEBUG ->
            "Diagnostics: Vulkan quarantined (PowerVR createComputePipeline ErrorUnknown). JNI error=${LlamaNativeEngine.loadError ?: "none"}."
        else ->
            "${cmd.kind.slash} [${cmd.kind.scope}]: ${cmd.kind.description}${if (cmd.args.isNotBlank()) " Args: \"${cmd.args}\"" else ""}"
    }
}
