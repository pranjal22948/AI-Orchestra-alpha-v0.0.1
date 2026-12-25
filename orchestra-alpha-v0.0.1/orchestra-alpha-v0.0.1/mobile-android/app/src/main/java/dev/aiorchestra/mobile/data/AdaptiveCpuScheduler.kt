package dev.aiorchestra.mobile.data

import java.io.File

data class CpuTopology(
    val totalCores: Int,
    val primeCores: Int,
    val perfCores: Int,
    val effCores: Int,
    val coreMaxFreqMhz: List<Int>,
    val recommendedThreads: Int,
    val summary: String
)

/**
 * Topology-aware adaptive CPU scheduler (Project Nano Fusion Phase IV).
 * Discovers Prime / Performance / Efficiency core clusters dynamically from
 * sysfs cpufreq limits instead of hardcoding a fixed thread count across devices.
 */
object AdaptiveCpuScheduler {
    fun discoverTopology(): CpuTopology {
        val total = Runtime.getRuntime().availableProcessors().coerceAtLeast(1)
        val freqs = (0 until total).map { core ->
            val p = File("/sys/devices/system/cpu/cpu$core/cpufreq/cpuinfo_max_freq")
            runCatching { p.readText().trim().toLong() / 1000L }.getOrNull()?.toInt() ?: 0
        }
        val known = freqs.filter { it > 0 }
        if (known.isEmpty()) {
            val fallback = (total - 2).coerceIn(1, total)
            return CpuTopology(total, 0, fallback, total - fallback, freqs, fallback, "$total cores (cpufreq unavailable; fallback ${fallback}t)")
        }
        val maxF = known.max()
        val minF = known.min()
        // Classify clusters relative to discovered device frequencies
        val prime = freqs.count { it >= (maxF * 0.94).toInt() && maxF > minF }
        val eff = if (maxF > minF) freqs.count { it in 1..(minF * 1.12).toInt() } else 0
        val perf = (known.size - prime - eff).coerceAtLeast(0)
        // Prefer Prime + Perf cores to avoid Efficiency-core barrier drag
        val recommended = (prime + perf).takeIf { it > 0 } ?: total
        return CpuTopology(
            totalCores = total,
            primeCores = prime,
            perfCores = perf,
            effCores = eff,
            coreMaxFreqMhz = freqs,
            recommendedThreads = recommended.coerceIn(1, total),
            summary = "${prime}P + ${perf}M + ${eff}E (${maxF} MHz peak) → auto ${recommended}t"
        )
    }

    /**
     * Computes effective thread count given user override, thermal status, and memory pressure.
     */
    fun selectThreads(
        topology: CpuTopology,
        manualOverride: Int?,
        thermalStatus: String,
        batteryPct: Int,
        isCharging: Boolean,
        profile: String
    ): Int {
        val base = when {
            profile == "Battery Saver" && !isCharging -> (topology.primeCores + 1).coerceIn(1, 2)
            profile == "Max Performance" -> topology.recommendedThreads
            manualOverride != null && profile == "Custom" -> manualOverride.coerceIn(1, topology.totalCores)
            else -> topology.recommendedThreads
        }
        return when (thermalStatus) {
            "Critical", "Severe" -> (base / 2).coerceAtLeast(1)
            "Moderate" -> (base - 1).coerceAtLeast(2).coerceAtMost(base)
            else -> if (!isCharging && batteryPct in 1..15) base.coerceAtMost(2) else base
        }
    }
}
