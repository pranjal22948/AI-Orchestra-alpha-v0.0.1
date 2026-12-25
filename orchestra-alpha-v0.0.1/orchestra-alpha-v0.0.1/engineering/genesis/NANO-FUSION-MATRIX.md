# Project Nano Fusion — Pixel 10 (Tensor G5) Hardware & Backend Capability Matrix

## Verified Physical Device Discovery (`58051FDCR00A4Z`, `frankel`, Android 18 Preview/Beta)
- **Android Build:** `ro.build.version.release=17`, **`release_or_codename=DEV`**, **`sdk=37`**, **`preview_sdk=3802`** (Android 18 Beta/DP), `security_patch=2026-12-05`
- **Fingerprint:** `google/frankel_beta/frankel:DEV/DP21.261204.009/17239458:user/release-keys` (`incremental=17239458`)
- **Hardware AI Feature Flags:** **`feature:android.hardware.npu`**, `feature:com.google.android.feature.AICORE_GMS_ONBOARDED`, `feature:android.hardware.vulkan.compute`
- **CPU Topology:** `8` cores (`1× Prime @ 3.78 GHz`, `5× Perf @ 3.05 GHz`, `2× Eff @ 2.25 GHz`), ARMv9 (`0xd87`/`0xd82`/`0xd80`)
- **ARM64 ISA Extensions:** `fp asimd evtstrm aes pmull sha1 sha2 crc32 atomics fphp asimdhp cpuid asimdrdm jscvt fcma lrcpc dcpop sha3 sm3 sm4 asimddp sha512 sve asimdfhm dit uscat ilrcpc flagm sb paca pacg dcpodp sve2 sveaes svepmull svebitperm svesha3 svesm4 flagm2 frint svei8mm svebf16 i8mm bf16 dgh bti ecv afp wfxt`
- **GPU:** `Imagination Technologies PowerVR D-Series DXT-48-1536`, OpenGL ES `3.2` (`build 26.1@7036548`)
- **Vulkan:** **`1.4.0`** (`vulkan.version=4210688`, `vulkan.level=1`, `android.hardware.vulkan.compute`)
- **AICore / Gemini Nano:** **`com.google.android.aicore` installed** (`26.11.12.6.thirdpartyexperimental.ffdf_aicore_20261112.00_RC06`, `AICORE_GMS_ONBOARDED`)
- **Display:** `1080×2424` @ **`120.00 Hz`** (`supportedRefreshRates: [120, 60, 40, 30, 24, 20]`)
- **RAM / Storage:** `11.3 GiB` total (`1.38 GiB` available at discovery — admission floor critical!), `56 GiB` free on `/data`
- **Thermal:** `Thermal Status: 0` (Nominal), `LITTLE 44.0°C`, `soc_therm 26.0°C`, `quiet_therm 21.7°C`

## 7-Adapter Backend Capability Matrix (Honest Status)

| Adapter | Hardware Target | Status | Notes |
|---|---|---|---|
| **A. `llama.cpp` CPU** | ARMv9 (`i8mm`, `SVE2`, `BF16`, `DOTPROD`, `REPACK`) | **`LIVE (CLI)`** | **Verified offline on Pixel 10!** `qwen2.5-0.5b-q4.gguf` (`b13712`), peak **`6t: 225.60 pp64 / 65.94 tg32 t/s`**, `llama-completion` **`65.07 t/s`** (`32.2°C`, `Thermal 0`) |
| **B. `llama.cpp` Vulkan GPU** | PowerVR DXT-48-1536 (`Vulkan 1.4.0`) | **`UNBUILT`** | Official `llama-b13712-bin-android-arm64.tar.gz` omits `libggml-vulkan.so`; requires Android NDK `r27c` build when storage/tmpfs is approved |
| **C. LiteRT / LiteRT-LM** | Runtime Delegate | `PENDING APPROVAL` | Only `tensorflow-lite-metadata-0.1.0-rc2.jar` cached locally |
| **D. Direct TPU Delegate** | Tensor G5 TPU | **`UNSUPPORTED`** | No public API for arbitrary custom GGUF execution on Tensor G5 TPU |
| **E. Gemini Nano (AICore)** | System-Managed AICore (`nano-v4-full`, `32K` ctx) | **`LIVE`** | **Verified offline on Pixel 10!** `ttft=466ms`, `total=1031ms`, `3` chunks, `99.8 MiB` app PSS, `30.8°C`, `Thermal 0` |
| **F. Laptop Ollama Bridge** | `qwen2.5:0.5b` (`127.0.0.1:8787`) | **`LIVE`** | Verified `Paris.` (`152 ms`, `3 tok`) over replay-protected ADB reverse |
| **G. On-Device Reflex** | CPU Deterministic Zero-LLM | **`LIVE`** | Verified `42 * 13 = 546` (`1 ms`, `0 tok`, `verified`) offline |
