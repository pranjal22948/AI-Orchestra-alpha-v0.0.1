package dev.aiorchestra.mobile.data

import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope

enum class CooperationMode(val label: String) {
    PARALLEL("Parallel (Qwen + Nano)"),
    QWEN_THEN_NANO_REVIEW("Qwen Draft → Nano Review"),
    QWEN_CLASSIFY_NANO_GEN("Qwen Classify → Nano Answer")
}

data class CooperationResult(
    val mode: CooperationMode,
    val combinedText: String,
    val wallMs: Long,
    val qwenMs: Long,
    val nanoMs: Long,
    val qwenTokPerSec: Double,
    val verificationNote: String
)

/**
 * Controlled multi-model cooperation between on-device Qwen2.5 0.5B (CPU)
 * and Gemini Nano (AICore system-managed) (Project Nano Fusion Phase IV Track 4).
 */
object CooperationEngine {
    suspend fun run(
        mode: CooperationMode,
        prompt: String,
        onProgress: suspend (String) -> Unit
    ): CooperationResult = coroutineScope {
        val t0 = System.nanoTime()
        when (mode) {
            CooperationMode.PARALLEL -> {
                val qwenJob = async { QwenLocalProvider.streamChat(prompt = prompt, maxTokens = 96) {} }
                val nanoJob = async { GeminiNanoProvider.generateStream(prompt = prompt) {} }
                val q = qwenJob.await()
                val n = nanoJob.await()
                val wall = ((System.nanoTime() - t0) / 1_000_000L).coerceAtLeast(1L)
                val out = buildString {
                    appendLine("[Qwen2.5 0.5B · ${q.durationMs}ms · ${String.format(java.util.Locale.US, "%.1f", q.genTokPerSec)} tok/s]")
                    appendLine(if (q.ok) q.text.trim() else "(unavailable: ${q.error})")
                    appendLine()
                    appendLine("[Gemini Nano · ${n.durationMs}ms · ttft=${n.ttftMs}ms]")
                    append(if (n.ok) n.text.trim() else "(unavailable: ${n.error})")
                }
                CooperationResult(
                    mode = mode,
                    combinedText = out,
                    wallMs = wall,
                    qwenMs = q.durationMs,
                    nanoMs = n.durationMs,
                    qwenTokPerSec = q.genTokPerSec,
                    verificationNote = "parallel · wall=${wall}ms vs seq=${q.durationMs + n.durationMs}ms"
                )
            }

            CooperationMode.QWEN_THEN_NANO_REVIEW -> {
                onProgress("Step 1/2: Qwen2.5 0.5B drafting…")
                val q = QwenLocalProvider.streamChat(prompt = prompt, maxTokens = 96) {}
                val draft = if (q.ok) q.text.trim() else "(Qwen offline: ${q.error})"
                onProgress("Step 2/2: Gemini Nano reviewing Qwen draft…")
                val reviewPrompt = "Briefly review and refine this draft answer in 1-2 sentences. Question: \"$prompt\" Draft: \"$draft\""
                val n = GeminiNanoProvider.generateStream(prompt = reviewPrompt) {}
                val wall = ((System.nanoTime() - t0) / 1_000_000L).coerceAtLeast(1L)
                val out = buildString {
                    appendLine("[Draft · Qwen2.5 0.5B · ${q.durationMs}ms]")
                    appendLine(draft)
                    appendLine()
                    appendLine("[Review · Gemini Nano · ${n.durationMs}ms]")
                    append(if (n.ok) n.text.trim() else "(unavailable: ${n.error})")
                }
                CooperationResult(
                    mode = mode,
                    combinedText = out,
                    wallMs = wall,
                    qwenMs = q.durationMs,
                    nanoMs = n.durationMs,
                    qwenTokPerSec = q.genTokPerSec,
                    verificationNote = "pipeline · Qwen→Nano · wall=${wall}ms"
                )
            }

            CooperationMode.QWEN_CLASSIFY_NANO_GEN -> {
                onProgress("Step 1/2: Qwen classifying intent…")
                val q = QwenLocalProvider.streamChat(
                    prompt = "Classify this prompt into ONE word (math, coding, qa, summary, creative): \"$prompt\"",
                    maxTokens = 12
                ) {}
                val label = if (q.ok) q.text.trim().take(24) else "qa"
                onProgress("Step 2/2: Gemini Nano generating ($label)…")
                val n = GeminiNanoProvider.generateStream(
                    prompt = "Category: $label. Respond concisely to: $prompt"
                ) {}
                val wall = ((System.nanoTime() - t0) / 1_000_000L).coerceAtLeast(1L)
                val out = buildString {
                    appendLine("[Category · Qwen2.5 0.5B · ${q.durationMs}ms] $label")
                    appendLine()
                    appendLine("[Answer · Gemini Nano · ${n.durationMs}ms]")
                    append(if (n.ok) n.text.trim() else "(unavailable: ${n.error})")
                }
                CooperationResult(
                    mode = mode,
                    combinedText = out,
                    wallMs = wall,
                    qwenMs = q.durationMs,
                    nanoMs = n.durationMs,
                    qwenTokPerSec = q.genTokPerSec,
                    verificationNote = "classify→gen · wall=${wall}ms"
                )
            }
        }
    }
}
