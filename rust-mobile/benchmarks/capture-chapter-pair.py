#!/usr/bin/env python3
"""Capture matched Phonon chapter-heading inputs and rewritten CTC predictions."""
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
import wave
from pathlib import Path


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as src:
        for block in iter(lambda: src.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def capture(binary, model, aligner, vocab, text, output):
    inputs = {"binary": binary, "model": model / "model.q8.gguf", "config": model / "config.json",
              "tokenizer": model / "tokenizer.json", "voice": model / "default-voice.safetensors",
              "aligner": aligner, "vocab": vocab}
    if os.environ.get("ORT_DYLIB_PATH"):
        inputs["onnx_runtime"] = Path(os.environ["ORT_DYLIB_PATH"])
    hashes = {key: digest(path) for key, path in inputs.items()}
    output.parent.mkdir(parents=True, exist_ok=True)
    output.mkdir()
    tmp = Path(tempfile.mkdtemp(prefix=".working-", dir=output))
    complete = False
    try:
        rewritten, original = tmp / "rewritten.wav", tmp / "original.wav"
        proc = subprocess.run([str(binary), str(model), str(aligner), str(vocab), text,
                               str(rewritten), str(original)], check=True, capture_output=True, text=True)
        result = json.loads(proc.stdout)
        if {key: digest(path) for key, path in inputs.items()} != hashes:
            raise ValueError("model, binary, or runtime changed during capture")
        for path, key in ((rewritten, "frames"), (original, "original_frames")):
            with wave.open(str(path), "rb") as wav:
                if (wav.getnchannels(), wav.getsampwidth(), wav.getframerate()) != (1, 2, 24000):
                    raise ValueError("expected mono 16-bit 24 kHz WAV")
                if wav.getnframes() <= 0 or wav.getnframes() != result.get(key):
                    raise ValueError("WAV frame count does not match synthesis")
        if result.get("source") != text or result.get("sample_rate") != 24000:
            raise ValueError("source or sample rate mismatch")
        source = text.encode("utf-8")
        def mapped(row):
            span = row.get("source")
            if (not isinstance(span, list) or len(span) != 2 or
                any(type(v) is not int for v in span) or not 0 <= span[0] < span[1] <= len(source)):
                raise ValueError("invalid source provenance")
            return source[span[0]:span[1]].decode("utf-8")
        spoken = result.get("spoken_provenance")
        words = result.get("words")
        if not isinstance(spoken, list) or not spoken or not isinstance(words, list) or not words:
            raise ValueError("missing transcript or displayed alignment")
        source_groups = []
        for row in spoken:
            if not isinstance(row.get("spoken"), str) or not row["spoken"] or mapped(row) != row.get("source_text"):
                raise ValueError("invalid spoken provenance")
            if not source_groups or source_groups[-1] != row["source"]:
                source_groups.append(row["source"])
        previous = 0
        for row in words:
            samples = row.get("samples")
            if mapped(row) != row.get("text") or not isinstance(samples, list) or len(samples) != 2 or \
                any(type(v) is not int for v in samples) or not previous <= samples[0] < samples[1] <= result["frames"]:
                raise ValueError("invalid displayed alignment")
            previous = samples[1]
        if [word["source"] for word in words] != source_groups:
            raise ValueError("displayed alignment does not cover spoken source groups")
        manifest = {"schema": 1, "synthesis": result, "inputs_sha256": hashes,
                    "original_sha256": digest(original), "rewritten_sha256": digest(rewritten),
                    "limitation": "Predictions use the same pre-quantized PCM used for rewritten WAV generation; WAV is quantized. Audio not listened to; CTC boundaries are not human labels or speaker timestamps. Original and rewritten text are different model inputs."}
        (tmp / "capture.json").write_text(json.dumps(manifest, indent=2) + "\n")
        (tmp / "stderr.txt").write_text(proc.stderr)
        for name in ("original.wav", "rewritten.wav", "capture.json", "stderr.txt"):
            os.link(tmp / name, output / name)
        complete = True
        return manifest
    finally:
        shutil.rmtree(tmp)
        if not complete:
            shutil.rmtree(output)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("binary", "model", "aligner", "vocab", "output"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--text", required=True)
    args = parser.parse_args()
    try:
        result = capture(args.binary.resolve(), args.model.resolve(), args.aligner.resolve(),
                         args.vocab.resolve(), args.text, args.output.resolve())
        print(json.dumps({"output": str(args.output), "original_sha256": result["original_sha256"],
                          "rewritten_sha256": result["rewritten_sha256"]}, indent=2))
    except (OSError, ValueError, KeyError, TypeError, UnicodeDecodeError, subprocess.CalledProcessError, wave.Error) as error:
        parser.exit(1, f"capture failed: {error}\n")


if __name__ == "__main__":
    main()
