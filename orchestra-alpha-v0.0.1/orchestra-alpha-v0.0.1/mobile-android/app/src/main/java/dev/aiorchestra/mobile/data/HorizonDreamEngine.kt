package dev.aiorchestra.mobile.data

data class DreamReport(
    val eligible: Boolean,
    val reason: String,
    val duplicatesFound: Int,
    val expiredPruned: Int,
    val verifiedCount: Int,
    val inferenceCount: Int
)

/**
 * Bounded, local-only Horizon / Dream memory hygiene engine (Project Omega Priority 6).
 * - Never promotes uncertain `model_inference` records into `verified_fact`.
 * - Enforces charging, battery, and thermal budgets before background consolidation.
 * - Supports explicit retention-window pruning.
 */
object HorizonDreamEngine {
    fun evaluateEligibility(hw: MobileHardwareSnapshot): Pair<Boolean, String> {
        if (hw.thermalStatus == "Severe" || hw.thermalStatus == "Critical") {
            return false to "Paused: thermal status ${hw.thermalStatus}"
        }
        if (hw.memoryPressure == "Critical") {
            return false to "Paused: critical memory pressure (${hw.memAvailableMib} MiB free)"
        }
        if (!hw.isCharging && hw.batteryPct in 1..25) {
            return false to "Paused: battery ${hw.batteryPct}% on discharge (threshold 25%)"
        }
        return true to "Eligible (batt=${hw.batteryPct}%, thermal=${hw.thermalStatus}, ram=${hw.memAvailableMib} MiB)"
    }

    fun runHygiene(
        db: LocalMemoryDb,
        hw: MobileHardwareSnapshot,
        retentionDays: Int = 90
    ): DreamReport {
        val (ok, reason) = evaluateEligibility(hw)
        if (!ok) {
            return DreamReport(false, reason, 0, 0, 0, 0)
        }
        val all = db.listRecent(200)
        val seen = mutableSetOf<String>()
        var dupes = 0
        val cutoffMs = System.currentTimeMillis() - (retentionDays.coerceIn(7, 3650).toLong() * 86_400_000L)
        var pruned = 0
        var verified = 0
        var inferences = 0

        for (m in all) {
            val norm = m.content.trim().lowercase(java.util.Locale.US)
            if (!seen.add(norm)) {
                if (db.deleteMemory(m.id)) dupes++
                continue
            }
            if (m.createdAtMs < cutoffMs && m.provenance == "model_inference") {
                if (db.deleteMemory(m.id)) pruned++
                continue
            }
            when (m.provenance) {
                "verified_fact" -> verified++
                "model_inference" -> inferences++
            }
        }
        return DreamReport(
            eligible = true,
            reason = reason,
            duplicatesFound = dupes,
            expiredPruned = pruned,
            verifiedCount = verified,
            inferenceCount = inferences
        )
    }
}
