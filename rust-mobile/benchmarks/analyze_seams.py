#!/usr/bin/env python3
"""Measure possible seam defects between separately generated PCM WAVs.

This is a diagnostic, not a substitute for listening or an acoustic alignment
test. It accepts mono 16-bit uncompressed WAVs at a common sample rate.
"""

import argparse
import json
import math
import struct
import wave


def read_wav(path):
    with wave.open(path, "rb") as f:
        if f.getnchannels() != 1 or f.getsampwidth() != 2 or f.getcomptype() != "NONE":
            raise ValueError(f"{path}: expected mono 16-bit PCM WAV")
        rate = f.getframerate()
        data = f.readframes(f.getnframes())
    samples = [s / 32768.0 for (s,) in struct.iter_unpack("<h", data)]
    if not samples:
        raise ValueError(f"{path}: empty WAV")
    return rate, samples


def analyze(left, right, rate, threshold):
    def silent_edge(samples, level=threshold):
        count = 0
        for sample in samples:
            if abs(sample) > level:
                break
            count += 1
        return count

    if not left or not right or rate <= 0:
        raise ValueError("nonempty PCM chunks and a positive sample rate are required")
    if not math.isfinite(threshold) or not 0 <= threshold < 1:
        raise ValueError("threshold must be finite and in [0, 1)")
    window = max(1, round(rate * 0.020))
    before, after = left[-window:], right[:window]
    step = abs(left[-1] - right[0])
    local_window = max(2, round(rate * 0.100))
    local_left, local_right = left[-local_window:], right[:local_window]
    # Exclude the seam itself so the comparison does not contain the value
    # being ranked. This is a signal diagnostic, not a click detector.
    local_steps = [abs(b - a) for clip in (local_left, local_right)
                   for a, b in zip(clip, clip[1:])]
    if local_steps:
        ordered = sorted(local_steps)
        p99 = ordered[math.ceil(.99 * len(ordered)) - 1]
        # Strict comparison makes zero versus a flat-zero edge report zero,
        # rather than an apparently extreme percentile caused entirely by ties.
        percentile = sum(x < step for x in ordered) / len(ordered)
    else:
        p99 = percentile = None
    sensitivity = []
    for level in sorted({1 / 32768, .001, .01, threshold}):
        left_frames = silent_edge(reversed(left), level)
        right_frames = silent_edge(right, level)
        sensitivity.append({"threshold": level,
            "left_edge_quiet_ms": 1000 * left_frames / rate,
            "right_edge_quiet_ms": 1000 * right_frames / rate,
            "combined_edge_quiet_ms": 1000 * (left_frames + right_frames) / rate})
    return {
        "left_duration_s": len(left) / rate,
        "right_duration_s": len(right) / rate,
        "edge_silence_ms": 1000 * (silent_edge(reversed(left)) + silent_edge(right)) / rate,
        "seam_step": step,
        "local_100ms_step_p99": p99,
        "fraction_local_steps_strictly_smaller_than_seam": percentile,
        "edge_quiet_threshold_sensitivity": sensitivity,
        "left_rms_20ms": math.sqrt(sum(x * x for x in before) / len(before)),
        "right_rms_20ms": math.sqrt(sum(x * x for x in after) / len(after)),
        "clipped_samples": sum(abs(x) >= 32767 / 32768 for x in before + after),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("wav", nargs="+", help="ordered mono PCM WAV chunks")
    parser.add_argument("--silence-threshold", type=float, default=0.001)
    args = parser.parse_args()
    if len(args.wav) < 2:
        parser.error("at least two chunks are required")
    if not 0 <= args.silence_threshold < 1:
        parser.error("silence threshold must be in [0, 1)")
    files = [read_wav(p) for p in args.wav]
    if any(rate != files[0][0] for rate, _ in files):
        parser.error("all files must have the same sample rate")
    rate = files[0][0]
    seams = []
    for i in range(len(files) - 1):
        result = analyze(files[i][1], files[i + 1][1], rate, args.silence_threshold)
        result.update(left=args.wav[i], right=args.wav[i + 1])
        seams.append(result)
    print(json.dumps({"sample_rate": rate, "silence_threshold": args.silence_threshold, "seams": seams}, indent=2))


if __name__ == "__main__":
    main()
