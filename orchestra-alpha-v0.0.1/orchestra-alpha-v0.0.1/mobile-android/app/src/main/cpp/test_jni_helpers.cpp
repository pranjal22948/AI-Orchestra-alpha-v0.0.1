// SPDX-License-Identifier: Apache-2.0
// Host-side C++ regression tests for Orchestra Android JNI UTF-8 and prompt-batching helpers.
#include "orchestra_jni_helpers.hpp"

#include <cassert>
#include <iostream>
#include <string>
#include <vector>

using orchestra_jni::complete_utf8_prefix_len;
using orchestra_jni::plan_prompt_batches;

static void test_utf8_streaming_fragments() {
    // 1. Plain ASCII
    assert(complete_utf8_prefix_len("hello world") == 11);

    // 2. Complete 2-byte (é), 3-byte (अ), 4-byte emoji (🚀 = F0 9F 9A 80)
    const std::string mixed = "Hi \xC3\xA9 \xE0\xA4\x85 \xF0\x9F\x9A\x80!";
    assert(complete_utf8_prefix_len(mixed) == mixed.size());

    // 3. Split 4-byte emoji byte-by-byte across streaming token pieces
    std::string pending;
    std::string emitted;
    const std::string rocket = "\xF0\x9F\x9A\x80";
    pending += "Go ";
    size_t n = complete_utf8_prefix_len(pending);
    assert(n == 3);
    emitted += pending.substr(0, n);
    pending.erase(0, n);

    for (size_t i = 0; i < 3; ++i) {
        pending.push_back(rocket[i]);
        assert(complete_utf8_prefix_len(pending) == 0); // Held back until final byte
    }
    pending.push_back(rocket[3]);
    n = complete_utf8_prefix_len(pending);
    assert(n == 4);
    emitted += pending.substr(0, n);
    pending.erase(0, n);
    assert(emitted == "Go \xF0\x9F\x9A\x80");
    assert(pending.empty());

    // 4. Invalid leading byte (0xFF) and stray continuation byte (0x80) do not stall
    assert(complete_utf8_prefix_len("\xFF""ok") == 3);
    assert(complete_utf8_prefix_len("\x80""ok") == 3);

    // 5. Broken multibyte sequence (0xF0 followed by ASCII 'A') flushes immediately instead of stalling
    assert(complete_utf8_prefix_len("\xF0""A") == 2);

    // 6. UTF-16 surrogate in UTF-8 (ED A0 80) rejected as invalid so it flushes cleanly
    assert(complete_utf8_prefix_len("\xED\xA0\x80") == 3);
}

static void test_prompt_batch_planning() {
    // 1. Prompt exceeding or equal to n_ctx rejected
    auto over = plan_prompt_batches(2048, 2048, 512);
    assert(!over.ok);
    assert(over.error == "[error: prompt exceeds context length]");

    auto over2 = plan_prompt_batches(3000, 2048, 512);
    assert(!over2.ok);

    // 2. Empty prompt rejected
    auto empty = plan_prompt_batches(0, 2048, 512);
    assert(!empty.ok);

    // 3. Multi-batch chunking (1200 tokens, n_ctx=2048, n_batch=512 -> 512 + 512 + 176)
    auto multi = plan_prompt_batches(1200, 2048, 512);
    assert(multi.ok);
    assert(multi.chunks.size() == 3);
    assert(multi.chunks[0].first == 0 && multi.chunks[0].second == 512);
    assert(multi.chunks[1].first == 512 && multi.chunks[1].second == 512);
    assert(multi.chunks[2].first == 1024 && multi.chunks[2].second == 176);

    // 4. Non-positive n_batch safely clamped to 1
    auto clamped = plan_prompt_batches(3, 64, 0);
    assert(clamped.ok);
    assert(clamped.chunks.size() == 3);
}

int main() {
    test_utf8_streaming_fragments();
    test_prompt_batch_planning();
    std::cout << "ALL HOST JNI HELPER TESTS PASSED (UTF-8 streaming + prompt batching)\n";
    return 0;
}
