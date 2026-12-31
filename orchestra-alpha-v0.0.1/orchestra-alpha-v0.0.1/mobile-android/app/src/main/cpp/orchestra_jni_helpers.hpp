// SPDX-License-Identifier: Apache-2.0
// Pure C++ helpers for Orchestra Android JNI Unicode streaming and prompt batching.
// Kept free of JNI/Android headers so host-side C++ unit tests can verify exact behavior.
#pragma once

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <limits>
#include <string>
#include <utility>
#include <vector>

namespace orchestra_jni {

constexpr size_t MAX_PROMPT_BYTES = 16u * 1024u * 1024u; // 16 MiB hard cap
constexpr int32_t MAX_PROMPT_TOKENS = 131072;            // 128K token hard cap
constexpr uint32_t MAX_CTX_TOKENS = 131072u;
constexpr int32_t MAX_THREADS = 64;
constexpr int32_t MAX_GPU_LAYERS = 256;
constexpr int32_t MAX_GEN_TOKENS = 16384;

/// Safely computes initial tokenization buffer size without signed int32 overflow.
/// Returns 0 if `prompt_bytes` exceeds `MAX_PROMPT_BYTES`.
inline int32_t safe_prompt_token_alloc(size_t prompt_bytes) {
    if (prompt_bytes > MAX_PROMPT_BYTES) {
        return 0;
    }
    const size_t desired = prompt_bytes + 16u;
    if (desired > static_cast<size_t>(std::numeric_limits<int32_t>::max())) {
        return 0;
    }
    return static_cast<int32_t>(desired);
}

/// Safely negates a negative `llama_tokenize` required-size return value without
/// signed `INT32_MIN` negation UB or oversized allocation. Returns 0 if invalid.
inline size_t safe_required_token_capacity(int32_t neg_tokens) {
    if (neg_tokens >= 0 || neg_tokens == std::numeric_limits<int32_t>::min()) {
        return 0;
    }
    const int64_t needed = -static_cast<int64_t>(neg_tokens);
    if (needed <= 0 || needed > static_cast<int64_t>(MAX_PROMPT_TOKENS)) {
        return 0;
    }
    return static_cast<size_t>(needed);
}

/// Safely validates a byte length before casting to JNI `jsize` (`int32_t`).
inline bool safe_jsize_len(size_t len, int32_t& out_len) {
    if (len > static_cast<size_t>(std::numeric_limits<int32_t>::max())) {
        out_len = 0;
        return false;
    }
    out_len = static_cast<int32_t>(len);
    return true;
}

inline uint32_t clamp_ctx(int32_t n_ctx) {
    if (n_ctx <= 0) return 2048u;
    return std::min<uint32_t>(static_cast<uint32_t>(n_ctx), MAX_CTX_TOKENS);
}

inline int32_t clamp_threads(int32_t n_threads) {
    if (n_threads <= 0) return 4;
    return std::min<int32_t>(n_threads, MAX_THREADS);
}

inline int32_t clamp_gpu_layers(int32_t n_gpu_layers) {
    if (n_gpu_layers < 0) return 0;
    return std::min<int32_t>(n_gpu_layers, MAX_GPU_LAYERS);
}

inline int32_t clamp_max_tokens(int32_t max_tokens) {
    if (max_tokens <= 0) return 128;
    return std::min<int32_t>(max_tokens, MAX_GEN_TOKENS);
}

/// Returns the byte length of the longest prefix in `buf` that ends on a complete
/// UTF-8 code-point boundary (or an invalid byte/sequence that cannot become valid
/// with additional trailing bytes). Incomplete valid 2-, 3-, or 4-byte sequences at
/// the tail are held back until subsequent token pieces arrive.
inline size_t complete_utf8_prefix_len(const std::string& buf) {
    size_t i = 0;
    const size_t n = buf.size();
    while (i < n) {
        const unsigned char c = static_cast<unsigned char>(buf[i]);
        if ((c & 0x80) == 0x00) {
            i += 1;
            continue;
        }
        size_t need = 0;
        if (c >= 0xC2 && c <= 0xDF) {
            need = 2;
        } else if (c >= 0xE0 && c <= 0xEF) {
            need = 3;
        } else if (c >= 0xF0 && c <= 0xF4) {
            need = 4;
        } else {
            // Invalid leading byte (e.g. stray continuation 0x80..0xBF, overlong 0xC0..0xC1, >U+10FFFF 0xF5..0xFF).
            i += 1;
            continue;
        }

        // Validate already-present continuation bytes; if any is invalid, advance 1 byte
        // so the caller emits it for U+FFFD replacement without stalling.
        const size_t avail = std::min(need, n - i);
        bool valid_cont = true;
        for (size_t k = 1; k < avail; ++k) {
            const unsigned char cont = static_cast<unsigned char>(buf[i + k]);
            if ((cont & 0xC0) != 0x80) {
                valid_cont = false;
                break;
            }
            if (k == 1) {
                if (c == 0xE0 && cont < 0xA0) valid_cont = false;
                if (c == 0xED && cont >= 0xA0) valid_cont = false; // UTF-16 surrogates
                if (c == 0xF0 && cont < 0x90) valid_cont = false;
                if (c == 0xF4 && cont > 0x8F) valid_cont = false;
                if (!valid_cont) break;
            }
        }
        if (!valid_cont) {
            i += 1;
            continue;
        }
        if (i + need > n) {
            break; // Valid incomplete multibyte sequence at tail; wait for next token piece.
        }
        i += need;
    }
    return i;
}

struct PromptBatchPlan {
    bool ok = false;
    std::string error;
    /// Pairs of (offset, chunk_len) covering [0, n_tokens).
    std::vector<std::pair<int32_t, int32_t>> chunks;
};

/// Validates prompt token length against `n_ctx` and splits evaluation into
/// bounded `(offset, chunk_len)` batches of at most `n_batch` tokens.
inline PromptBatchPlan plan_prompt_batches(int32_t n_tokens, uint32_t n_ctx, int32_t n_batch) {
    PromptBatchPlan plan;
    if (n_tokens <= 0) {
        plan.error = "[error: empty prompt tokens]";
        return plan;
    }
    if (n_tokens > MAX_PROMPT_TOKENS) {
        plan.error = "[error: prompt exceeds safe token limit]";
        return plan;
    }
    if (n_ctx == 0 || static_cast<uint32_t>(n_tokens) >= n_ctx) {
        plan.error = "[error: prompt exceeds context length]";
        return plan;
    }
    const int32_t step = std::max<int32_t>(1, n_batch);
    int32_t offset = 0;
    while (offset < n_tokens) {
        const int32_t remaining = n_tokens - offset;
        const int32_t chunk = std::min<int32_t>(step, remaining);
        plan.chunks.emplace_back(offset, chunk);
        offset += chunk; // Never exceeds n_tokens (<= MAX_PROMPT_TOKENS << INT32_MAX)
    }
    plan.ok = true;
    return plan;
}

} // namespace orchestra_jni
