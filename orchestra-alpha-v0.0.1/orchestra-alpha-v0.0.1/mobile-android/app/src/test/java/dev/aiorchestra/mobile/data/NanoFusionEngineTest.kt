package dev.aiorchestra.mobile.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class NanoFusionEngineTest {

    private val flagshipTopology = CpuTopology(
        totalCores = 8,
        primeCores = 1,
        perfCores = 4,
        effCores = 3,
        coreMaxFreqMhz = listOf(3800, 3200, 3200, 3200, 3200, 2100, 2100, 2100),
        recommendedThreads = 5,
        summary = "1P + 4M + 3E (3800 MHz peak) -> auto 5t"
    )

    private fun hw(
        thermalStatus: String = "Nominal",
        batteryPct: Int = 80,
        isCharging: Boolean = false,
        aiCoreInstalled: Boolean = true,
        vulkanCompute: Boolean = true,
        memoryPressure: String = "Normal",
        memAvailableMib: Long = 4096L
    ) = MobileHardwareSnapshot(
        deviceName = "Pixel 10 Pro (blazer)",
        soc = "Google Tensor G5",
        cpuCores = 8,
        isaHighlights = listOf("dotprod", "fp16", "i8mm"),
        vulkanVersion = "1.3.268",
        vulkanCompute = vulkanCompute,
        aiCoreInstalled = aiCoreInstalled,
        aiCoreVersion = "0.1.2-test",
        memTotalMib = 16384L,
        memAvailableMib = memAvailableMib,
        lowMemory = false,
        storageFreeGib = 128.0,
        batteryPct = batteryPct,
        isCharging = isCharging,
        thermalStatus = thermalStatus,
        thermalHeadroom = 0.25f,
        memoryPressure = memoryPressure,
        displayRefreshHz = 120
    )

    private fun adapter(matrix: List<InferenceAdapterSpec>, id: String): InferenceAdapterSpec =
        matrix.first { it.id == id }

    @Test
    fun executionProfiles_containsAllElevenExpectedProfiles() {
        val expected = listOf(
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
        assertEquals(11, NanoFusionEngine.executionProfiles.size)
        assertEquals(expected, NanoFusionEngine.executionProfiles)
    }

    @Test
    fun buildAdapterMatrix_directTpuAndVulkanSafetyStates() {
        val matrix = NanoFusionEngine.buildAdapterMatrix(
            hw = hw(vulkanCompute = true, aiCoreInstalled = true),
            topology = flagshipTopology,
            qwenLocalOnline = true,
            geminiAvailable = true,
            laptopOnline = true
        )
        assertEquals(7, matrix.size)

        val reflex = adapter(matrix, "reflex")
        assertEquals(AdapterStatus.LIVE, reflex.status)
        assertTrue(reflex.supportsDirectControl)

        val tpu = adapter(matrix, "direct_tpu")
        assertEquals(AdapterStatus.UNSUPPORTED, tpu.status)
        assertFalse(tpu.supportsDirectControl)

        val vulkan = adapter(matrix, "llamacpp_vulkan")
        assertFalse(LlamaNativeEngine.vulkanLoaded)
        assertEquals(AdapterStatus.UNSUPPORTED, vulkan.status)
        assertFalse(vulkan.supportsDirectControl)

        val litert = adapter(matrix, "litert_lm")
        assertEquals(AdapterStatus.PENDING_APPROVAL, litert.status)
        assertFalse(litert.supportsDirectControl)
    }

    @Test
    fun buildAdapterMatrix_aiCoreCpuAndLaptopStates() {
        val allOnline = NanoFusionEngine.buildAdapterMatrix(
            hw = hw(aiCoreInstalled = true),
            topology = flagshipTopology,
            qwenLocalOnline = true,
            geminiAvailable = true,
            laptopOnline = true
        )
        assertEquals(AdapterStatus.LIVE, adapter(allOnline, "gemini_nano").status)
        assertEquals(AdapterStatus.LIVE, adapter(allOnline, "llamacpp_cpu").status)
        assertEquals(AdapterStatus.LIVE, adapter(allOnline, "laptop_ollama").status)

        val aiCoreInstalledOnly = NanoFusionEngine.buildAdapterMatrix(
            hw = hw(aiCoreInstalled = true),
            topology = flagshipTopology,
            qwenLocalOnline = false,
            geminiAvailable = false,
            laptopOnline = false
        )
        assertEquals(AdapterStatus.AICORE_READY, adapter(aiCoreInstalledOnly, "gemini_nano").status)
        assertEquals(AdapterStatus.PENDING_APPROVAL, adapter(aiCoreInstalledOnly, "llamacpp_cpu").status)
        assertEquals(AdapterStatus.PENDING_APPROVAL, adapter(aiCoreInstalledOnly, "laptop_ollama").status)

        val aiCoreMissing = NanoFusionEngine.buildAdapterMatrix(
            hw = hw(aiCoreInstalled = false),
            topology = flagshipTopology,
            qwenLocalOnline = false,
            geminiAvailable = false,
            laptopOnline = false
        )
        assertEquals(AdapterStatus.UNSUPPORTED, adapter(aiCoreMissing, "gemini_nano").status)
    }

    @Test
    fun decideRoute_deterministicShortCircuitsBeforeAllOtherPolicies() {
        val decision = NanoFusionEngine.decideRoute(
            cfg = NanoLabConfig(profile = "Maximum Performance", thermalAutoThrottle = false),
            hw = hw(thermalStatus = "Nominal", batteryPct = 100, isCharging = true),
            topology = flagshipTopology,
            qwenLocalOnline = true,
            geminiAvailable = true,
            laptopOnline = true,
            isDeterministic = true
        )
        assertEquals("on_device_reflex", decision.selectedBackend)
        assertTrue(decision.reason.contains("0 tokens"))
    }

    @Test
    fun decideRoute_severeAndCriticalThermalThrottleToReflex() {
        for (thermal in listOf("Severe", "Critical")) {
            val throttled = NanoFusionEngine.decideRoute(
                cfg = NanoLabConfig(profile = "Maximum Performance", thermalAutoThrottle = true),
                hw = hw(thermalStatus = thermal),
                topology = flagshipTopology,
                qwenLocalOnline = true,
                geminiAvailable = true,
                laptopOnline = true,
                isDeterministic = false
            )
            assertEquals("on_device_reflex", throttled.selectedBackend)
            assertTrue(throttled.reason.contains(thermal))

            val unthrottled = NanoFusionEngine.decideRoute(
                cfg = NanoLabConfig(profile = "Maximum Performance", thermalAutoThrottle = false),
                hw = hw(thermalStatus = thermal),
                topology = flagshipTopology,
                qwenLocalOnline = true,
                geminiAvailable = true,
                laptopOnline = true,
                isDeterministic = false
            )
            assertEquals("qwen_local_cpu", unthrottled.selectedBackend)
        }
    }

    @Test
    fun decideRoute_batterySaverFloorAndChargingBypass() {
        val atFloor = NanoFusionEngine.decideRoute(
            cfg = NanoLabConfig(profile = "Battery Saver", batteryFloorPct = 20),
            hw = hw(batteryPct = 20, isCharging = false),
            topology = flagshipTopology,
            qwenLocalOnline = true,
            geminiAvailable = true,
            laptopOnline = true,
            isDeterministic = false
        )
        assertEquals("on_device_reflex", atFloor.selectedBackend)

        val chargingAtLowBattery = NanoFusionEngine.decideRoute(
            cfg = NanoLabConfig(profile = "Battery Saver", batteryFloorPct = 20),
            hw = hw(batteryPct = 10, isCharging = true),
            topology = flagshipTopology,
            qwenLocalOnline = true,
            geminiAvailable = true,
            laptopOnline = true,
            isDeterministic = false
        )
        assertEquals("gemini_nano_aicore", chargingAtLowBattery.selectedBackend)

        val offloadToLaptop = NanoFusionEngine.decideRoute(
            cfg = NanoLabConfig(profile = "Battery Saver", batteryFloorPct = 20),
            hw = hw(batteryPct = 50, isCharging = false),
            topology = flagshipTopology,
            qwenLocalOnline = true,
            geminiAvailable = false,
            laptopOnline = true,
            isDeterministic = false
        )
        assertEquals("laptop_ollama_stream", offloadToLaptop.selectedBackend)

        val offlineFallback = NanoFusionEngine.decideRoute(
            cfg = NanoLabConfig(profile = "Battery Saver", batteryFloorPct = 20),
            hw = hw(batteryPct = 50, isCharging = false),
            topology = flagshipTopology,
            qwenLocalOnline = false,
            geminiAvailable = false,
            laptopOnline = false,
            isDeterministic = false
        )
        assertEquals("on_device_reflex", offlineFallback.selectedBackend)
    }

    @Test
    fun decideRoute_privacyFirstAndPhoneOnlyNeverRouteToLaptop() {
        for (profile in listOf("Privacy First", "Phone Only")) {
            val withGemini = NanoFusionEngine.decideRoute(
                cfg = NanoLabConfig(profile = profile),
                hw = hw(),
                topology = flagshipTopology,
                qwenLocalOnline = true,
                geminiAvailable = true,
                laptopOnline = true,
                isDeterministic = false
            )
            assertEquals("gemini_nano_aicore", withGemini.selectedBackend)

            val withQwen = NanoFusionEngine.decideRoute(
                cfg = NanoLabConfig(profile = profile),
                hw = hw(),
                topology = flagshipTopology,
                qwenLocalOnline = true,
                geminiAvailable = false,
                laptopOnline = true,
                isDeterministic = false
            )
            assertEquals("qwen_local_cpu", withQwen.selectedBackend)

            val laptopOnlyOnline = NanoFusionEngine.decideRoute(
                cfg = NanoLabConfig(profile = profile),
                hw = hw(),
                topology = flagshipTopology,
                qwenLocalOnline = false,
                geminiAvailable = false,
                laptopOnline = true,
                isDeterministic = false
            )
            assertEquals("on_device_reflex", laptopOnlyOnline.selectedBackend)
            assertNotEquals("laptop_ollama_stream", laptopOnlyOnline.selectedBackend)
        }
    }

    @Test
    fun decideRoute_gpuFirstSafelyDowngrades() {
        val qwen = NanoFusionEngine.decideRoute(
            cfg = NanoLabConfig(profile = "GPU First"),
            hw = hw(),
            topology = flagshipTopology,
            qwenLocalOnline = true,
            geminiAvailable = true,
            laptopOnline = true,
            isDeterministic = false
        )
        assertEquals("qwen_local_cpu", qwen.selectedBackend)
        assertTrue(qwen.reason.contains("GPU First"))

        val gemini = NanoFusionEngine.decideRoute(
            cfg = NanoLabConfig(profile = "GPU First"),
            hw = hw(),
            topology = flagshipTopology,
            qwenLocalOnline = false,
            geminiAvailable = true,
            laptopOnline = true,
            isDeterministic = false
        )
        assertEquals("gemini_nano_aicore", gemini.selectedBackend)

        val reflex = NanoFusionEngine.decideRoute(
            cfg = NanoLabConfig(profile = "GPU First"),
            hw = hw(),
            topology = flagshipTopology,
            qwenLocalOnline = false,
            geminiAvailable = false,
            laptopOnline = true,
            isDeterministic = false
        )
        assertEquals("on_device_reflex", reflex.selectedBackend)
    }

    @Test
    fun decideRoute_parallelIntelligenceFallbackChain() {
        val both = NanoFusionEngine.decideRoute(
            cfg = NanoLabConfig(profile = "Parallel Intelligence"),
            hw = hw(),
            topology = flagshipTopology,
            qwenLocalOnline = true,
            geminiAvailable = true,
            laptopOnline = true,
            isDeterministic = false
        )
        assertEquals("coop_parallel", both.selectedBackend)

        val geminiOnly = NanoFusionEngine.decideRoute(
            cfg = NanoLabConfig(profile = "Parallel Intelligence"),
            hw = hw(),
            topology = flagshipTopology,
            qwenLocalOnline = false,
            geminiAvailable = true,
            laptopOnline = true,
            isDeterministic = false
        )
        assertEquals("gemini_nano_aicore", geminiOnly.selectedBackend)

        val qwenOnly = NanoFusionEngine.decideRoute(
            cfg = NanoLabConfig(profile = "Parallel Intelligence"),
            hw = hw(),
            topology = flagshipTopology,
            qwenLocalOnline = true,
            geminiAvailable = false,
            laptopOnline = true,
            isDeterministic = false
        )
        assertEquals("qwen_local_cpu", qwenOnly.selectedBackend)

        val none = NanoFusionEngine.decideRoute(
            cfg = NanoLabConfig(profile = "Parallel Intelligence"),
            hw = hw(),
            topology = flagshipTopology,
            qwenLocalOnline = false,
            geminiAvailable = false,
            laptopOnline = true,
            isDeterministic = false
        )
        assertEquals("on_device_reflex", none.selectedBackend)
    }

    @Test
    fun decideRoute_remainingProfilesAllCovered() {
        // CPU Only
        assertEquals(
            "qwen_local_cpu",
            NanoFusionEngine.decideRoute(NanoLabConfig(profile = "CPU Only"), hw(), flagshipTopology, true, true, true, false).selectedBackend
        )
        assertEquals(
            "on_device_reflex",
            NanoFusionEngine.decideRoute(NanoLabConfig(profile = "CPU Only"), hw(), flagshipTopology, false, true, true, false).selectedBackend
        )

        // Gemini Nano First
        assertEquals(
            "gemini_nano_aicore",
            NanoFusionEngine.decideRoute(NanoLabConfig(profile = "Gemini Nano First"), hw(), flagshipTopology, true, true, true, false).selectedBackend
        )
        assertEquals(
            "qwen_local_cpu",
            NanoFusionEngine.decideRoute(NanoLabConfig(profile = "Gemini Nano First"), hw(), flagshipTopology, true, false, true, false).selectedBackend
        )
        assertEquals(
            "on_device_reflex",
            NanoFusionEngine.decideRoute(NanoLabConfig(profile = "Gemini Nano First"), hw(), flagshipTopology, false, false, true, false).selectedBackend
        )

        // Automatic, Balanced, Custom
        for (profile in listOf("Automatic", "Balanced", "Custom")) {
            assertEquals(
                "gemini_nano_aicore",
                NanoFusionEngine.decideRoute(NanoLabConfig(profile = profile), hw(), flagshipTopology, true, true, true, false).selectedBackend
            )
            assertEquals(
                "qwen_local_cpu",
                NanoFusionEngine.decideRoute(NanoLabConfig(profile = profile), hw(), flagshipTopology, true, false, true, false).selectedBackend
            )
            assertEquals(
                "laptop_ollama_stream",
                NanoFusionEngine.decideRoute(NanoLabConfig(profile = profile), hw(), flagshipTopology, false, false, true, false).selectedBackend
            )
            assertEquals(
                "on_device_reflex",
                NanoFusionEngine.decideRoute(NanoLabConfig(profile = profile), hw(), flagshipTopology, false, false, false, false).selectedBackend
            )
        }

        // Maximum Performance prefers Qwen CPU over Gemini Nano when both are online
        assertEquals(
            "qwen_local_cpu",
            NanoFusionEngine.decideRoute(NanoLabConfig(profile = "Maximum Performance"), hw(), flagshipTopology, true, true, true, false).selectedBackend
        )
    }

    @Test
    fun enforcePrivacyPolicy_blocksRemoteAndUnknownBackendsFailClosed() {
        var remoteCalls = 0
        fun dispatchWithSpy(decision: RoutingDecision, mode: OperatingPrivacyMode): RoutingDecision {
            val safe = NanoFusionEngine.enforcePrivacyPolicy(decision, mode)
            if (NanoFusionEngine.isRemoteExecutionPermitted(safe, mode)) {
                remoteCalls++
            }
            return safe
        }

        // 1. PHONE_ONLY and STRICT_OFFLINE never permit remote transmission even if laptop_ollama_stream requested
        for (mode in listOf(OperatingPrivacyMode.PHONE_ONLY, OperatingPrivacyMode.STRICT_OFFLINE)) {
            val blocked = dispatchWithSpy(RoutingDecision("laptop_ollama_stream", "pinned"), mode)
            assertEquals("privacy_blocked", blocked.selectedBackend)
            assertFalse(NanoFusionEngine.isRemoteExecutionPermitted(blocked, mode))
        }

        // 2. Unknown backend identifiers fail closed regardless of privacy mode
        for (mode in OperatingPrivacyMode.values()) {
            val unknown = dispatchWithSpy(RoutingDecision("untrusted_cloud_backend", "injected"), mode)
            assertEquals("privacy_blocked", unknown.selectedBackend)
            assertFalse(NanoFusionEngine.isRemoteExecutionPermitted(unknown, mode))
        }

        // 3. Thermal throttling and low battery never silently enable remote inference
        val thermal = NanoFusionEngine.decideRoute(
            NanoLabConfig(profile = "Automatic", thermalAutoThrottle = true),
            hw(thermalStatus = "Critical"),
            flagshipTopology,
            qwenLocalOnline = false,
            geminiAvailable = false,
            laptopOnline = true,
            isDeterministic = false
        )
        assertEquals("on_device_reflex", thermal.selectedBackend)
        assertFalse(NanoFusionEngine.isRemoteExecutionPermitted(thermal, OperatingPrivacyMode.AUTOMATIC))

        val lowBattery = NanoFusionEngine.decideRoute(
            NanoLabConfig(profile = "Battery Saver", batteryFloorPct = 20),
            hw(batteryPct = 10, isCharging = false),
            flagshipTopology,
            qwenLocalOnline = false,
            geminiAvailable = false,
            laptopOnline = true,
            isDeterministic = false
        )
        assertEquals("on_device_reflex", lowBattery.selectedBackend)
        assertFalse(NanoFusionEngine.isRemoteExecutionPermitted(lowBattery, OperatingPrivacyMode.AUTOMATIC))

        // Zero remote calls occurred for all denied/local cases
        assertEquals(0, remoteCalls)

        // 4. Explicit permitted mode allows laptop_ollama_stream
        val allowed = dispatchWithSpy(RoutingDecision("laptop_ollama_stream", "allowed"), OperatingPrivacyMode.PHONE_FIRST)
        assertEquals("laptop_ollama_stream", allowed.selectedBackend)
        assertEquals(1, remoteCalls)
    }
}
