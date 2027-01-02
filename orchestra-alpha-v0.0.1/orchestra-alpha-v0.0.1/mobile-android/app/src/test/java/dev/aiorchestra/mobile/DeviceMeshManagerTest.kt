// SPDX-License-Identifier: Apache-2.0
package dev.aiorchestra.mobile

import org.junit.Assert.*
import org.junit.Test
import java.io.ByteArrayInputStream

class DeviceMeshManagerTest {
    private val testKeyHex = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
    private val wrongKeyHex = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210"

    @Test
    fun crockfordNormalizationAndPrivacyModesEnforceStrictOffline() {
        assertEquals("0110K7QF", DeviceMeshManager.normalizePairingCode("o-i-l-0 k7qf"))
        assertEquals(1_000L, DeviceMeshManager.reconnectBackoffMs(0))
        assertEquals(60_000L, DeviceMeshManager.reconnectBackoffMs(10))

        val host = PairedHostRecord(
            hostDeviceId = "orch-desktop",
            label = "Laptop",
            scopes = DeviceMeshManager.DEFAULT_LEAST_PRIVILEGE_SCOPES,
            pairedAtMs = 1000L,
            lastSeenMs = 1000L,
            revoked = false,
            sharedKeyHex = testKeyHex,
            humanConfirmed = false
        )
        // SEC-02: Unconfirmed host MUST be blocked even in LOCAL_MESH!
        assertFalse(DeviceMeshManager.canTransmitOverMesh(OrchestraPrivacyMode.LOCAL_MESH, host))
        val confirmed = host.copy(humanConfirmed = true)
        assertFalse(DeviceMeshManager.canTransmitOverMesh(OrchestraPrivacyMode.STRICT_OFFLINE, confirmed))
        assertFalse(DeviceMeshManager.canTransmitOverMesh(OrchestraPrivacyMode.STANDALONE, confirmed))
        assertTrue(DeviceMeshManager.canTransmitOverMesh(OrchestraPrivacyMode.LOCAL_MESH, confirmed))
        assertFalse(DeviceMeshManager.canTransmitOverMesh(OrchestraPrivacyMode.LOCAL_MESH, confirmed.copy(revoked = true)))

        // SEC-01: CSPRNG Crockford codes are 8-char formatted XXXX-XXXX and non-predictable
        val (raw1, fmt1) = DeviceMeshManager.generateCrockfordCode()
        val (raw2, _) = DeviceMeshManager.generateCrockfordCode()
        assertEquals(8, raw1.length)
        assertEquals(9, fmt1.length)
        assertNotEquals(raw1, raw2)

        // SEC-04: Least-privilege granular scopes
        assertEquals(listOf("device_telemetry"), DeviceMeshManager.DEFAULT_LEAST_PRIVILEGE_SCOPES)
        assertEquals("device_telemetry", DeviceMeshManager.requiredScopeForAction("ping"))
        assertEquals("local_worker", DeviceMeshManager.requiredScopeForAction("gemini_nano_opic"))
        assertEquals("memory_write", DeviceMeshManager.requiredScopeForAction("memory_sync", isWrite = true))
        assertEquals("memory_delete", DeviceMeshManager.requiredScopeForAction("memory_sync", isDelete = true))
    }

    @Test
    fun v18_7_ecdhP256MutualKeyDerivationAndMitmDetection() {
        val (hostKp, hostPub) = DeviceMeshManager.generateP256KeyPair()
        val (peerKp, peerPub) = DeviceMeshManager.generateP256KeyPair()
        val (_, mitmPub) = DeviceMeshManager.generateP256KeyPair()

        val hostDerived = DeviceMeshManager.deriveEcdhPairingKeys(
            myKeyPair = hostKp,
            peerPubSec1Hex = peerPub,
            hostPubSec1Hex = hostPub,
            clientPubSec1Hex = peerPub,
            normalizedCode = "AB12CD34",
            hostDeviceId = "orch-laptop",
            peerDeviceId = "pixel10-frankel"
        )
        val peerDerived = DeviceMeshManager.deriveEcdhPairingKeys(
            myKeyPair = peerKp,
            peerPubSec1Hex = hostPub,
            hostPubSec1Hex = hostPub,
            clientPubSec1Hex = peerPub,
            normalizedCode = "AB12CD34",
            hostDeviceId = "orch-laptop",
            peerDeviceId = "pixel10-frankel"
        )

        // Both sides independently derive identical 256-bit session key & 6-digit SAS (zero key on wire!)
        assertEquals(hostDerived.sessionKeyHex, peerDerived.sessionKeyHex)
        assertEquals(hostDerived.sasCode, peerDerived.sasCode)
        assertEquals(6, hostDerived.sasCode.length)

        // MITM public key substitution produces completely different confirmation MAC
        val mitmDerived = DeviceMeshManager.deriveEcdhPairingKeys(
            myKeyPair = hostKp,
            peerPubSec1Hex = mitmPub,
            hostPubSec1Hex = hostPub,
            clientPubSec1Hex = mitmPub,
            normalizedCode = "AB12CD34",
            hostDeviceId = "orch-laptop",
            peerDeviceId = "pixel10-frankel"
        )
        assertNotEquals(hostDerived.sessionKeyHex, mitmDerived.sessionKeyHex)
    }

    @Test
    fun v18_7_boundedFrameReaderRejectsOversizedTruncatedAndMalformed() {
        // 1. Valid bounded frame succeeds
        val ok = DeviceMeshManager.readBoundedLine(ByteArrayInputStream("{\"ok\":true}\n".toByteArray()), 1024)
        assertEquals("{\"ok\":true}", ok)

        // 2. Oversized 70 KiB frame rejected IMMEDIATELY before full allocation!
        val oversized = ByteArray(DeviceMeshManager.MAX_FRAME_BYTES + 4096) { 'A'.code.toByte() }
        assertThrows(MeshFrameTooLargeException::class.java) {
            DeviceMeshManager.readBoundedLine(ByteArrayInputStream(oversized))
        }

        // 3. Truncated EOF without newline rejected
        assertThrows(IllegalStateException::class.java) {
            DeviceMeshManager.readBoundedLine(ByteArrayInputStream("{\"partial\":1".toByteArray()))
        }

        // 4. Malformed non-JSON envelope rejected
        assertThrows(IllegalArgumentException::class.java) {
            MeshEnvelope.fromJson("not-json-at-all")
        }
    }

    @Test
    fun aes256GcmHkdfAadAndAdversarialReplayProtection() {
        val cache = BoundedMeshReplayCache(maxEntries = 16, minEpoch = 3L)
        val env = DeviceMeshManager.encryptEnvelope(testKeyHex, "pixel10-main", 3L, "hello-pixel-mesh".toByteArray())
        assertEquals(4L, env.v)
        assertEquals("aes-256-gcm", env.cipher)
        assertFalse(env.ciphertextHex.contains("hello"))

        val parsed = MeshEnvelope.fromJson(env.toJson())
        assertEquals(env, parsed)

        val pt = DeviceMeshManager.decryptEnvelope(testKeyHex, "pixel10-main", parsed, cache)
        assertEquals("hello-pixel-mesh", String(pt))
        assertEquals(1, cache.size())

        // Exact replay fails
        assertThrows(IllegalArgumentException::class.java) {
            DeviceMeshManager.decryptEnvelope(testKeyHex, "pixel10-main", parsed, cache)
        }

        // Tampered timestamp (AAD) fails WITHOUT mutating replay cache
        val env2 = DeviceMeshManager.encryptEnvelope(testKeyHex, "pixel10-main", 3L, "second".toByteArray())
        val tampered = env2.copy(tsMs = env2.tsMs + 1L)
        assertThrows(Exception::class.java) {
            DeviceMeshManager.decryptEnvelope(testKeyHex, "pixel10-main", tampered, cache)
        }
        assertEquals(1, cache.size())
        assertEquals("second", String(DeviceMeshManager.decryptEnvelope(testKeyHex, "pixel10-main", env2, cache)))

        // Future timestamp (> +30s) rejected
        val future = env2.copy(tsMs = System.currentTimeMillis() + 60_000L)
        assertThrows(IllegalArgumentException::class.java) {
            DeviceMeshManager.decryptEnvelope(testKeyHex, "pixel10-main", future, cache)
        }

        // Wrong key rejected without cache mutation
        val forged = DeviceMeshManager.encryptEnvelope(wrongKeyHex, "pixel10-main", 3L, "forged".toByteArray())
        assertThrows(Exception::class.java) {
            DeviceMeshManager.decryptEnvelope(testKeyHex, "pixel10-main", forged, cache)
        }
        assertEquals(2, cache.size())

        // HMAC-SHA256 stage token verification
        val tok = DeviceMeshManager.mintStageToken(testKeyHex, "pixel10-main", "task_delegate", 120L)
        assertTrue(DeviceMeshManager.verifyStageToken(testKeyHex, "pixel10-main", "task_delegate", tok))
        assertFalse(DeviceMeshManager.verifyStageToken(testKeyHex, "pixel10-main", "memory_sync", tok))
        assertFalse(DeviceMeshManager.verifyStageToken(wrongKeyHex, "pixel10-main", "task_delegate", tok))
    }
}
