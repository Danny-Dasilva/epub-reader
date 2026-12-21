#!/usr/bin/env python3
"""Check one fixed Leokani fixture at each reader generation-speed preset.

Requires numpy and onnxruntime. This checks model output structure, not audio
quality, word-to-source mapping, Android behavior or general speed monotonicity.
"""
import argparse
import hashlib
import json
from pathlib import Path

import numpy as np
import onnxruntime as ort


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("model", type=Path)
    parser.add_argument("config", type=Path)
    args = parser.parse_args()
    vocabulary = json.loads(args.config.read_text())["vocab"]
    # A known fixture consisting entirely of single-codepoint graphemes.
    phrase = "həlˈO wˈɜɹld."
    if any(char not in vocabulary for char in phrase):
        raise SystemExit("fixture contains an unsupported phoneme")
    ids = np.array([[0, *(vocabulary[char] for char in phrase), 0]], dtype=np.int64)
    session = ort.InferenceSession(str(args.model), providers=["CPUExecutionProvider"])
    rows = []
    previous = None
    for speed in (0.9, 1.0, 1.1, 1.25, 1.5):
        mag, phase, durations = session.run(None, {"ids": ids, "speed": np.array([speed], dtype=np.float32)})
        durations = durations.reshape(-1)
        frames = mag.shape[-1]
        if (mag.shape != phase.shape or frames <= 0 or not np.isfinite(mag).all()
                or not np.isfinite(phase).all() or len(durations) != ids.shape[1]
                or np.any(durations < 0) or int(durations.sum()) != frames):
            raise SystemExit(f"invalid model output at {speed}x")
        if previous is not None and frames > previous:
            raise SystemExit(f"fixture became longer at {speed}x")
        rows.append({"speed": speed, "frames": frames, "durations": len(durations),
                     "zero_durations": int((durations == 0).sum())})
        previous = frames
    print(json.dumps({"model_sha256": hashlib.sha256(args.model.read_bytes()).hexdigest(),
                      "config_sha256": hashlib.sha256(args.config.read_bytes()).hexdigest(),
                      "onnxruntime": ort.__version__, "results": rows}, indent=2))


if __name__ == "__main__":
    main()
