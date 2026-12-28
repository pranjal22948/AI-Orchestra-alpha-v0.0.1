# AI Orchestra — Selected Reusable Components (`02-selected-components/`)

Components extracted from acquired upstream source with preserved license notices, ready for bounded integration slices:

| Component Bundle | Upstream & Commit | License | Selected Files / Primitives | Verification Status |
|---|---|---|---|---|
| `memory-sqlite-vec/` | `asg017/sqlite-vec` (`04d28bd217`) | Apache-2.0 / MIT | `sqlite-vec.c`, `sqlite-vec-diskann.c`, `sqlite-vec.h` | **BENCHMARKED (`ORCHESTRA_MEASURED`):** Compiled `188,088` B `vec0.so`; `1,000 × 384-d` insert in `31.16 ms`, top-5 KNN in `0.988 ms` |
| `android-musedive/` | `notef-neighbor/musedive-android` (`7aceac2de2`) | Apache-2.0 | `39` non-relay Kotlin files (`PilotAccessibilityService.kt`, `AccessibilityPhone.kt`, `ScreenTreeReader.kt`, `GestureDriver.kt`, `TextEntry.kt`, `AppLauncher.kt`, `PaymentStop.kt`, `MuseCursor.kt`) | **COMPONENT_SELECTED:** Meta/Muse relay stripped; ready for Kotlin integration behind Shield overlay |
| `security-skillspector/` | `NVIDIA/SkillSpector` (`94770978f4`) | Apache-2.0 | `agent_skills.yar`, `cryptominers.yar`, `hacktools.yar`, `webshells.yar` | **COMPONENT_SELECTED:** 4 YARA rule suites staged for `yara-x` Skill Shield |
| `sandbox-monty-alloc/` | `pydantic/monty` (`14ddf4b87f`) | MIT | `crates/monty-alloc/src/lib.rs` (`LimitedAllocator`, `set_hard_limit`, `charge`, `refund`) | **COMPONENT_SELECTED:** Hard memory-capped allocator verified; full crate needs `monty_types` workspace dep |
| `harness-jcode-runtime/` | `1jehuang/jcode` (`3cfcccca63`) | MIT | `crates/jcode-agent-runtime/src/lib.rs` (`SoftInterruptMessage`, `InterruptSignal::fire`) | **COMPONENT_SELECTED:** Cooperative soft-interrupt runtime patterns extracted |
| `harness-harness2/` | `google-research/harness2` (`6868817518`) | Apache-2.0 | `harness2/` dual-recursion Propose–Probe–Compose reference | **COMPONENT_SELECTED:** Ready for Rust adaptation into `singularity.rs` |
| `inference-hyperflare-eos/` | `NVIDIA/hyperflare-inference` (`73a95ac8c2`) | Apache-2.0 | `eos/src/{completion,ioring,lib,process}.rs` (`ReadRing`, `Slot`, `Queue`) | **HARDWARE_BLOCKED:** Zero-Python `io_uring` Rust runtime awaiting RTX 5090 Laptop |
