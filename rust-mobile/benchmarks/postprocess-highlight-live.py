#!/usr/bin/env python3
"""Independently decode and validate a retained live highlight trace.

Only decoded, non-text diagnostic events are written. The original live log,
benchmark output, screenshots and earlier validation results are never edited.
"""
import argparse
import hashlib
import importlib.util
import json
from collections import Counter
from pathlib import Path


HERE = Path(__file__).resolve().parent
NAMES = frozenset({"reader_ready", "ui_highlight_session", "ui_highlight_observation",
                   "trace_output_segment", "trace_output_end", "startup_alignment_wait",
                   "deferred_alignment_complete", "output_underruns_before_drain"})


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def sha(data):
    return hashlib.sha256(data).hexdigest()


def decode(raw, run_id, module):
    decoder = module.ChunkDecoder()
    result = []
    for line in raw.decode("utf-8", errors="strict").splitlines():
        if not line.startswith("{"):
            continue  # logcat headers, not event packets
        packet = json.loads(line)
        if not isinstance(packet, dict):
            raise ValueError("non-object log packet")
        kind = packet.get("event")
        name = packet.get("source_event") if kind in ("__chunk", "__transport_error") else kind
        if packet.get("run_id") != run_id or name not in NAMES:
            continue
        try:
            event = decoder.feed(packet)
        except module.BenchmarkError as error:
            raise ValueError(f"invalid benchmark event transport: {error}") from error
        if event is not None:
            result.append(event)
    missing = decoder.incomplete(run_id, NAMES)
    if missing:
        raise ValueError("incomplete relevant chunked events: " + ", ".join(missing))
    return result


def check_captures(receipt, capture_dir, observations):
    if not isinstance(receipt, dict) or receipt.get("status") not in ("session-ended", "capture-limit", "stopped", "timeout"):
        raise ValueError("capture did not finish successfully")
    captures = receipt.get("captures")
    if not isinstance(captures, list) or not captures or len(captures) > 32:
        raise ValueError("invalid capture count")
    seen = set()
    for capture in captures:
        if not isinstance(capture, dict):
            raise ValueError("invalid capture record")
        event, name = capture.get("event"), capture.get("file")
        if not isinstance(event, dict) or event not in observations:
            raise ValueError("capture event absent from the live observation trace")
        key = (event.get("session"), event.get("monotonic_ns"))
        if key in seen:
            raise ValueError("duplicate captured event")
        seen.add(key)
        if not isinstance(name, str) or Path(name).name != name or not name.endswith(".png"):
            raise ValueError("invalid PNG filename")
        data = (capture_dir / name).read_bytes()
        if len(data) != capture.get("bytes") or sha(data) != capture.get("sha256"):
            raise ValueError("screenshot hash or size mismatch")
        times = [capture.get(key) for key in ("event_received_host_monotonic_ns", "capture_start_host_monotonic_ns", "capture_end_host_monotonic_ns")]
        if any(type(value) is not int or value < 0 for value in times) or times != sorted(times):
            raise ValueError("invalid host capture times")
    return len(captures)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--live", required=True, type=Path)
    parser.add_argument("--benchmark", required=True, type=Path)
    parser.add_argument("--expected", required=True, type=Path)
    parser.add_argument("--fixture", required=True, type=Path)
    parser.add_argument("--captures", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path, help="new output directory")
    parser.add_argument("--frame-semantics", choices=("presented-count", "legacy-next-frame"),
                        default="presented-count", help="use legacy-next-frame only for older builds")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=False)
    try:
        raw = args.live.read_bytes()
        expected_bytes = args.expected.read_bytes()
        expected = json.loads(expected_bytes)
        fixture_sha = sha(args.fixture.read_bytes())
        if fixture_sha != expected.get("fixture_sha256"):
            raise ValueError("fixture bytes do not match expected fixture hash")
        benchmark_bytes = args.benchmark.read_bytes()
        benchmark = json.loads(benchmark_bytes)
        if benchmark.get("status") != "complete" or benchmark.get("fixture", {}).get("sha256") != fixture_sha:
            raise ValueError("benchmark did not complete for the expected fixture")
        trials = benchmark.get("native")
        if not isinstance(trials, list) or len(trials) != 1:
            raise ValueError("expected exactly one native benchmark trial")
        run_id = trials[0]["events"]["synthesis_start"]["run_id"]
        if not isinstance(run_id, str) or not run_id:
            raise ValueError("invalid benchmark run ID")
        module = load_module("android_device", HERE / "android-device.py")
        validator = load_module("highlight_observations", HERE / "validate-highlight-observations.py")
        events = decode(raw, run_id, module)
        validation = validator.validate(events, expected, run_id, frame_semantics=args.frame_semantics)
        if not any(e.get("event") == "ui_highlight_session" and e.get("phase") == "end" for e in events):
            raise ValueError("live UI session end was not captured")
        receipt_bytes = args.captures.read_bytes()
        receipt = json.loads(receipt_bytes)
        if receipt.get("run_id") != run_id or receipt.get("fixture_sha256") != fixture_sha:
            raise ValueError("capture receipt identity mismatch")
        observations = [e for e in events if e.get("event") == "ui_highlight_observation"]
        captures = check_captures(receipt, args.captures.parent, observations)
        result = {"status": "valid", "run_id": run_id, "fixture_sha256": fixture_sha,
                  "input_sha256": {"live": sha(raw), "benchmark": sha(benchmark_bytes),
                                   "expected": sha(expected_bytes), "capture_receipt": sha(receipt_bytes)},
                  "event_counts": dict(sorted(Counter(e["event"] for e in events).items())),
                  "highlight_validation": validation, "capture_files_verified": captures,
                  "limitation": "UI state and asynchronous screenshots only; not acoustic or frame-accurate visual validation."}
        (args.output / "events.json").write_text(json.dumps(events, indent=2) + "\n")
        (args.output / "result.json").write_text(json.dumps(result, indent=2) + "\n")
        print(json.dumps(result, indent=2))
    except (OSError, UnicodeError, ValueError, TypeError, KeyError, IndexError, json.JSONDecodeError) as error:
        (args.output / "error.txt").write_text(f"{type(error).__name__}: {error}\n")
        raise SystemExit(f"live highlight processing failed: {error}")


if __name__ == "__main__":
    main()
