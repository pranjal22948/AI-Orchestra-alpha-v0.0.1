#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""AI Orchestra V18.2 — Real Asset Pack Checksum/Rollback (ASSET-01..03) &
Real Offline Speech-In -> Silero VAD -> Moonshine STT -> Wake-Word -> Ollama LLM -> Kokoro TTS Verification (VOICE-01..05)."""

import json
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import wave
import zipfile
from pathlib import Path

REPO = Path("/home/rd/.gemini/antigravity/scratch/orchestra-work/orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1")
CORE_BIN = REPO / "rust-core/target/release/orchestra-core"
REAL_PACK = Path.home() / "Downloads/AI-ORCHESTRA-PREMIUM-BRAND-ASSET-PACK.zip"
OUT_DIR = REPO / "engineering/v18.2-reports"
OUT_DIR.mkdir(parents=True, exist_ok=True)


def run_core(args: list[str], env_extra: dict | None = None, timeout: int = 120) -> tuple[int, str, str]:
    env = os.environ.copy()
    if env_extra:
        env.update(env_extra)
    res = subprocess.run([str(CORE_BIN), *args], capture_output=True, text=True, timeout=timeout, env=env)
    return res.returncode, res.stdout.strip(), res.stderr.strip()


def verify_asset_pack_and_rollback(state_dir: Path) -> dict:
    env = {"ORCHESTRA_STATE_DIR": str(state_dir)}

    # 1. Install genuine 141.36 MiB Premium Brand Asset Pack (expected-vs-calculated SHA-256)
    rc, out, err = run_core(["omega", "asset-pack-install", str(REAL_PACK)], env)
    assert rc == 0, f"Real pack install failed: {err}"
    inst = json.loads(out)
    wp_paths = inst.get("wallpaper_paths", {})
    all_40_exist = len(wp_paths) == 40 and all(Path(p).is_file() for p in wp_paths.values())

    # 2. Build a CORRUPTED replacement pack (1 byte tampered in wp-046.webp)
    bad_zip = state_dir / "corrupted_pack.zip"
    with zipfile.ZipFile(REAL_PACK, "r") as zin, zipfile.ZipFile(bad_zip, "w", compression=zipfile.ZIP_STORED) as zout:
        for info in zin.infolist():
            data = zin.read(info.filename)
            if info.filename.endswith("wp-046.webp"):
                data = data[:-1] + bytes([data[-1] ^ 0xFF])
            zout.writestr(info, data)

    rc_bad, out_bad, err_bad = run_core(["omega", "asset-pack-install", str(bad_zip)], env)
    rejected_corrupted = rc_bad != 0

    # 3. Verify previous valid installation survived 100% intact (ASSET-02 rollback invariant!)
    rc_st, out_st, _ = run_core(["omega", "asset-pack-status"], env)
    st_after_fail = json.loads(out_st)
    previous_preserved = (
        rc_st == 0
        and st_after_fail.get("installed") is True
        and len(st_after_fail.get("wallpaper_paths", {})) == 40
        and all(Path(p).is_file() for p in st_after_fail["wallpaper_paths"].values())
    )

    # 4. Clean removal
    rc_rem, out_rem, _ = run_core(["omega", "asset-pack-remove"], env)
    rem = json.loads(out_rem)

    return {
        "real_pack_size_mib": round(REAL_PACK.stat().st_size / (1024 * 1024), 2),
        "internal_manifest_verified": inst.get("internal_manifest_verified") is True,
        "extracted_asset_count": inst.get("asset_count"),
        "wallpaper_count": len(wp_paths),
        "all_40_hd_files_exist_on_disk": all_40_exist,
        "corrupted_replacement_rejected": rejected_corrupted,
        "corrupted_error_preview": (err_bad or out_bad)[:220],
        "previous_valid_pack_preserved_after_failed_update": previous_preserved,
        "clean_removal_ok": rc_rem == 0 and rem.get("removed") is True,
    }


def word_error_rate(expected: str, actual: str) -> float:
    ref = [w.strip(".,?!").lower() for w in expected.split() if w.strip(".,?!")]
    hyp = [w.strip(".,?!").lower() for w in actual.split() if w.strip(".,?!")]
    if not ref:
        return 0.0
    dp = [[0] * (len(hyp) + 1) for _ in range(len(ref) + 1)]
    for i in range(len(ref) + 1):
        dp[i][0] = i
    for j in range(len(hyp) + 1):
        dp[0][j] = j
    for i in range(1, len(ref) + 1):
        for j in range(1, len(hyp) + 1):
            cost = 0 if ref[i - 1] == hyp[j - 1] else 1
            dp[i][j] = min(dp[i - 1][j] + 1, dp[i][j - 1] + 1, dp[i - 1][j - 1] + cost)
    return round(dp[len(ref)][len(hyp)] / len(ref), 3)


def verify_real_offline_voice_conversation(state_dir: Path) -> dict:
    # Run inside /tmp/orch-verify-venv/bin/python which has onnxruntime for Silero/Moonshine/Kokoro
    py_bin = "/tmp/orch-verify-venv/bin/python"
    helper = r"""
import json, sys, wave, struct
from pathlib import Path
sys.path.insert(0, str(Path(sys.argv[1]) / "scripts"))
import desktop_jarvis_voice as djv

out_dir = Path(sys.argv[2])
eng = djv.JarvisVoiceEngine(djv.DEFAULT_MODELS_ROOT, num_threads=4)

def resample_24k_to_16k(samples):
    n_out = int(len(samples) * 16000 / 24000)
    out = []
    for i in range(n_out):
        pos = i * 1.5
        idx = int(pos)
        frac = pos - idx
        s0 = samples[idx] if idx < len(samples) else 0.0
        s1 = samples[idx + 1] if idx + 1 < len(samples) else s0
        out.append(s0 * (1.0 - frac) + s1 * frac)
    return out

test_utterances = [
    ("pos_math", "Hey Orchestra, what is twelve times twelve?", True),
    ("pos_sqlite", "Hey Orchestra, is offline voice ready?", True),
    ("neg_control", "The yellow lamps lit up the street.", False),
]

results = []
for tag, text, expect_wake in test_utterances:
    # Synthesize real human-like speech WAV via offline Kokoro INT8 -> resample to 16kHz PCM
    eng._ensure_words_in_lexicon(text)
    audio = eng._tts.generate(text, sid=0, speed=1.0)
    s_raw = list(audio.samples)
    sr_raw = int(audio.sample_rate)
    s16 = resample_24k_to_16k(s_raw) if sr_raw == 24000 else s_raw
    wav_16k = out_dir / f"in_{tag}_16k.wav"
    padded = [0.0] * 4800 + s16 + [0.0] * 4800
    djv.write_wav_f32(wav_16k, padded, 16000)

    reply_wav = out_dir / f"reply_{tag}.wav"
    turn = eng.run_turn(wav_in=wav_16k, model="qwen2.5-coder:1.5b", output_wav=reply_wav, skip_llm=False)
    tr = (turn.get("transcript") or "").strip()
    wake_detected = ("orchestra" in tr.lower()) or ("jarvis" in tr.lower())
    results.append({
        "tag": tag,
        "expected_transcript": text,
        "actual_transcript": tr,
        "vad_segments": turn.get("vad_segments", 0),
        "expected_wake_word": expect_wake,
        "wake_word_detected": wake_detected,
        "llm_reply": turn.get("reply_text", ""),
        "llm_total_ms": turn.get("latencies_ms", {}).get("llm_total_ms", 0.0),
        "tts_ms": turn.get("latencies_ms", {}).get("tts_ms", 0.0),
        "output_wav": str(reply_wav),
        "output_wav_bytes": reply_wav.stat().st_size if reply_wav.is_file() else 0,
        "latencies_ms": turn.get("latencies_ms", {}),
    })
eng.close()

print(json.dumps({"turns": results}))
"""
    res = subprocess.run([py_bin, "-c", helper, str(REPO), str(state_dir)], capture_output=True, text=True, timeout=180)
    assert res.returncode == 0, f"Offline voice test failed: {res.stderr}"
    parsed = json.loads(res.stdout)
    for t in parsed["turns"]:
        t["wer"] = word_error_rate(t["expected_transcript"], t["actual_transcript"])
        # Copy the real conversation reply WAV into engineering/v18.2-reports/ for evidence archive
        if t["tag"] == "pos_math" and Path(t["output_wav"]).is_file():
            shutil.copy2(t["output_wav"], OUT_DIR / "jarvis_v18_2_real_conversation_reply.wav")

    # Probe real PipeWire audio sinks via orchestra-core jarvis-voice-status
    _, st_out, _ = run_core(["omega", "jarvis-voice-status"])
    voice_status = json.loads(st_out)

    pos_turns = [t for t in parsed["turns"] if t["expected_wake_word"]]
    neg_turns = [t for t in parsed["turns"] if not t["expected_wake_word"]]
    all_speech_detected = all(t["vad_segments"] >= 1 and len(t["actual_transcript"]) > 0 for t in parsed["turns"])
    all_llm_ran = all(t["llm_total_ms"] > 0 and len(t["llm_reply"]) > 0 for t in pos_turns)
    wake_ok = all(t["wake_word_detected"] for t in pos_turns) and all(not t["wake_word_detected"] for t in neg_turns)
    return {
        "all_speech_detected_and_transcribed": all_speech_detected,
        "real_llm_inference_occurred": all_llm_ran,
        "wake_word_positive_and_negative_passed": wake_ok,
        "audio_sinks_detected": voice_status.get("audio_sinks", []),
        "audio_sources_detected": voice_status.get("audio_sources", []),
        "turns": parsed["turns"],
    }


def main() -> None:
    with tempfile.TemporaryDirectory(prefix="orch-v18.2-av-") as tmp:
        sdir = Path(tmp)
        print("1/2 Verifying ASSET-01..03 (manifest SHA-256 + atomic rollback + 40 HD files)...", flush=True)
        asset_res = verify_asset_pack_and_rollback(sdir)
        print("2/2 Verifying VOICE-01..05 (real speech-in -> VAD -> Moonshine STT -> Wake-word -> LLM -> Kokoro TTS)...", flush=True)
        voice_res = verify_real_offline_voice_conversation(sdir)

        report = {
            "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "asset_verification": asset_res,
            "voice_conversation_verification": voice_res,
        }
        (OUT_DIR / "V18.2-ASSET-AND-VOICE-VERIFICATION.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
        print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
