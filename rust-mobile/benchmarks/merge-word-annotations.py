#!/usr/bin/env python3
"""Join reference marks and predictions by ID and exact word text."""
import argparse
import json
import re
import sys
from pathlib import Path


def merge(reference, predictions, *, allow_id_only=False):
    digest = reference.get("audio_sha256")
    rate = reference.get("sample_rate")
    if (not isinstance(digest, str) or not re.fullmatch(r"[0-9a-f]{64}", digest) or
            not isinstance(rate, int) or isinstance(rate, bool) or rate <= 0 or
            digest != predictions.get("audio_sha256") or rate != predictions.get("sample_rate")):
        raise ValueError("audio hash and sample rate must match")
    words = reference.get("words")
    predicted_words = predictions.get("words")
    if not isinstance(words, list) or not words or not isinstance(predicted_words, list):
        raise ValueError("both inputs need word lists")

    def word_text(word, label):
        if "text" not in word:
            if allow_id_only:
                return None
            raise ValueError(f"{label} must include word text; use --allow-id-only for legacy data")
        text = word["text"]
        if not isinstance(text, str) or not text.strip():
            raise ValueError(f"{label} has invalid word text")
        return text

    by_id = {}
    for word in predicted_words:
        key = word.get("id")
        if not isinstance(key, str) or not key or key in by_id:
            raise ValueError("prediction IDs must be nonempty and unique")
        interval = word.get("predicted")
        if interval is not None and (not isinstance(interval, list) or len(interval) != 2 or
                any(not isinstance(v, int) or isinstance(v, bool) for v in interval) or
                interval[0] < 0 or interval[0] >= interval[1]):
            raise ValueError(f"invalid predicted interval for {key}")
        by_id[key] = (word_text(word, f"prediction {key}"), interval)
    seen = set()
    combined = []
    for word in words:
        key = word.get("id")
        if not isinstance(key, str) or not key or key in seen:
            raise ValueError("reference IDs must be nonempty and unique")
        seen.add(key)
        text = word_text(word, f"reference {key}")
        predicted = by_id.get(key)
        if predicted is not None:
            predicted_text, interval = predicted
            # Compatibility permits absent labels, never conflicting labels.
            if text is not None and predicted_text is not None and text != predicted_text:
                raise ValueError(f"word text mismatch for {key}")
        else:
            interval = None
        combined.append({**word, "predicted": interval})
    if by_id.keys() - seen:
        raise ValueError("predictions contain IDs absent from the reference")
    return {**reference, "words": combined}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("predictions", type=Path)
    parser.add_argument("--allow-id-only", action="store_true",
                        help="allow legacy entries with missing text; IDs alone cannot verify word correspondence")
    args = parser.parse_args()
    try:
        combined = merge(json.loads(args.reference.read_text()), json.loads(args.predictions.read_text()),
                         allow_id_only=args.allow_id_only)
        print(json.dumps(combined, indent=2))
    except (OSError, ValueError, TypeError, AttributeError, json.JSONDecodeError) as error:
        parser.exit(1, f"merge failed: {error}\n")


if __name__ == "__main__":
    sys.exit(main())
