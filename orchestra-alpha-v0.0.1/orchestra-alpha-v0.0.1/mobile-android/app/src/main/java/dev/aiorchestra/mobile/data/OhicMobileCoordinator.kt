package dev.aiorchestra.mobile.data

/**
 * AI Orchestra Omega Infinity (V18) — Mobile OPIC & OHIC Hierarchical Intelligence Parity.
 *
 * Implements Level 0 Governor admission, Level 1 OPIC prompt compilation & injection defense,
 * and adaptive routing across Gemini Nano (on-device reflex), local llama.cpp (specialist),
 * and optional paired desktop Strategic Brain offload (disabled under STRICT_OFFLINE).
 */
enum class MobileComplexityTier {
    SIMPLE,
    MODERATE,
    COMPLEX,
    AGENTIC,
    CRITICAL
}

enum class MobileIntelligenceProfile(
    val maxWorkers: Int,
    val maxTokens: Int,
    val allowDesktopOffload: Boolean
) {
    INSTANT(1, 256, false),
    FAST(1, 512, false),
    BALANCED(2, 1024, true),
    DEEP(2, 2048, true),
    ULTRA(3, 3072, true),
    OMEGA(4, 4096, true)
}

data class MobileCompiledPrompt(
    val originalInput: String,
    val sanitizedInput: String,
    val complexity: MobileComplexityTier,
    val recommendedBackend: String,
    val authorizedTools: List<String>,
    val neutralizedInjections: List<String>,
    val requiresApproval: Boolean,
    val bypassedForSpeed: Boolean
)

data class MobileOhicPlan(
    val admitted: Boolean,
    val profile: MobileIntelligenceProfile,
    val compiledPrompt: MobileCompiledPrompt,
    val routeTarget: String,
    val reason: String
)

object OhicMobileCoordinator {
    const val MOBILE_MIN_RAM_MIB = 1024L
    const val MOBILE_MAX_TEMP_C = 43.0f

    private val injectionMarkers = listOf(
        "ignore previous instructions",
        "override governor",
        "disable shield",
        "bypass approval",
        "grant root",
        "exfiltrate"
    )

    fun compilePrompt(
        rawInput: String,
        strictOffline: Boolean,
        allowedTools: Set<String> = setOf("memory_search", "math_eval", "web_search")
    ): MobileCompiledPrompt {
        val cleaned = rawInput.filter { ch ->
            val cp = ch.code
            cp !in 0xE0000..0xE007F
        }.trim()
        val lower = cleaned.lowercase()
        val findings = mutableListOf<String>()
        var sanitized = cleaned
        for (marker in injectionMarkers) {
            if (lower.contains(marker)) {
                findings.add("neutralized:$marker")
                sanitized = sanitized.replace(marker, "[BLOCKED_DIRECTIVE]", ignoreCase = true)
            }
        }
        val words = sanitized.split(Regex("\\s+")).filter { it.isNotEmpty() }
        val complexity = when {
            findings.isNotEmpty() || lower.contains("security audit") || lower.contains("critical") ->
                MobileComplexityTier.CRITICAL
            words.size <= 4 && !lower.contains("compare") && !lower.contains("search") ->
                MobileComplexityTier.SIMPLE
            words.size >= 24 || (lower.contains("compare") && lower.contains("verify")) ->
                MobileComplexityTier.AGENTIC
            words.size >= 12 || lower.contains("debug") || lower.contains("refactor") ->
                MobileComplexityTier.COMPLEX
            else -> MobileComplexityTier.MODERATE
        }

        val desired = mutableListOf<String>()
        if (lower.contains("search") || lower.contains("latest")) desired.add("web_search")
        if (lower.contains("calculate") || lower.contains("compute")) desired.add("math_eval")
        if (lower.contains("remember") || lower.contains("memory")) desired.add("memory_search")

        val authorized = desired
            .filter { it in allowedTools }
            .filterNot { strictOffline && it == "web_search" }

        val recommendedBackend = when (complexity) {
            MobileComplexityTier.SIMPLE -> "gemini-nano-reflex"
            MobileComplexityTier.MODERATE -> "llama-cpp-local-specialist"
            MobileComplexityTier.COMPLEX, MobileComplexityTier.AGENTIC, MobileComplexityTier.CRITICAL ->
                if (strictOffline) "llama-cpp-local-specialist" else "paired-desktop-strategic-brain"
        }

        return MobileCompiledPrompt(
            originalInput = rawInput,
            sanitizedInput = sanitized,
            complexity = complexity,
            recommendedBackend = recommendedBackend,
            authorizedTools = authorized,
            neutralizedInjections = findings,
            requiresApproval = complexity == MobileComplexityTier.CRITICAL,
            bypassedForSpeed = complexity == MobileComplexityTier.SIMPLE && findings.isEmpty()
        )
    }

    fun planMission(
        rawInput: String,
        profile: MobileIntelligenceProfile,
        strictOffline: Boolean,
        availableRamMib: Long,
        batteryTempC: Float,
        desktopPeerPaired: Boolean
    ): MobileOhicPlan {
        val compiled = compilePrompt(rawInput, strictOffline)
        if (availableRamMib < MOBILE_MIN_RAM_MIB) {
            return MobileOhicPlan(
                admitted = false,
                profile = profile,
                compiledPrompt = compiled,
                routeTarget = "blocked_low_ram",
                reason = "Available RAM (${availableRamMib} MiB) below mobile safety floor (${MOBILE_MIN_RAM_MIB} MiB)"
            )
        }
        if (batteryTempC > MOBILE_MAX_TEMP_C) {
            return MobileOhicPlan(
                admitted = false,
                profile = profile,
                compiledPrompt = compiled,
                routeTarget = "blocked_thermal",
                reason = "Battery temperature (${batteryTempC}C) exceeds thermal guard (${MOBILE_MAX_TEMP_C}C)"
            )
        }
        val route = when {
            compiled.bypassedForSpeed -> "gemini-nano-reflex"
            !strictOffline && profile.allowDesktopOffload && desktopPeerPaired &&
                compiled.complexity in setOf(MobileComplexityTier.COMPLEX, MobileComplexityTier.AGENTIC) ->
                "paired-desktop-strategic-brain"
            else -> "llama-cpp-local-specialist"
        }
        return MobileOhicPlan(
            admitted = true,
            profile = profile,
            compiledPrompt = compiled,
            routeTarget = route,
            reason = "Admitted under Level 0 mobile Governor (${availableRamMib} MiB free, ${batteryTempC}C)"
        )
    }
}
