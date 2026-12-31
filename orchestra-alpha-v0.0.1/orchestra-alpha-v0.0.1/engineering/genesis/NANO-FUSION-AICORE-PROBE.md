# Project Nano Fusion — Pixel 10 AICore & Android 18 Preview Verification

## Exact Verified Device Properties (`58051FDCR00A4Z`)
- **Device / Product:** `Pixel 10` (`frankel` / `frankel_beta`)
- **Android Release / Codename:** `release=17`, `release_or_codename=DEV`, `codename=DEV`
- **SDK / Preview SDK:** `sdk=37`, **`preview_sdk=3802`** (Android 18 Beta / DP)
- **Build / Patch:** `DP21.261204.009` (`incremental=17239458`), `security_patch=2026-12-05`
- **Fingerprint:** `google/frankel_beta/frankel:DEV/DP21.261204.009/17239458:user/release-keys`

## Verified AICore Services (Read-Only `dumpsys package com.google.android.aicore`)
- **Version:** `26.11.12.6.thirdpartyexperimental.ffdf_aicore_20261112.00_RC06` (`versionCode=565355`, `minSdk=34`, `targetSdk=36`)
- **Stub Base:** `0.stub.aicore_20260703.00_RC01.955890832` (`versionCode=480268`, `targetSdk=37`)
- **Bound System Services:**
  - `android.service.ondeviceintelligence.OnDeviceSandboxedInferenceService` -> `AiCoreNonIsolatedInferenceService`
  - `android.service.ondeviceintelligence.OnDeviceIntelligenceGatewayService` -> `AiCoreGatewayService`
- **Flags:** `feature:android.hardware.npu`, `feature:com.google.android.feature.AICORE_GMS_ONBOARDED`, `feature:android.hardware.vulkan.compute`, `vulkan.version=4210688` (`1.4.0`)

## Official ML Kit GenAI Prompt API Requirements (Verified Upstream)
- **Maven Artifact:** `com.google.mlkit:genai-prompt:1.0.0` (plus optional `com.google.mlkit:genai-schema:1.0.0`)
- **Min SDK / Kotlin:** API 26+, Kotlin 2.0+ (both satisfied by `mobile-android/`: `minSdk=29`, `Kotlin 2.0.20`).
- **Status:** **Not yet downloaded** (awaiting explicit owner approval to fetch `com.google.mlkit:genai-prompt:1.0.0` into Gradle cache).
- **Important Honesty Note:** AICore installation confirms system infrastructure only — it does **not** prove third-party Gemini Nano model readiness until `Generation.getClient().checkStatus()` executes on-device.

## Exact Pending Approval Options
1. **Option A — Enable Live Gemini Nano (Recommended first, smallest download):** Approve fetching `com.google.mlkit:genai-prompt:1.0.0` (+ transitive Play/ML Kit AARs) into `~/.gradle/caches` to implement and run the live `checkStatus()` / streaming / summarization / proofreading provider on your Pixel 10 (`0` extra model weight transfer — uses system-managed AICore!).
2. **Option B — Enable `llama.cpp` ARM64 CPU + Vulkan GPU:** Approve installing **Android NDK (~600 MB)** + transferring the already-cached **`qwen2.5:0.5b` GGUF (`380 MB`)** from `/tmp/ollama-models` to the Pixel 10 (`56.4 GiB` free on `/data`).
