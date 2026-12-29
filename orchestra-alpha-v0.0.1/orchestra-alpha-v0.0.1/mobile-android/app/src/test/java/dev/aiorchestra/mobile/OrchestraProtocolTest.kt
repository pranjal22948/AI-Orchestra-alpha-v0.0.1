// SPDX-License-Identifier: Apache-2.0
package dev.aiorchestra.mobile

import dev.aiorchestra.mobile.protocol.ExecutionMode
import dev.aiorchestra.mobile.protocol.ExecutionTier
import dev.aiorchestra.mobile.protocol.MissionRequestDto
import dev.aiorchestra.mobile.protocol.OrchestraProtocol
import dev.aiorchestra.mobile.protocol.OrchestraRustCore
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class OrchestraProtocolTest {

    @Test
    fun enforcesStrictOfflineAndExplicitUnavailableTelemetry() {
        val caps = OrchestraRustCore.initCore(ExecutionMode.STRICT_OFFLINE, 20L)
        assertEquals(OrchestraProtocol.PROTOCOL_VERSION, caps.protocolVersion)
        assertEquals(ExecutionMode.STRICT_OFFLINE, caps.privacyMode)
        assertEquals(20L, caps.batchIntervalMs)

        val remoteBlocked = OrchestraRustCore.submitRequest(
            MissionRequestDto(
                requestId = "jvm-remote-1",
                objective = "Run on desktop",
                executionMode = ExecutionMode.DESKTOP_ASSISTED,
                requiresRemote = true,
            ),
            nowMs = 1000L,
        )
        assertFalse(remoteBlocked.ok)
        assertEquals("PRIVACY_MODE_BLOCKED", remoteBlocked.errorCode)

        val localAdmitted = OrchestraRustCore.submitRequest(
            MissionRequestDto(
                requestId = "jvm-local-1",
                objective = "Quick check",
                executionMode = ExecutionMode.STRICT_OFFLINE,
                requestedTier = ExecutionTier.TIER0_REFLEX,
            ),
            nowMs = 1010L,
        )
        assertTrue(localAdmitted.ok)
        assertEquals(ExecutionTier.TIER0_REFLEX, localAdmitted.tier)

        val cancelled = OrchestraRustCore.cancelRequest("jvm-local-1", "user_stop", 1020L)
        assertTrue(cancelled.ok)
        assertTrue(cancelled.wasActive)
        assertTrue(cancelled.flushedImmediately)

        val resources = OrchestraRustCore.getResourceStatus(4096L, 11540L, 35.0f, 82, 1030L)
        assertTrue(resources.availableRamMb.isAvailable())
        assertFalse(resources.availableVramMb.isAvailable())
        assertFalse(resources.cpuUtilizationPct.isAvailable())
        assertTrue(resources.toJson().contains("\"status\":\"unavailable\""))
    }
}
