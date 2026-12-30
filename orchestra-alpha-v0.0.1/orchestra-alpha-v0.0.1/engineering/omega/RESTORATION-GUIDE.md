# AI Orchestra Omega Infinity — Disaster Recovery & Restoration Guide

## 1. Verify Master Archive Integrity
```bash
cd ~/Downloads
sha256sum -c AI-ORCHESTRA-OMEGA-INFINITY-MASTER-COMPLETE-V5.zip.sha256
unzip -t AI-ORCHESTRA-OMEGA-INFINITY-MASTER-COMPLETE-V5.zip
```

## 2. Extract & Verify All Internal File Checksums
```bash
unzip AI-ORCHESTRA-OMEGA-INFINITY-MASTER-COMPLETE-V5.zip
cd AI-ORCHESTRA-OMEGA-INFINITY-MASTER-COMPLETE-V5
sha256sum -c SHA256SUMS.txt
```

## 3. Restore Full Git Repository History
```bash
git clone 16-RECOVERY/orchestra-full-history-*.bundle ai-orchestra
cd ai-orchestra
git checkout orchestra-2.0-stabilization
# Original untouched development branch is also preserved:
git log -1 origin/orchestra-2.0-dev
```

## 4. Rebuild & Test Desktop (Linux x86_64, Rust 1.89.0 + Node 20+)
```bash
cd ai-orchestra/orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1
cargo test --manifest-path rust-core/Cargo.toml
cargo build --release --manifest-path rust-core/Cargo.toml
cd desktop-next && npm ci && npx tsc --noEmit && npx vitest run && npx vite build
cargo build --release --manifest-path src-tauri/Cargo.toml
```

## 5. Rebuild & Install Android APK (JDK 17 + Android NDK r27c + Android SDK)
```bash
cd ai-orchestra/orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/mobile-android
JAVA_HOME=/path/to/jdk-17 ANDROID_HOME=$HOME/Android/Sdk gradle --no-daemon testDebugUnitTest assembleRelease
adb install -r ../03-ANDROID-RELEASES/Final-release.apk
```

## 6. Restore Local Models (Not Bundled Due to Size / Research License)
- Desktop Ollama: `ollama pull qwen2.5-coder:3b` (Qwen Research License) and/or `ollama pull qwen2.5-coder:1.5b` (Apache-2.0).
- Speech models: Download `silero_vad.onnx`, `sherpa-onnx-moonshine-tiny-en-int8.tar.bz2`, and `kokoro-int8-en-v0_19.tar.bz2` and verify against `12-MODEL-REGISTRY/SPEECH-MODELS-SHA256SUMS.txt`.
- Pixel 10 GGUF: Push `qwen2.5-0.5b-q4.gguf` (`397,807,936` B, Apache-2.0) to `/storage/emulated/0/Android/data/dev.aiorchestra.mobile/files/models/`.
