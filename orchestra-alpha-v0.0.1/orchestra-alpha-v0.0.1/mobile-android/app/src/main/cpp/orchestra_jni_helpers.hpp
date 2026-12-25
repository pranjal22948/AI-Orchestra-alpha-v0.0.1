// SPDX-License-Identifier: Apache-2.0
// Pure C++ helpers for Orchestra Android JNI Unicode streaming and prompt batching.
// Kept free of JNI/Android headers so host-side C++ unit tests can verify exact behavior.
#pragma once

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <string>
#include <utility>
#include <vector>

namespace orchestra_jni {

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
    if (n_ctx == 0 || static_cast<uint32_t>(n_tokens) >= n_ctx) {
        plan.error = "[error: prompt exceeds context length]";
        return plan;
    }
    const int32_t step = std::max<int32_t>(1, n_batch);
    for (int32_t offset = 0; offset < n_tokens; offset += step) {
        const int32_t chunk = std::min<int32_t>(step, n_tokens - offset);
        plan.chunks.emplace_back(offset, chunk);
    }
    plan.ok = true;
    return plan;
}

} // namespace orchestra_jni
