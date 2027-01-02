// SPDX-License-Identifier: Apache-2.0
package dev.aiorchestra.mobile

import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.io.OutputStreamWriter
import java.math.BigInteger
import java.net.InetSocketAddress
import java.net.ServerSocket
import java.net.Socket
import java.nio.charset.StandardCharsets
import java.security.AlgorithmParameters
import java.security.KeyFactory
import java.security.KeyPair
import java.security.KeyPairGenerator
import java.security.MessageDigest
import java.security.SecureRandom
import java.security.interfaces.ECPublicKey
import java.security.spec.ECGenParameterSpec
import java.security.spec.ECParameterSpec
import java.security.spec.ECPoint
import java.security.spec.ECPublicKeySpec
import java.util.ArrayDeque
import java.util.concurrent.Semaphore
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong
import javax.crypto.Cipher
import javax.crypto.KeyAgreement
import javax.crypto.Mac
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/**
 * AI Orchestra V18.7 — Mutually Authenticated P-256 ECDH + AES-256-GCM Wireless Device Mesh
 * with Bounded Framing & Hardened Network Resource Limits (Android).
 *
 * Wire-compatible byte-for-byte with Rust Core `device_mesh.rs` (Protocol v4):
 * - Initial Pairing: Standard NIST P-256 ECDH (`secp256r1`) + RFC 5869 HKDF-SHA256 +
 *   RFC 2104 HMAC-SHA256 mutual key confirmation bound to single-use Crockford code + 6-digit SAS.
 *   ZERO shared keys and ZERO pairing codes are ever transmitted on the wire.
 * - Transport Confidentiality & Integrity: AES-256-GCM (`AES/GCM/NoPadding`, 128-bit tag,
 *   96-bit SecureRandom nonce) with full metadata AAD.
 * - Network Hardening: `readBoundedLine` reads raw bytes from `InputStream` and rejects
 *   oversized frames (> 65,536 bytes) IMMEDIATELY BEFORE allocating unbounded memory
 *   (ZERO `BufferedReader.readLine()` usage!). Enforces `Semaphore(16)` concurrency cap,
 *   connect/read timeouts, authenticate-before-replay-mutation, and `STRICT_OFFLINE`.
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
    val scopes: List<String> = listOf("device_telemetry"),
    val pairedAtMs: Long,
    val lastSeenMs: Long,
    val revoked: Boolean = false,
    val endpoint: String = "",
    val deviceId: String = "pixel10-frankel",
    val sharedKeyHex: String = "",
    val sasCode: String = "",
    val humanConfirmed: Boolean = false,
    val replayEpoch: Long = 1L
)

data class EcdhDerivedKeys(
    val confirmKey: ByteArray,
    val sessionKeyHex: String,
    val sasCode: String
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

        fun fromJson(json: String): MeshEnvelope {
            val trimmed = json.trim()
            require(trimmed.startsWith("{") && trimmed.endsWith("}")) { "Malformed mesh JSON envelope" }
            return MeshEnvelope(
                v = extractLong(trimmed, "v") ?: -1L,
                cipher = extractString(trimmed, "cipher") ?: "",
                deviceId = extractString(trimmed, "device_id") ?: "",
                epoch = extractLong(trimmed, "epoch") ?: 0L,
                nonceHex = extractString(trimmed, "nonce_hex") ?: "",
                jti = extractString(trimmed, "jti") ?: "",
                tsMs = extractLong(trimmed, "ts_ms") ?: 0L,
                ciphertextHex = extractString(trimmed, "ciphertext_hex") ?: ""
            )
        }
    }
}

class MeshFrameTooLargeException(message: String) : IllegalArgumentException(message)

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
    const val PROTOCOL_VERSION = 4L
    const val CIPHER_NAME = "aes-256-gcm"
    const val KEX_NAME = "ecdh-p256-hkdf-sha256"
    const val MAX_FRAME_BYTES = 65_536
    const val MAX_CONCURRENT_CONNS = 16
    private const val CROCKFORD_ALPHABET = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
    val ALLOWED_SCOPES: Set<String> = setOf(
        "device_telemetry",
        "remote_inference",
        "local_worker",
        "memory_read",
        "memory_write",
        "memory_delete",
        "mission_monitor",
        "mission_cancel",
        "artifact_transfer"
    )
    val DEFAULT_LEAST_PRIVILEGE_SCOPES: List<String> = listOf("device_telemetry")

    /** SEC-01: Generates a high-entropy 40-bit Crockford Base32 pairing code using SecureRandom. */
    fun generateCrockfordCode(): Pair<String, String> {
        val rnd = ByteArray(8).also { rng.nextBytes(it) }
        val raw = buildString(8) {
            for (b in rnd) {
                append(CROCKFORD_ALPHABET[(b.toInt() and 0xff) % 32])
            }
        }
        return raw to "${raw.substring(0, 4)}-${raw.substring(4, 8)}"
    }

    fun requiredScopeForAction(action: String, isWrite: Boolean = false, isDelete: Boolean = false): String =
        when (action) {
            "ping" -> "device_telemetry"
            "task_delegate", "jarvis_relay" -> "remote_inference"
            "gemini_nano_opic", "gemini_nano_worker", "llama_local" -> "local_worker"
            "memory_sync" -> when {
                isDelete -> "memory_delete"
                isWrite -> "memory_write"
                else -> "memory_read"
            }
            "mission_monitor" -> "mission_monitor"
            "mission_cancel" -> "mission_cancel"
            "artifact_transfer" -> "artifact_transfer"
            else -> "remote_inference"
        }
    private const val MAX_BACKOFF_MS = 60_000L
    private const val MAX_PAST_SKEW_MS = 120_000L
    private const val MAX_FUTURE_SKEW_MS = 30_000L

    private val HKDF_INFO_ENVELOPE = "orchestra-mesh-v3-aes256gcm".toByteArray(StandardCharsets.UTF_8)
    private val HKDF_INFO_PAIR_CONFIRM = "orchestra-pair-v4-confirm".toByteArray(StandardCharsets.UTF_8)
    private val HKDF_INFO_PAIR_SESSION = "orchestra-pair-v4-session".toByteArray(StandardCharsets.UTF_8)
    private val HKDF_INFO_PAIR_SAS = "orchestra-pair-v4-sas".toByteArray(StandardCharsets.UTF_8)

    private val rng = SecureRandom()
    private val seq = AtomicLong(1L)

    /**
     * Bounded newline-delimited frame reader.
     * Reads directly from `InputStream` and aborts IMMEDIATELY if bytes exceed `maxBytes`
     * BEFORE allocating unbounded memory (completely replaces `BufferedReader.readLine()`).
     */
    fun readBoundedLine(input: InputStream, maxBytes: Int = MAX_FRAME_BYTES): String {
        val cap = maxBytes.coerceIn(64, MAX_FRAME_BYTES)
        val out = ByteArrayOutputStream(minOf(cap, 4096))
        var count = 0
        while (true) {
            val b = input.read()
            if (b == -1) {
                if (count == 0) throw IllegalStateException("Connection closed before frame")
                throw IllegalStateException("Truncated mesh frame (EOF before newline)")
            }
            if (b == '\n'.code) {
                break
            }
            count++
            if (count > cap) {
                throw MeshFrameTooLargeException("Mesh frame exceeds maximum size ($cap bytes)")
            }
            if (b != '\r'.code) {
                out.write(b)
            }
        }
        return String(out.toByteArray(), StandardCharsets.UTF_8)
    }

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
        if (host == null || host.revoked || !host.humanConfirmed || host.sharedKeyHex.isBlank()) return false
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

    private fun sha256(data: ByteArray): ByteArray =
        MessageDigest.getInstance("SHA-256").digest(data)

    private fun hmacSha256(key: ByteArray, data: ByteArray): ByteArray {
        val mac = Mac.getInstance("HmacSHA256")
        mac.init(SecretKeySpec(key, "HmacSHA256"))
        return mac.doFinal(data)
    }

    private fun hkdfSha256(salt: ByteArray, ikm: ByteArray, info: ByteArray, len: Int = 32): ByteArray {
        require(len in 1..32) { "HKDF single-block output 1..32 bytes" }
        val prk = hmacSha256(salt, ikm)
        val t1Input = ByteArray(info.size + 1)
        System.arraycopy(info, 0, t1Input, 0, info.size)
        t1Input[info.size] = 0x01
        val full = hmacSha256(prk, t1Input)
        return if (len == 32) full else full.copyOf(len)
    }

    private fun toFixed32(bi: BigInteger): ByteArray {
        val raw = bi.toByteArray()
        val out = ByteArray(32)
        if (raw.size == 32) {
            System.arraycopy(raw, 0, out, 0, 32)
        } else if (raw.size > 32) {
            System.arraycopy(raw, raw.size - 32, out, 0, 32)
        } else {
            System.arraycopy(raw, 0, out, 32 - raw.size, raw.size)
        }
        return out
    }

    /** Generates an ephemeral NIST P-256 keypair with 65-byte uncompressed SEC1 public key hex. */
    fun generateP256KeyPair(): Pair<KeyPair, String> {
        val kpg = KeyPairGenerator.getInstance("EC")
        kpg.initialize(ECGenParameterSpec("secp256r1"), rng)
        val kp = kpg.generateKeyPair()
        val pub = kp.public as ECPublicKey
        val sec1 = ByteArray(65)
        sec1[0] = 0x04
        System.arraycopy(toFixed32(pub.w.affineX), 0, sec1, 1, 32)
        System.arraycopy(toFixed32(pub.w.affineY), 0, sec1, 33, 32)
        return kp to hexEncode(sec1)
    }

    private fun decodeSec1P256PublicKey(sec1Hex: String): ECPublicKey {
        val bytes = hexDecode(sec1Hex)
        require(bytes.size == 65 && bytes[0] == 0x04.toByte()) { "Invalid uncompressed P-256 SEC1 public key" }
        val x = BigInteger(1, bytes.copyOfRange(1, 33))
        val y = BigInteger(1, bytes.copyOfRange(33, 65))
        val params = AlgorithmParameters.getInstance("EC")
        params.init(ECGenParameterSpec("secp256r1"))
        val ecSpec = params.getParameterSpec(ECParameterSpec::class.java)
        val kf = KeyFactory.getInstance("EC")
        return kf.generatePublic(ECPublicKeySpec(ECPoint(x, y), ecSpec)) as ECPublicKey
    }

    /**
     * Derives `(confirmKey, sessionKeyHex, sasCode)` via standard P-256 ECDH + HKDF-SHA256,
     * matching Rust Core `derive_ecdh_pairing_keys` byte-for-byte.
     */
    fun deriveEcdhPairingKeys(
        myKeyPair: KeyPair,
        peerPubSec1Hex: String,
        hostPubSec1Hex: String,
        clientPubSec1Hex: String,
        normalizedCode: String,
        hostDeviceId: String,
        peerDeviceId: String
    ): EcdhDerivedKeys {
        val peerPub = decodeSec1P256PublicKey(peerPubSec1Hex)
        val ka = KeyAgreement.getInstance("ECDH")
        ka.init(myKeyPair.private)
        ka.doPhase(peerPub, true)
        val sharedSecret = ka.generateSecret()

        val confirmSalt = "$normalizedCode|$hostDeviceId|$peerDeviceId".toByteArray(StandardCharsets.UTF_8)
        val kConfirm = hkdfSha256(confirmSalt, sharedSecret, HKDF_INFO_PAIR_CONFIRM, 32)

        val transcriptHash = sha256("$hostPubSec1Hex|$clientPubSec1Hex|$normalizedCode".toByteArray(StandardCharsets.UTF_8))
        val kSession = hkdfSha256(transcriptHash, sharedSecret, HKDF_INFO_PAIR_SESSION, 32)

        val sasSalt = sha256("$hostPubSec1Hex|$clientPubSec1Hex".toByteArray(StandardCharsets.UTF_8))
        val sasRaw = hkdfSha256(sasSalt, sharedSecret, HKDF_INFO_PAIR_SAS, 4)
        val sasNum = (((sasRaw[0].toLong() and 0xff) shl 24) or
            ((sasRaw[1].toLong() and 0xff) shl 16) or
            ((sasRaw[2].toLong() and 0xff) shl 8) or
            (sasRaw[3].toLong() and 0xff)) % 1_000_000L
        val sasCode = "%06d".format(sasNum)

        return EcdhDerivedKeys(kConfirm, hexEncode(kSession), sasCode)
    }

    fun computePairConfirmMacHex(
        confirmKey: ByteArray,
        role: String,
        hostPubHex: String,
        peerPubHex: String,
        deviceId: String
    ): String {
        val msg = "$role|$hostPubHex|$peerPubHex|$deviceId".toByteArray(StandardCharsets.UTF_8)
        return hexEncode(hmacSha256(confirmKey, msg))
    }

    fun deriveEnvelopeKey(sharedKeyHex: String, nonceBytes: ByteArray): ByteArray {
        val ikm = hexDecode(sharedKeyHex)
        require(ikm.size >= 16) { "Shared key too short" }
        return hkdfSha256(nonceBytes, ikm, HKDF_INFO_ENVELOPE, 32)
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

    /**
     * Mutually authenticated P-256 ECDH pairing over Wi-Fi.
     * NEVER transmits the pairing code or derived session key over TCP!
     */
    fun pairWithDesktopEcdh(
        mode: OrchestraPrivacyMode,
        hostIp: String,
        port: Int,
        hostDeviceId: String,
        hostPubKeySec1Hex: String,
        code: String,
        deviceId: String = "pixel10-frankel",
        deviceName: String = "Google Pixel 10"
    ): PairedHostRecord {
        require(mode.allowsLanMesh()) { "Pairing blocked in $mode mode" }
        val norm = normalizePairingCode(code)
        val (peerKp, peerPubHex) = generateP256KeyPair()
        val derived = deriveEcdhPairingKeys(
            myKeyPair = peerKp,
            peerPubSec1Hex = hostPubKeySec1Hex,
            hostPubSec1Hex = hostPubKeySec1Hex,
            clientPubSec1Hex = peerPubHex,
            normalizedCode = norm,
            hostDeviceId = hostDeviceId,
            peerDeviceId = deviceId
        )
        val clientConfirmHex = computePairConfirmMacHex(
            derived.confirmKey, "client", hostPubKeySec1Hex, peerPubHex, deviceId
        )
        val req = """{"action":"pair_ecdh_redeem","device_id":"$deviceId","device_name":"$deviceName","platform":"android","capabilities":["gemini_nano","llama_cpp_arm64","jarvis_android"],"peer_pubkey_hex":"$peerPubHex","client_confirm_hex":"$clientConfirmHex"}"""

        Socket().use { sock ->
            sock.connect(InetSocketAddress(hostIp, port), 5_000)
            sock.soTimeout = 10_000
            val out = OutputStreamWriter(sock.getOutputStream(), StandardCharsets.UTF_8)
            out.write("$req\n")
            out.flush()
            val line = readBoundedLine(sock.getInputStream(), MAX_FRAME_BYTES)
            require(line.contains(""""ok":true""")) { "ECDH pairing rejected: $line" }

            val hostConfirmHex = Regex(""""host_confirm_hex"\s*:\s*"([^"]+)"""").find(line)?.groupValues?.get(1)
                ?: error("Missing host_confirm_hex")
            val expectedHostConfirm = computePairConfirmMacHex(
                derived.confirmKey, "host", hostPubKeySec1Hex, peerPubHex, deviceId
            )
            require(
                MessageDigest.isEqual(hexDecode(hostConfirmHex), hexDecode(expectedHostConfirm))
            ) { "Host ECDH confirmation MAC failed (possible MITM)!" }

            val serverSas = Regex(""""sas_code"\s*:\s*"([^"]+)"""").find(line)?.groupValues?.get(1) ?: ""
            require(serverSas == derived.sasCode) { "SAS verification code mismatch!" }

            val epoch = Regex(""""replay_epoch"\s*:\s*(\d+)""").find(line)?.groupValues?.get(1)?.toLongOrNull() ?: 1L
            val now = System.currentTimeMillis()
            return PairedHostRecord(
                hostDeviceId = hostDeviceId,
                label = "Orchestra Desktop ($hostIp)",
                scopes = listOf("memory_sync", "task_delegate", "jarvis_relay"),
                pairedAtMs = now,
                lastSeenMs = now,
                revoked = false,
                endpoint = "$hostIp:$port",
                deviceId = deviceId,
                sharedKeyHex = derived.sessionKeyHex,
                sasCode = derived.sasCode,
                replayEpoch = epoch
            )
        }
    }

    /** Sends an AES-256-GCM encrypted request over Wi-Fi using bounded frame reading. */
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
            val line = readBoundedLine(sock.getInputStream(), MAX_FRAME_BYTES)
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
     * Hardened AES-256-GCM LAN peer server on Android with bounded framing (`readBoundedLine`),
     * `Semaphore(16)` concurrency limiting, and authenticate-before-replay-mutation.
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
        val connSlots = Semaphore(MAX_CONCURRENT_CONNS)
        val thread = Thread {
            while (running.get()) {
                val client = try {
                    server.accept()
                } catch (_: Exception) {
                    continue
                }
                if (!connSlots.tryAcquire()) {
                    runCatching { client.close() }
                    continue
                }
                val worker = Thread {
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
                            val line = readBoundedLine(sock.getInputStream(), MAX_FRAME_BYTES)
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
                        // Oversized, truncated, malformed, or unauthenticated frame dropped safely
                    } finally {
                        connSlots.release()
                    }
                }
                worker.isDaemon = true
                worker.start()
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
