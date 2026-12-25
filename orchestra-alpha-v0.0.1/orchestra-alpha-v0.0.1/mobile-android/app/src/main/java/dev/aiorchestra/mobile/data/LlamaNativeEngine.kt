package dev.aiorchestra.mobile.data

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

fun interface LlamaTokenCallback {
    fun onToken(piece: String)
}

data class LlamaNativeResult(
    val ok: Boolean,
    val text: String,
    val ttftMs: Long,
    val durationMs: Long,
    val chunkCount: Int,
    val error: String? = null
)

/**
 * Self-contained in-process llama.cpp JNI engine (Project Omega Priority 2).
 * Loads libggml-base / libggml-cpu / libggml-vulkan / libllama / liborchestra_llama_jni
 * directly from the APK's nativeLibraryDir — zero ADB shell, zero /data/local/tmp.
 */
object LlamaNativeEngine {
    val librariesLoaded: Boolean
    val vulkanLoaded: Boolean
    val loadError: String?

    init {
        var ok = false
        var vkOk = false
        var err: String? = null
        try {
            // Prevent ggml-vulkan from auto-dispatching onto PowerVR DXT-48-1536,
            // which crashes with `vk::Device::createComputePipeline: ErrorUnknown`.
            // Setting GGML_VK_VISIBLE_DEVICES="" before loading satisfies DT_NEEDED
            // while forcing 100% pure ARM64 CPU execution.
            runCatching { android.system.Os.setenv("GGML_VK_VISIBLE_DEVICES", "-1", true) }
            runCatching { android.system.Os.setenv("GGML_VK_DISABLE_COOPMAT", "1", true) }
            runCatching { android.system.Os.setenv("GGML_VK_DISABLE_COOPMAT2", "1", true) }
            runCatching { android.system.Os.setenv("GGML_VK_DISABLE_F16", "1", true) }
            runCatching { System.loadLibrary("c++_shared") }
            runCatching { System.loadLibrary("ggml-base") }
            runCatching { System.loadLibrary("ggml-cpu") }
            System.loadLibrary("ggml")
            System.loadLibrary("llama")
            System.loadLibrary("orchestra_llama_jni")
            ok = true
        } catch (t: Throwable) {
            err = "${t.javaClass.simpleName}: ${t.message}"
        }
        librariesLoaded = ok
        vulkanLoaded = vkOk
        loadError = err
    }

    private external fun nativeLoadModel(path: String, nCtx: Int, nThreads: Int, nGpuLayers: Int): Boolean
    private external fun nativeUnload()
    private external fun nativeCancel()
    private external fun nativeIsLoaded(): Boolean
    private external fun nativeSystemInfo(): String
    private external fun nativeGenerateStream(prompt: String, maxTokens: Int, callback: LlamaTokenCallback): String

    fun systemInfo(): String = if (librariesLoaded) {
        runCatching { nativeSystemInfo() }.getOrDefault("unavailable")
    } else "JNI unavailable: ${loadError ?: "not bundled"}"

    fun isLoaded(): Boolean = librariesLoaded && runCatching { nativeIsLoaded() }.getOrDefault(false)

    suspend fun loadModel(
        path: String,
        nCtx: Int = 2048,
        nThreads: Int = 6,
        nGpuLayers: Int = 0
    ): Boolean = withContext(Dispatchers.IO) {
        if (!librariesLoaded) return@withContext false
        runCatching { nativeLoadModel(path, nCtx, nThreads, nGpuLayers) }.getOrDefault(false)
    }

    fun unload() {
        // AND-04: Signal cancel immediately and unload off the UI thread so onTrimMemory never blocks.
        if (!librariesLoaded) return
        runCatching { nativeCancel() }
        Thread { runCatching { nativeUnload() } }.start()
    }

    fun cancel() {
        if (librariesLoaded) runCatching { nativeCancel() }
    }

    /** Formats a user + system message using the official Qwen2.5 ChatML template. */
    fun formatChatMl(systemPrompt: String, userPrompt: String): String =
        "<|im_start|>system\n$systemPrompt<|im_end|>\n<|im_start|>user\n$userPrompt<|im_end|>\n<|im_start|>assistant\n"

    suspend fun generateStream(
        userPrompt: String,
        systemPrompt: String = "You are AI Orchestra running locally on Pixel 10 Tensor G5. Be concise and accurate.",
        maxTokens: Int = 128,
        onPartial: suspend (String) -> Unit
    ): LlamaNativeResult = withContext(Dispatchers.IO) {
        if (!librariesLoaded || !isLoaded()) {
            return@withContext LlamaNativeResult(
                ok = false,
                text = "",
                ttftMs = -1L,
                durationMs = 1L,
                chunkCount = 0,
                error = loadError ?: "No model loaded in native JNI engine."
            )
        }
        val formatted = formatChatMl(systemPrompt, userPrompt)
        runStreamingSession(
            formattedPrompt = formatted,
            maxTokens = maxTokens,
            onPartial = onPartial,
            emitDispatcher = Dispatchers.Main.immediate,
            runner = { p, maxTok, cb -> nativeGenerateStream(p, maxTok, cb) }
        )
    }

    internal suspend fun runStreamingSession(
        formattedPrompt: String,
        maxTokens: Int,
        onPartial: suspend (String) -> Unit,
        emitDispatcher: kotlin.coroutines.CoroutineContext = Dispatchers.Unconfined,
        clockNs: () -> Long = System::nanoTime,
        runner: (String, Int, LlamaTokenCallback) -> String
    ): LlamaNativeResult {
        val t0 = clockNs()
        var ttftMs = -1L
        var lastEmitNs = 0L
        var lastEmitted: String? = null
        var chunks = 0
        val acc = StringBuilder()
        val result = runCatching {
            runner(formattedPrompt, maxTokens, LlamaTokenCallback { piece ->
                val now = clockNs()
                if (ttftMs < 0L) {
                    ttftMs = ((now - t0) / 1_000_000L).coerceAtLeast(1L)
                }
                chunks++
                acc.append(piece)
                // AND-05: Deliver incremental partial output during generation (throttled ~50ms).
                if (now - lastEmitNs >= 50_000_000L || chunks == 1) {
                    lastEmitNs = now
                    val snapshot = acc.toString()
                    lastEmitted = snapshot
                    kotlinx.coroutines.runBlocking(emitDispatcher) {
                        onPartial(snapshot)
                    }
                }
            })
        }
        val ms = ((clockNs() - t0) / 1_000_000L).coerceAtLeast(1L)
        return if (result.isFailure) {
            LlamaNativeResult(false, acc.toString(), ttftMs, ms, chunks, result.exceptionOrNull()?.message)
        } else {
            val finalTxt = result.getOrDefault(acc.toString())
            if (finalTxt.startsWith("[error:")) {
                LlamaNativeResult(false, "", ttftMs, ms, chunks, finalTxt)
            } else {
                if (finalTxt.isNotEmpty() && finalTxt != lastEmitted) {
                    onPartial(finalTxt)
                }
                LlamaNativeResult(finalTxt.isNotEmpty(), finalTxt, ttftMs, ms, chunks)
            }
        }
    }
}
