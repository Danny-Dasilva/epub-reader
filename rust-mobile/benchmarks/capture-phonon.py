#!/usr/bin/env python3
"""Capture a single Phonon waveform and CTC estimates for blinded annotation."""
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
import time
import wave
from pathlib import Path


def sha256(path):
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def capture(binary, model, aligner, vocab, text, output):
    if not text.strip():
        raise ValueError("text must not be empty")
    paths = {"binary": binary, "model": model / "model.q8.gguf",
             "config": model / "config.json", "tokenizer": model / "tokenizer.json",
             "voice": model / "default-voice.safetensors", "aligner": aligner, "vocab": vocab}
    hashes = {name: sha256(path) for name, path in paths.items()}
    output.parent.mkdir(parents=True, exist_ok=True)
    output.mkdir()
    temporary = Path(tempfile.mkdtemp(prefix=".working-", dir=output))
    complete = False
    try:
        wav = temporary / "audio.wav"
        process = subprocess.run([str(binary), str(model), str(aligner), str(vocab), text, str(wav)],
                                 check=True, capture_output=True, text=True)
        result = json.loads(process.stdout)
        if {name: sha256(path) for name, path in paths.items()} != hashes:
            raise ValueError("a model, voice, aligner, or binary changed during capture")
        with wave.open(str(wav), "rb") as audio:
            if audio.getnchannels() != 1 or audio.getsampwidth() != 2:
                raise ValueError("expected mono 16-bit PCM WAV")
            rate, frames = audio.getframerate(), audio.getnframes()
        if rate != result.get("sample_rate") or frames != result.get("frames") or frames <= 0:
            raise ValueError("WAV differs from synthesis result")
        runs = result.get("runs")
        if not isinstance(runs, list) or len(runs) != 1:
            raise ValueError("expected one synthesis run")
        previous = 0
        for word in runs[0].get("words", []):
            span = word.get("samples")
            if (not isinstance(span, list) or len(span) != 2 or
                    any(not isinstance(v, int) or isinstance(v, bool) for v in span) or
                    not previous <= span[0] < span[1] <= frames):
                raise ValueError("invalid or unordered prediction interval")
            previous = span[1]
        manifest = {"schema": 1, "created_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                    "text": text, "audio_sha256": sha256(wav), "sample_rate": rate, "frames": frames,
                    "artifacts_sha256": hashes, "synthesis": result,
                    "limitation": "CTC estimates from pre-quantized synthesis PCM, not human labels or speaker-output timing; record ONNX Runtime version separately."}
        (temporary / "capture.json").write_text(json.dumps(manifest, indent=2) + "\n")
        (temporary / "stderr.txt").write_text(process.stderr)
        for name in ("audio.wav", "stderr.txt", "capture.json"):
            os.link(temporary / name, output / name)
        complete = True
        return manifest
    finally:
        shutil.rmtree(temporary)
        if not complete:
            try:
                output.rmdir()
            except OSError:
                pass


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("binary", "model", "aligner", "vocab", "output"):
        parser.add_argument("--" + option, type=Path, required=True)
    parser.add_argument("--text", required=True)
    args = parser.parse_args()
    try:
        result = capture(args.binary.resolve(), args.model.resolve(), args.aligner.resolve(),
                         args.vocab.resolve(), args.text, args.output.resolve())
        print(json.dumps({"output": str(args.output), "audio_sha256": result["audio_sha256"],
                          "frames": result["frames"],
                          "alignment_error": result["synthesis"]["runs"][0]["alignment_error"]}))
    except (OSError, ValueError, KeyError, TypeError, json.JSONDecodeError, subprocess.CalledProcessError, wave.Error) as error:
        parser.exit(1, f"capture failed: {error}\n")


if __name__ == "__main__":
    main()
