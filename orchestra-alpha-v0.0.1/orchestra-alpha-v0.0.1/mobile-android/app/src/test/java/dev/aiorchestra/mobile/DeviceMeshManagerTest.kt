// SPDX-License-Identifier: Apache-2.0
package dev.aiorchestra.mobile

import org.junit.Assert.*
import org.junit.Test

class DeviceMeshManagerTest {
    @Test
    fun crockfordNormalizationAndPrivacyModesEnforceStrictOffline() {
        assertEquals("0110K7QF", DeviceMeshManager.normalizePairingCode("o-i-l-0 k7qf"))
        assertEquals(1_000L, DeviceMeshManager.reconnectBackoffMs(0))
        assertEquals(60_000L, DeviceMeshManager.reconnectBackoffMs(10))

        val host = PairedHostRecord("orch-1", "Laptop", listOf("memory_sync"), 1L, 2L, revoked = false)
        assertFalse(DeviceMeshManager.canTransmitOverMesh(OrchestraPrivacyMode.STRICT_OFFLINE, host))
        assertFalse(DeviceMeshManager.canTransmitOverMesh(OrchestraPrivacyMode.STANDALONE, host))
        assertTrue(DeviceMeshManager.canTransmitOverMesh(OrchestraPrivacyMode.LOCAL_MESH, host))
        assertFalse(DeviceMeshManager.canTransmitOverMesh(OrchestraPrivacyMode.LOCAL_MESH, host.copy(revoked = true)))
    }
}
