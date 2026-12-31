# AI Orchestra Omega Infinity — Remaining Blockers (V13.3)

1. **Physical NVIDIA RTX 5050 / RTX 5090 Hardware (`0.0%` physical acceptance):** `nvidia-smi` is absent on the Intel i5-1235U development laptop and Tailscale is `Logged out.` (per owner directive, Tailscale and remote RTX 5050 access remain deferred).
2. **Linux WebKitGTK Idle RSS Floor (`~413–417 MiB`):** Measured per-process breakdown shows `ai-orchestra-tauri` (`182 MiB`) + `WebKitWebProcess` (`155 MiB`) + `WebKitNetworkProcess` (`53 MiB`) + `glycin-svg` (`19 MiB`) + `bwrap` (`4 MiB`). Further major reduction requires replacing WebKitGTK, which violates the Tauri 2 language/framework freeze.
3. **Standalone Gradle CLI for Fresh Android APK Rebuild:** `gradle` is not currently on `$PATH` on this host (`dev.aiorchestra.mobile v2.0.0-omega.9` remains installed and verified on the connected Pixel 10; prior `68/68` APK preserved).
4. **Live Retail E-Commerce Bot Challenges:** Direct retailer checkout pages protected by Cloudflare/CAPTCHA (`anomaly.js`) are never bypassed; Orchestra cites verified public news/spec/API listings and refuses to fabricate prices.
