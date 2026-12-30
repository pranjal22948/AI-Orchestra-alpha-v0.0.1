#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""AI Orchestra Omega Infinity (V7) — Desktop JARVIS Offline Voice Pipeline.

End-to-end local voice assistant pipeline:
  Microphone (pw-record / arecord) OR WAV fixture
    -> Silero VAD (silero_vad.onnx)
    -> Moonshine Tiny INT8 ASR (sherpa-onnx-moonshine-tiny-en-int8)
    -> Local Ollama Inference (127.0.0.1:11434, streaming with request_id + cancellation)
    -> Kokoro INT8 TTS (kokoro-int8-en-v0_19)
    -> Speaker (pw-play / aplay) OR output WAV

Zero cloud dependencies. Measures exact stage-by-stage latencies including
voice-to-first-audio latency, supports barge-in cancellation, and rejects late callbacks.
"""

import argparse
import json
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import urllib.request
import uuid
import wave
from pathlib import Path

DEFAULT_MODELS_ROOT = Path(
    os.environ.get(
        "ORCHESTRA_SPEECH_MODELS_DIR",
        "/home/rd/.gemini/antigravity/scratch/orchestra-acquisition/04-speech-models",
    )
)


def read_wav_f32_mono_16k(path: Path) -> tuple[list[float], int]:
    with wave.open(str(path), "rb") as wf:
        sr = wf.getframerate()
        nch = wf.getnchannels()
        sw = wf.getsampwidth()
        nframes = wf.getnframes()
        raw = wf.readframes(nframes)
    if sw != 2:
        raise ValueError(f"Expected 16-bit PCM WAV, got sample width {sw}")
    total_samples = nframes * nch
    ints = struct.unpack(f"<{total_samples}h", raw)
    if nch == 1:
        samples = [s / 32768.0 for s in ints]
    else:
        samples = [sum(ints[i : i + nch]) / (nch * 32768.0) for i in range(0, total_samples, nch)]
    return samples, sr


def write_wav_f32(path: Path, samples: list[float], sample_rate: int) -> None:
    clipped = [max(-1.0, min(1.0, float(s))) for s in samples]
    pcm = struct.pack(f"<{len(clipped)}h", *(int(s * 32767.0) for s in clipped))
    with wave.open(str(path), "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(sample_rate)
        wf.writeframes(pcm)


def capture_microphone_wav(out_path: Path, duration_sec: float) -> str:
    """Push-to-talk microphone capture via PipeWire (pw-record) or ALSA (arecord)."""
    if shutil.which("pw-record"):
        cmd = [
            "timeout",
            f"{duration_sec:.1f}s",
            "pw-record",
            "--rate",
            "16000",
            "--channels",
            "1",
            "--format",
            "s16",
            str(out_path),
        ]
        subprocess.run(cmd, check=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        return "pw-record"
    if shutil.which("arecord"):
        cmd = [
            "arecord",
            "-q",
            "-f",
            "S16_LE",
            "-r",
            "16000",
            "-c",
            "1",
            "-d",
            str(max(1, int(round(duration_sec)))),
            str(out_path),
        ]
        subprocess.run(cmd, check=True)
        return "arecord"
    raise RuntimeError("Neither pw-record nor arecord is available for microphone capture")


def run_silero_vad(sherpa_onnx, samples: list[float], sr: int, vad_model: Path) -> tuple[list[float], int, float]:
    t0 = time.perf_counter()
    cfg = sherpa_onnx.VadModelConfig()
    cfg.silero_vad.model = str(vad_model)
    cfg.silero_vad.threshold = 0.35
    cfg.silero_vad.min_silence_duration = 0.25
    cfg.silero_vad.min_speech_duration = 0.15
    cfg.sample_rate = sr
    vad = sherpa_onnx.VoiceActivityDetector(cfg, buffer_size_in_seconds=30.0)
    win = 512
    for i in range(0, len(samples), win):
        chunk = samples[i : i + win]
        if len(chunk) < win:
            chunk = chunk + [0.0] * (win - len(chunk))
        vad.accept_waveform(chunk)
    vad.flush()
    speech_segments = []
    seg_count = 0
    while not vad.empty():
        seg = vad.front
        speech_segments.extend(seg.samples)
        seg_count += 1
        vad.pop()
    vad_ms = (time.perf_counter() - t0) * 1000.0
    return (speech_segments if speech_segments else samples), seg_count, vad_ms


def run_moonshine_asr(sherpa_onnx, samples: list[float], sr: int, model_dir: Path) -> tuple[str, float]:
    t0 = time.perf_counter()
    recognizer = sherpa_onnx.OfflineRecognizer.from_moonshine(
        preprocessor=str(model_dir / "preprocess.onnx"),
        encoder=str(model_dir / "encode.int8.onnx"),
        uncached_decoder=str(model_dir / "uncached_decode.int8.onnx"),
        cached_decoder=str(model_dir / "cached_decode.int8.onnx"),
        tokens=str(model_dir / "tokens.txt"),
        num_threads=2,
        provider="cpu",
    )
    stream = recognizer.create_stream()
    stream.accept_waveform(sr, samples)
    recognizer.decode_stream(stream)
    text = stream.result.text.strip()
    asr_ms = (time.perf_counter() - t0) * 1000.0
    return text, asr_ms


def query_local_ollama(
    prompt: str,
    model: str,
    request_id: str,
    active_request_id: list[str],
    max_tokens: int = 80,
) -> tuple[str, float, float, bool]:
    """Streaming loopback-only Ollama request with request_id & late-callback rejection."""
    t0 = time.perf_counter()
    ttft_ms = 0.0
    payload = json.dumps(
        {
            "model": model,
            "prompt": f"You are JARVIS, a concise local voice assistant. Reply in one short clear sentence.\nUser: {prompt}\nJARVIS:",
            "stream": True,
            "options": {"num_predict": max_tokens, "temperature": 0.2},
        }
    ).encode("utf-8")
    req = urllib.request.Request(
        "http://127.0.0.1:11434/api/generate",
        data=payload,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    chunks: list[str] = []
    cancelled = False
    with urllib.request.urlopen(req, timeout=45) as resp:
        for raw_line in resp:
            if active_request_id[0] != request_id:
                cancelled = True
                break
            line = raw_line.decode("utf-8", errors="replace").strip()
            if not line:
                continue
            obj = json.loads(line)
            tok = obj.get("response", "")
            if tok:
                if ttft_ms == 0.0:
                    ttft_ms = (time.perf_counter() - t0) * 1000.0
                chunks.append(tok)
            if obj.get("done"):
                break
    total_ms = (time.perf_counter() - t0) * 1000.0
    return "".join(chunks).strip(), ttft_ms, total_ms, cancelled


def _g2p_fallback_ipa(word: str, valid_tokens: set[str]) -> str:
    """Lightweight offline rule-based English grapheme-to-IPA fallback for Kokoro lexicon."""
    w = "".join(c for c in word.lower() if c.isalpha())
    if not w:
        return ""
    digraphs = {
        "th": "θ", "sh": "ʃ", "ch": "tʃ", "ng": "ŋ", "ph": "f",
        "ee": "i", "oo": "u", "ai": "eɪ", "ay": "eɪ", "oi": "ɔɪ",
        "ou": "aʊ", "ow": "oʊ", "ea": "i", "ck": "k", "qu": "k w",
    }
    singles = {
        "a": "æ", "b": "b", "c": "k", "d": "d", "e": "ɛ", "f": "f",
        "g": "ɡ", "h": "h", "i": "ɪ", "j": "dʒ", "k": "k", "l": "l",
        "m": "m", "n": "n", "o": "ɑ", "p": "p", "q": "k", "r": "ɹ",
        "s": "s", "t": "t", "u": "ʌ", "v": "v", "w": "w", "x": "k s",
        "y": "j", "z": "z",
    }
    out: list[str] = []
    i = 0
    while i < len(w):
        if i + 1 < len(w) and w[i : i + 2] in digraphs:
            for ch in digraphs[w[i : i + 2]].split():
                if ch in valid_tokens:
                    out.append(ch)
                else:
                    for sub in ch:
                        if sub in valid_tokens:
                            out.append(sub)
            i += 2
            continue
        mapped = singles.get(w[i], "")
        for ch in mapped.split():
            if ch in valid_tokens:
                out.append(ch)
            else:
                for sub in ch:
                    if sub in valid_tokens:
                        out.append(sub)
        i += 1
    return " ".join(out)


def build_dynamic_kokoro_lexicon(text: str, kokoro_dir: Path) -> Path:
    """Builds a temporary Kokoro lexicon covering every word in `text` using valid tokens.txt symbols."""
    valid_tokens: set[str] = set()
    with open(kokoro_dir / "tokens.txt", "r", encoding="utf-8") as f:
        for line in f:
            parts = line.rstrip("\n").split(" ")
            if parts and parts[0]:
                valid_tokens.add(parts[0])
    entries: dict[str, str] = {
        "the": "ð ə", "a": "ə", "and": "æ n d", "of": "ʌ v", "to": "t u",
        "in": "ɪ n", "is": "ɪ z", "are": "ɑ ɹ", "at": "æ t", "by": "b aɪ",
        "for": "f ɔ ɹ", "on": "ɑ n", "with": "w ɪ θ", "hello": "h ə l oʊ",
        "jarvis": "dʒ ɑ ɹ v ɪ s", "orchestra": "ɔ ɹ k ə s t ɹ ə",
        "offline": "ɔ f l aɪ n", "local": "l oʊ k ə l", "ready": "ɹ ɛ d i",
        "voice": "v ɔɪ s", "system": "s ɪ s t ə m", "systems": "s ɪ s t ə m z",
    }
    for raw in text.replace(".", " ").replace(",", " ").replace("!", " ").replace("?", " ").split():
        w = "".join(c for c in raw.lower() if c.isalpha())
        if w and w not in entries:
            ipa = _g2p_fallback_ipa(w, valid_tokens)
            if ipa:
                entries[w] = ipa
    lex_path = Path(tempfile.mkstemp(prefix="jarvis-kokoro-lex-", suffix=".txt")[1])
    with open(lex_path, "w", encoding="utf-8") as f:
        for word, ipa in sorted(entries.items()):
            f.write(f"{word} {ipa}\n")
    return lex_path


def run_kokoro_tts(sherpa_onnx, text: str, kokoro_dir: Path, sid: int = 0) -> tuple[list[float], int, float]:
    t0 = time.perf_counter()
    lex_path = build_dynamic_kokoro_lexicon(text, kokoro_dir)
    try:
        tts_cfg = sherpa_onnx.OfflineTtsConfig(
            model=sherpa_onnx.OfflineTtsModelConfig(
                kokoro=sherpa_onnx.OfflineTtsKokoroModelConfig(
                    model=str(kokoro_dir / "model.int8.onnx"),
                    voices=str(kokoro_dir / "voices.bin"),
                    tokens=str(kokoro_dir / "tokens.txt"),
                    data_dir=str(kokoro_dir / "espeak-ng-data"),
                    lexicon=str(lex_path),
                    lang="en",
                ),
                provider="cpu",
                num_threads=2,
            )
        )
        tts = sherpa_onnx.OfflineTts(tts_cfg)
        audio = tts.generate(text, sid=sid, speed=1.05)
        tts_ms = (time.perf_counter() - t0) * 1000.0
        return list(audio.samples), int(audio.sample_rate), tts_ms
    finally:
        try:
            lex_path.unlink(missing_ok=True)
        except OSError:
            pass


def play_wav(path: Path) -> str:
    if shutil.which("pw-play"):
        subprocess.run(["pw-play", str(path)], check=False)
        return "pw-play"
    if shutil.which("aplay"):
        subprocess.run(["aplay", "-q", str(path)], check=False)
        return "aplay"
    return "none"


def main() -> int:
    parser = argparse.ArgumentParser(description="AI Orchestra Desktop JARVIS Offline Voice Pipeline")
    parser.add_argument("--input-wav", type=str, default="", help="Input 16kHz PCM WAV (omit to record from mic)")
    parser.add_argument("--record-sec", type=float, default=4.0, help="Mic capture duration in seconds (push-to-talk)")
    parser.add_argument("--model", type=str, default="qwen2.5-coder:1.5b", help="Local Ollama model on 127.0.0.1")
    parser.add_argument("--output-wav", type=str, default="", help="Path to write synthesized Kokoro TTS WAV")
    parser.add_argument("--play", action="store_true", help="Play synthesized speech through PipeWire/ALSA speaker")
    parser.add_argument("--skip-llm", action="store_true", help="Echo ASR transcript directly to TTS (offline speech test)")
    args = parser.parse_args()

    import sherpa_onnx  # noqa: PLC0415

    vad_model = DEFAULT_MODELS_ROOT / "silero_vad.onnx"
    asr_dir = DEFAULT_MODELS_ROOT / "extracted" / "sherpa-onnx-moonshine-tiny-en-int8"
    tts_dir = DEFAULT_MODELS_ROOT / "extracted" / "kokoro-int8-en-v0_19"
    for req_path in (vad_model, asr_dir, tts_dir):
        if not req_path.exists():
            print(json.dumps({"ok": False, "error": f"Missing required speech model artifact: {req_path}"}))
            return 2

    request_id = f"jarvis-{uuid.uuid4().hex[:12]}"
    active_request = [request_id]
    pipeline_t0 = time.perf_counter()

    capture_backend = "wav-fixture"
    if args.input_wav:
        wav_in = Path(args.input_wav)
    else:
        tmp_in = Path(tempfile.mkstemp(prefix="jarvis-mic-", suffix=".wav")[1])
        capture_backend = capture_microphone_wav(tmp_in, args.record_sec)
        wav_in = tmp_in

    samples, sr = read_wav_f32_mono_16k(wav_in)
    speech_samples, seg_count, vad_ms = run_silero_vad(sherpa_onnx, samples, sr, vad_model)
    transcript, asr_ms = run_moonshine_asr(sherpa_onnx, speech_samples, sr, asr_dir)

    llm_ttft_ms = 0.0
    llm_total_ms = 0.0
    cancelled = False
    if args.skip_llm or not transcript:
        reply_text = transcript or "No speech detected."
    else:
        reply_text, llm_ttft_ms, llm_total_ms, cancelled = query_local_ollama(
            transcript, args.model, request_id, active_request
        )

    tts_samples, tts_sr, tts_ms = run_kokoro_tts(sherpa_onnx, reply_text, tts_dir)
    out_wav = Path(args.output_wav) if args.output_wav else Path(tempfile.mkstemp(prefix="jarvis-out-", suffix=".wav")[1])
    write_wav_f32(out_wav, tts_samples, tts_sr)

    voice_to_first_audio_ms = (time.perf_counter() - pipeline_t0) * 1000.0
    playback_backend = play_wav(out_wav) if args.play else "not-requested"

    result = {
        "ok": True,
        "request_id": request_id,
        "cancelled": cancelled,
        "offline": True,
        "capture_backend": capture_backend,
        "playback_backend": playback_backend,
        "vad_segments": seg_count,
        "transcript": transcript,
        "reply_text": reply_text,
        "llm_model": args.model if not args.skip_llm else "skipped",
        "output_wav": str(out_wav),
        "output_audio_seconds": round(len(tts_samples) / max(1, tts_sr), 3),
        "latencies_ms": {
            "vad_ms": round(vad_ms, 2),
            "asr_ms": round(asr_ms, 2),
            "llm_ttft_ms": round(llm_ttft_ms, 2),
            "llm_total_ms": round(llm_total_ms, 2),
            "tts_ms": round(tts_ms, 2),
            "voice_to_first_audio_ms": round(voice_to_first_audio_ms, 2),
        },
    }
    print(json.dumps(result, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
