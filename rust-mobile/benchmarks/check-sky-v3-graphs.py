#!/usr/bin/env python3
"""Smoke-check the local Sky v3 duration/decoder graph contract on CPU.

Uses a fixed pre-phonemized synthetic input and zero noise. This is not a
frontend, audio-quality, alignment, mobile-performance or web-parity test.
Requires numpy and onnxruntime; it writes no model or audio files.
"""
import hashlib
import json
import time
from pathlib import Path

import numpy as np
import onnxruntime as ort

root = Path(__file__).resolve().parents[2] / "public/models/inflect/sky-v3"
config = json.loads((root / "config.json").read_text())
inventory = json.loads((root / "symbols.json").read_text())
symbols = inventory["symbols"]
if inventory["count"] != len(symbols):
    raise SystemExit("invalid symbol inventory")
phonemes = "həloʊ"
if not all(symbol in symbols for symbol in phonemes):
    raise SystemExit("fixture contains an unknown phoneme")
ids = [symbols.index(symbol) for symbol in phonemes]
if config["data"]["add_blank"]:
    ids = [part for symbol in ids for part in (0, symbol)] + [0]
tokens = np.asarray([ids], dtype=np.int64)
options = ort.SessionOptions()
options.intra_op_num_threads = 2
options.inter_op_num_threads = 1
duration = ort.InferenceSession(str(root / "onnx/duration.onnx"), options, providers=["CPUExecutionProvider"])
decoder = ort.InferenceSession(str(root / "onnx/decode.onnx"), options, providers=["CPUExecutionProvider"])
start = time.perf_counter()
values = duration.run(None, {"tokens": tokens, "lengths": np.asarray([len(ids)], dtype=np.int64),
                             "length_scale": np.asarray(1.0, dtype=np.float32)})
duration_ms = (time.perf_counter() - start) * 1000
outputs = dict(zip((output.name for output in duration.get_outputs()), values, strict=True))
required = ("m_p_exp", "logs_p_exp", "y_mask")
if not all(name in outputs and np.isfinite(outputs[name]).all() for name in required):
    raise SystemExit("duration output is missing or non-finite")
noise = np.zeros_like(outputs["m_p_exp"], dtype=np.float32)
start = time.perf_counter()
waveform = decoder.run(["waveform"], {name: outputs[name] for name in required} | {
    "zp_noise": noise, "noise_scale": np.asarray(0.667, dtype=np.float32),
})[0]
decode_ms = (time.perf_counter() - start) * 1000
if waveform.size == 0 or not np.isfinite(waveform).all():
    raise SystemExit("decoder produced empty or non-finite samples")
print(json.dumps({"fixture": phonemes, "tokens": len(ids), "frames": int(outputs["y_mask"].shape[2]),
                  "sample_rate": config["data"]["sampling_rate"], "samples": int(waveform.size),
                  "duration_ms": round(duration_ms, 2), "decode_ms": round(decode_ms, 2),
                  "raw_pcm_sha256": hashlib.sha256(waveform.astype("<f4").tobytes()).hexdigest(),
                  "onnxruntime": ort.__version__}, indent=2))
