#include <jni.h>
#include <string>
#include <vector>
#include <atomic>
#include <mutex>
#include <cstring>
#include <android/log.h>
#include "llama.h"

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
bool g_backend_initialized = false;

void ensure_backend() {
    if (!g_backend_initialized) {
        llama_backend_init();
        g_backend_initialized = true;
    }
}

void unload_locked() {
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
    std::lock_guard<std::mutex> lock(g_mutex);
    ensure_backend();
    const char* cpath = env->GetStringUTFChars(jpath, nullptr);
    if (!cpath) return JNI_FALSE;
    std::string path(cpath);
    env->ReleaseStringUTFChars(jpath, cpath);

    unload_locked();

    llama_model_params mparams = llama_model_default_params();
    mparams.n_gpu_layers = n_gpu_layers;

    LOGI("Loading model: %s (ctx=%d, threads=%d, gpu_layers=%d)", path.c_str(), n_ctx, n_threads, n_gpu_layers);
    g_model = llama_model_load_from_file(path.c_str(), mparams);
    if (!g_model) {
        LOGE("Failed to load model: %s", path.c_str());
        return JNI_FALSE;
    }

    llama_context_params cparams = llama_context_default_params();
    cparams.n_ctx = static_cast<uint32_t>(n_ctx > 0 ? n_ctx : 2048);
    cparams.n_threads = n_threads > 0 ? n_threads : 4;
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
    LOGI("Model loaded successfully (threads=%d, gpu_layers=%d)", g_n_threads, g_n_gpu_layers);
    return JNI_TRUE;
}

JNIEXPORT void JNICALL
Java_dev_aiorchestra_mobile_data_LlamaNativeEngine_nativeUnload(JNIEnv* /*env*/, jobject /*thiz*/) {
    std::lock_guard<std::mutex> lock(g_mutex);
    g_cancel.store(true);
    unload_locked();
    LOGI("Model unloaded");
}

JNIEXPORT void JNICALL
Java_dev_aiorchestra_mobile_data_LlamaNativeEngine_nativeCancel(JNIEnv* /*env*/, jobject /*thiz*/) {
    g_cancel.store(true);
}

JNIEXPORT jboolean JNICALL
Java_dev_aiorchestra_mobile_data_LlamaNativeEngine_nativeIsLoaded(JNIEnv* /*env*/, jobject /*thiz*/) {
    std::lock_guard<std::mutex> lock(g_mutex);
    return (g_model != nullptr && g_ctx != nullptr) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jstring JNICALL
Java_dev_aiorchestra_mobile_data_LlamaNativeEngine_nativeSystemInfo(JNIEnv* env, jobject /*thiz*/) {
    ensure_backend();
    const char* info = llama_print_system_info();
    return env->NewStringUTF(info ? info : "unavailable");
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
        return env->NewStringUTF("");
    }
    g_cancel.store(false);

    const char* cprompt = env->GetStringUTFChars(jprompt, nullptr);
    if (!cprompt) return env->NewStringUTF("");
    std::string prompt(cprompt);
    env->ReleaseStringUTFChars(jprompt, cprompt);

    jclass cbClass = callback ? env->GetObjectClass(callback) : nullptr;
    jmethodID onToken = cbClass ? env->GetMethodID(cbClass, "onToken", "(Ljava/lang/String;)V") : nullptr;

    llama_memory_clear(llama_get_memory(g_ctx), true);
    const llama_vocab* vocab = llama_model_get_vocab(g_model);

    // Tokenize prompt
    int n_prompt_max = static_cast<int>(prompt.size()) + 16;
    std::vector<llama_token> tokens(n_prompt_max);
    int n_tokens = llama_tokenize(vocab, prompt.c_str(), static_cast<int32_t>(prompt.size()),
                                  tokens.data(), n_prompt_max, true, true);
    if (n_tokens < 0) {
        tokens.resize(-n_tokens);
        n_tokens = llama_tokenize(vocab, prompt.c_str(), static_cast<int32_t>(prompt.size()),
                                  tokens.data(), static_cast<int32_t>(tokens.size()), true, true);
    }
    if (n_tokens <= 0) return env->NewStringUTF("");
    tokens.resize(n_tokens);

    llama_batch batch = llama_batch_get_one(tokens.data(), n_tokens);
    if (llama_decode(g_ctx, batch) != 0) {
        LOGE("Prompt decode failed");
        return env->NewStringUTF("");
    }

    auto sparams = llama_sampler_chain_default_params();
    llama_sampler* smpl = llama_sampler_chain_init(sparams);
    llama_sampler_chain_add(smpl, llama_sampler_init_greedy());

    std::string out;
    int limit = max_tokens > 0 ? max_tokens : 128;
    for (int i = 0; i < limit && !g_cancel.load(); ++i) {
        llama_token tok = llama_sampler_sample(smpl, g_ctx, -1);
        if (llama_vocab_is_eog(vocab, tok)) break;
        std::string piece = token_to_piece(vocab, tok);
        if (!piece.empty()) {
            out += piece;
            if (callback && onToken) {
                jstring jpiece = env->NewStringUTF(piece.c_str());
                env->CallVoidMethod(callback, onToken, jpiece);
                env->DeleteLocalRef(jpiece);
            }
        }
        batch = llama_batch_get_one(&tok, 1);
        if (llama_decode(g_ctx, batch) != 0) break;
    }

    llama_sampler_free(smpl);
    return env->NewStringUTF(out.c_str());
}

} // extern "C"
