package dev.aiorchestra.mobile.data

import org.junit.Assert.assertEquals
import org.junit.Test

class AdaptiveCpuSchedulerTest {

    private val flagshipTopology = CpuTopology(
        totalCores = 8,
        primeCores = 1,
        perfCores = 4,
        effCores = 3,
        coreMaxFreqMhz = listOf(3800, 3200, 3200, 3200, 3200, 2100, 2100, 2100),
        recommendedThreads = 5,
        summary = "1P + 4M + 3E (3800 MHz peak) -> auto 5t"
    )

    @Test
    fun batterySaver_nonChargingUsesPrimePlusOneCappedAtTwo() {
        val threads = AdaptiveCpuScheduler.selectThreads(
            topology = flagshipTopology,
            manualOverride = null,
            thermalStatus = "Nominal",
            batteryPct = 80,
            isCharging = false,
            profile = "Battery Saver"
        )
        assertEquals(2, threads)

        val dualPrime = flagshipTopology.copy(primeCores = 2)
        assertEquals(
            2,
            AdaptiveCpuScheduler.selectThreads(dualPrime, null, "Nominal", 80, false, "Battery Saver")
        )

        val zeroPrime = flagshipTopology.copy(primeCores = 0)
        assertEquals(
            1,
            AdaptiveCpuScheduler.selectThreads(zeroPrime, null, "Nominal", 80, false, "Battery Saver")
        )
    }

    @Test
    fun batterySaver_whenChargingUsesRecommendedThreads() {
        val threads = AdaptiveCpuScheduler.selectThreads(
            topology = flagshipTopology,
            manualOverride = null,
            thermalStatus = "Nominal",
            batteryPct = 40,
            isCharging = true,
            profile = "Battery Saver"
        )
        assertEquals(5, threads)
    }

    @Test
    fun maxPerformance_usesRecommendedThreads() {
        val threads = AdaptiveCpuScheduler.selectThreads(
            topology = flagshipTopology,
            manualOverride = 2,
            thermalStatus = "Nominal",
            batteryPct = 90,
            isCharging = false,
            profile = "Max Performance"
        )
        assertEquals(5, threads)
    }

    @Test
    fun customProfile_clampsManualOverrideToCoreBounds() {
        assertEquals(
            1,
            AdaptiveCpuScheduler.selectThreads(flagshipTopology, 0, "Nominal", 90, false, "Custom")
        )
        assertEquals(
            1,
            AdaptiveCpuScheduler.selectThreads(flagshipTopology, -4, "Nominal", 90, false, "Custom")
        )
        assertEquals(
            4,
            AdaptiveCpuScheduler.selectThreads(flagshipTopology, 4, "Nominal", 90, false, "Custom")
        )
        assertEquals(
            8,
            AdaptiveCpuScheduler.selectThreads(flagshipTopology, 99, "Nominal", 90, false, "Custom")
        )
    }

    @Test
    fun thermalThrottling_moderateSevereCritical() {
        assertEquals(
            4,
            AdaptiveCpuScheduler.selectThreads(flagshipTopology, null, "Moderate", 80, false, "Automatic")
        )
        // Base 2 under Moderate stays at 2
        assertEquals(
            2,
            AdaptiveCpuScheduler.selectThreads(flagshipTopology, 2, "Moderate", 80, false, "Custom")
        )
        // Base 1 under Moderate stays at 1 (coerceAtMost(base))
        assertEquals(
            1,
            AdaptiveCpuScheduler.selectThreads(flagshipTopology, 1, "Moderate", 80, false, "Custom")
        )
        // Severe & Critical halve base, min 1
        assertEquals(
            2,
            AdaptiveCpuScheduler.selectThreads(flagshipTopology, null, "Severe", 80, false, "Automatic")
        )
        assertEquals(
            2,
            AdaptiveCpuScheduler.selectThreads(flagshipTopology, null, "Critical", 80, false, "Automatic")
        )
        assertEquals(
            1,
            AdaptiveCpuScheduler.selectThreads(flagshipTopology, 1, "Critical", 80, false, "Custom")
        )
    }

    @Test
    fun lowBattery_nonChargingCapsAtTwo() {
        assertEquals(
            2,
            AdaptiveCpuScheduler.selectThreads(flagshipTopology, null, "Nominal", 15, false, "Automatic")
        )
        assertEquals(
            2,
            AdaptiveCpuScheduler.selectThreads(flagshipTopology, null, "Nominal", 1, false, "Max Performance")
        )
        // Charging overrides low-battery cap
        assertEquals(
            5,
            AdaptiveCpuScheduler.selectThreads(flagshipTopology, null, "Nominal", 10, true, "Automatic")
        )
        // 16% is above threshold
        assertEquals(
            5,
            AdaptiveCpuScheduler.selectThreads(flagshipTopology, null, "Nominal", 16, false, "Automatic")
        )
    }
}
