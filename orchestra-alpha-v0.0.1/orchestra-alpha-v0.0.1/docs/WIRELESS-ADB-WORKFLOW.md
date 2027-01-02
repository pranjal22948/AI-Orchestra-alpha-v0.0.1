# AI Orchestra V18.4 — Wireless ADB Development Workflow (Developer-Only)

> **CRITICAL DISTINCTION:**
> - **Production Orchestra Connectivity (`LOCAL_MESH` / `PERSONAL_CLOUD`):** Uses Orchestra's native encrypted device mesh (`Devices → Add Device → QR / Crockford Pairing Code → Stage Tokens`). Does **NOT** require USB, ADB, or Android Developer Mode.
> - **Wireless ADB (This Guide):** Strictly for developers installing debug/release APKs, capturing `logcat`, and running physical hardware acceptance tests on an authorized Pixel 10 without a USB cable.

## 1. One-Time Wireless ADB Pairing (User-Authorized on Pixel 10)
1. On Pixel 10: **Settings → Developer options → Wireless debugging → Pair device with pairing code**.
2. On the development laptop (never automated without owner consent):
   ```bash
   $HOME/Android/Sdk/platform-tools/adb pair <PIXEL_LAN_IP>:<PAIRING_PORT>
   # Enter the 6-digit pairing code displayed on the Pixel 10
   ```

## 2. Connect, Install Fresh APK & Collect Logs
```bash
ADB="$HOME/Android/Sdk/platform-tools/adb"
"$ADB" connect <PIXEL_LAN_IP>:<DEBUG_PORT>
"$ADB" devices -l
"$ADB" install -r "$HOME/Downloads/AI-Orchestra-Omega-Infinity-V18.4-arm64-v8a.apk"
"$ADB" logcat -d -s OrchestraJNI:* MainActivity:* | tail -n 100
```

## 3. Safe Disconnect
```bash
"$ADB" disconnect <PIXEL_LAN_IP>:<DEBUG_PORT>
```
Disable **Wireless debugging** on the Pixel 10 when development testing is complete.
