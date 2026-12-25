#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Reproducibly compiles liborchestra_llama_jni.so (arm64-v8a) against pinned
# llama.cpp b13712 headers and the bundled libllama.so using Android NDK r27c.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ANDROID_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
NDK_DIR="${ANDROID_NDK_HOME:-/tmp/ndk-work/android-ndk-r27c}"
LLAMA_SRC="${LLAMA_CPP_DIR:-/home/rd/.cache/orch-llama-cpp-b13712}"
JNI_DIR="$ANDROID_DIR/app/src/main/jniLibs/arm64-v8a"
CPP_DIR="$ANDROID_DIR/app/src/main/cpp"

CXX="$NDK_DIR/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android29-clang++"
STRIP="$NDK_DIR/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-strip"

if [[ ! -x "$CXX" ]]; then
  echo "ERROR: Android NDK compiler not found at $CXX" >&2
  exit 1
fi
if [[ ! -f "$LLAMA_SRC/include/llama.h" || ! -f "$LLAMA_SRC/ggml/include/ggml.h" ]]; then
  echo "ERROR: Pinned llama.cpp headers not found under $LLAMA_SRC" >&2
  exit 1
fi
if [[ ! -f "$JNI_DIR/libllama.so" ]]; then
  echo "ERROR: Bundled libllama.so not found at $JNI_DIR/libllama.so" >&2
  exit 1
fi

OUT_SO="$JNI_DIR/liborchestra_llama_jni.so"
TMP_SO="$JNI_DIR/.liborchestra_llama_jni.so.new"

"$CXX" -std=c++17 -O2 -fPIC -shared -Wall -Wextra \
  -I"$LLAMA_SRC/include" \
  -I"$LLAMA_SRC/ggml/include" \
  -I"$CPP_DIR" \
  "$CPP_DIR/orchestra_llama_jni.cpp" \
  -L"$JNI_DIR" \
  -Wl,-soname,liborchestra_llama_jni.so \
  -Wl,--no-undefined \
  -lllama -lggml -lggml-base -llog -lc++_shared \
  -o "$TMP_SO"

"$STRIP" --strip-unneeded "$TMP_SO"
mv -f "$TMP_SO" "$OUT_SO"
chmod 755 "$OUT_SO"

echo "Built $OUT_SO"
sha256sum "$OUT_SO"
