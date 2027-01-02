// SPDX-License-Identifier: Apache-2.0
package dev.aiorchestra.mobile.data

import android.content.Context
import android.util.Log
import dev.aiorchestra.mobile.BoundedMeshReplayCache
import dev.aiorchestra.mobile.DeviceMeshManager
import dev.aiorchestra.mobile.MeshEnvelope
import dev.aiorchestra.mobile.OrchestraPrivacyMode
import dev.aiorchestra.mobile.PairedHostRecord
import kotlinx.coroutines.runBlocking
import java.io.File
import java.net.ServerSocket
import java.nio.charset.StandardCharsets
import java.security.KeyPair
import java.security.MessageDigest
import java.util.concurrent.Semaphore
import java.util.concurrent.atomic.AtomicBoolean

/**
 * AI Orchestra V18.7 — Real In-App Physical Pixel 10 Distributed Intelligence Node.
 *
 * Runs inside `dev.aiorchestra.mobile` on TCP port 18766 (Wi-Fi LAN) when `LOCAL_MESH` is
 * authorized, using:
 * - Mutually authenticated NIST P-256 ECDH + HKDF-SHA256 + HMAC-SHA256 pairing (ZERO cleartext
 *   shared keys on the wire!).
 * - AES-256-GCM + full AAD + bounded `readBoundedLine` (64 KiB cap) + `Semaphore(16)` backpressure.
 * - Real on-device Gemini Nano (`GeminiNanoProvider`) for Distributed OPIC Prompt Compilation
 *   (`gemini_nano_opic`) and Specialist Worker execution (`gemini_nano_worker`).
 * - Real bidirectional SQLite persistent memory sync against `LocalMemoryDb`.
 * - Real on-device ARM64 `llama.cpp` (`LlamaNativeEngine`) execution (`llama_local`).
 */
object MobileDistributedNode {
    private const val TAG = "OrchestraMobileNode"
    const val DEFAULT_PORT = 18766

    private val running = AtomicBoolean(false)
    @Volatile private var serverSocket: ServerSocket? = null
    @Volatile private var privacyMode: OrchestraPrivacyMode = OrchestraPrivacyMode.STRICT_OFFLINE
    @Volatile private var pairedHost: PairedHostRecord? = null
    @Volatile private var pendingPairCode: String? = null
    @Volatile private var pendingKeyPair: KeyPair? = null
    @Volatile private var pendingPubHex: String? = null
    @Volatile private var pendingCodeExpiresMs: Long = 0L

    private fun trustFile(ctx: Context): File = File(ctx.filesDir, "orchestra_mesh_trust_v4.json")

    private fun escapeJson(s: String): String =
        s.replace("\\", "\\\\")
            .replace("\"", "\\\"")
            .replace("\n", "\\n")
            .replace("\r", "\\r")
            .replace("\t", "\\t")

    private fun extractStr(json: String, key: String): String? =
        Regex(""""$key"\s*:\s*"((?:\\.|[^"\\])*)"""").find(json)?.groupValues?.get(1)
            ?.replace("\\n", "\n")?.replace("\\\"", "\"")?.replace("\\\\", "\\")

    private fun extractLong(json: String, key: String): Long? =
        Regex(""""$key"\s*:\s*(-?\d+)""").find(json)?.groupValues?.get(1)?.toLongOrNull()

    fun loadPersistedTrust(ctx: Context) {
        val f = trustFile(ctx)
        if (!f.exists()) return
        runCatching {
            val raw = f.readText(StandardCharsets.UTF_8)
            val modeName = extractStr(raw, "privacy_mode") ?: "STRICT_OFFLINE"
            privacyMode = runCatching { OrchestraPrivacyMode.valueOf(modeName) }
                .getOrDefault(OrchestraPrivacyMode.STRICT_OFFLINE)
            val keyHex = extractStr(raw, "shared_key_hex") ?: ""
            val hostId = extractStr(raw, "host_device_id") ?: ""
            if (keyHex.length == 64 && hostId.isNotEmpty()) {
                pairedHost = PairedHostRecord(
                    hostDeviceId = hostId,
                    label = extractStr(raw, "label") ?: "Orchestra Laptop",
                    scopes = listOf("memory_sync", "task_delegate", "jarvis_relay"),
                    pairedAtMs = extractLong(raw, "paired_at_ms") ?: System.currentTimeMillis(),
                    lastSeenMs = System.currentTimeMillis(),
                    revoked = raw.contains(""""revoked":true"""),
                    endpoint = extractStr(raw, "endpoint") ?: "",
                    deviceId = extractStr(raw, "device_id") ?: "pixel10-frankel",
                    sharedKeyHex = keyHex,
                    sasCode = extractStr(raw, "sas_code") ?: "",
                    replayEpoch = (extractLong(raw, "replay_epoch") ?: 1L) + 1L
                )
            }
        }
    }

    private fun savePersistedTrust(ctx: Context) {
        val host = pairedHost
        val json = if (host != null) {
            """{"privacy_mode":"${privacyMode.name}","host_device_id":"${escapeJson(host.hostDeviceId)}","label":"${escapeJson(host.label)}","device_id":"${escapeJson(host.deviceId)}","endpoint":"${escapeJson(host.endpoint)}","shared_key_hex":"${host.sharedKeyHex}","sas_code":"${host.sasCode}","paired_at_ms":${host.pairedAtMs},"replay_epoch":${host.replayEpoch},"revoked":${host.revoked}}"""
        } else {
            """{"privacy_mode":"${privacyMode.name}"}"""
        }
        val f = trustFile(ctx)
        val tmp = File(ctx.filesDir, "orchestra_mesh_trust_v4.json.tmp")
        tmp.writeText(json, StandardCharsets.UTF_8)
        tmp.renameTo(f)
    }

    fun setPrivacyMode(ctx: Context, mode: OrchestraPrivacyMode) {
        privacyMode = mode
        savePersistedTrust(ctx)
        if (!mode.allowsLanMesh()) {
            stop()
        } else {
            start(ctx)
        }
    }

    fun createEcdhPairingWindow(ctx: Context, codeRaw: String? = null, ttlMs: Long = 300_000L): Pair<String, String> {
        val code = DeviceMeshManager.normalizePairingCode(codeRaw ?: "V187PAIR")
        val (kp, pubHex) = DeviceMeshManager.generateP256KeyPair()
        pendingPairCode = code
        pendingKeyPair = kp
        pendingPubHex = pubHex
        pendingCodeExpiresMs = System.currentTimeMillis() + ttlMs.coerceIn(30_000L, 600_000L)
        Log.i(TAG, "ECDH_PAIR_WINDOW_OPEN=pubkey:$pubHex,expiresMs:$pendingCodeExpiresMs")
        return code to pubHex
    }

    fun revokePairedHost(ctx: Context) {
        pairedHost = pairedHost?.copy(revoked = true, sharedKeyHex = "")
        savePersistedTrust(ctx)
    }

    fun start(ctx: Context, port: Int = DEFAULT_PORT) {
        loadPersistedTrust(ctx)
        if (!privacyMode.allowsLanMesh()) {
            Log.i(TAG, "MOBILE_NODE_SKIPPED=mode:${privacyMode.name}")
            return
        }
        if (!running.compareAndSet(false, true)) return

        val appCtx = ctx.applicationContext
        val memDb = LocalMemoryDb(appCtx)
        val replayCache = BoundedMeshReplayCache(4096, 1L)
        val connSlots = Semaphore(DeviceMeshManager.MAX_CONCURRENT_CONNS)

        val thread = Thread {
            try {
                val ss = ServerSocket(port)
                ss.reuseAddress = true
                ss.soTimeout = 1_000
                serverSocket = ss
                Log.i(TAG, "MOBILE_NODE_LISTENING=port:$port,mode:${privacyMode.name},kex:${DeviceMeshManager.KEX_NAME},cipher:${DeviceMeshManager.CIPHER_NAME}")

                while (running.get()) {
                    val sock = try {
                        ss.accept()
                    } catch (_: Exception) {
                        continue
                    }
                    if (!connSlots.tryAcquire()) {
                        runCatching { sock.close() }
                        continue
                    }
                    val worker = Thread {
                        try {
                            sock.use { client ->
                                client.soTimeout = 15_000
                                if (!privacyMode.allowsLanMesh()) {
                                    client.getOutputStream().write("""{"ok":false,"error":"STRICT_OFFLINE active"}""" .toByteArray() + '\n'.code.toByte())
                                    return@use
                                }
                                val line = DeviceMeshManager.readBoundedLine(client.getInputStream(), DeviceMeshManager.MAX_FRAME_BYTES)
                                val action = extractStr(line, "action")

                                // 1. Public ECDH info probe (returns ONLY ephemeral public key, zero secrets)
                                if (action == "pair_ecdh_info") {
                                    val pub = pendingPubHex
                                    val resp = if (pub != null && System.currentTimeMillis() <= pendingCodeExpiresMs) {
                                        """{"ok":true,"v":4,"kex":"${DeviceMeshManager.KEX_NAME}","host_device_id":"pixel10-frankel","host_pubkey_hex":"$pub"}"""
                                    } else {
                                        """{"ok":false,"error":"No active pairing window"}"""
                                    }
                                    client.getOutputStream().write("$resp\n".toByteArray(StandardCharsets.UTF_8))
                                    client.getOutputStream().flush()
                                    return@use
                                }

                                // 2. Mutually authenticated P-256 ECDH pairing redemption (ZERO cleartext keys!)
                                if (action == "pair_ecdh_redeem") {
                                    val resp = handleEcdhRedeem(appCtx, line, client.inetAddress.hostAddress ?: "")
                                    client.getOutputStream().write("$resp\n".toByteArray(StandardCharsets.UTF_8))
                                    client.getOutputStream().flush()
                                    return@use
                                }

                                // 3. Authenticated AES-256-GCM operational request
                                val host = pairedHost
                                if (!DeviceMeshManager.canTransmitOverMesh(privacyMode, host) || host == null) {
                                    client.getOutputStream().write("""{"ok":false,"error":"Not paired or revoked"}""" .toByteArray() + '\n'.code.toByte())
                                    return@use
                                }
                                val env = MeshEnvelope.fromJson(line)
                                val pt = DeviceMeshManager.decryptEnvelope(host.sharedKeyHex, host.deviceId, env, replayCache)
                                val inner = String(pt, StandardCharsets.UTF_8)
                                val respJson = handleAuthenticatedAction(appCtx, memDb, host, inner)
                                val respEnv = DeviceMeshManager.encryptEnvelope(
                                    host.sharedKeyHex,
                                    host.deviceId,
                                    host.replayEpoch,
                                    respJson.toByteArray(StandardCharsets.UTF_8)
                                )
                                client.getOutputStream().write("${respEnv.toJson()}\n".toByteArray(StandardCharsets.UTF_8))
                                client.getOutputStream().flush()
                            }
                        } catch (t: Throwable) {
                            Log.w(TAG, "MOBILE_NODE_CLIENT_REJECTED=${t.javaClass.simpleName}:${t.message}")
                        } finally {
                            connSlots.release()
                        }
                    }
                    worker.isDaemon = true
                    worker.start()
                }
            } catch (t: Throwable) {
                Log.e(TAG, "MOBILE_NODE_SERVER_ERR=${t.javaClass.simpleName}:${t.message}")
            } finally {
                running.set(false)
            }
        }
        thread.isDaemon = true
        thread.start()
    }

    private fun handleEcdhRedeem(ctx: Context, line: String, peerIp: String): String {
        val code = pendingPairCode
        val kp = pendingKeyPair
        val myPub = pendingPubHex
        if (code == null || kp == null || myPub == null || System.currentTimeMillis() > pendingCodeExpiresMs) {
            return """{"ok":false,"error":"Pairing invitation expired or not active"}"""
        }
        val peerDevId = extractStr(line, "device_id") ?: return """{"ok":false,"error":"Missing device_id"}"""
        val peerPub = extractStr(line, "peer_pubkey_hex") ?: return """{"ok":false,"error":"Missing peer_pubkey_hex"}"""
        val clientConfirm = extractStr(line, "client_confirm_hex") ?: return """{"ok":false,"error":"Missing client_confirm_hex"}"""

        val derived = runCatching {
            DeviceMeshManager.deriveEcdhPairingKeys(
                myKeyPair = kp,
                peerPubSec1Hex = peerPub,
                hostPubSec1Hex = myPub,
                clientPubSec1Hex = peerPub,
                normalizedCode = code,
                hostDeviceId = "pixel10-frankel",
                peerDeviceId = peerDevId
            )
        }.getOrElse {
            return """{"ok":false,"error":"Invalid peer ECDH public key"}"""
        }

        val expectedClientConfirm = DeviceMeshManager.computePairConfirmMacHex(
            derived.confirmKey, "client", myPub, peerPub, peerDevId
        )
        val ok = runCatching {
            MessageDigest.isEqual(
                DeviceMeshManager.hexDecode(clientConfirm),
                DeviceMeshManager.hexDecode(expectedClientConfirm)
            )
        }.getOrDefault(false)
        if (!ok) {
            return """{"ok":false,"error":"ECDH client confirmation failed (wrong code or MITM)"}"""
        }

        val hostConfirm = DeviceMeshManager.computePairConfirmMacHex(
            derived.confirmKey, "host", myPub, peerPub, peerDevId
        )
        // Consume single-use invitation & wipe ephemeral private key immediately!
        pendingPairCode = null
        pendingKeyPair = null
        pendingPubHex = null

        val now = System.currentTimeMillis()
        pairedHost = PairedHostRecord(
            hostDeviceId = peerDevId,
            label = "Orchestra Laptop ($peerIp)",
            scopes = listOf("memory_sync", "task_delegate", "jarvis_relay"),
            pairedAtMs = now,
            lastSeenMs = now,
            revoked = false,
            endpoint = "$peerIp:18765",
            deviceId = peerDevId,
            sharedKeyHex = derived.sessionKeyHex,
            sasCode = derived.sasCode,
            replayEpoch = 1L
        )
        savePersistedTrust(ctx)
        Log.i(TAG, "ECDH_PAIR_SUCCESS=peer:$peerDevId,sas:${derived.sasCode}")
        // NEVER returns shared_key_hex!
        return """{"ok":true,"v":4,"kex":"${DeviceMeshManager.KEX_NAME}","cipher":"${DeviceMeshManager.CIPHER_NAME}","host_device_id":"pixel10-frankel","host_pubkey_hex":"$myPub","host_confirm_hex":"$hostConfirm","sas_code":"${derived.sasCode}","replay_epoch":1}"""
    }

    private fun handleAuthenticatedAction(
        ctx: Context,
        memDb: LocalMemoryDb,
        host: PairedHostRecord,
        innerJson: String
    ): String {
        val action = extractStr(innerJson, "action") ?: "ping"
        val token = extractStr(innerJson, "stage_token") ?: ""
        val reqStage = when (action) {
            "memory_sync" -> "memory_sync"
            "jarvis_relay" -> "jarvis_relay"
            else -> "task_delegate"
        }
        if (!DeviceMeshManager.verifyStageToken(host.sharedKeyHex, host.deviceId, reqStage, token)) {
            return """{"ok":false,"error":"Invalid HMAC stage token"}"""
        }

        return when (action) {
            "ping" -> {
                val gn = runBlocking { GeminiNanoProvider.probe() }
                val memCount = memDb.listRecent(200).size
                """{"ok":true,"device":"Google Pixel 10 (frankel)","android_sdk":${android.os.Build.VERSION.SDK_INT},"gemini_nano":"${escapeJson(gn.statusLabel)}","gemini_model":"${escapeJson(gn.baseModelName)}","llama_jni_ready":${LlamaNativeEngine.librariesLoaded},"sqlite_memory_count":$memCount,"sas_code":"${host.sasCode}"}"""
            }
            "gemini_nano_opic" -> {
                val rawPrompt = extractStr(innerJson, "task_prompt") ?: ""
                val opicInstruction =
                    "You are Orchestra's OPIC Prompt Compiler on Pixel 10. Compile the following user request into a concise structured brief with: INTENT, CONSTRAINTS, EXPECTED_OUTPUT, VERIFICATION_CRITERIA, PRIVACY_CLASS. Preserve the user's exact goal and never expand permissions.\nUser request: $rawPrompt"
                val res = runBlocking { GeminiNanoProvider.generateStream(opicInstruction) {} }
                """{"ok":${res.ok},"role":"pixel10_gemini_nano_opic","device":"Google Pixel 10 (frankel)","original_prompt":"${escapeJson(rawPrompt)}","compiled_prompt":"${escapeJson(res.text)}","ttft_ms":${res.ttftMs},"duration_ms":${res.durationMs},"chunks":${res.chunkCount},"error":"${escapeJson(res.error ?: "")}"}"""
            }
            "gemini_nano_worker" -> {
                val taskPrompt = extractStr(innerJson, "task_prompt") ?: ""
                val res = runBlocking { GeminiNanoProvider.generateStream(taskPrompt) {} }
                """{"ok":${res.ok},"role":"pixel10_gemini_nano_specialist_worker","device":"Google Pixel 10 (frankel)","response":"${escapeJson(res.text)}","ttft_ms":${res.ttftMs},"duration_ms":${res.durationMs},"chunks":${res.chunkCount},"error":"${escapeJson(res.error ?: "")}"}"""
            }
            "memory_sync" -> {
                val incomingContent = extractStr(innerJson, "content") ?: ""
                val incomingKind = extractStr(innerJson, "kind") ?: "fact"
                var insertedId = -1L
                if (incomingContent.isNotBlank()) {
                    insertedId = memDb.addMemory(incomingKind, incomingContent, "verified_mesh_sync:${host.hostDeviceId}")
                }
                val recent = memDb.listRecent(20)
                val items = recent.joinToString(",") { r ->
                    """{"id":${r.id},"kind":"${escapeJson(r.kind)}","content":"${escapeJson(r.content)}","provenance":"${escapeJson(r.provenance)}","created_at":${r.createdAtMs}}"""
                }
                """{"ok":true,"device":"Google Pixel 10 (frankel)","inserted_id":$insertedId,"total_pixel_memories":${recent.size},"records":[$items]}"""
            }
            "llama_local" -> {
                val taskPrompt = extractStr(innerJson, "task_prompt") ?: "Reply with OK."
                val modelFile = File(ctx.getExternalFilesDir("models"), "qwen2.5-0.5b-q4.gguf")
                if (!modelFile.exists()) {
                    """{"ok":false,"error":"GGUF model not present in app-scoped models/"}"""
                } else {
                    val t0 = System.currentTimeMillis()
                    val loaded = LlamaNativeEngine.isLoaded() || runBlocking {
                        LlamaNativeEngine.loadModel(modelFile.absolutePath, 1024, 6, 0)
                    }
                    val loadMs = System.currentTimeMillis() - t0
                    if (!loaded) {
                        """{"ok":false,"error":"LlamaNativeEngine failed to load GGUF"}"""
                    } else {
                        val res = runBlocking { LlamaNativeEngine.generateStream(taskPrompt, "Be concise.", 48) {} }
                        """{"ok":${res.ok},"role":"pixel10_llama_cpp_arm64","device":"Google Pixel 10 (frankel)","load_ms":$loadMs,"response":"${escapeJson(res.text)}","ttft_ms":${res.ttftMs},"duration_ms":${res.durationMs},"chunks":${res.chunkCount}}"""
                    }
                }
            }
            else -> """{"ok":false,"error":"Unsupported mobile action '$action'"}"""
        }
    }

    fun stop() {
        running.set(false)
        runCatching { serverSocket?.close() }
        serverSocket = null
    }
}
