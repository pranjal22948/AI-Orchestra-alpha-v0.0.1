package dev.aiorchestra.mobile.data

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.BufferedReader
import java.io.InputStreamReader
import java.io.OutputStreamWriter
import java.net.HttpURLConnection
import java.net.URL

data class LaptopHealth(
    val online: Boolean,
    val version: String = "",
    val uptimeSecs: Long = 0,
    val activeJobs: Int = 0,
    val note: String = ""
)

data class GuardianSnapshot(
    val memTotalMib: Long = 0,
    val memAvailableMib: Long = 0,
    val swapUsedMib: Long = 0,
    val tmpFreeGib: Double = 0.0,
    val btrfsCorruptionErrs: Long = -1,
    val cpuTempMaxC: Double = -1.0,
    val warnings: List<String> = emptyList()
)

data class MissionItem(
    val id: String,
    val objective: String,
    val projectScope: String,
    val priority: String,
    val state: String,
    val checkpointNote: String
)

data class NanoCandidate(
    val id: String,
    val sizeMb: Int,
    val status: String,
    val runtime: String
)

data class RemoteChatResult(
    val ok: Boolean,
    val status: String,
    val answer: String,
    val backend: String,
    val verification: String,
    val tokensUsed: Long,
    val durationMs: Long
)

/**
 * Narrow authenticated loopback HTTP client targeting `http://127.0.0.1:8787`
 * over `adb reverse tcp:8787 tcp:8787`. Public hosts are strictly rejected.
 */
object OrchestraClient {
    const val BASE_URL = "http://127.0.0.1:8787"

    private suspend fun request(
        method: String,
        path: String,
        token: String,
        body: JSONObject? = null,
        timeoutMs: Int = 8_000
    ): Pair<Int, String> = withContext(Dispatchers.IO) {
        val url = URL("$BASE_URL$path")
        check(url.host == "127.0.0.1" || url.host == "localhost") {
            "Non-loopback bridge target rejected"
        }
        val conn = (url.openConnection() as HttpURLConnection).apply {
            requestMethod = method
            connectTimeout = 2_500
            readTimeout = timeoutMs
            setRequestProperty("Accept", "application/json")
            if (token.isNotBlank()) {
                setRequestProperty("Authorization", "Bearer ${token.trim()}")
            }
            if (body != null) {
                doOutput = true
                setRequestProperty("Content-Type", "application/json")
            }
        }
        try {
            if (body != null) {
                OutputStreamWriter(conn.outputStream, Charsets.UTF_8).use { w ->
                    w.write(body.toString())
                    w.flush()
                }
            }
            val code = conn.responseCode
            val stream = if (code in 200..299) conn.inputStream else conn.errorStream
            val text = stream?.use { s ->
                BufferedReader(InputStreamReader(s, Charsets.UTF_8)).readText()
            } ?: ""
            code to text
        } finally {
            conn.disconnect()
        }
    }

    suspend fun checkHealth(token: String): LaptopHealth = try {
        val (code, text) = request("GET", "/health", token)
        if (code == 200) {
            val j = JSONObject(text)
            LaptopHealth(
                online = true,
                version = j.optString("version", "2.0.0"),
                uptimeSecs = j.optLong("uptime_secs"),
                activeJobs = j.optInt("active_jobs"),
                note = "Connected via ADB reverse loopback"
            )
        } else if (code == 401) {
            LaptopHealth(online = false, note = "Unauthorized (401) — check Keystore pairing token")
        } else {
            LaptopHealth(online = false, note = "Bridge HTTP $code")
        }
    } catch (_: Exception) {
        LaptopHealth(online = false, note = "Offline — run adb reverse tcp:8787 tcp:8787")
    }

    suspend fun fetchGuardian(token: String): GuardianSnapshot? = try {
        val (code, text) = request("GET", "/api/guardian", token)
        if (code != 200) null else {
            val j = JSONObject(text)
            val warns = j.optJSONArray("warnings")?.let { arr ->
                (0 until arr.length()).map { arr.optString(it) }
            } ?: emptyList()
            GuardianSnapshot(
                memTotalMib = j.optLong("mem_total_mib"),
                memAvailableMib = j.optLong("mem_available_mib"),
                swapUsedMib = j.optLong("swap_used_mib"),
                tmpFreeGib = j.optDouble("tmp_free_gib", 0.0),
                btrfsCorruptionErrs = j.optLong("btrfs_corruption_errs", -1),
                cpuTempMaxC = j.optDouble("cpu_temp_max_c", -1.0),
                warnings = warns
            )
        }
    } catch (_: Exception) {
        null
    }

    suspend fun fetchMissions(token: String): List<MissionItem> = try {
        val (code, text) = request("GET", "/api/missions", token)
        if (code != 200) emptyList() else {
            val arr = JSONObject(text).optJSONArray("missions") ?: return emptyList()
            (0 until arr.length()).map { i ->
                val o = arr.getJSONObject(i)
                MissionItem(
                    id = o.optString("id"),
                    objective = o.optString("objective"),
                    projectScope = o.optString("project_scope"),
                    priority = o.optString("priority"),
                    state = o.optString("state"),
                    checkpointNote = o.optString("checkpoint_note")
                )
            }
        }
    } catch (_: Exception) {
        emptyList()
    }

    suspend fun createMission(token: String, id: String, objective: String): Boolean = try {
        val body = JSONObject()
            .put("id", id)
            .put("objective", objective)
            .put("project_scope", "pixel-10")
            .put("priority", "high")
        val (code, _) = request("POST", "/api/missions", token, body)
        code == 201
    } catch (_: Exception) {
        false
    }

    suspend fun fetchNanoProfiles(token: String): List<NanoCandidate> = try {
        val (code, text) = request("GET", "/api/nano/profiles", token)
        if (code != 200) defaultNanoProfiles() else {
            val arr = JSONObject(text).optJSONArray("candidates") ?: return defaultNanoProfiles()
            (0 until arr.length()).map { i ->
                val o = arr.getJSONObject(i)
                NanoCandidate(
                    id = o.optString("id"),
                    sizeMb = o.optInt("size_mb"),
                    status = o.optString("status"),
                    runtime = o.optString("runtime")
                )
            }
        }
    } catch (_: Exception) {
        defaultNanoProfiles()
    }

    fun defaultNanoProfiles() = listOf(
        NanoCandidate("smollm2-135m", 95, "requires_approval", "llama.cpp / LiteRT"),
        NanoCandidate("qwen2.5-0.5b", 397, "cached_on_laptop_only", "llama.cpp / LiteRT"),
        NanoCandidate("gemma-3-1b", 650, "requires_approval", "LiteRT / MediaPipe"),
        NanoCandidate("llama-3.2-1b", 720, "requires_approval", "ExecuTorch / llama.cpp"),
        NanoCandidate("qwen3-1.7b", 1100, "requires_approval", "llama.cpp Android")
    )

    suspend fun sendLaptopChat(token: String, prompt: String): RemoteChatResult {
        val t0 = System.nanoTime()
        return try {
            val body = JSONObject()
                .put("prompt", prompt)
                .put("mode", "automatic")
                .put("model", "qwen2.5:0.5b")
            val (code, text) = request("POST", "/api/chat", token, body, timeoutMs = 30_000)
            val ms = ((System.nanoTime() - t0) / 1_000_000L).coerceAtLeast(1L)
            if (code == 200) {
                val j = JSONObject(text)
                RemoteChatResult(
                    ok = true,
                    status = j.optString("status", "completed"),
                    answer = j.optString("answer"),
                    backend = j.optString("backend", "laptop"),
                    verification = j.optString("verification", "unverified"),
                    tokensUsed = j.optLong("tokens_used"),
                    durationMs = ms
                )
            } else {
                val err = runCatching { JSONObject(text).optString("error") }.getOrDefault(text)
                RemoteChatResult(false, "error", "Bridge HTTP $code: $err", "laptop_bridge", "error", 0, ms)
            }
        } catch (e: Exception) {
            val ms = ((System.nanoTime() - t0) / 1_000_000L).coerceAtLeast(1L)
            RemoteChatResult(false, "offline", "Laptop bridge unreachable (${e.javaClass.simpleName}).", "offline", "not performed", 0, ms)
        }
    }
}
