# Project JARVIS Infinity — Security Closure Register

| ID | Area | Severity | Status | Evidence / Notes |
|---|---|---|---|---|
| GEN-SEC-01 | Vault nonce disclosure | High | **Closed** | `rust-core/src/vault.rs` redacts raw nonces; unit test PASS |
| GEN-SEC-02 | Mobile replay protection | High | **Closed** | `X-Orchestra-Nonce` + `X-Orchestra-Timestamp` (`±300s` skew, `409 Conflict`) |
| GEN-SEC-03 | Loopback-only cleartext | High | **Closed** | `network_security_config.xml` locks cleartext strictly to `127.0.0.1` |
| GEN-SEC-04 | App backup disabled | Medium | **Closed** | `android:allowBackup="false"` in `AndroidManifest.xml` |
| JAR-SEC-01 | GGUF import bounds | High | **Closed** | `GgufInspector.kt` enforces magic, v2/v3, counts, `8 GiB` max ceiling |
| JAR-SEC-02 | Personality vs policy | High | **Closed** | `JarvisSettings.buildSystemPrompt()` isolated from security/offline rules |
| JAR-SEC-03 | Strict Offline fail-closed | High | **Closed** | `OperatingPrivacyMode.STRICT_OFFLINE` sets `allowLaptop=false, allowCloud=false` |
| JAR-SEC-04 | Scoped GGUF `0660` permission | Low | **Fixed** | `chmod 644` resolved `FileNotFoundException` caught in real Pixel 10 screenshot `p10-nf4-compute-lab.png` |
| JAR-SEC-05 | No arbitrary shell tools | High | **Closed** | `JarvisTools.kt` exposes typed, validated actions only |
| JAR-SEC-06 | Audio recording retention | Medium | **Closed** | `VoiceEngine.kt` retains zero raw recordings on disk |
| JAR-SEC-07 | SSE `JSONObject.NULL` prefix bug | Low | **Fixed** | `QwenLocalProvider.kt` guards `!delta.isNull("content")`; caught in real Pixel 10 screenshot `p10-jarvis1-chat.png` |
