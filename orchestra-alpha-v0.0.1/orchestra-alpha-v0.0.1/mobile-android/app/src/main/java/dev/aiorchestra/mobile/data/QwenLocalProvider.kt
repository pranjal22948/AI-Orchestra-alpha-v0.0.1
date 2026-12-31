package dev.aiorchestra.mobile.data

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.BufferedReader
import java.io.InputStreamReader
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.atomic.AtomicBoolean

data class QwenLocalHealth(
    val online: Boolean,
    val model: String = "",
    val note: String = ""
)

data class QwenLocalResult(
    val ok: Boolean,
    val text: String,
    val ttftMs: Long,
    val durationMs: Long,
    val promptTokens: Long,
    val completionTokens: Long,
    val promptTokPerSec: Double,
    val genTokPerSec: Double,
    val error: String? = null
)

/**
 * On-device llama.cpp loopback streaming client (`http://127.0.0.1:8080`).
 * Uses proper instruction-tuned ChatML formatting via `/v1/chat/completions` SSE streaming
 * (never raw completion masquerading as chat), with cancellation & real throughput metrics.
 *
 * Strictly loopback-only (`127.0.0.1`), honoring network_security_config.xml.
 */
object QwenLocalProvider {
    private const val BASE_URL = "http://127.0.0.1:8080"

    suspend fun checkHealth(): QwenLocalHealth = withContext(Dispatchers.IO) {
        try {
            val conn = (URL("$BASE_URL/health").openConnection() as HttpURLConnection).apply {
                requestMethod = "GET"
                connectTimeout = 800
                readTimeout = 1000
            }
            val code = conn.responseCode
            val body = conn.inputStream.bufferedReader().use { it.readText() }
            conn.disconnect()
            if (code == 200) {
                val model = runCatching {
                    val props = (URL("$BASE_URL/props").openConnection() as HttpURLConnection).apply {
                        connectTimeout = 800
                        readTimeout = 1000
                    }
                    val pBody = props.inputStream.bufferedReader().use { it.readText() }
                    props.disconnect()
                    val obj = JSONObject(pBody)
                    obj.optString("model_alias").ifBlank {
                        obj.optString("model_path").substringAfterLast('/')
                    }
                }.getOrDefault("qwen2.5-0.5b-q4.gguf")
                QwenLocalHealth(online = true, model = model, note = "llama-server loopback ready ($body)")
            } else {
                QwenLocalHealth(online = false, note = "HTTP $code")
            }
        } catch (t: Throwable) {
            QwenLocalHealth(online = false, note = "Local llama-server offline")
        }
    }

    suspend fun streamChat(
        prompt: String,
        systemPrompt: String = "You are AI Orchestra running locally on Tensor G5. Be concise and accurate.",
        maxTokens: Int = 128,
        temperature: Double = 0.0,
        cancelled: AtomicBoolean = AtomicBoolean(false),
        onPartial: suspend (String) -> Unit
    ): QwenLocalResult = withContext(Dispatchers.IO) {
        val t0 = System.nanoTime()
        var ttftMs = -1L
        val acc = StringBuilder()
        var promptTok = 0L
        var compTok = 0L
        var ppTps = 0.0
        var tgTps = 0.0
        var conn: HttpURLConnection? = null
        try {
            val payload = JSONObject()
                .put(
                    "messages",
                    JSONArray()
                        .put(JSONObject().put("role", "system").put("content", systemPrompt))
                        .put(JSONObject().put("role", "user").put("content", prompt))
                )
                .put("max_tokens", maxTokens)
                .put("temperature", temperature)
                .put("stream", true)
                .put("timings_per_token", true)

            conn = (URL("$BASE_URL/v1/chat/completions").openConnection() as HttpURLConnection).apply {
                requestMethod = "POST"
                setRequestProperty("Content-Type", "application/json")
                setRequestProperty("Accept", "text/event-stream")
                connectTimeout = 2000
                readTimeout = 30000
                doOutput = true
            }
            conn.outputStream.use { it.write(payload.toString().toByteArray(Charsets.UTF_8)) }

            val code = conn.responseCode
            if (code != 200) {
                val errBody = runCatching { conn.errorStream?.bufferedReader()?.readText() }.getOrNull().orEmpty()
                val ms = ((System.nanoTime() - t0) / 1_000_000L).coerceAtLeast(1L)
                return@withContext QwenLocalResult(false, "", -1, ms, 0, 0, 0.0, 0.0, "HTTP $code: $errBody")
            }

            BufferedReader(InputStreamReader(conn.inputStream, Charsets.UTF_8)).use { reader ->
                while (!cancelled.get()) {
                    val line = reader.readLine() ?: break
                    if (!line.startsWith("data:")) continue
                    val data = line.removePrefix("data:").trim()
                    if (data == "[DONE]") break
                    if (data.isEmpty()) continue
                    val obj = runCatching { JSONObject(data) }.getOrNull() ?: continue
                    val choices = obj.optJSONArray("choices")
                    if (choices != null && choices.length() > 0) {
                        val delta = choices.getJSONObject(0).optJSONObject("delta")
                        val rawContent = if (delta != null && !delta.isNull("content")) delta.optString("content", "") else ""
                        if (rawContent.isNotEmpty()) {
                            if (ttftMs < 0L) {
                                ttftMs = ((System.nanoTime() - t0) / 1_000_000L).coerceAtLeast(1L)
                            }
                            acc.append(rawContent)
                            withContext(Dispatchers.Main) { onPartial(acc.toString()) }
                        }
                    }
                    obj.optJSONObject("timings")?.let { t ->
                        promptTok = t.optLong("prompt_n", promptTok)
                        compTok = t.optLong("predicted_n", compTok)
                        ppTps = t.optDouble("prompt_per_second", ppTps)
                        tgTps = t.optDouble("predicted_per_second", tgTps)
                    }
                }
            }
            val totalMs = ((System.nanoTime() - t0) / 1_000_000L).coerceAtLeast(1L)
            if (compTok == 0L && acc.isNotEmpty()) {
                compTok = (acc.length / 4L).coerceAtLeast(1L)
            }
            if (cancelled.get()) {
                QwenLocalResult(false, acc.toString(), ttftMs, totalMs, promptTok, compTok, ppTps, tgTps, "cancelled by user")
            } else {
                QwenLocalResult(acc.isNotEmpty(), acc.toString(), ttftMs, totalMs, promptTok, compTok, ppTps, tgTps)
            }
        } catch (t: Throwable) {
            val totalMs = ((System.nanoTime() - t0) / 1_000_000L).coerceAtLeast(1L)
            QwenLocalResult(false, acc.toString(), ttftMs, totalMs, promptTok, compTok, ppTps, tgTps, "${t.javaClass.simpleName}: ${t.message}")
        } finally {
            runCatching { conn?.disconnect() }
        }
    }
}
