#!/usr/bin/env python3
"""Compare two independent timing estimates on retained Leokani waveforms.

Neither model supplies acoustic ground truth. This tool records disagreement
and missing source mappings; it does not select a winner or correct timings.
"""
import argparse
import hashlib
import json
import math
import os
import struct
import subprocess
import tempfile
import wave
from pathlib import Path

TEXTS = (
    "The lighthouse shines brightly",
    "The reader watched the waves and waited for the morning",
    "We heard the wind before the rain began",
    "A small bird crossed the quiet garden",
    "When the train arrived the travelers returned home",
)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--speaker", type=Path, required=True)
    p.add_argument("--aligner", type=Path, required=True)
    p.add_argument("--model", type=Path, required=True)
    p.add_argument("--config", type=Path, required=True)
    p.add_argument("--g2p", type=Path, required=True)
    p.add_argument("--espeak", type=Path, required=True)
    p.add_argument("--ctc", type=Path, required=True)
    p.add_argument("--vocab", type=Path, required=True)
    p.add_argument("--output", type=Path, required=True)
    args = p.parse_args()
    args.output.mkdir(parents=True, exist_ok=False)
    report = {"schema": 1, "status": "incomplete", "rows": [], "artifacts": {
        name: digest(getattr(args, name)) for name in ("speaker", "aligner", "model", "config", "espeak", "ctc", "vocab")},
        "g2p_sha256": {name: digest(args.g2p / name) for name in (
            "context.onnx", "oov-encoder.onnx", "oov-decoder.onnx", "leokani-g2p.data", "leokani-g2p-words.data")},
        "limitations": ["Both systems are estimates; neither is a human acoustic reference.",
                        "CTC uses quantized 16-bit WAV; model intervals refer to the same samples before quantization.",
                        "Small English-only convenience corpus and host execution do not establish phone performance or listening quality."]}
    env = dict(os.environ, BENCH_REPEATS="1")
    for i, text in enumerate(TEXTS):
        wav = args.output / f"{i:02}.wav"
        proc = subprocess.run([str(args.speaker), str(args.model), str(args.config), str(args.g2p), str(args.espeak), text, str(wav)],
                              check=True, capture_output=True, text=True, env=env)
        speech = json.loads(proc.stdout)
        if speech.get("sample_rate") != 24000 or len(speech.get("runs", [])) != 1:
            raise ValueError("expected one 24 kHz synthesis run")
        with wave.open(str(wav), "rb") as f:
            if f.getnchannels() != 1 or f.getsampwidth() != 2 or f.getframerate() != 24000:
                raise ValueError("expected 24 kHz mono PCM16")
            frames, data = f.getnframes(), f.readframes(f.getnframes())
        values = struct.unpack(f"<{frames}h", data)
        with tempfile.NamedTemporaryFile(suffix=".f32") as raw:
            raw.write(struct.pack(f"<{frames}f", *(sample / 32768.0 for sample in values)))
            raw.flush()
            aligned = subprocess.run([str(args.aligner), str(args.ctc), str(args.vocab), raw.name, text],
                                     check=True, capture_output=True, text=True, env=env)
        ctc = json.loads(aligned.stdout)
        predicted = speech["runs"][0].get("words")
        # Human annotators can use the separate plain transcript without
        # opening a predictions file; the capture is for post-label merging.
        (args.output / f"{i:02}.words.txt").write_text("\n".join(text.split()) + "\n")
        capture = {"schema": 1, "text": text, "audio_sha256": digest(wav),
                   "sample_rate": 24000, "frames": frames, "synthesis": speech,
                   "limitation": "Model-derived predictions; not human annotation."}
        (args.output / f"{i:02}.capture.json").write_text(json.dumps(capture, indent=2) + "\n")
        comparison = []
        if predicted is not None:
            if len(predicted) != len(ctc["words"]):
                raise ValueError("different word counts cannot be safely compared")
            previous_samples = 0
            previous_seconds = 0.0
            for model, ctc_word in zip(predicted, ctc["words"]):
                if model["text"] != ctc_word["text"] or model["source"] != ctc_word["source"]:
                    raise ValueError("source words or UTF-8 ranges differ")
                samples = model.get("samples")
                start, end = ctc_word.get("start"), ctc_word.get("end")
                if (not isinstance(samples, list) or len(samples) != 2 or
                        any(type(v) is not int for v in samples) or
                        not previous_samples <= samples[0] < samples[1] <= frames or
                        any(type(v) not in (int, float) or not math.isfinite(v) for v in (start, end)) or
                        not previous_seconds <= start < end <= frames / 24000):
                    raise ValueError("invalid, unordered or out-of-range timing")
                previous_samples, previous_seconds = samples[1], end
                comparison.append({"text": model["text"], "source": model["source"],
                    "model_samples": model["samples"], "ctc_seconds": [ctc_word["start"], ctc_word["end"]],
                    "start_delta_ms": 1000 * (model["samples"][0] / 24000 - ctc_word["start"]),
                    "end_delta_ms": 1000 * (model["samples"][1] / 24000 - ctc_word["end"])})
        report["rows"].append({"text": text, "audio_file": wav.name, "audio_sha256": digest(wav),
                               "frames": frames, "frontend": speech["runs"][0]["backend"],
                               "fallback_reason": speech["runs"][0].get("fallback_reason"),
                               "model_words_available": predicted is not None, "words": comparison})
        (args.output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    report["status"] = "complete"
    (args.output / "report.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
