#!/usr/bin/env python3
"""Capture bounded asynchronous screenshots after sampled UI word events.

Start before the benchmark on an explicit disposable device. Screenshots are
not atomic with the triggering event and cannot prove which word was painted.
"""
import argparse
import hashlib
import importlib.util
import json
import queue
import re
import signal
import shutil
import struct
import subprocess
import threading
import time
from pathlib import Path


BENCHMARK = Path(__file__).with_name("android-device.py")
PNG = b"\x89PNG\r\n\x1a\n"


def positive(value, name):
    if type(value) is not int or value <= 0:
        raise ValueError(f"invalid {name}")
    return value


def nonnegative(value, name):
    if type(value) is not int or value < 0:
        raise ValueError(f"invalid {name}")
    return value


def png_dimensions(data):
    if len(data) < 33 or len(data) > 64 * 1024 * 1024 or data[:8] != PNG:
        raise ValueError("invalid or oversized PNG")
    if data[8:16] != b"\x00\x00\x00\rIHDR":
        raise ValueError("PNG has no standard IHDR")
    width, height = struct.unpack(">II", data[16:24])
    if not 0 < width <= 10000 or not 0 < height <= 10000:
        raise ValueError("invalid PNG dimensions")
    return width, height


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--adb", default="adb")
    parser.add_argument("--port", type=int, required=True, help="private ADB server port")
    parser.add_argument("--serial", required=True, help="explicit disposable device serial")
    parser.add_argument("--expected", required=True, type=Path, help="hash-bound expected fixture JSON")
    parser.add_argument("--output", required=True, type=Path, help="new output directory")
    parser.add_argument("--run-id", help="exact run ID; otherwise bind first matching fixture readiness event")
    parser.add_argument("--timeout", type=int, default=180)
    parser.add_argument("--max-captures", type=int, default=12)
    parser.add_argument("--min-free-bytes", type=int, default=11 * 1024**3)
    args = parser.parse_args()
    if not 1 <= args.port <= 65535 or not args.serial:
        parser.error("a valid explicit ADB server port and serial are required")
    if not 1 <= args.timeout <= 600 or not 1 <= args.max_captures <= 32 or args.min_free_bytes < 0:
        parser.error("invalid timeout, capture limit, or free-space floor")
    if args.run_id is not None and (not args.run_id or len(args.run_id) > 128):
        parser.error("invalid run ID")
    expected = json.loads(args.expected.read_text())
    fixture = expected.get("fixture_sha256")
    if not isinstance(fixture, str) or re.fullmatch(r"[0-9a-f]{64}", fixture) is None:
        parser.error("expected fixture must provide a lowercase SHA-256")
    args.output.mkdir(parents=True, exist_ok=False)
    spec = importlib.util.spec_from_file_location("android_device", BENCHMARK)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    decoder = module.ChunkDecoder()
    prefix = [args.adb, "-P", str(args.port), "-s", args.serial]
    proc = subprocess.Popen(prefix + ["logcat", "-T", "1", "-v", "raw", "-s", "NarratorBench:I", "*:S"],
                            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, bufsize=1)
    incoming = queue.Queue(maxsize=512)
    reader_failed = threading.Event()
    stop_requested = threading.Event()
    signal.signal(signal.SIGTERM, lambda _signum, _frame: stop_requested.set())

    def read():
        try:
            for line in proc.stdout:
                try:
                    packet = json.loads(line)
                except json.JSONDecodeError:
                    continue
                if not isinstance(packet, dict):
                    continue
                event_name = packet.get("source_event") if packet.get("event") in ("__chunk", "__transport_error") else packet.get("event")
                if event_name not in ("reader_ready", "ui_highlight_session", "ui_highlight_observation"):
                    continue
                incoming.put((time.monotonic_ns(), packet), timeout=1)
        except (OSError, ValueError, queue.Full):
            reader_failed.set()
        finally:
            reader_failed.set()

    worker = threading.Thread(target=read, daemon=True)
    worker.start()
    events, captures, seen = [], [], set()
    active = None
    run_id = args.run_id
    ready = False
    outcome = "timeout"
    error = None
    deadline = time.monotonic() + args.timeout
    try:
        while time.monotonic() < deadline and not stop_requested.is_set():
            if reader_failed.is_set() and incoming.empty():
                raise RuntimeError("benchmark log stream ended or overflowed")
            try:
                received_ns, packet = incoming.get(timeout=min(.2, max(.001, deadline - time.monotonic())))
            except queue.Empty:
                continue
            event = decoder.feed(packet)
            if event is None:
                continue
            candidate_run = event.get("run_id")
            if event.get("event") == "reader_ready" and event.get("fixture_sha256") == fixture:
                if run_id is None:
                    if not isinstance(candidate_run, str) or not candidate_run or len(candidate_run) > 128:
                        raise ValueError("invalid fixture run ID")
                    run_id = candidate_run
                if candidate_run == run_id:
                    if ready:
                        raise ValueError("duplicate fixture readiness event")
                    ready = True
            if not ready or candidate_run != run_id:
                continue
            if len(events) >= 512:
                raise ValueError("too many observation events")
            events.append(event)
            kind = event.get("event")
            if kind == "ui_highlight_session":
                session = positive(event.get("session"), "session")
                if event.get("phase") == "start":
                    active = session
                elif event.get("phase") == "end":
                    if session == active:
                        active = None
                        if captures:
                            outcome = "session-ended"
                            break
                else:
                    raise ValueError("invalid session phase")
                continue
            if kind != "ui_highlight_observation":
                continue
            session = positive(event.get("session"), "session")
            if session != active:
                raise ValueError("stale or unstarted session observation")
            values = [event.get(key) for key in ("source_start", "source_end", "word_start_frame", "word_end_frame")]
            if all(value is None for value in values):
                continue
            if any(value is None for value in values):
                raise ValueError("incomplete word observation")
            start, end, word_start, word_end = [nonnegative(value, "word field") for value in values]
            frame = positive(event.get("frame"), "frame")
            chapter = nonnegative(event.get("chapter"), "chapter")
            sentence = nonnegative(event.get("sentence"), "sentence")
            if start >= end or not word_start <= frame < word_end:
                raise ValueError("invalid word interval")
            key = (session, chapter, sentence, start, end)
            if key in seen:
                continue
            seen.add(key)
            if shutil.disk_usage(args.output).free < args.min_free_bytes + 64 * 1024**2:
                raise RuntimeError("capture stopped at free-space floor")
            capture_start = time.monotonic_ns()
            result = subprocess.run(prefix + ["exec-out", "screencap", "-p"],
                                    stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=15, check=False)
            capture_end = time.monotonic_ns()
            if result.returncode:
                raise RuntimeError("screencap failed")
            width, height = png_dimensions(result.stdout)
            name = f"capture-{len(captures):03d}.png"
            (args.output / name).write_bytes(result.stdout)
            captures.append({"file": name, "sha256": hashlib.sha256(result.stdout).hexdigest(),
                             "bytes": len(result.stdout), "width": width, "height": height,
                             "event": event, "event_received_host_monotonic_ns": received_ns,
                             "capture_start_host_monotonic_ns": capture_start,
                             "capture_end_host_monotonic_ns": capture_end})
            if len(captures) >= args.max_captures:
                outcome = "capture-limit"
                break
        if stop_requested.is_set() and outcome == "timeout":
            outcome = "stopped"
        if not captures:
            raise RuntimeError("no active-word screenshots captured")
    except (ValueError, RuntimeError, OSError, subprocess.TimeoutExpired, module.BenchmarkError) as exc:
        outcome = "error"
        error = str(exc)
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill(); proc.wait()
        worker.join(timeout=2)
        (args.output / "events.json").write_text(json.dumps(events, indent=2) + "\n")
        (args.output / "captures.json").write_text(json.dumps({
            "status": outcome, "error": error, "run_id": run_id, "fixture_sha256": fixture,
            "captures": captures, "limitation": "Screenshots are asynchronous and may show a different word; host and Android clocks are not calibrated."
        }, indent=2) + "\n")
    if error is not None:
        raise SystemExit(f"highlight capture failed: {error}")
    print(json.dumps({"status": outcome, "run_id": run_id, "captures": len(captures)}))


if __name__ == "__main__":
    main()
