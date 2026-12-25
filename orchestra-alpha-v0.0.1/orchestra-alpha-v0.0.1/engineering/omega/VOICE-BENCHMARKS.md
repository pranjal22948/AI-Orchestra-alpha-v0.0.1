# Project Omega — Voice & Audio Verification Record

- **Device:** Google Pixel 10 (`frankel_beta`, Tensor G5)
- **Installed TTS Engine:** `com.google.android.tts` (confirmed via `pm list packages` & `settings get secure tts_default_synth`).
- **Offline TTS Check (`VoiceEngine.kt`):** Checks `!voice.isNetworkConnectionRequired` on initialization (`_ttsOfflineVerified`).
- **STT Configuration:** `SpeechRecognizer` with `EXTRA_PREFER_OFFLINE = true`, live RMS amplitude driving `JarvisOrb.kt`, zero raw audio retained on disk.
- **Languages Exposed:** `en-US` (English) and `hi-IN` (Hindi / Hinglish).
- **Status:** **`IMPLEMENTED_UNVERIFIED`** for full airplane-mode spoken conversation — physical human microphone/ear verification queued (`OMEGA-BLK-VOICE`).
- **Do not claim** `EXTRA_PREFER_OFFLINE=true` proves 100% offline speech recognition until tested in airplane mode with human speech.
