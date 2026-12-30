#include <jni.h>
#include <string>
#include <vector>
#include <atomic>
#include <mutex>
#include <cstring>
#include <algorithm>
#include <android/log.h>
#include "llama.h"
#include "orchestra_jni_helpers.hpp"

#define LOG_TAG "OrchestraLlamaJNI"
#define LOGI(...) __android_log_print(ANDROID_LOG_INFO, LOG_TAG, __VA_ARGS__)
#define LOGE(...) __android_log_print(ANDROID_LOG_ERROR, LOG_TAG, __VA_ARGS__)

namespace {
std::mutex g_mutex;
llama_model* g_model = nullptr;
llama_context* g_ctx = nullptr;
std::string g_loaded_path;
int g_n_threads = 6;
int g_n_gpu_layers = 0;
std::atomic<bool> g_cancel{false};
std::atomic<bool> g_loaded{false};
bool g_backend_initialized = false;

void ensure_backend() {
    if (!g_backend_initialized) {
        llama_backend_init();
        g_backend_initialized = true;
    }
}

void unload_locked() {
    g_loaded.store(false, std::memory_order_release);
    if (g_ctx) {
        llama_free(g_ctx);
        g_ctx = nullptr;
    }
    if (g_model) {
        llama_model_free(g_model);
        g_model = nullptr;
    }
    g_loaded_path.clear();
}

std::string token_to_piece(const llama_vocab* vocab, llama_token tok) {
    char buf[256];
    int n = llama_token_to_piece(vocab, tok, buf, sizeof(buf), 0, true);
    if (n < 0) return "";
    return std::string(buf, static_cast<size_t>(n));
}

// AND-02: Convert standard UTF-8 bytes (including 4-byte emoji / supplementary code points)
// safely to a Java String using String(byte[], "UTF-8") instead of Modified-UTF-8 NewStringUTF.
jstring utf8_bytes_to_jstring(JNIEnv* env, const std::string& bytes) {
    int32_t safe_len = 0;
    if (!orchestra_jni::safe_jsize_len(bytes.size(), safe_len)) {
        return nullptr;
    }
    jbyteArray arr = env->NewByteArray(static_cast<jsize>(safe_len));
    if (!arr || env->ExceptionCheck()) {
        env->ExceptionClear();
        return nullptr;
    }
    if (safe_len > 0) {
        env->SetByteArrayRegion(arr, 0, static_cast<jsize>(safe_len),
                                reinterpret_cast<const jbyte*>(bytes.data()));
    }
    jclass strClass = env->FindClass("java/lang/String");
    jmethodID ctor = strClass ? env->GetMethodID(strClass, "<init>", "([BLjava/lang/String;)V") : nullptr;
    jstring charset = env->NewStringUTF("UTF-8");
    jstring result = nullptr;
    if (strClass && ctor && charset) {
        result = static_cast<jstring>(env->NewObject(strClass, ctor, arr, charset));
        if (env->ExceptionCheck()) {
            env->ExceptionClear();
            result = nullptr;
        }
    }
    if (charset) env->DeleteLocalRef(charset);
    if (strClass) env->DeleteLocalRef(strClass);
    env->DeleteLocalRef(arr);
    return result;
}

// AND-02: Convert Java String to standard UTF-8 bytes via String.getBytes("UTF-8")
// instead of Modified-UTF-8 GetStringUTFChars, preserving 4-byte emoji / supplementary code points.
bool jstring_to_utf8_bytes(JNIEnv* env, jstring jstr, std::string& out) {
    out.clear();
    if (!jstr) return false;
    jclass strClass = env->FindClass("java/lang/String");
    jmethodID getBytes = strClass ? env->GetMethodID(strClass, "getBytes", "(Ljava/lang/String;)[B") : nullptr;
    jstring charset = env->NewStringUTF("UTF-8");
    bool ok = false;
    if (strClass && getBytes && charset) {
        jbyteArray arr = static_cast<jbyteArray>(env->CallObjectMethod(jstr, getBytes, charset));
        if (env->ExceptionCheck()) {
            env->ExceptionClear();
            arr = nullptr;
        }
        if (arr) {
            const jsize len = env->GetArrayLength(arr);
            if (len > 0) {
                out.resize(static_cast<size_t>(len));
                env->GetByteArrayRegion(arr, 0, len, reinterpret_cast<jbyte*>(&out[0]));
            }
            if (env->ExceptionCheck()) {
                env->ExceptionClear();
                out.clear();
            } else {
                ok = true;
            }
            env->DeleteLocalRef(arr);
        }
    }
    if (charset) env->DeleteLocalRef(charset);
    if (strClass) env->DeleteLocalRef(strClass);
    return ok;
}
} // namespace

extern "C" {

JNIEXPORT jboolean JNICALL
Java_dev_aiorchestra_mobile_data_LlamaNativeEngine_nativeLoadModel(
    JNIEnv* env,
    jobject /*thiz*/,
    jstring jpath,
    jint n_ctx,
    jint n_threads,
    jint n_gpu_layers
) {
    g_cancel.store(true, std::memory_order_release);
    std::lock_guard<std::mutex> lock(g_mutex);
    ensure_backend();
    std::string path;
    if (!jstring_to_utf8_bytes(env, jpath, path) || path.empty()) return JNI_FALSE;

    unload_locked();

    llama_model_params mparams = llama_model_default_params();
    const int32_t safe_gpu_layers = orchestra_jni::clamp_gpu_layers(n_gpu_layers);
    mparams.n_gpu_layers = safe_gpu_layers;

    LOGI("Loading model: %s (ctx=%d, threads=%d, gpu_layers=%d)", path.c_str(), n_ctx, n_threads, safe_gpu_layers);
    g_model = llama_model_load_from_file(path.c_str(), mparams);
    if (!g_model) {
        LOGE("Failed to load model: %s", path.c_str());
        return JNI_FALSE;
    }

    llama_context_params cparams = llama_context_default_params();
    cparams.n_ctx = orchestra_jni::clamp_ctx(n_ctx);
    cparams.n_batch = std::min<uint32_t>(cparams.n_ctx, 512u);
    cparams.n_threads = orchestra_jni::clamp_threads(n_threads);
    cparams.n_threads_batch = cparams.n_threads;

    g_ctx = llama_init_from_model(g_model, cparams);
    if (!g_ctx) {
        LOGE("Failed to create llama context");
        llama_model_free(g_model);
        g_model = nullptr;
        return JNI_FALSE;
    }

    g_loaded_path = path;
    g_n_threads = cparams.n_threads;
    g_n_gpu_layers = n_gpu_layers;
    g_loaded.store(true, std::memory_order_release);
    LOGI("Model loaded successfully (threads=%d, gpu_layers=%d, n_batch=%u)", g_n_threads, g_n_gpu_layers, cparams.n_batch);
    return JNI_TRUE;
}

JNIEXPORT void JNICALL
Java_dev_aiorchestra_mobile_data_LlamaNativeEngine_nativeUnload(JNIEnv* /*env*/, jobject /*thiz*/) {
    // AND-04: Signal cancellation BEFORE acquiring mutex so active generation stops immediately.
    g_cancel.store(true, std::memory_order_release);
    std::lock_guard<std::mutex> lock(g_mutex);
    unload_locked();
    LOGI("Model unloaded");
}

JNIEXPORT void JNICALL
Java_dev_aiorchestra_mobile_data_LlamaNativeEngine_nativeCancel(JNIEnv* /*env*/, jobject /*thiz*/) {
    g_cancel.store(true, std::memory_order_release);
}

JNIEXPORT jboolean JNICALL
Java_dev_aiorchestra_mobile_data_LlamaNativeEngine_nativeIsLoaded(JNIEnv* /*env*/, jobject /*thiz*/) {
    // AND-04: Lock-free query so Compose UI never blocks on active generation.
    return g_loaded.load(std::memory_order_acquire) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jstring JNICALL
Java_dev_aiorchestra_mobile_data_LlamaNativeEngine_nativeSystemInfo(JNIEnv* env, jobject /*thiz*/) {
    ensure_backend();
    const char* info = llama_print_system_info();
    return utf8_bytes_to_jstring(env, info ? std::string(info) : std::string("unavailable"));
}

JNIEXPORT jstring JNICALL
Java_dev_aiorchestra_mobile_data_LlamaNativeEngine_nativeGenerateStream(
    JNIEnv* env,
    jobject /*thiz*/,
    jstring jprompt,
    jint max_tokens,
    jobject callback
) {
    std::lock_guard<std::mutex> lock(g_mutex);
    if (!g_model || !g_ctx) {
        return utf8_bytes_to_jstring(env, "");
    }
    g_cancel.store(false, std::memory_order_release);

    std::string prompt;
    if (!jstring_to_utf8_bytes(env, jprompt, prompt)) {
        return utf8_bytes_to_jstring(env, "");
    }

    jclass cbClass = callback ? env->GetObjectClass(callback) : nullptr;
    jmethodID onToken = cbClass ? env->GetMethodID(cbClass, "onToken", "(Ljava/lang/String;)V") : nullptr;

    llama_memory_clear(llama_get_memory(g_ctx), true);
    const llama_vocab* vocab = llama_model_get_vocab(g_model);

    // Tokenize prompt (checked bounds against INT32 overflow & oversized allocation)
    const int32_t n_prompt_max = orchestra_jni::safe_prompt_token_alloc(prompt.size());
    if (n_prompt_max <= 0) {
        if (cbClass) env->DeleteLocalRef(cbClass);
        return utf8_bytes_to_jstring(env, "[error: prompt exceeds safe byte limit]");
    }
    std::vector<llama_token> tokens(static_cast<size_t>(n_prompt_max));
    int n_tokens = llama_tokenize(vocab, prompt.c_str(), static_cast<int32_t>(prompt.size()),
                                  tokens.data(), n_prompt_max, true, true);
    if (n_tokens < 0) {
        const size_t needed = orchestra_jni::safe_required_token_capacity(n_tokens);
        if (needed == 0) {
            if (cbClass) env->DeleteLocalRef(cbClass);
            return utf8_bytes_to_jstring(env, "[error: prompt token count exceeds safe limit]");
        }
        tokens.resize(needed);
        n_tokens = llama_tokenize(vocab, prompt.c_str(), static_cast<int32_t>(prompt.size()),
                                  tokens.data(), static_cast<int32_t>(tokens.size()), true, true);
    }
    if (n_tokens <= 0) {
        if (cbClass) env->DeleteLocalRef(cbClass);
        return utf8_bytes_to_jstring(env, "");
    }
    tokens.resize(static_cast<size_t>(n_tokens));

    // AND-03: Check context overflow & chunk prompt evaluation by n_batch with cancellation checks.
    const uint32_t n_ctx = llama_n_ctx(g_ctx);
    const int32_t n_batch = static_cast<int32_t>(llama_n_batch(g_ctx));
    const auto batch_plan = orchestra_jni::plan_prompt_batches(n_tokens, n_ctx, n_batch);
    if (!batch_plan.ok) {
        LOGE("Prompt rejected: %s (tokens=%d, n_ctx=%u)", batch_plan.error.c_str(), n_tokens, n_ctx);
        if (cbClass) env->DeleteLocalRef(cbClass);
        return utf8_bytes_to_jstring(env, batch_plan.error);
    }
    for (const auto& item : batch_plan.chunks) {
        if (g_cancel.load(std::memory_order_acquire)) {
            if (cbClass) env->DeleteLocalRef(cbClass);
            return utf8_bytes_to_jstring(env, "");
        }
        const int32_t offset = item.first;
        const int32_t chunk = item.second;
        llama_batch batch = llama_batch_get_one(tokens.data() + offset, chunk);
        if (llama_decode(g_ctx, batch) != 0) {
            LOGE("Prompt decode failed at offset %d (chunk %d)", offset, chunk);
            if (cbClass) env->DeleteLocalRef(cbClass);
            return utf8_bytes_to_jstring(env, "[error: prompt decode failed]");
        }
    }

    auto sparams = llama_sampler_chain_default_params();
    llama_sampler* smpl = llama_sampler_chain_init(sparams);
    llama_sampler_chain_add(smpl, llama_sampler_init_greedy());

    std::string out;
    std::string pending_utf8;
    int limit = orchestra_jni::clamp_max_tokens(max_tokens);
    for (int i = 0; i < limit && !g_cancel.load(std::memory_order_acquire); ++i) {
        llama_token tok = llama_sampler_sample(smpl, g_ctx, -1);
        if (llama_vocab_is_eog(vocab, tok)) break;
        std::string piece = token_to_piece(vocab, tok);
        if (!piece.empty()) {
            out += piece;
            pending_utf8 += piece;
            size_t valid_len = orchestra_jni::complete_utf8_prefix_len(pending_utf8);
            if (valid_len > 0 && callback && onToken) {
                std::string emit = pending_utf8.substr(0, valid_len);
                pending_utf8.erase(0, valid_len);
                jstring jpiece = utf8_bytes_to_jstring(env, emit);
                if (jpiece) {
                    env->CallVoidMethod(callback, onToken, jpiece);
                    if (env->ExceptionCheck()) {
                        env->ExceptionClear();
                        g_cancel.store(true, std::memory_order_release);
                    }
                    env->DeleteLocalRef(jpiece);
                }
            }
        }
        llama_batch step = llama_batch_get_one(&tok, 1);
        if (llama_decode(g_ctx, step) != 0) break;
    }

    if (!pending_utf8.empty() && callback && onToken && !g_cancel.load(std::memory_order_acquire)) {
        jstring jtail = utf8_bytes_to_jstring(env, pending_utf8);
        if (jtail) {
            env->CallVoidMethod(callback, onToken, jtail);
            if (env->ExceptionCheck()) env->ExceptionClear();
            env->DeleteLocalRef(jtail);
        }
    }

    llama_sampler_free(smpl);
    if (cbClass) env->DeleteLocalRef(cbClass);
    return utf8_bytes_to_jstring(env, out);
}

} // extern "C"
