#!/usr/bin/env python3
"""Prepare a fixed 16 kHz speech input and native reference logits."""
import argparse
import hashlib
import json
import wave
from pathlib import Path
import numpy as np
import onnxruntime as ort


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


p = argparse.ArgumentParser(description=__doc__)
p.add_argument("wav", type=Path)
p.add_argument("model", type=Path)
p.add_argument("output", type=Path)
args = p.parse_args()
args.output.mkdir(parents=True, exist_ok=False)
with wave.open(str(args.wav), "rb") as wav:
    if (wav.getnchannels(), wav.getsampwidth(), wav.getframerate()) != (1, 2, 24000):
        p.error("expected mono 16-bit 24 kHz PCM WAV")
    pcm = np.frombuffer(wav.readframes(wav.getnframes()), dtype="<i2").astype(np.float32) / 32768
# Deliberately simple resampling for runtime feasibility only. This is not
# the native reader's band-limited downsampler and must not be used for timing.
positions = np.arange(len(pcm) * 2 // 3, dtype=np.float64) * 1.5
samples = np.interp(positions, np.arange(len(pcm)), pcm).astype(np.float32)
samples = ((samples - samples.mean()) / np.sqrt(samples.var() + 1e-7)).astype("<f4")
session = ort.InferenceSession(str(args.model), providers=["CPUExecutionProvider"])
logits = np.asarray(session.run(["logits"], {"input_values": samples[None, :]})[0], dtype="<f4")
samples.tofile(args.output / "input.f32")
logits.tofile(args.output / "native-logits.f32")
(args.output / "manifest.json").write_text(json.dumps({
    "input_samples": len(samples), "logit_shape": list(logits.shape),
    "wav_sha256": sha(args.wav), "model_sha256": sha(args.model),
    "input_sha256": sha(args.output / "input.f32"),
    "native_logits_sha256": sha(args.output / "native-logits.f32"),
    "native_onnxruntime": ort.__version__,
    "limitation": "Simple-resampled runtime probe, not production preprocessing or acoustic word accuracy."
}, indent=2) + "\n")
