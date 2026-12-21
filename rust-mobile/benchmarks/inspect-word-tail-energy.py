#!/usr/bin/env python3
"""Measure waveform energy between two existing word-end estimates.

This is a signal diagnostic, not voice activity detection or a source of word
boundaries. All frame ranges are interpreted on the retained PCM16 timeline.
"""
import argparse
import hashlib
import json
import math
import struct
import wave
from pathlib import Path

THRESHOLDS = (0.001, 0.003, 0.01)


def rms(samples):
    if not samples:
        raise ValueError("RMS window is empty")
    return math.sqrt(sum(value * value for value in samples) / len(samples)) / 32768


def measure(samples, rate, start, end):
    if not isinstance(rate, int) or rate <= 0 or not 0 <= start < end <= len(samples):
        raise ValueError("invalid PCM interval")
    ten = max(1, round(rate * 0.1))
    width = max(1, round(rate * 0.02))
    region = samples[start:end]
    windows = [region[i:i + width] for i in range(0, len(region), width)]
    levels = [(rms(window), len(window)) for window in windows]
    return {
        "start_frame": start, "end_frame": end,
        "duration_ms": (end - start) * 1000 / rate,
        "rms_full": rms(region),
        "peak_abs": max(abs(value) for value in region) / 32768,
        "previous_100ms_rms": rms(samples[max(0, start - ten):start]) if start else None,
        "first_100ms_rms": rms(region[:ten]),
        "last_100ms_rms": rms(region[-ten:]),
        # Weight partial windows by frame count so the last partial window does
        # not count as much as a complete 20 ms window.
        "rms_window_ms": 20,
        "fraction_frames_in_windows_below_rms": {
            str(level): sum(length for value, length in levels if value < level) / len(region)
            for level in THRESHOLDS
        },
    }


def inspect(report, audio_root):
    if report.get("status") != "complete" or not isinstance(report.get("rows"), list) or not report["rows"]:
        raise ValueError("expected a complete nonempty cross-check report")
    results = []
    for row in report["rows"]:
        name = row["audio_file"]
        if Path(name).name != name:
            raise ValueError("audio filename must be a basename")
        path = audio_root / name
        blob = path.read_bytes()
        digest = hashlib.sha256(blob).hexdigest()
        if digest != row["audio_sha256"]:
            raise ValueError(f"{name}: audio SHA-256 mismatch")
        with wave.open(str(path), "rb") as audio:
            if audio.getnchannels() != 1 or audio.getsampwidth() != 2 or audio.getcomptype() != "NONE":
                raise ValueError(f"{name}: expected mono PCM16")
            rate, count = audio.getframerate(), audio.getnframes()
            raw = audio.readframes(count)
        if count != row["frames"] or len(raw) != count * 2 or rate != 24000:
            raise ValueError(f"{name}: unexpected frame count or sample rate")
        samples = struct.unpack(f"<{count}h", raw)
        words = row.get("words")
        if not isinstance(words, list) or not words:
            raise ValueError(f"{name}: missing word estimates")
        word = words[-1]
        ctc_end = word["ctc_seconds"][1]
        model_end = word["model_samples"][1]
        if not isinstance(ctc_end, (int, float)) or not math.isfinite(ctc_end) or not isinstance(model_end, int):
            raise ValueError(f"{name}: invalid end estimate")
        start = round(ctc_end * rate)
        results.append({"audio_file": name, "audio_sha256": digest,
                        "word": word["text"], **measure(samples, rate, start, model_end)})
    return {"method": "PCM16 RMS in interval [CTC end, Leokani model end)",
            "limitations": ["CTC and model ends are estimates, not labels",
                            "low waveform energy does not identify phonetic speech boundaries",
                            "PCM16 quantization and arbitrary thresholds affect these observations",
                            "five host-generated English sentences do not establish device or listening quality"],
            "rows": results}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    parser.add_argument("audio_root", type=Path)
    args = parser.parse_args()
    try:
        report = json.loads(args.report.read_text(encoding="utf-8"))
        print(json.dumps(inspect(report, args.audio_root), indent=2))
    except (OSError, ValueError, KeyError, TypeError, wave.Error) as error:
        parser.exit(1, f"error: {error}\n")


if __name__ == "__main__":
    main()
