#!/usr/bin/env python3
"""Prepare blinded word annotation for one experimental Phonon alignment.

The timing estimates are not acoustic labels. `prepare` preserves one exact
waveform identity and a spoken transcript without exposing predicted times;
`predictions` runs only after annotation and refuses mismatched audio or text.
"""
import argparse
import array
import hashlib
import json
import math
import struct
import sys
import wave
from pathlib import Path


def prepare(raw_path, index, output):
    raw = json.loads(raw_path.read_text())
    rate = raw["sample_rate"]
    case = raw["cases"][index]
    if not isinstance(rate, int) or rate <= 0:
        raise ValueError("invalid sample rate")
    data = Path(case["pcm_path"]).read_bytes()
    if len(data) % 4 or len(data) // 4 != case["samples"]:
        raise ValueError("PCM byte length differs from benchmark result")
    pcm = array.array("h")
    for (sample,) in struct.iter_unpack("<f", data):
        if not math.isfinite(sample):
            raise ValueError("non-finite PCM")
        pcm.append(round(max(-1.0, min(1.0, sample)) * 32767))
    if sys.byteorder != "little":
        pcm.byteswap()
    output.mkdir(parents=True, exist_ok=False)
    wav_path = output / "audio.wav"
    with wave.open(str(wav_path), "wb") as wav:
        wav.setparams((1, 2, rate, len(pcm), "NONE", "not compressed"))
        wav.writeframes(pcm.tobytes())
    words = case["words"]
    if not words or any(not isinstance(w.get("spoken"), str) or not w["spoken"] for w in words):
        raise ValueError("missing spoken transcript")
    (output / "spoken.txt").write_text("\n".join(w["spoken"] for w in words) + "\n")
    (output / "source.txt").write_text(case["text"] + "\n")
    manifest = {"schema": 1, "sample_rate": rate, "frames": case["samples"],
                "audio_sha256": hashlib.sha256(wav_path.read_bytes()).hexdigest(),
                "float_pcm_sha256": hashlib.sha256(data).hexdigest(),
                "raw_result_sha256": hashlib.sha256(raw_path.read_bytes()).hexdigest(),
                "case_index": index, "conversion": "clamp float PCM to [-1,1], round to signed PCM16",
                "limitation": "Predictions were generated on float PCM. Listen and verify the transcript before labeling; labels are independent of model estimates."}
    (output / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")


def predictions(reference, manifest, raw, kind):
    for key in ("audio_sha256", "sample_rate", "frames"):
        if reference.get(key) != manifest.get(key):
            raise ValueError(f"reference {key} differs from prepared audio")
    if not isinstance(manifest.get("sample_rate"), int) or manifest["sample_rate"] <= 0:
        raise ValueError("invalid sample rate")
    case = raw["cases"][manifest["case_index"]]
    if case["samples"] != manifest["frames"] or raw["sample_rate"] != manifest["sample_rate"]:
        raise ValueError("raw case differs from audio manifest")
    words, refs = case["words"], reference.get("words")
    if not isinstance(refs, list) or len(words) != len(refs):
        raise ValueError("transcript count differs; map the annotation manually")
    output, seen, previous_end = [], set(), 0
    for word, ref in zip(words, refs):
        identifier = ref.get("id")
        if not isinstance(identifier, str) or not identifier or identifier in seen or ref.get("text") != word["spoken"]:
            raise ValueError("IDs or spoken transcript differ; map the annotation manually")
        seen.add(identifier)
        a, b = word[kind + "_start"], word[kind + "_end"]
        if not all(isinstance(v, (int, float)) and math.isfinite(v) for v in (a, b)):
            raise ValueError("invalid alignment times")
        start, end = round(a * manifest["sample_rate"]), round(b * manifest["sample_rate"])
        if not previous_end <= start < end <= manifest["frames"]:
            raise ValueError("invalid or overlapping prediction interval")
        previous_end = end
        output.append({"id": identifier, "predicted": [start, end]})
    return {"audio_sha256": manifest["audio_sha256"], "sample_rate": manifest["sample_rate"], "words": output}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    p = sub.add_parser("prepare")
    p.add_argument("raw", type=Path); p.add_argument("index", type=int); p.add_argument("output", type=Path)
    p = sub.add_parser("predictions")
    p.add_argument("reference", type=Path); p.add_argument("manifest", type=Path); p.add_argument("raw", type=Path)
    p.add_argument("--kind", choices=("full", "window"), required=True)
    args = parser.parse_args()
    try:
        if args.command == "prepare":
            prepare(args.raw, args.index, args.output)
        else:
            manifest = json.loads(args.manifest.read_text())
            if hashlib.sha256(args.raw.read_bytes()).hexdigest() != manifest.get("raw_result_sha256"):
                raise ValueError("raw alignment result changed")
            print(json.dumps(predictions(json.loads(args.reference.read_text()), manifest,
                                         json.loads(args.raw.read_text()), args.kind), indent=2))
    except (OSError, ValueError, TypeError, KeyError, IndexError, json.JSONDecodeError, wave.Error) as error:
        parser.exit(1, f"annotation preparation failed: {error}\n")


if __name__ == "__main__":
    main()
