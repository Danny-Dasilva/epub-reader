#!/usr/bin/env python3
"""Compare saved float32 logits; exact frame ranges are reported separately."""
import hashlib
import json
import math
import struct
import sys
from pathlib import Path


def compare(left: bytes, right: bytes) -> dict:
    if not left or len(left) != len(right) or len(left) % 4:
        raise ValueError("logit buffers must be equally sized nonempty f32 arrays")
    count = different = 0
    total = maximum = 0.0
    for (a,), (b,) in zip(struct.iter_unpack("<f", left), struct.iter_unpack("<f", right)):
        if not math.isfinite(a) or not math.isfinite(b):
            raise ValueError("non-finite logit")
        count += 1
        different += a != b
        delta = abs(a - b)
        total += delta
        maximum = max(maximum, delta)
    return {"count": count, "different_values": different, "max_abs_difference": maximum,
            "mean_abs_difference": total / count,
            "left_sha256": hashlib.sha256(left).hexdigest(),
            "right_sha256": hashlib.sha256(right).hexdigest()}


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: compare.py LEFT_F32LE RIGHT_F32LE")
    print(json.dumps(compare(Path(sys.argv[1]).read_bytes(), Path(sys.argv[2]).read_bytes()), indent=2))
