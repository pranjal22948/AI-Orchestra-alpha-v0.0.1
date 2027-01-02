// SPDX-License-Identifier: Apache-2.0
package dev.aiorchestra.mobile

/**
 * AI Orchestra V18.4 — Native Wireless Pixel 10 Device Mesh Manager (Android Parity).
 *
 * Implements Crockford Base32 pairing-code normalization, bounded exponential backoff
 * reconnection (1s..60s), Orchestra Network Privacy Modes (`STRICT_OFFLINE` blocks all
 * LAN/remote traffic), and persistent trusted-device revocation without requiring USB/ADB.
 */
enum class OrchestraPrivacyMode {
    STRICT_OFFLINE,
    LOCAL_MESH,
    PERSONAL_CLOUD,
    DISTRIBUTED_OMEGA,
    STANDALONE;

    fun allowsLanMesh(): Boolean =
        this == LOCAL_MESH || this == PERSONAL_CLOUD || this == DISTRIBUTED_OMEGA
}

data class PairedHostRecord(
    val hostDeviceId: String,
    val label: String,
    val scopes: List<String>,
    val pairedAtMs: Long,
    val lastSeenMs: Long,
    val revoked: Boolean = false
)

object DeviceMeshManager {
    private const val MAX_BACKOFF_MS = 60_000L

    fun normalizePairingCode(raw: String): String =
        raw.uppercase()
            .filter { it.isLetterOrDigit() }
            .map { ch ->
                when (ch) {
                    'O' -> '0'
                    'I', 'L' -> '1'
                    else -> ch
                }
            }
            .joinToString("")

    fun reconnectBackoffMs(attempt: Int): Long {
        val shift = attempt.coerceIn(0, 6)
        return (1_000L shl shift).coerceAtMost(MAX_BACKOFF_MS)
    }

    fun canTransmitOverMesh(mode: OrchestraPrivacyMode, host: PairedHostRecord?): Boolean {
        if (!mode.allowsLanMesh()) return false
        if (host == null || host.revoked) return false
        return true
    }
}
