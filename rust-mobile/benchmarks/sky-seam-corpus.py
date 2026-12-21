#!/usr/bin/env python3
"""Offline Sky/CTC seam feasibility probe; never modifies app playback."""
import argparse
import hashlib
import json
import os
import re
import subprocess
import tempfile
import wave
from pathlib import Path

import numpy as np

parser = argparse.ArgumentParser()
for option in ("probe", "model", "espeak", "espeak-data", "align-model", "vocab", "output"):
    parser.add_argument("--" + option, required=True, type=Path)
args = parser.parse_args()
if not os.environ.get("ORT_DYLIB_PATH"):
    parser.error("set ORT_DYLIB_PATH to the host ONNX Runtime library")
fixtures = json.loads(Path(__file__).with_name("sky-seam-corpus.json").read_text())
args.output.mkdir(parents=True, exist_ok=False)
rate = 24000
limit, guard, threshold = rate // 4, round(rate * 0.12), 0.001
rows, audio = [], []
with tempfile.TemporaryDirectory(prefix="narrator-sky-corpus-") as temporary:
    for fixture in fixtures:
        out = Path(temporary) / (fixture["id"] + ".f32")
        common = [str(args.probe), str(args.model)]
        synth = subprocess.run(common + ["--stream-text", fixture["text"], str(args.espeak),
                               str(args.espeak_data), str(out)], capture_output=True, text=True, timeout=120)
        if synth.returncode:
            rows.append({**fixture, "synthesis": "failed", "error": synth.stderr.strip()[-500:]})
            audio.append(None)
            continue
        pcm = np.fromfile(out, "<f4")
        if not len(pcm) or not np.isfinite(pcm).all():
            raise ValueError("invalid PCM: " + fixture["id"])
        align = subprocess.run(common + ["--align-text", fixture["text"], str(args.espeak),
                               str(args.espeak_data), str(args.align_model), str(args.vocab)],
                               capture_output=True, text=True, timeout=120)
        row = {**fixture, "synthesis": "ok", "frames": len(pcm),
               "pcm_sha256": hashlib.sha256(pcm.tobytes()).hexdigest()}
        intervals = []
        for line in align.stdout.splitlines():
            m = re.fullmatch(r"(\d+)\.\.(\d+) (\d+\.\d+)\.\.(\d+\.\d+)", line)
            if m:
                intervals.append([int(m[1]), int(m[2]), round(float(m[3]) * rate), round(float(m[4]) * rate)])
        count = re.search(r"^samples=(\d+)$", align.stdout, re.MULTILINE)
        source = fixture["text"]
        boundaries = {0}
        byte_offset = 0
        for char in source:
            byte_offset += len(char.encode("utf-8"))
            boundaries.add(byte_offset)
        if align.returncode or not count or int(count[1]) != len(pcm) or not intervals:
            row.update(alignment="unavailable", alignment_error=align.stderr.strip()[-500:])
        elif any(not (a < b and a in boundaries and b in boundaries and 0 <= c < d <= len(pcm))
                 for a, b, c, d in intervals) or any(
            a[1] > b[0] or a[3] > b[2] for a, b in zip(intervals, intervals[1:])):
            row.update(alignment="invalid")
        else:
            row.update(alignment="ok", word_intervals=intervals)
            above = np.flatnonzero(np.abs(pcm[::-1]) > threshold)
            low_tail = int(above[0]) if len(above) else len(pcm)
            allowed = max(0, len(pcm) - intervals[-1][3] - guard)
            row.update(low_tail_frames=low_tail, allowed_guard_frames=allowed,
                       proposed_tail_trim_frames=min(limit, low_tail, allowed))
        rows.append(row)
        audio.append(pcm)

# Only trim a boundary when both adjacent sentences synthesized and aligned.
available = [pcm for pcm in audio if pcm is not None]
if not available:
    raise ValueError("no synthesized audio")
peak = max(float(np.max(np.abs(x))) for x in available)
gain = min(1., 0.8 / peak) if peak else 1.
original, candidate = [], []
for index, (row, pcm) in enumerate(zip(rows, audio)):
    if pcm is None:
        continue
    trim = (row.get("proposed_tail_trim_frames", 0)
            if index + 1 < len(rows) and rows[index + 1].get("alignment") == "ok"
            and audio[index + 1] is not None else 0)
    if trim:
        left = round(float(pcm[-trim - 1]) * gain * 32767)
        right = round(float(audio[index + 1][0]) * gain * 32767)
        row["candidate_join_jump_pcm16"] = abs(left - right)
        if row["candidate_join_jump_pcm16"] > 8:
            row["trim_rejected"] = "join jump exceeds eight PCM16 units"
            trim = 0
    row["applied_offline_trim_frames"] = trim
    original.append(pcm)
    candidate.append(pcm[:-trim] if trim else pcm)
for name, pieces in (("original.wav", original), ("candidate.wav", candidate)):
    samples = np.concatenate(pieces).astype(np.float64) * gain
    if np.max(np.abs(samples)) > 1.:
        raise ValueError("output would clip")
    with wave.open(str(args.output / name), "wb") as wav:
        wav.setnchannels(1); wav.setsampwidth(2); wav.setframerate(rate)
        wav.writeframes(np.rint(samples * 32767).astype("<i2").tobytes())
(args.output / "results.json").write_text(json.dumps({"sample_rate": rate, "gain": gain,
    "threshold": threshold, "guard_frames": guard, "max_trim_frames": limit, "sentences": rows}, indent=2) + "\n")
