// SPDX-License-Identifier: Apache-2.0
package dev.aiorchestra.mobile.protocol

/**
 * Single-source protocol schema mirror generated from `crates/orchestra-protocol/src/lib.rs` (v2.1.0).
 * Unsupported hardware metrics MUST use [MetricValue.Unavailable], never zero.
 */
object OrchestraProtocol {
    const val PROTOCOL_VERSION = "2.1.0"
    const val SUPPORTED_MIN_PROTOCOL_VERSION = "2.0.0"
    const val MIN_BATCH_INTERVAL_MS = 16L
    const val DEFAULT_BATCH_INTERVAL_MS = 20L
    const val MAX_BATCH_INTERVAL_MS = 33L
}

sealed class MetricValue<out T> {
    data class Available<T>(val value: T) : MetricValue<T>()
    data class Unavailable(val reason: String) : MetricValue<Nothing>()

    fun isAvailable(): Boolean = this is Available

    fun toJsonString(): String = when (this) {
        is Available -> "{\"status\":\"available\",\"value\":$value}"
        is Unavailable -> "{\"status\":\"unavailable\",\"reason\":\"${escapeJson(reason)}\"}"
    }
}

enum class ExecutionMode(val wireName: String) {
    STRICT_OFFLINE("STRICT_OFFLINE"),
    PHONE_ONLY("PHONE_ONLY"),
    DESKTOP_ASSISTED("DESKTOP_ASSISTED"),
    HYBRID("HYBRID");

    fun allowsNetwork(): Boolean = this == DESKTOP_ASSISTED || this == HYBRID

    companion object {
        fun parse(raw: String?): ExecutionMode =
            values().firstOrNull { it.wireName.equals(raw?.trim(), ignoreCase = true) }
                ?: STRICT_OFFLINE
    }
}

enum class ExecutionTier(val wireName: String) {
    TIER0_REFLEX("tier0_reflex"),
    TIER1_REASONING("tier1_reasoning"),
    TIER2_DEEP_MISSION("tier2_deep_mission"),
    TIER3_OMEGA_RESEARCH("tier3_omega_research");

    companion object {
        fun parse(raw: String?): ExecutionTier =
            values().firstOrNull { it.wireName.equals(raw?.trim(), ignoreCase = true) }
                ?: TIER0_REFLEX
    }
}

data class MissionRequestDto(
    val requestId: String,
    val objective: String,
    val executionMode: ExecutionMode,
    val requestedTier: ExecutionTier? = null,
    val preferredModel: String? = null,
    val requiresTools: Boolean = false,
    val requiresRemote: Boolean = false,
    val workspaceRoot: String? = null,
    val protocolVersion: String = OrchestraProtocol.PROTOCOL_VERSION,
) {
    fun toJson(): String {
        val tierVal = requestedTier?.let { "\"${it.wireName}\"" } ?: "null"
        val modelVal = preferredModel?.let { "\"${escapeJson(it)}\"" } ?: "null"
        val wsVal = workspaceRoot?.let { "\"${escapeJson(it)}\"" } ?: "null"
        return buildString {
            append("{")
            append("\"protocol_version\":\"${escapeJson(protocolVersion)}\",")
            append("\"request_id\":\"${escapeJson(requestId)}\",")
            append("\"objective\":\"${escapeJson(objective)}\",")
            append("\"execution_mode\":\"${executionMode.wireName}\",")
            append("\"requested_tier\":$tierVal,")
            append("\"preferred_model\":$modelVal,")
            append("\"requires_tools\":$requiresTools,")
            append("\"requires_remote\":$requiresRemote,")
            append("\"workspace_root\":$wsVal")
            append("}")
        }
    }
}

data class CoreCapabilitiesDto(
    val coreVersion: String,
    val protocolVersion: String,
    val privacyMode: ExecutionMode,
    val batchIntervalMs: Long,
    val nativeLoaded: Boolean,
)

data class SubmitRequestOutcome(
    val ok: Boolean,
    val protocolVersion: String,
    val requestId: String,
    val tier: ExecutionTier,
    val executionMode: ExecutionMode,
    val errorCode: String? = null,
    val errorMessage: String? = null,
)

data class CancelRequestOutcome(
    val ok: Boolean,
    val requestId: String,
    val wasActive: Boolean,
    val flushedImmediately: Boolean,
)

data class ResourceSnapshotDto(
    val protocolVersion: String,
    val timestampMs: Long,
    val availableRamMb: MetricValue<Long>,
    val totalRamMb: MetricValue<Long>,
    val availableVramMb: MetricValue<Long>,
    val totalVramMb: MetricValue<Long>,
    val cpuUtilizationPct: MetricValue<Float>,
    val thermalCelsius: MetricValue<Float>,
    val batteryPct: MetricValue<Int>,
    val activeRequests: Int,
) {
    fun toJson(): String = buildString {
        append("{")
        append("\"protocol_version\":\"${escapeJson(protocolVersion)}\",")
        append("\"timestamp_ms\":$timestampMs,")
        append("\"available_ram_mb\":${availableRamMb.toJsonString()},")
        append("\"total_ram_mb\":${totalRamMb.toJsonString()},")
        append("\"available_vram_mb\":${availableVramMb.toJsonString()},")
        append("\"total_vram_mb\":${totalVramMb.toJsonString()},")
        append("\"cpu_utilization_pct\":${cpuUtilizationPct.toJsonString()},")
        append("\"thermal_celsius\":${thermalCelsius.toJsonString()},")
        append("\"battery_pct\":${batteryPct.toJsonString()},")
        append("\"active_requests\":$activeRequests")
        append("}")
    }
}

private fun escapeJson(raw: String): String =
    raw.replace("\\", "\\\\")
        .replace("\"", "\\\"")
        .replace("\n", "\\n")
        .replace("\r", "\\r")
        .replace("\t", "\\t")

/**
 * Kotlin JNI bridge to `crates/orchestra-ffi-android` (`liborchestra_core_android.so`).
 * Fails closed to a deterministic Kotlin protocol fallback when the ARM64 Rust `.so`
 * has not yet been linked with Android NDK, preserving all existing APK functionality.
 */
object OrchestraRustCore {
    @Volatile
    private var nativeLoaded: Boolean = false

    @Volatile
    private var privacyMode: ExecutionMode = ExecutionMode.STRICT_OFFLINE

    private val activeRequests = linkedSetOf<String>()

    init {
        nativeLoaded = try {
            System.loadLibrary("orchestra_core_android")
            true
        } catch (_: UnsatisfiedLinkError) {
            false
        }
    }

    fun isNativeLoaded(): Boolean = nativeLoaded

    /**
     * Exercises all 9 native ARM64 Rust JNI entrypoints with synthetic test fixtures
     * (never touches personal chats or credentials) and returns a summary map.
     */
    fun runPhysicalJniSelfTest(): Map<String, Any> {
        val t0 = System.nanoTime()
        if (!nativeLoaded) {
            return mapOf("ok" to false, "native_loaded" to false, "reason" to "UnsatisfiedLinkError")
        }
        val initRes = nativeInitCore("{\"privacy_mode\":\"STRICT_OFFLINE\",\"batch_interval_ms\":20}")
        val capsRes = nativeGetCapabilities()
        val modeRes = nativeSetPrivacyMode("STRICT_OFFLINE")
        val blockedReq = MissionRequestDto(
            requestId = "px10-selftest-blocked",
            objective = "remote ping",
            executionMode = ExecutionMode.DESKTOP_ASSISTED,
            requiresRemote = true,
        ).toJson()
        val blockedRes = nativeSubmitRequest(blockedReq, 1000L)
        val localReq = MissionRequestDto(
            requestId = "px10-selftest-local",
            objective = "reflex check",
            executionMode = ExecutionMode.STRICT_OFFLINE,
            requestedTier = ExecutionTier.TIER0_REFLEX,
        ).toJson()
        val localRes = nativeSubmitRequest(localReq, 1010L)
        val cancelRes = nativeCancelRequest("px10-selftest-local", "selftest_cancel", 1015L)
        val memRecRes = nativeRecordMemory(
            "px10-selftest-key",
            "synthetic test fixture",
            "selftest",
            "procedural_trusted",
            1020L,
        )
        val memQueryRes = nativeQueryMemory("synthetic test", 4)
        val resSnap = nativeGetResourceStatus(2000L, 11544L, 33.2f, 45, 1025L)
        val drained = nativeDrainUiEvents(1050L, true)
        val elapsedUs = (System.nanoTime() - t0) / 1000L

        val allOk = initRes.contains("\"protocol_version\":\"2.1.0\"") &&
            capsRes.contains("\"target_arch\":\"aarch64\"") &&
            modeRes.contains("\"ok\":true") &&
            blockedRes.contains("PRIVACY_MODE_BLOCKED") &&
            localRes.contains("\"ok\":true") &&
            cancelRes.contains("\"was_active\":true") &&
            memRecRes.contains("\"trust\":\"untrusted_external\"") &&
            memQueryRes.contains("px10-selftest-key") &&
            resSnap.contains("\"status\":\"unavailable\"") &&
            drained.startsWith("[")

        return mapOf(
            "ok" to allOk,
            "native_loaded" to true,
            "elapsed_us" to elapsedUs,
            "jni_functions_tested" to 9,
            "arch_aarch64" to capsRes.contains("\"target_arch\":\"aarch64\""),
            "privacy_blocked" to blockedRes.contains("PRIVACY_MODE_BLOCKED"),
            "cancel_ok" to cancelRes.contains("\"was_active\":true"),
            "trust_clamped" to memRecRes.contains("\"trust\":\"untrusted_external\""),
            "unavailable_vram" to resSnap.contains("\"status\":\"unavailable\""),
        )
    }

    @JvmStatic
    private external fun nativeInitCore(configJson: String): String

    @JvmStatic
    private external fun nativeGetCapabilities(): String

    @JvmStatic
    private external fun nativeSetPrivacyMode(mode: String): String

    @JvmStatic
    private external fun nativeSubmitRequest(requestJson: String, nowMs: Long): String

    @JvmStatic
    private external fun nativeCancelRequest(requestId: String, reason: String, nowMs: Long): String

    @JvmStatic
    private external fun nativeRecordMemory(
        key: String,
        content: String,
        source: String,
        trust: String,
        timestampMs: Long,
    ): String

    @JvmStatic
    private external fun nativeQueryMemory(query: String, limit: Int): String

    @JvmStatic
    private external fun nativeGetResourceStatus(
        availRamMb: Long,
        totalRamMb: Long,
        thermalCelsius: Float,
        batteryPct: Int,
        timestampMs: Long,
    ): String

    @JvmStatic
    private external fun nativeDrainUiEvents(nowMs: Long, force: Boolean): String

    fun initCore(
        mode: ExecutionMode = ExecutionMode.STRICT_OFFLINE,
        batchIntervalMs: Long = OrchestraProtocol.DEFAULT_BATCH_INTERVAL_MS,
    ): CoreCapabilitiesDto {
        privacyMode = mode
        val clampedInterval = batchIntervalMs.coerceIn(
            OrchestraProtocol.MIN_BATCH_INTERVAL_MS,
            OrchestraProtocol.MAX_BATCH_INTERVAL_MS,
        )
        if (nativeLoaded) {
            val cfg = "{\"privacy_mode\":\"${mode.wireName}\",\"batch_interval_ms\":$clampedInterval}"
            nativeInitCore(cfg)
        }
        return CoreCapabilitiesDto(
            coreVersion = if (nativeLoaded) "2.1.0-rust-arm64" else "2.1.0-kotlin-fallback",
            protocolVersion = OrchestraProtocol.PROTOCOL_VERSION,
            privacyMode = mode,
            batchIntervalMs = clampedInterval,
            nativeLoaded = nativeLoaded,
        )
    }

    fun setPrivacyMode(mode: ExecutionMode): Boolean {
        privacyMode = mode
        if (nativeLoaded) {
            return nativeSetPrivacyMode(mode.wireName).contains("\"ok\":true")
        }
        return true
    }

    fun getPrivacyMode(): ExecutionMode = privacyMode

    fun submitRequest(
        request: MissionRequestDto,
        nowMs: Long = System.currentTimeMillis(),
    ): SubmitRequestOutcome {
        val effectiveMode = if (!privacyMode.allowsNetwork()) privacyMode else request.executionMode
        if (request.requiresRemote && !effectiveMode.allowsNetwork()) {
            return SubmitRequestOutcome(
                ok = false,
                protocolVersion = OrchestraProtocol.PROTOCOL_VERSION,
                requestId = request.requestId,
                tier = ExecutionTier.TIER0_REFLEX,
                executionMode = effectiveMode,
                errorCode = "PRIVACY_MODE_BLOCKED",
                errorMessage = "Remote execution denied under ${effectiveMode.wireName}",
            )
        }
        if (nativeLoaded) {
            nativeSubmitRequest(request.toJson(), nowMs)
        }
        synchronized(activeRequests) { activeRequests.add(request.requestId) }
        val tier = request.requestedTier ?: if (request.objective.length < 48 && !request.requiresTools) {
            ExecutionTier.TIER0_REFLEX
        } else {
            ExecutionTier.TIER1_REASONING
        }
        return SubmitRequestOutcome(
            ok = true,
            protocolVersion = OrchestraProtocol.PROTOCOL_VERSION,
            requestId = request.requestId,
            tier = tier,
            executionMode = effectiveMode,
        )
    }

    fun cancelRequest(
        requestId: String,
        reason: String = "user_cancelled",
        nowMs: Long = System.currentTimeMillis(),
    ): CancelRequestOutcome {
        if (nativeLoaded) {
            nativeCancelRequest(requestId, reason, nowMs)
        }
        val existed = synchronized(activeRequests) { activeRequests.remove(requestId) }
        return CancelRequestOutcome(
            ok = true,
            requestId = requestId,
            wasActive = existed,
            flushedImmediately = true,
        )
    }

    fun getResourceStatus(
        availRamMb: Long,
        totalRamMb: Long,
        thermalCelsius: Float,
        batteryPct: Int,
        timestampMs: Long = System.currentTimeMillis(),
    ): ResourceSnapshotDto {
        if (nativeLoaded) {
            nativeGetResourceStatus(availRamMb, totalRamMb, thermalCelsius, batteryPct, timestampMs)
        }
        val activeCount = synchronized(activeRequests) { activeRequests.size }
        return ResourceSnapshotDto(
            protocolVersion = OrchestraProtocol.PROTOCOL_VERSION,
            timestampMs = timestampMs,
            availableRamMb = if (availRamMb >= 0) MetricValue.Available(availRamMb) else MetricValue.Unavailable("unavailable"),
            totalRamMb = if (totalRamMb > 0) MetricValue.Available(totalRamMb) else MetricValue.Unavailable("unavailable"),
            availableVramMb = MetricValue.Unavailable("Android unified memory; no discrete VRAM"),
            totalVramMb = MetricValue.Unavailable("Android unified memory; no discrete VRAM"),
            cpuUtilizationPct = MetricValue.Unavailable("Android SELinux blocks /proc/stat"),
            thermalCelsius = if (thermalCelsius.isFinite() && thermalCelsius > -40f) MetricValue.Available(thermalCelsius) else MetricValue.Unavailable("thermal sensor unavailable"),
            batteryPct = if (batteryPct in 0..100) MetricValue.Available(batteryPct) else MetricValue.Unavailable("battery telemetry unavailable"),
            activeRequests = activeCount,
        )
    }
}
