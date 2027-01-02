// SPDX-License-Identifier: Apache-2.0
package dev.aiorchestra.mobile

import org.junit.Assert.*
import org.junit.Test

class DeviceMeshManagerTest {
    private val testKeyHex = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
    private val wrongKeyHex = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210"

    @Test
    fun crockfordNormalizationAndPrivacyModesEnforceStrictOffline() {
        assertEquals("0110K7QF", DeviceMeshManager.normalizePairingCode("o-i-l-0 k7qf"))
        assertEquals(1_000L, DeviceMeshManager.reconnectBackoffMs(0))
        assertEquals(60_000L, DeviceMeshManager.reconnectBackoffMs(10))

        val host = PairedHostRecord("orch-desktop", "Laptop", listOf("memory_sync"), 1000L, 1000L, false)
        assertFalse(DeviceMeshManager.canTransmitOverMesh(OrchestraPrivacyMode.STRICT_OFFLINE, host))
        assertFalse(DeviceMeshManager.canTransmitOverMesh(OrchestraPrivacyMode.STANDALONE, host))
        assertTrue(DeviceMeshManager.canTransmitOverMesh(OrchestraPrivacyMode.LOCAL_MESH, host))
        assertFalse(DeviceMeshManager.canTransmitOverMesh(OrchestraPrivacyMode.LOCAL_MESH, host.copy(revoked = true)))
    }

    @Test
    fun aes256GcmHkdfAadAndAdversarialReplayProtection() {
        val cache = BoundedMeshReplayCache(maxEntries = 16, minEpoch = 3L)
        val env = DeviceMeshManager.encryptEnvelope(testKeyHex, "pixel10-main", 3L, "hello-pixel-mesh".toByteArray())
        assertEquals(3L, env.v)
        assertEquals("aes-256-gcm", env.cipher)
        assertFalse(env.ciphertextHex.contains("hello"))

        // JSON roundtrip matches wire format
        val parsed = MeshEnvelope.fromJson(env.toJson())
        assertEquals(env, parsed)

        // 1. Valid decrypt succeeds
        val pt = DeviceMeshManager.decryptEnvelope(testKeyHex, "pixel10-main", parsed, cache)
        assertEquals("hello-pixel-mesh", String(pt))
        assertEquals(1, cache.size())

        // 2. Exact replay fails
        assertThrows(IllegalArgumentException::class.java) {
            DeviceMeshManager.decryptEnvelope(testKeyHex, "pixel10-main", parsed, cache)
        }

        // 3. Tampered timestamp (AAD) fails WITHOUT mutating replay cache
        val env2 = DeviceMeshManager.encryptEnvelope(testKeyHex, "pixel10-main", 3L, "second".toByteArray())
        val tampered = env2.copy(tsMs = env2.tsMs + 1L)
        assertThrows(Exception::class.java) {
            DeviceMeshManager.decryptEnvelope(testKeyHex, "pixel10-main", tampered, cache)
        }
        assertEquals(1, cache.size())
        // Original env2 still succeeds!
        assertEquals("second", String(DeviceMeshManager.decryptEnvelope(testKeyHex, "pixel10-main", env2, cache)))

        // 4. Future timestamp (> +30s) rejected
        val future = env2.copy(tsMs = System.currentTimeMillis() + 60_000L)
        assertThrows(IllegalArgumentException::class.java) {
            DeviceMeshManager.decryptEnvelope(testKeyHex, "pixel10-main", future, cache)
        }

        // 5. Wrong key rejected without cache mutation
        val forged = DeviceMeshManager.encryptEnvelope(wrongKeyHex, "pixel10-main", 3L, "forged".toByteArray())
        assertThrows(Exception::class.java) {
            DeviceMeshManager.decryptEnvelope(testKeyHex, "pixel10-main", forged, cache)
        }
        assertEquals(2, cache.size())

        // 6. HMAC-SHA256 stage token verification
        val tok = DeviceMeshManager.mintStageToken(testKeyHex, "pixel10-main", "task_delegate", 120L)
        assertTrue(DeviceMeshManager.verifyStageToken(testKeyHex, "pixel10-main", "task_delegate", tok))
        assertFalse(DeviceMeshManager.verifyStageToken(testKeyHex, "pixel10-main", "memory_sync", tok))
        assertFalse(DeviceMeshManager.verifyStageToken(wrongKeyHex, "pixel10-main", "task_delegate", tok))
    }
}
