package dev.aiorchestra.mobile.data

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class HorizonDreamEngineTest {

    private fun hw(
        thermalStatus: String = "Nominal",
        memoryPressure: String = "Normal",
        memAvailableMib: Long = 4096L,
        batteryPct: Int = 80,
        isCharging: Boolean = false
    ) = MobileHardwareSnapshot(
        deviceName = "Pixel 10 Pro (blazer)",
        soc = "Google Tensor G5",
        cpuCores = 8,
        isaHighlights = listOf("dotprod", "fp16", "i8mm"),
        vulkanVersion = "1.3.268",
        vulkanCompute = true,
        aiCoreInstalled = true,
        aiCoreVersion = "0.1.2-test",
        memTotalMib = 16384L,
        memAvailableMib = memAvailableMib,
        lowMemory = memoryPressure == "Critical",
        storageFreeGib = 128.0,
        batteryPct = batteryPct,
        isCharging = isCharging,
        thermalStatus = thermalStatus,
        thermalHeadroom = 0.25f,
        memoryPressure = memoryPressure,
        displayRefreshHz = 120
    )

    @Test
    fun evaluateEligibility_pausesOnSevereOrCriticalThermal() {
        val (severeOk, severeReason) = HorizonDreamEngine.evaluateEligibility(hw(thermalStatus = "Severe"))
        assertFalse(severeOk)
        assertTrue(severeReason.contains("Severe"))

        val (criticalOk, criticalReason) = HorizonDreamEngine.evaluateEligibility(hw(thermalStatus = "Critical"))
        assertFalse(criticalOk)
        assertTrue(criticalReason.contains("Critical"))
    }

    @Test
    fun evaluateEligibility_pausesOnCriticalMemoryPressure() {
        val (ok, reason) = HorizonDreamEngine.evaluateEligibility(
            hw(memoryPressure = "Critical", memAvailableMib = 768L)
        )
        assertFalse(ok)
        assertTrue(reason.contains("critical memory pressure", ignoreCase = true))
        assertTrue(reason.contains("768"))
    }

    @Test
    fun evaluateEligibility_pausesOnDischargeBatteryAtOrBelow25Percent() {
        val (at1, reason1) = HorizonDreamEngine.evaluateEligibility(hw(batteryPct = 1, isCharging = false))
        assertFalse(at1)
        assertTrue(reason1.contains("1%"))

        val (at25, reason25) = HorizonDreamEngine.evaluateEligibility(hw(batteryPct = 25, isCharging = false))
        assertFalse(at25)
        assertTrue(reason25.contains("25%"))
    }

    @Test
    fun evaluateEligibility_allowsChargingBypassAtLowBattery() {
        val (okAt5, reason5) = HorizonDreamEngine.evaluateEligibility(hw(batteryPct = 5, isCharging = true))
        assertTrue(okAt5)
        assertTrue(reason5.startsWith("Eligible"))

        val (okAt25, reason25) = HorizonDreamEngine.evaluateEligibility(hw(batteryPct = 25, isCharging = true))
        assertTrue(okAt25)
        assertTrue(reason25.startsWith("Eligible"))
    }

    @Test
    fun evaluateEligibility_healthyWhenNominalAndAboveThreshold() {
        val (ok, reason) = HorizonDreamEngine.evaluateEligibility(
            hw(thermalStatus = "Nominal", memoryPressure = "Normal", memAvailableMib = 6144L, batteryPct = 26, isCharging = false)
        )
        assertTrue(ok)
        assertTrue(reason.contains("batt=26%"))
        assertTrue(reason.contains("thermal=Nominal"))
        assertTrue(reason.contains("ram=6144 MiB"))
    }
}
