package dev.aiorchestra.mobile.data

import com.google.mlkit.genai.common.FeatureStatus
import com.google.mlkit.genai.prompt.Generation
import com.google.mlkit.genai.prompt.GenerativeModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.withContext

data class GeminiNanoProbeResult(
    val statusCode: Int,
    val statusLabel: String,
    val baseModelName: String,
    val tokenLimit: Int,
    val cachingAvailable: Boolean,
    val structuredOutputAvailable: Boolean,
    val systemPromptAvailable: Boolean,
    val thinkingModeAvailable: Boolean,
    val error: String? = null
)

data class GeminiNanoStreamResult(
    val ok: Boolean,
    val text: String,
    val ttftMs: Long,
    val durationMs: Long,
    val chunkCount: Int,
    val error: String? = null
)

/**
 * First-class on-device Gemini Nano provider via official ML Kit GenAI Prompt API
 * (`com.google.mlkit:genai-prompt:1.0.0`) backed by system-managed Android AICore.
 *
 * Security & honesty invariants:
 * - Never extracts weights or modifies AICore system components.
 * - Never auto-initiates large model downloads without explicit owner approval.
 * - Accelerator placement inside AICore is system-managed (not directly observable).
 */
object GeminiNanoProvider {
    private fun statusName(code: Int): String = when (code) {
        FeatureStatus.AVAILABLE -> "AVAILABLE"
        FeatureStatus.DOWNLOADABLE -> "DOWNLOADABLE"
        FeatureStatus.DOWNLOADING -> "DOWNLOADING"
        FeatureStatus.UNAVAILABLE -> "UNAVAILABLE"
        else -> "UNKNOWN($code)"
    }

    suspend fun probe(): GeminiNanoProbeResult = withContext(Dispatchers.IO) {
        var client: GenerativeModel? = null
        try {
            client = Generation.getClient()
            val code = client.checkStatus()
            val label = statusName(code)
            if (code != FeatureStatus.AVAILABLE) {
                return@withContext GeminiNanoProbeResult(
                    statusCode = code,
                    statusLabel = label,
                    baseModelName = "n/a",
                    tokenLimit = 0,
                    cachingAvailable = false,
                    structuredOutputAvailable = false,
                    systemPromptAvailable = false,
                    thinkingModeAvailable = false
                )
            }
            val modelName = runCatching { client.getBaseModelName() }.getOrDefault("gemini-nano")
            val tokLimit = runCatching { client.getTokenLimit() }.getOrDefault(0)
            GeminiNanoProbeResult(
                statusCode = code,
                statusLabel = label,
                baseModelName = modelName,
                tokenLimit = tokLimit,
                cachingAvailable = false,
                structuredOutputAvailable = false,
                systemPromptAvailable = false,
                thinkingModeAvailable = false
            )
        } catch (t: Throwable) {
            GeminiNanoProbeResult(
                statusCode = FeatureStatus.UNAVAILABLE,
                statusLabel = "ERROR",
                baseModelName = "n/a",
                tokenLimit = 0,
                cachingAvailable = false,
                structuredOutputAvailable = false,
                systemPromptAvailable = false,
                thinkingModeAvailable = false,
                error = "${t.javaClass.simpleName}: ${t.message ?: "AICore call failed"}"
            )
        } finally {
            runCatching { client?.close() }
        }
    }

    suspend fun generateStream(
        prompt: String,
        onPartial: suspend (String) -> Unit
    ): GeminiNanoStreamResult = withContext(Dispatchers.IO) {
        val t0 = System.nanoTime()
        var firstTokMs = -1L
        var chunks = 0
        val acc = StringBuilder()
        var errMsg: String? = null
        var client: GenerativeModel? = null
        try {
            client = Generation.getClient()
            val status = client.checkStatus()
            if (status != FeatureStatus.AVAILABLE) {
                val ms = ((System.nanoTime() - t0) / 1_000_000L).coerceAtLeast(1L)
                return@withContext GeminiNanoStreamResult(
                    ok = false,
                    text = "",
                    ttftMs = -1L,
                    durationMs = ms,
                    chunkCount = 0,
                    error = "Gemini Nano not ready: ${statusName(status)} (no auto-download performed)."
                )
            }
            client.generateContentStream(prompt)
                .catch { e -> errMsg = "${e.javaClass.simpleName}: ${e.message}" }
                .collect { resp ->
                    val piece = resp.candidates.firstOrNull()?.text.orEmpty()
                    if (piece.isNotEmpty()) {
                        if (firstTokMs < 0L) {
                            firstTokMs = ((System.nanoTime() - t0) / 1_000_000L).coerceAtLeast(1L)
                        }
                        chunks++
                        acc.append(piece)
                        withContext(Dispatchers.Main) { onPartial(acc.toString()) }
                    }
                }
            val totalMs = ((System.nanoTime() - t0) / 1_000_000L).coerceAtLeast(1L)
            GeminiNanoStreamResult(
                ok = errMsg == null && acc.isNotEmpty(),
                text = acc.toString(),
                ttftMs = firstTokMs,
                durationMs = totalMs,
                chunkCount = chunks,
                error = errMsg
            )
        } catch (t: Throwable) {
            val totalMs = ((System.nanoTime() - t0) / 1_000_000L).coerceAtLeast(1L)
            GeminiNanoStreamResult(
                ok = false,
                text = acc.toString(),
                ttftMs = firstTokMs,
                durationMs = totalMs,
                chunkCount = chunks,
                error = "${t.javaClass.simpleName}: ${t.message}"
            )
        } finally {
            runCatching { client?.close() }
        }
    }
}
