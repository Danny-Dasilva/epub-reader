#!/usr/bin/env python3
"""Capture Leokani audio and its model-derived timings as one reviewable run."""
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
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


def capture(binary, model, config, g2p, espeak, text, output):
    if not text.strip():
        raise ValueError("text must not be empty")
    g2p_hashes = {name: sha256(g2p / name) for name in (
        "context.onnx", "oov-encoder.onnx", "oov-decoder.onnx",
        "leokani-g2p.data", "leokani-g2p-words.data")}
    output.parent.mkdir(parents=True, exist_ok=True)
    # Reserve a new directory atomically. Never replace an existing directory;
    # another process might create it between an existence check and rename.
    output.mkdir()
    temporary = Path(tempfile.mkdtemp(prefix=".working-", dir=output))
    complete = False
    try:
        wav = temporary / "audio.wav"
        env = os.environ.copy()
        env["BENCH_REPEATS"] = "1"
        process = subprocess.run([str(binary), str(model), str(config), str(g2p), str(espeak), text, str(wav)],
                                 check=True, capture_output=True, text=True, env=env)
        result = json.loads(process.stdout)
        if len(result.get("runs", [])) != 1 or not wav.is_file():
            raise ValueError("synthesis did not produce one WAV and one result")
        with wave.open(str(wav), "rb") as audio:
            if audio.getnchannels() != 1 or audio.getsampwidth() != 2:
                raise ValueError("expected mono 16-bit PCM WAV")
            rate, frames = audio.getframerate(), audio.getnframes()
        if rate != result.get("sample_rate") or frames <= 0:
            raise ValueError("WAV sample rate or length differs from synthesis result")
        for word in result["runs"][0].get("words") or []:
            span = word.get("samples")
            if (not isinstance(span, list) or len(span) != 2 or
                    any(not isinstance(v, int) or isinstance(v, bool) for v in span) or
                    not 0 <= span[0] < span[1] <= frames):
                raise ValueError("synthesis returned an invalid word interval")
        manifest = {
            "schema": 1, "created_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "text": text, "audio_sha256": sha256(wav), "sample_rate": rate, "frames": frames,
            "artifacts": {"binary_sha256": sha256(binary), "model_sha256": sha256(model),
                          "config_sha256": sha256(config), "espeak_sha256": sha256(espeak)},
            "g2p_directory": str(g2p), "g2p_sha256": g2p_hashes, "synthesis": result,
            "limitation": "Model-derived timing, not human annotation or speaker-output timing; runtime and eSpeak data provenance must be recorded separately.",
        }
        (temporary / "capture.json").write_text(json.dumps(manifest, indent=2) + "\n")
        (temporary / "stderr.txt").write_text(process.stderr)
        # Exclusive hard links avoid overwriting any file created concurrently.
        # Publish the manifest last: its absence marks an incomplete capture.
        for name in ("audio.wav", "stderr.txt", "capture.json"):
            os.link(temporary / name, output / name)
        complete = True
        return manifest
    finally:
        if temporary.exists():
            shutil.rmtree(temporary)
        if not complete:
            try:
                output.rmdir()  # Preserve any files that appeared concurrently.
            except OSError:
                pass


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--model", type=Path, required=True)
    parser.add_argument("--config", type=Path, required=True)
    parser.add_argument("--g2p", type=Path, required=True)
    parser.add_argument("--espeak", type=Path, required=True)
    parser.add_argument("--text", required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    try:
        result = capture(args.binary.resolve(), args.model.resolve(), args.config.resolve(),
                         args.g2p.resolve(), args.espeak.resolve(), args.text, args.output.resolve())
        print(json.dumps({"output": str(args.output), "audio_sha256": result["audio_sha256"],
                          "sample_rate": result["sample_rate"], "frames": result["frames"]}))
    except (OSError, ValueError, KeyError, TypeError, json.JSONDecodeError, subprocess.CalledProcessError, wave.Error) as error:
        print(f"capture failed: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
