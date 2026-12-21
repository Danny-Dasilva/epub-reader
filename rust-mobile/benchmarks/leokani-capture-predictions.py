#!/usr/bin/env python3
"""Convert a Leokani capture to predictions only when every reference word matches."""
import argparse
import json
import re
import sys
from pathlib import Path


def convert(reference, capture):
    digest = capture.get("audio_sha256")
    rate = capture.get("sample_rate")
    if (not isinstance(digest, str) or not re.fullmatch(r"[0-9a-f]{64}", digest) or
            not isinstance(rate, int) or isinstance(rate, bool) or rate <= 0 or
            reference.get("audio_sha256") != digest or
            reference.get("sample_rate") != rate or
            reference.get("frames") != capture.get("frames")):
        raise ValueError("reference and capture audio identity or sample rate differ")
    text = capture.get("text")
    if not isinstance(text, str):
        raise ValueError("capture lacks source text")
    encoded = text.encode("utf-8")
    references = reference.get("words")
    runs = capture.get("synthesis", {}).get("runs")
    if not isinstance(references, list) or not references or not isinstance(runs, list) or len(runs) != 1:
        raise ValueError("expected reference words and one synthesis run")
    words = runs[0].get("words")
    if not isinstance(words, list) or len(words) != len(references):
        raise ValueError("prediction word count differs; map ambiguous or missing words manually")
    entries = []
    seen = set()
    last_source_end = last_sample_end = 0
    frames = capture.get("frames")
    if not isinstance(frames, int) or isinstance(frames, bool) or frames <= 0:
        raise ValueError("invalid audio frame count")
    for reference_word, predicted_word in zip(references, words):
        identifier = reference_word.get("id")
        start_end = predicted_word.get("source")
        samples = predicted_word.get("samples")
        if not isinstance(identifier, str) or not identifier or identifier in seen:
            raise ValueError("reference word IDs must be nonempty and unique")
        seen.add(identifier)
        for interval in (start_end, samples):
            if (not isinstance(interval, list) or len(interval) != 2 or
                    any(not isinstance(v, int) or isinstance(v, bool) for v in interval) or
                    interval[0] < 0 or interval[0] >= interval[1]):
                raise ValueError("invalid source or sample interval")
        if (start_end[0] < last_source_end or start_end[1] > len(encoded) or
                samples[0] < last_sample_end or samples[1] > frames):
            raise ValueError("unordered or out-of-range word interval")
        try:
            source_word = encoded[start_end[0]:start_end[1]].decode("utf-8")
        except UnicodeDecodeError as error:
            raise ValueError("word range splits a UTF-8 character") from error
        if reference_word.get("text") != source_word or predicted_word.get("text") != source_word:
            raise ValueError(f"reference word {identifier} does not exactly match source")
        # Preserve the matched source word so a later merge can detect an
        # independently edited or reordered annotation using the same IDs.
        entries.append({"id": identifier, "text": source_word, "predicted": samples})
        last_source_end, last_sample_end = start_end[1], samples[1]
    return {"audio_sha256": capture["audio_sha256"], "sample_rate": capture["sample_rate"], "words": entries}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("capture", type=Path)
    args = parser.parse_args()
    try:
        print(json.dumps(convert(json.loads(args.reference.read_text()), json.loads(args.capture.read_text())), indent=2))
    except (OSError, ValueError, TypeError, AttributeError, KeyError, json.JSONDecodeError) as error:
        parser.exit(1, f"conversion failed: {error}\n")


if __name__ == "__main__":
    sys.exit(main())
