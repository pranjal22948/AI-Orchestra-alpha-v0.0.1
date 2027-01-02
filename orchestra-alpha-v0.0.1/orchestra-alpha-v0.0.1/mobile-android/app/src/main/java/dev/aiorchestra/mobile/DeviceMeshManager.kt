// SPDX-License-Identifier: Apache-2.0
package dev.aiorchestra.mobile

import java.io.BufferedReader
import java.io.InputStreamReader
import java.io.OutputStreamWriter
import java.net.InetSocketAddress
import java.net.ServerSocket
import java.net.Socket
import java.nio.charset.StandardCharsets
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.ArrayDeque
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong
import javax.crypto.Cipher
import javax.crypto.Mac
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/**
 * AI Orchestra V18.6 — Standard Cryptographic Wireless Device Mesh Manager (Android).
 *
 * Wire-compatible byte-for-byte with Rust Core `device_mesh.rs` (Protocol v3):
 * - Confidentiality & integrity: standard JCA AES-256-GCM (`AES/GCM/NoPadding`, 128-bit tag,
 *   96-bit SecureRandom nonce).
 * - Per-envelope key derivation: RFC 5869 HKDF-SHA256 (`HmacSHA256`) with 96-bit nonce as salt
 *   and info = `"orchestra-mesh-v3-aes256gcm"`.
 * - Full AAD binding: `v={v}|c={cipher}|d={device_id}|n={nonce_hex}|j={jti}|t={ts_ms}|e={epoch}`.
 * - Stage tokens: RFC 2104 HMAC-SHA256 (`orch2.{device_id}.{stage}.{exp}.{hmac_hex}`) verified
 *   in constant time (`MessageDigest.isEqual`).
 * - Replay protection: AEAD authentication executes BEFORE replay-cache mutation; bounded cache
 *   (4,096 entries), future timestamp rejection (> +30s skew), and past expiry (> 120s).
 * - Privacy enforcement: `STRICT_OFFLINE` blocks all LAN/remote communication.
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
    val revoked: Boolean = false,
    val endpoint: String = "",
    val deviceId: String = "pixel10-main",
    val sharedKeyHex: String = "",
    val replayEpoch: Long = 1L
)

data class MeshEnvelope(
    val v: Long,
    val cipher: String,
    val deviceId: String,
    val epoch: Long,
    val nonceHex: String,
    val jti: String,
    val tsMs: Long,
    val ciphertextHex: String
) {
    fun toJson(): String =
        """{"v":$v,"cipher":"${escapeJson(cipher)}","device_id":"${escapeJson(deviceId)}","epoch":$epoch,"nonce_hex":"${escapeJson(nonceHex)}","jti":"${escapeJson(jti)}","ts_ms":$tsMs,"ciphertext_hex":"${escapeJson(ciphertextHex)}"}"""

    companion object {
        private fun escapeJson(s: String): String =
            s.replace("\\", "\\\\").replace("\"", "\\\"")

        private fun extractString(json: String, key: String): String? {
            val re = Regex(""""$key"\s*:\s*"([^"]*)"""")
            return re.find(json)?.groupValues?.get(1)
        }

        private fun extractLong(json: String, key: String): Long? {
            val re = Regex(""""$key"\s*:\s*(-?\d+)""")
            return re.find(json)?.groupValues?.get(1)?.toLongOrNull()
        }

        fun fromJson(json: String): MeshEnvelope = MeshEnvelope(
            v = extractLong(json, "v") ?: -1L,
            cipher = extractString(json, "cipher") ?: "",
            deviceId = extractString(json, "device_id") ?: "",
            epoch = extractLong(json, "epoch") ?: 0L,
            nonceHex = extractString(json, "nonce_hex") ?: "",
            jti = extractString(json, "jti") ?: "",
            tsMs = extractLong(json, "ts_ms") ?: 0L,
            ciphertextHex = extractString(json, "ciphertext_hex") ?: ""
        )
    }
}

class BoundedMeshReplayCache(
    private val maxEntries: Int = 4096,
    private val minEpoch: Long = 1L
) {
    private val order = ArrayDeque<Pair<String, Long>>()
    private val seen = HashMap<String, Long>()

    @Synchronized
    fun size(): Int = seen.size

    @Synchronized
    fun checkAndRecord(epoch: Long, jti: String, tsMs: Long, nowMs: Long) {
        require(epoch >= minEpoch) { "Stale replay epoch $epoch (minimum $minEpoch)" }
        val cutoff = nowMs - 120_000L
        while (order.isNotEmpty()) {
            val head = order.peekFirst() ?: break
            if (head.second < cutoff || seen.size >= maxEntries) {
                order.removeFirst()
                seen.remove(head.first)
            } else {
                break
            }
        }
        require(!seen.containsKey(jti)) { "Replay detected for jti '$jti'" }
        if (seen.size >= maxEntries) {
            val oldest = order.removeFirst()
            seen.remove(oldest.first)
        }
        order.addLast(jti to tsMs)
        seen[jti] = tsMs
    }
}

object DeviceMeshManager {
    const val PROTOCOL_VERSION = 3L
    const val CIPHER_NAME = "aes-256-gcm"
    const val MAX_FRAME_BYTES = 65_536
    private const val MAX_BACKOFF_MS = 60_000L
    private const val MAX_PAST_SKEW_MS = 120_000L
    private const val MAX_FUTURE_SKEW_MS = 30_000L
    private val HKDF_INFO = "orchestra-mesh-v3-aes256gcm".toByteArray(StandardCharsets.UTF_8)
    private val rng = SecureRandom()
    private val seq = AtomicLong(1L)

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

    fun hexEncode(bytes: ByteArray): String =
        bytes.joinToString("") { "%02x".format(it.toInt() and 0xff) }

    fun hexDecode(hex: String): ByteArray {
        require(hex.length % 2 == 0) { "Invalid hex length" }
        return ByteArray(hex.length / 2) { i ->
            hex.substring(i * 2, i * 2 + 2).toInt(16).toByte()
        }
    }

    private fun hmacSha256(key: ByteArray, data: ByteArray): ByteArray {
        val mac = Mac.getInstance("HmacSHA256")
        mac.init(SecretKeySpec(key, "HmacSHA256"))
        return mac.doFinal(data)
    }

    /** RFC 5869 HKDF-SHA256 matching Rust `hkdf::Hkdf::<Sha256>::new(Some(salt), ikm).expand(info, 32)`. */
    fun deriveEnvelopeKey(sharedKeyHex: String, nonceBytes: ByteArray): ByteArray {
        val ikm = hexDecode(sharedKeyHex)
        require(ikm.size >= 16) { "Shared key too short" }
        val prk = hmacSha256(nonceBytes, ikm)
        val t1Input = ByteArray(HKDF_INFO.size + 1)
        System.arraycopy(HKDF_INFO, 0, t1Input, 0, HKDF_INFO.size)
        t1Input[HKDF_INFO.size] = 0x01
        return hmacSha256(prk, t1Input)
    }

    private fun buildAad(
        version: Long,
        cipher: String,
        deviceId: String,
        nonceHex: String,
        jti: String,
        tsMs: Long,
        epoch: Long
    ): ByteArray =
        "v=$version|c=$cipher|d=$deviceId|n=$nonceHex|j=$jti|t=$tsMs|e=$epoch"
            .toByteArray(StandardCharsets.UTF_8)

    fun mintStageToken(sharedKeyHex: String, deviceId: String, stage: String, ttlSecs: Long = 120L): String {
        val capped = ttlSecs.coerceIn(10L, 600L)
        val exp = (System.currentTimeMillis() / 1000L) + capped
        val body = "orch2.$deviceId.$stage.$exp"
        val keyBytes = runCatching { hexDecode(sharedKeyHex) }.getOrElse { sharedKeyHex.toByteArray(StandardCharsets.UTF_8) }
        val tagHex = hexEncode(hmacSha256(keyBytes, body.toByteArray(StandardCharsets.UTF_8)))
        return "$body.$tagHex"
    }

    fun verifyStageToken(
        sharedKeyHex: String,
        expectedDeviceId: String,
        expectedStage: String,
        token: String
    ): Boolean {
        val parts = token.split('.')
        if (parts.size != 5 || parts[0] != "orch2") return false
        if (parts[1] != expectedDeviceId || parts[2] != expectedStage) return false
        val exp = parts[3].toLongOrNull() ?: return false
        val nowS = System.currentTimeMillis() / 1000L
        if (nowS > exp + 30L || exp > nowS + 630L) return false
        val body = "${parts[0]}.${parts[1]}.${parts[2]}.${parts[3]}"
        val keyBytes = runCatching { hexDecode(sharedKeyHex) }.getOrElse { sharedKeyHex.toByteArray(StandardCharsets.UTF_8) }
        val expectedTag = hmacSha256(keyBytes, body.toByteArray(StandardCharsets.UTF_8))
        val providedTag = runCatching { hexDecode(parts[4]) }.getOrNull() ?: return false
        return MessageDigest.isEqual(providedTag, expectedTag)
    }

    fun encryptEnvelope(
        sharedKeyHex: String,
        deviceId: String,
        epoch: Long,
        plaintext: ByteArray
    ): MeshEnvelope {
        val ts = System.currentTimeMillis()
        val nonce = ByteArray(12).also { rng.nextBytes(it) }
        val nonceHex = hexEncode(nonce)
        val jtiRand = ByteArray(8).also { rng.nextBytes(it) }
        val jti = "jti-$epoch-$ts-${seq.getAndIncrement()}-${hexEncode(jtiRand)}"
        val key = deriveEnvelopeKey(sharedKeyHex, nonce)
        val aad = buildAad(PROTOCOL_VERSION, CIPHER_NAME, deviceId, nonceHex, jti, ts, epoch)

        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(128, nonce))
        cipher.updateAAD(aad)
        val ctWithTag = cipher.doFinal(plaintext)

        return MeshEnvelope(
            v = PROTOCOL_VERSION,
            cipher = CIPHER_NAME,
            deviceId = deviceId,
            epoch = epoch,
            nonceHex = nonceHex,
            jti = jti,
            tsMs = ts,
            ciphertextHex = hexEncode(ctWithTag)
        )
    }

    /**
     * Authenticates AES-256-GCM + full AAD BEFORE mutating `replayCache`,
     * and rejects both expired (> 120s) and future (> +30s) timestamps.
     */
    fun decryptEnvelope(
        sharedKeyHex: String,
        expectedDeviceId: String,
        env: MeshEnvelope,
        replayCache: BoundedMeshReplayCache
    ): ByteArray {
        require(env.v == PROTOCOL_VERSION) { "Unsupported mesh protocol version ${env.v}" }
        require(env.cipher == CIPHER_NAME) { "Unsupported mesh cipher '${env.cipher}'" }
        require(env.deviceId == expectedDeviceId) { "Envelope device_id mismatch" }

        val now = System.currentTimeMillis()
        require(env.tsMs <= now + MAX_FUTURE_SKEW_MS) { "Envelope timestamp is too far in the future" }
        require(now - env.tsMs <= MAX_PAST_SKEW_MS) { "Envelope timestamp expired" }

        val nonce = hexDecode(env.nonceHex)
        require(nonce.size == 12) { "Invalid AES-GCM nonce length" }
        val ct = hexDecode(env.ciphertextHex)
        require(ct.size >= 16) { "Ciphertext shorter than GCM tag" }

        val key = deriveEnvelopeKey(sharedKeyHex, nonce)
        val aad = buildAad(env.v, env.cipher, env.deviceId, env.nonceHex, env.jti, env.tsMs, env.epoch)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(128, nonce))
        cipher.updateAAD(aad)
        val plaintext = cipher.doFinal(ct)

        // Mutate replay cache ONLY AFTER AEAD authentication succeeds
        replayCache.checkAndRecord(env.epoch, env.jti, env.tsMs, now)
        return plaintext
    }

    /** Pairs directly with a Desktop Orchestra LAN mesh daemon over Wi-Fi (no USB/ADB required). */
    fun pairWithDesktopOverWifi(
        mode: OrchestraPrivacyMode,
        hostIp: String,
        port: Int,
        code: String,
        deviceId: String = "pixel10-main",
        deviceName: String = "Google Pixel 10"
    ): PairedHostRecord {
        require(mode.allowsLanMesh()) { "Pairing blocked in $mode mode" }
        val norm = normalizePairingCode(code)
        val req = """{"action":"pair_redeem","code":"$norm","device_id":"$deviceId","device_name":"$deviceName","platform":"android","capabilities":["gemini_nano","llama_cpp_arm64","jarvis_android"]}"""
        Socket().use { sock ->
            sock.connect(InetSocketAddress(hostIp, port), 5_000)
            sock.soTimeout = 10_000
            val out = OutputStreamWriter(sock.getOutputStream(), StandardCharsets.UTF_8)
            out.write("$req\n")
            out.flush()
            val line = BufferedReader(InputStreamReader(sock.getInputStream(), StandardCharsets.UTF_8)).readLine()
                ?: error("Empty pairing response")
            require(line.length <= MAX_FRAME_BYTES) { "Pairing response exceeds max frame size" }
            require(line.contains(""""ok":true""")) { "Pairing failed: $line" }
            val hostId = Regex(""""host_device_id"\s*:\s*"([^"]+)"""").find(line)?.groupValues?.get(1) ?: "orch-desktop"
            val sharedKey = Regex(""""shared_key_hex"\s*:\s*"([^"]+)"""").find(line)?.groupValues?.get(1)
                ?: error("Missing shared_key_hex")
            val epoch = Regex(""""replay_epoch"\s*:\s*(\d+)""").find(line)?.groupValues?.get(1)?.toLongOrNull() ?: 1L
            val now = System.currentTimeMillis()
            return PairedHostRecord(
                hostDeviceId = hostId,
                label = "Orchestra Desktop ($hostIp)",
                scopes = listOf("memory_sync", "task_delegate", "jarvis_relay"),
                pairedAtMs = now,
                lastSeenMs = now,
                revoked = false,
                endpoint = "$hostIp:$port",
                deviceId = deviceId,
                sharedKeyHex = sharedKey,
                replayEpoch = epoch
            )
        }
    }

    /** Sends a real AES-256-GCM encrypted JSON payload to a paired Desktop host over Wi-Fi. */
    fun sendEncryptedRequestJson(
        mode: OrchestraPrivacyMode,
        host: PairedHostRecord,
        action: String,
        extraFieldsJson: String = ""
    ): String {
        require(canTransmitOverMesh(mode, host)) { "Mesh transmission blocked by privacy mode or revocation" }
        val parts = host.endpoint.split(':')
        require(parts.size == 2) { "Invalid host endpoint '${host.endpoint}'" }
        val stage = when (action) {
            "memory_sync" -> "memory_sync"
            "jarvis_relay" -> "jarvis_relay"
            else -> "task_delegate"
        }
        val token = mintStageToken(host.sharedKeyHex, host.deviceId, stage, 120L)
        val inner = if (extraFieldsJson.isBlank()) {
            """{"action":"$action","device_id":"${host.deviceId}","stage_token":"$token"}"""
        } else {
            """{"action":"$action","device_id":"${host.deviceId}","stage_token":"$token",$extraFieldsJson}"""
        }
        val env = encryptEnvelope(
            host.sharedKeyHex,
            host.deviceId,
            host.replayEpoch,
            inner.toByteArray(StandardCharsets.UTF_8)
        )
        Socket().use { sock ->
            sock.connect(InetSocketAddress(parts[0], parts[1].toInt()), 5_000)
            sock.soTimeout = 45_000
            val out = OutputStreamWriter(sock.getOutputStream(), StandardCharsets.UTF_8)
            out.write("${env.toJson()}\n")
            out.flush()
            val line = BufferedReader(InputStreamReader(sock.getInputStream(), StandardCharsets.UTF_8)).readLine()
                ?: error("Empty mesh response")
            require(line.length <= MAX_FRAME_BYTES) { "Mesh response exceeds max frame size" }
            if (line.contains(""""ok":false""")) {
                error("Remote peer rejected request: $line")
            }
            val respEnv = MeshEnvelope.fromJson(line)
            val cache = BoundedMeshReplayCache(64, 1L)
            val pt = decryptEnvelope(host.sharedKeyHex, host.deviceId, respEnv, cache)
            return String(pt, StandardCharsets.UTF_8)
        }
    }

    /**
     * Lightweight AES-256-GCM LAN peer server on Android so Desktop can delegate
     * on-device Gemini Nano / ARM64 llama.cpp inference & memory sync to Pixel 10 over Wi-Fi.
     */
    fun startPeerServer(
        port: Int,
        modeProvider: () -> OrchestraPrivacyMode,
        hostProvider: () -> PairedHostRecord?,
        onRequestJson: (innerJson: String) -> String
    ): AutoCloseable {
        val running = AtomicBoolean(true)
        val server = ServerSocket(port)
        server.soTimeout = 1_000
        val replayCache = BoundedMeshReplayCache(4096, 1L)
        val thread = Thread {
            while (running.get()) {
                val client = try {
                    server.accept()
                } catch (_: Exception) {
                    continue
                }
                try {
                    client.use { sock ->
                        sock.soTimeout = 10_000
                        val mode = modeProvider()
                        val host = hostProvider()
                        if (!canTransmitOverMesh(mode, host) || host == null) {
                            val err = """{"ok":false,"error":"Blocked by $mode or revoked"}"""
                            sock.getOutputStream().write("$err\n".toByteArray(StandardCharsets.UTF_8))
                            return@use
                        }
                        val line = BufferedReader(InputStreamReader(sock.getInputStream(), StandardCharsets.UTF_8)).readLine()
                            ?: return@use
                        if (line.length > MAX_FRAME_BYTES) return@use
                        val env = MeshEnvelope.fromJson(line)
                        val pt = decryptEnvelope(host.sharedKeyHex, host.deviceId, env, replayCache)
                        val respPayload = onRequestJson(String(pt, StandardCharsets.UTF_8))
                        val respEnv = encryptEnvelope(
                            host.sharedKeyHex,
                            host.deviceId,
                            host.replayEpoch,
                            respPayload.toByteArray(StandardCharsets.UTF_8)
                        )
                        sock.getOutputStream().write("${respEnv.toJson()}\n".toByteArray(StandardCharsets.UTF_8))
                        sock.getOutputStream().flush()
                    }
                } catch (_: Exception) {
                    // Closed or malformed client frame ignored safely
                }
            }
        }
        thread.isDaemon = true
        thread.start()
        return AutoCloseable {
            running.set(false)
            runCatching { server.close() }
        }
    }
}
