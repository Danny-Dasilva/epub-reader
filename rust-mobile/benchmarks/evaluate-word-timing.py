#!/usr/bin/env python3
"""Compare predicted word intervals with independently annotated audio frames."""
import argparse
import hashlib
import json
import math
import statistics
import wave
from pathlib import Path


def validate_wav_frames(path, data):
    """Cross-check supported PCM WAVs only when no resampling is involved.

    Other audio formats and WAV encodings remain supported by the evaluator;
    the browser may have decoded/resampled them to the annotation rate.
    """
    if "frames" not in data:
        return
    try:
        with wave.open(str(path), "rb") as audio:
            rate, frames = audio.getframerate(), audio.getnframes()
    except (wave.Error, EOFError):
        return
    if rate == data.get("sample_rate") and frames != data["frames"]:
        raise ValueError("annotation frame count does not match PCM WAV header")


def evaluate(data, audio_hash):
    if data.get("audio_sha256") != audio_hash:
        raise ValueError("audio hash does not match annotation")
    rate = data.get("sample_rate")
    if not isinstance(rate, int) or isinstance(rate, bool) or rate <= 0:
        raise ValueError("sample_rate must be a positive integer")
    words = data.get("words")
    if not isinstance(words, list) or not words:
        raise ValueError("words must be a nonempty list")
    frames = data.get("frames")
    if frames is not None and (not isinstance(frames, int) or isinstance(frames, bool) or frames <= 0):
        raise ValueError("frames must be a positive integer when present")
    seen, errors, prediction_order_violations = set(), [], []
    reference_end = 0
    previous_prediction = None
    for word in words:
        key = word.get("id")
        if not isinstance(key, str) or not key or key in seen:
            raise ValueError("word ids must be nonempty and unique")
        seen.add(key)
        def interval(name, optional=False):
            value = word.get(name)
            if value is None and optional:
                return None
            if (not isinstance(value, list) or len(value) != 2 or
                    any(not isinstance(x, int) or isinstance(x, bool) for x in value) or
                    value[0] < 0 or value[0] >= value[1] or
                    (frames is not None and value[1] > frames)):
                raise ValueError(f"{key}: invalid {name} frame interval")
            return value
        reference = interval("reference")
        if reference[0] < reference_end:
            raise ValueError(f"{key}: references must be ordered and non-overlapping")
        reference_end = reference[1]
        predicted = interval("predicted", optional=True)
        if predicted is not None:
            if previous_prediction is not None and predicted[0] < previous_prediction[1]:
                prediction_order_violations.append({"previous_id": previous_prediction[0], "id": key})
            previous_prediction = (key, predicted[1])
            errors.append({"id": key, "start_ms": (predicted[0] - reference[0]) * 1000 / rate,
                           "end_ms": (predicted[1] - reference[1]) * 1000 / rate})
    def summary(name):
        signed = [error[name] for error in errors]
        if not signed:
            return None
        vals = [abs(value) for value in signed]
        vals.sort()
        return {"mean_signed_ms": statistics.mean(signed), "median_signed_ms": statistics.median(signed),
                "early_words": sum(value < 0 for value in signed),
                "exact_words": sum(value == 0 for value in signed),
                "late_words": sum(value > 0 for value in signed),
                "mean_absolute_ms": statistics.mean(vals), "median_absolute_ms": statistics.median(vals),
                "p90_absolute_ms": vals[math.ceil(.9 * len(vals)) - 1],
                "within_100ms_fraction": sum(value <= 100 for value in vals) / len(vals)}
    # A word succeeds only when *both* of its boundaries are close. Report
    # the denominator explicitly: missing predictions must not disappear from
    # the full-set result, even though their error is undefined.
    joint = {}
    for threshold in (50, 100, 200):
        passed = sum(abs(error["start_ms"]) <= threshold and abs(error["end_ms"]) <= threshold
                     for error in errors)
        joint[str(threshold)] = {"passed_words": passed,
                                 "matched_fraction": passed / len(errors) if errors else None,
                                 "all_reference_fraction": passed / len(words)}
    return {"reference_words": len(words), "matched_words": len(errors),
            "coverage": len(errors) / len(words), "start": summary("start_ms"),
            "end": summary("end_ms"), "both_boundaries_within_ms": joint,
            "prediction_order_violations": prediction_order_violations, "errors": errors}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("annotation", type=Path)
    parser.add_argument("audio", type=Path, help="the exact audio file used for annotation")
    args = parser.parse_args()
    try:
        data = json.loads(args.annotation.read_text())
        digest = hashlib.sha256(args.audio.read_bytes()).hexdigest()
        validate_wav_frames(args.audio, data)
        print(json.dumps(evaluate(data, digest), indent=2))
    except (OSError, ValueError, TypeError, AttributeError, json.JSONDecodeError) as error:
        parser.exit(1, f"evaluation failed: {error}\n")


if __name__ == "__main__":
    main()
