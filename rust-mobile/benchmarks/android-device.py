#!/usr/bin/env python3
"""Run explicit-instrumentation Android reader benchmarks; never infer missing events."""
import argparse
import base64
import binascii
import hashlib
import json
import os
import queue
import re
import subprocess
import sys
import threading
import time
import uuid
from pathlib import Path
from urllib.parse import urlparse

ROOT = Path(__file__).resolve().parents[2]
NATIVE = "app.narrator.reader"
ACTION = "app.narrator.reader.BENCHMARK"


class BenchmarkError(Exception):
    pass


def run(args, *, timeout=30, check=True, env=None, cwd=ROOT, failure_label=None):
    try:
        result = subprocess.run(args, cwd=cwd, text=True, capture_output=True, timeout=timeout, env=env)
    except subprocess.TimeoutExpired as exc:
        if failure_label:
            raise BenchmarkError(f"{failure_label} timed out") from None
        raise BenchmarkError(f"{args[0]} failed: {exc}") from exc
    except OSError as exc:
        if failure_label:
            raise BenchmarkError(f"{failure_label} could not start") from None
        raise BenchmarkError(f"{args[0]} failed: {exc}") from exc
    if check and result.returncode:
        if failure_label:
            # ADB may echo a serial, path, command text, or extras in its
            # output. Only surface exact known transport errors; everything
            # else is represented by the exit code and the operation label.
            reasons = {"error: closed": "transport closed", "error: device offline": "device offline"}
            detail = reasons.get(result.stderr.strip())
            suffix = f": {detail}" if detail else ""
            raise BenchmarkError(f"{failure_label} failed ({result.returncode}){suffix}")
        raise BenchmarkError(f"{args[0]} failed ({result.returncode}): {result.stderr.strip() or result.stdout.strip()}")
    return result.stdout


def adb_operation(args):
    """Fixed, allowlisted operation name; never include arguments or output."""
    if not args:
        return "adb"
    if args[0] in ("get-state", "forward", "reverse"):
        return f"adb {args[0]}"
    if args[0] != "shell":
        return "adb operation"
    command = args[1:]
    if command[:2] in (["am", "start"], ["am", "broadcast"], ["pm", "path"]):
        return f"adb shell {command[0]} {command[1]}"
    if command[:3] == ["cmd", "package", "resolve-activity"]:
        return "adb shell cmd package resolve-activity"
    if command and command[0] in ("dumpsys", "getprop", "sha256sum", "run-as"):
        return f"adb shell {command[0]}"
    return "adb shell"


def adb(args, options, **kwargs):
    return run([options.adb, "-s", options.serial, *args], failure_label=adb_operation(args), **kwargs)


def shell(options, *args, **kwargs):
    return adb(["shell", *args], options, **kwargs)


def resolve_launcher(options):
    output = shell(options, "cmd", "package", "resolve-activity", "--brief", "-a",
                   "android.intent.action.MAIN", "-c", "android.intent.category.LAUNCHER", NATIVE)
    components = [line.strip() for line in output.splitlines()
                  if re.fullmatch(re.escape(NATIVE) + r"/[A-Za-z0-9_.$]+", line.strip())]
    if len(components) != 1:
        raise BenchmarkError(f"could not resolve a unique reader launcher: {output.strip()}")
    return components[0]


def snapshot(options, package):
    """Raw dumps preserve values for later inspection; counters can include other work."""
    data = {}
    for key, command in {
        "battery": ["dumpsys", "battery"],
        "thermal": ["dumpsys", "thermalservice"],
        "memory": ["dumpsys", "meminfo", package],
        "graphics": ["dumpsys", "gfxinfo", package, "framestats"],
    }.items():
        data[key] = shell(options, *command, timeout=20, check=False).strip()
    data["parsed"] = parse_android_dumps(data["memory"], data["graphics"])
    return data


def parse_android_dumps(memory, graphics):
    """Extract only explicitly labeled totals; retain raw dumps as authority."""
    output = {}
    match = re.search(r"(?m)^\s*TOTAL PSS:\s*([\d,]+)", memory)
    if match:
        output["total_pss_kib"] = int(match.group(1).replace(",", ""))
    patterns = {"total_frames": r"(?m)^\s*Total frames rendered:\s*(\d+)",
                "janky_frames": r"(?m)^\s*Janky frames:\s*(\d+)",
                "p90_frame_ms": r"(?m)^\s*90th percentile:\s*(\d+)ms",
                "p95_frame_ms": r"(?m)^\s*95th percentile:\s*(\d+)ms",
                "p99_frame_ms": r"(?m)^\s*99th percentile:\s*(\d+)ms"}
    for name, pattern in patterns.items():
        match = re.search(pattern, graphics)
        if match:
            output[name] = int(match.group(1))
    # Android can print sentinel percentiles even for an empty histogram.
    # They are not observations and must not be reported as frame times.
    if output.get("total_frames", 0) == 0:
        for name in ("p90_frame_ms", "p95_frame_ms", "p99_frame_ms"):
            output.pop(name, None)
    return output


def metadata(options):
    props = ["ro.product.manufacturer", "ro.product.model", "ro.build.version.release",
             "ro.build.version.sdk", "ro.build.fingerprint", "ro.product.cpu.abilist"]
    info = {prop: shell(options, "getprop", prop).strip() for prop in props}
    info["serial"] = options.serial
    info["adb_version"] = run([options.adb, "version"], failure_label="adb version").splitlines()[0]
    info["native_package"] = shell(options, "dumpsys", "package", NATIVE, check=False).strip()
    paths = shell(options, "pm", "path", NATIVE, check=False).splitlines()
    info["native_apk_sha256"] = [shell(options, "sha256sum", path.removeprefix("package:"), check=False).strip()
                                 for path in paths if path.startswith("package:")]
    info["controller_git_head"] = run(["git", "rev-parse", "HEAD"], check=False).strip()
    info["controller_git_dirty"] = bool(run(["git", "status", "--porcelain"], check=False).strip())
    return info


class ChunkDecoder:
    """Reassemble bounded debug events without trusting partial or corrupt logcat records."""
    CHUNK_BYTES = 1024
    MAX_BYTES = 1024 * 1024
    MAX_PENDING = 8

    def __init__(self):
        self.pending = {}
        self.completed = set()

    def feed(self, packet):
        kind = packet.get("event")
        if kind == "__transport_error":
            raise BenchmarkError(f"native event transport failed for {packet.get('source_event')}: {packet.get('error')}")
        if kind != "__chunk":
            return packet
        run, source, ident, digest, data = (packet.get(k) for k in
            ("run_id", "source_event", "chunk_id", "sha256", "data"))
        index, total, length = (packet.get(k) for k in ("index", "total", "bytes"))
        if (not isinstance(run, str) or len(run) > 128 or not isinstance(source, str)
                or not source or len(source) > 128 or source.startswith("__")
                or not isinstance(ident, str) or not re.fullmatch(r"[0-9]{1,20}", ident)
                or not isinstance(digest, str) or not re.fullmatch(r"[0-9a-f]{64}", digest)
                or not isinstance(data, str) or len(data) > 1368
                or any(type(v) is not int for v in (index, total, length))
                or not 2800 < length <= self.MAX_BYTES
                or total != (length + self.CHUNK_BYTES - 1) // self.CHUNK_BYTES
                or not 0 <= index < total):
            raise BenchmarkError("invalid native event chunk envelope")
        try:
            raw = base64.b64decode(data, validate=True)
        except (ValueError, binascii.Error) as exc:
            raise BenchmarkError("invalid native event chunk data") from exc
        expected = min(self.CHUNK_BYTES, length - index * self.CHUNK_BYTES)
        if len(raw) != expected:
            raise BenchmarkError("invalid native event chunk length")
        key = (run, ident)
        if key in self.completed:
            raise BenchmarkError("duplicate completed native event chunk")
        meta = (source, digest, total, length)
        if key not in self.pending:
            if len(self.pending) >= self.MAX_PENDING:
                raise BenchmarkError("too many incomplete native events")
            self.pending[key] = (meta, {})
        old_meta, chunks = self.pending[key]
        if old_meta != meta or index in chunks:
            raise BenchmarkError("duplicate or inconsistent native event chunk")
        chunks[index] = raw
        if len(chunks) != total:
            return None
        raw = b"".join(chunks[i] for i in range(total))
        del self.pending[key]
        if hashlib.sha256(raw).hexdigest() != digest:
            raise BenchmarkError("native event chunk checksum mismatch")
        try:
            event = json.loads(raw.decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError) as exc:
            raise BenchmarkError("invalid reconstructed native event") from exc
        if not isinstance(event, dict) or event.get("run_id") != run or event.get("event") != source:
            raise BenchmarkError("reconstructed native event identity mismatch")
        if len(self.completed) >= 4096:
            raise BenchmarkError("too many chunked native events")
        self.completed.add(key)
        return event

    def incomplete(self, run_id, names):
        return sorted({meta[0] for (run, _), (meta, _) in self.pending.items()
                       if run == run_id and meta[0] in names})


class Events:
    def __init__(self, options):
        self.process = subprocess.Popen(
            [options.adb, "-s", options.serial, "logcat", "-T", "1", "-v", "raw", "-s", "NarratorBench:I", "*:S"],
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, bufsize=1)
        self.messages = queue.Queue()
        self.decoder = ChunkDecoder()
        self.thread = threading.Thread(target=self._read, daemon=True)
        self.thread.start()

    def _read(self):
        for line in self.process.stdout:
            try:
                event = json.loads(line)
                if isinstance(event, dict):
                    self.messages.put(event)
            except json.JSONDecodeError:
                continue

    def get(self, run_id, names, timeout):
        found = {}
        if not hasattr(self, "decoder"):
            self.decoder = ChunkDecoder()
        deadline = time.monotonic() + timeout
        while len(found) < len(names):
            if self.process.poll() is not None:
                raise BenchmarkError("logcat exited before instrumentation completed")
            try:
                event = self.messages.get(timeout=min(0.25, max(deadline - time.monotonic(), 0)))
            except queue.Empty:
                if time.monotonic() >= deadline:
                    incomplete = self.decoder.incomplete(run_id, names)
                    if incomplete:
                        raise BenchmarkError(f"incomplete native event chunks: {', '.join(incomplete)}")
                    raise BenchmarkError(f"missing native instrumentation events: {', '.join(sorted(set(names) - found.keys()))}")
                continue
            if event.get("run_id") != run_id:
                continue
            event = self.decoder.feed(event)
            if event is None:
                continue
            name = event.get("event")
            if name in names:
                if name in found:
                    raise BenchmarkError(f"duplicate native event {name!r}")
                found[name] = event
        return found

    def close(self):
        self.process.terminate()
        try:
            self.process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()
        self.process.stdout.close()
        self.process.stderr.close()


def broadcast(options, run_id, command, remote_path="", fixture_sha=""):
    if command not in ("capabilities", "run") or not re.fullmatch(
        r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}", run_id
    ):
        raise BenchmarkError("invalid benchmark command identity")
    args = ["am", "broadcast", "-a", ACTION, "-p", NATIVE,
            "--es", "command", command, "--es", "run_id", run_id]
    # `adb shell` joins its arguments into a shell command without preserving
    # empty argv entries. Capabilities do not use fixture extras; omit them
    # entirely so the following option cannot be consumed as their value.
    if command == "run":
        if not re.fullmatch(r"narrator-bench-[0-9a-f]{32}\.epub", remote_path) or not re.fullmatch(r"[0-9a-f]{64}", fixture_sha):
            raise BenchmarkError("invalid benchmark fixture identity")
        if options.model not in ("phonon", "leokani", "paradee", "chotu"):
            raise BenchmarkError("invalid benchmark model")
        args += ["--es", "fixture_path", remote_path, "--es", "fixture_sha256", fixture_sha,
                 "--es", "model", options.model]
    result = shell(options, *args, timeout=15)
    if "Broadcast completed" not in result:
        raise BenchmarkError("Android benchmark broadcast did not complete")


def push_private_fixture(options, name, data):
    # Debuggable APK + run-as puts the fixture where the app can read it under
    # scoped storage; unlike /sdcard this needs no broad storage permission.
    command = f"run-as {NATIVE} sh -c 'cat > files/{name}'"
    try:
        result = subprocess.run([options.adb, "-s", options.serial, "shell", "-T", command],
                                input=data, capture_output=True, timeout=120)
    except (OSError, subprocess.TimeoutExpired):
        raise BenchmarkError("adb shell run-as fixture staging failed to start or timed out") from None
    if result.returncode:
        raise BenchmarkError(f"adb shell run-as fixture staging failed ({result.returncode}; debuggable APK required)")


def wait_capabilities(options, stream):
    # This is per-process: every am start -S kills the reader and resets the
    # Java receiver's nativeReady flag. The Activity launch completion does
    # not prove the GPUI control poll has started.
    run_id = str(uuid.uuid4())
    deadline = time.monotonic() + min(options.timeout, 15)
    while time.monotonic() < deadline:
        broadcast(options, run_id, "capabilities")
        try:
            capability = stream.get(run_id, ["capabilities"], min(.5, max(.01, deadline - time.monotonic())))["capabilities"]
        except BenchmarkError as exc:
            if "missing native instrumentation events" not in str(exc):
                raise
            continue
        if not {"import", "model_load", "tts", "first_pcm"}.issubset(set(capability.get("features", []))):
            raise BenchmarkError("native benchmark capabilities do not include import, model_load, tts and first_pcm")
        return capability
    raise BenchmarkError("missing native instrumentation capabilities (debug receiver and benchmark-feature Rust required)")


def require_capabilities(options, stream):
    startup = shell(options, "am", "start", "-S", "-W", "-n", options.activity, timeout=45)
    if "Status: ok" not in startup:
        raise BenchmarkError(f"could not launch benchmark APK: {startup.strip()}")
    wait_capabilities(options, stream)


def event_delta(events, start, end):
    a, b = events[start].get("monotonic_ns"), events[end].get("monotonic_ns")
    if not isinstance(a, int) or not isinstance(b, int) or b < a:
        raise BenchmarkError(f"invalid monotonic timestamps in {start}/{end}")
    return (b - a) / 1_000_000


def validate_alignment(event, sentence, samples):
    available, count, reported, words = (event.get(key) for key in
                                           ("available", "word_count", "valid_ranges", "words"))
    if (type(available) is not bool or type(count) is not int or count < 0 or
            type(reported) is not bool or not isinstance(words, list) or count != len(words) or
            not isinstance(sentence, str) or type(samples) is not int or samples < 0 or
            (not available and count)):
        raise BenchmarkError("invalid Phonon alignment outcome")
    source = sentence.encode("utf-8")
    previous_end = 0
    valid = bool(words)
    for word in words:
        if not isinstance(word, dict):
            raise BenchmarkError("invalid Phonon alignment word")
        values = [word.get(key) for key in ("source_start", "source_end", "sample_start", "sample_end")]
        if any(type(value) is not int for value in values):
            valid = False
            continue
        start, end, sample_start, sample_end = values
        try:
            boundary = (source[:start].decode("utf-8"), source[:end].decode("utf-8"))
        except UnicodeDecodeError:
            boundary = None
        valid = (valid and boundary is not None and 0 <= start < end <= len(source)
                 and previous_end <= sample_start < sample_end <= samples)
        previous_end = sample_end
    if reported != valid:
        raise BenchmarkError("Phonon alignment validity flag disagrees with word ranges")


def validate_underruns(event):
    """Validate snapshots without inferring a count when AudioTrack is unavailable."""
    if not isinstance(event, dict) or not all(k in event for k in (
            "baseline", "end", "delta", "session_alive", "output_failed", "producer_error")):
        raise BenchmarkError("invalid Android underrun snapshot")
    if any(type(event[k]) is not bool for k in ("session_alive", "output_failed", "producer_error")):
        raise BenchmarkError("invalid Android underrun session status")
    baseline, end, delta = (event[k] for k in ("baseline", "end", "delta"))
    for value in (baseline, end, delta):
        if value is not None and (type(value) is not int or not 0 <= value <= 2**31 - 1):
            raise BenchmarkError("invalid Android underrun snapshot")
    expected = end - baseline if baseline is not None and end is not None and end >= baseline else None
    if delta != expected:
        raise BenchmarkError("Android underrun delta disagrees with snapshots")
    return {key: event[key] for key in (
        "baseline", "end", "delta", "session_alive", "output_failed", "producer_error")}


def validate_native_pcm(first, complete, model):
    """Only derive a duration when both reported PCM events are consistent."""
    for event in (first, complete):
        if (event.get("model") != model or type(event.get("samples")) is not int
                or event["samples"] <= 0 or type(event.get("sample_rate")) is not int
                or event["sample_rate"] <= 0):
            raise BenchmarkError("native TTS events require matching model and nonempty PCM")
    if first["sample_rate"] != complete["sample_rate"] or first["samples"] > complete["samples"]:
        raise BenchmarkError("native TTS PCM events disagree")
    return complete["samples"] / complete["sample_rate"]


def native_trial(options, stream, fixture_path, fixture_sha):
    trial_id = str(uuid.uuid4())
    start = shell(options, "am", "start", "-S", "-W", "-n", options.activity, timeout=45)
    # Android's activity launch timing is separate from first meaningful render.
    match = re.search(r"(?m)^TotalTime:\s*(\d+)\s*$", start)
    if not match or "Status: ok" not in start:
        raise BenchmarkError(f"Android activity launch failed or lacks TotalTime: {start.strip()}")
    capability = wait_capabilities(options, stream)
    before = snapshot(options, NATIVE)
    broadcast(options, trial_id, "run", fixture_path, fixture_sha)
    expected = ["import_start", "reader_ready", "model_load_start", "model_ready", "synthesis_start", "first_pcm", "synthesis_complete"]
    # Older benchmark APKs predate the output submission event. Preserve their
    # existing measurements without mislabeling generated PCM as output.
    output_instrumented = isinstance(capability, dict) and "first_output_write_start" in capability.get("features", [])
    if output_instrumented:
        expected.append("first_output_write_start")
    wait_underruns = getattr(options, "wait_for_underruns", False) is True
    if wait_underruns:
        # Opt-in for newer Rust benchmark builds. This event is taken before
        # final drain and does not prove the book completed without interruption.
        if not output_instrumented:
            raise BenchmarkError("underrun probe requires first output instrumentation")
        expected.append("output_underruns_before_drain")
    if options.model == "phonon":
        # PCM generation precedes CTC alignment in the reader. Requiring the
        # separate outcome prevents a completed run from implying that word
        # alignment ran successfully or has finished at all.
        expected.append("alignment_complete")
    overlap_expected = getattr(options, "expect_cold_align_overlap", False) is True
    if overlap_expected:
        if options.model != "phonon":
            raise BenchmarkError("cold alignment overlap probe requires Phonon")
        expected.extend(["experimental_aligner_load_start", "experimental_aligner_load_complete"])
    events = stream.get(trial_id, expected, options.timeout)
    if events["reader_ready"].get("fixture_sha256") != fixture_sha:
        raise BenchmarkError("native app did not confirm the requested fixture SHA-256")
    if not events["synthesis_start"].get("text") or not events["first_pcm"].get("model"):
        raise BenchmarkError("native TTS event must record exact input text and model")
    if events["first_pcm"]["model"] != options.model:
        raise BenchmarkError("native app used a different model than requested")
    audio_duration = validate_native_pcm(events["first_pcm"], events["synthesis_complete"], options.model)
    result = {"activity_total_ms": int(match.group(1)),
            "import_to_reader_ready_ms": event_delta(events, "import_start", "reader_ready"),
            "model_load_ms": event_delta(events, "model_load_start", "model_ready"),
            "synthesis_to_first_pcm_ms": event_delta(events, "synthesis_start", "first_pcm"),
            "synthesis_complete_ms": event_delta(events, "synthesis_start", "synthesis_complete"),
            "events": events, "before": before, "after": snapshot(options, NATIVE)}
    result["synthesis_audio_duration_seconds"] = audio_duration
    result["synthesis_realtime_factor"] = result["synthesis_complete_ms"] / (audio_duration * 1000)
    if overlap_expected:
        if events["model_ready"].get("alignment_pending") is not True:
            raise BenchmarkError("APK did not advertise pending experimental alignment")
        if events["experimental_aligner_load_complete"].get("available") is not True:
            raise BenchmarkError("experimental aligner did not load")
        result["experimental_aligner_load_ms"] = event_delta(
            events, "experimental_aligner_load_start", "experimental_aligner_load_complete")
        # In this feature `model_ready` precedes aligner readiness and must not
        # be compared with the serial build's model_load_ms.
        result["model_load_ms"] = None
    if output_instrumented:
        result["model_load_to_first_output_write_start_ms"] = event_delta(
            events, "model_load_start", "first_output_write_start")
    if output_instrumented:
        output = events["first_output_write_start"]
        if not isinstance(output.get("samples"), int) or output["samples"] <= 0 or output.get("sample_rate") != 24000:
            raise BenchmarkError("invalid first audio output submission")
        result["synthesis_to_first_output_write_start_ms"] = event_delta(events, "synthesis_start", "first_output_write_start")
        result["first_pcm_to_first_output_write_start_ms"] = event_delta(events, "first_pcm", "first_output_write_start")
    if wait_underruns:
        result["output_underruns_before_drain"] = validate_underruns(events["output_underruns_before_drain"])
        result["output_write_start_to_underrun_snapshot_ms"] = event_delta(
            events, "first_output_write_start", "output_underruns_before_drain")
    if options.model == "phonon":
        alignment = events["alignment_complete"]
        validate_alignment(alignment, events["synthesis_start"]["text"], events["synthesis_complete"].get("samples"))
        result["alignment_after_synthesis_ms"] = event_delta(events, "synthesis_complete", "alignment_complete")
    return result


def validate_web_synthesis(result, requested_text=None):
    """Check the actual text recorded on every isolated worker request."""
    trials = result.get("trials")
    if not isinstance(trials, list) or not trials:
        raise BenchmarkError("web benchmark contains no trials")
    for trial in trials:
        if not isinstance(trial, dict):
            raise BenchmarkError("invalid web trial")
        isolated = trial.get("isolatedSameTextWorker")
        if not isinstance(isolated, dict):
            raise BenchmarkError("web benchmark omitted isolated synthesis")
        text = isolated.get("inputText")
        runs = isolated.get("synthesis")
        if (not isinstance(text, str) or not text or
                (requested_text is not None and text != requested_text) or
                not isinstance(runs, list) or len(runs) != 3):
            raise BenchmarkError("web isolated synthesis text or run count mismatch")
        if any(not isinstance(run, dict) or run.get("inputText") != text or
               type(run.get("samples")) is not int or run["samples"] <= 0 for run in runs):
            raise BenchmarkError("web isolated worker request text or PCM mismatch")


def web_trials(options, fixture, fixture_sha, tts_text=None):
    if not options.web_url or not options.cdp_url:
        raise BenchmarkError("web mode requires --web-url and a forwarded Android Chrome --cdp-url")
    endpoint = urlparse(options.cdp_url)
    if endpoint.scheme != "http" or endpoint.hostname not in ("localhost", "127.0.0.1") or not endpoint.port:
        raise BenchmarkError("--cdp-url must use a local adb-forwarded HTTP TCP port")
    forwards = adb(["forward", "--list"], options)
    required_forward = f"tcp:{endpoint.port}"
    if not any(len(parts := line.split()) == 3 and parts[0] == options.serial and
               parts[1] == required_forward and parts[2] == "localabstract:chrome_devtools_remote"
               for line in forwards.splitlines()):
        raise BenchmarkError("CDP must be forwarded from chrome_devtools_remote on the selected device")
    if not shell(options, "pm", "path", options.browser_package).strip().startswith("package:"):
        raise BenchmarkError(f"browser package {options.browser_package!r} is not installed")
    before = snapshot(options, options.browser_package)
    env = os.environ.copy()
    env.update(BENCH_URL=options.web_url, BENCH_CDP_URL=options.cdp_url)
    if tts_text is not None:
        env["BENCH_TTS_TEXT"] = tts_text
    output = run(["node", "rust-mobile/benchmarks/web-baseline.mjs", str(fixture), str(options.trials)],
                 timeout=options.timeout * options.trials * 4, env=env)
    try:
        result = json.loads(output)
    except json.JSONDecodeError as exc:
        raise BenchmarkError(f"web benchmark did not return JSON: {exc}") from exc
    if not isinstance(result, dict):
        raise BenchmarkError("web benchmark did not return an object")
    if result.get("fixture", {}).get("sha256") != fixture_sha:
        raise BenchmarkError("web benchmark fixture hash mismatch")
    if result.get("environment", {}).get("browserLocation") != "remote-cdp":
        raise BenchmarkError("web benchmark did not use the remote browser")
    validate_web_synthesis(result, tts_text)
    if len(result["trials"]) != options.trials:
        raise BenchmarkError("web benchmark trial count mismatch")
    return {"benchmark": result, "before": before, "after": snapshot(options, options.browser_package),
            "browser_package_metadata": shell(options, "dumpsys", "package", options.browser_package, check=False).strip()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--serial", required=True, help="explicit adb device serial")
    parser.add_argument("--fixture", default=str(ROOT / "e2e/fixtures/sample.epub"))
    parser.add_argument("--mode", choices=["both", "native", "web"], default="both")
    parser.add_argument("--trials", type=int, default=3)
    parser.add_argument("--timeout", type=int, default=180)
    parser.add_argument("--model", choices=["phonon", "leokani", "paradee", "chotu"], default="phonon")
    parser.add_argument("--expect-cold-align-overlap", action="store_true",
                        help="require experimental cold-align load instrumentation (Phonon only)")
    parser.add_argument("--wait-for-underruns", action="store_true",
                        help="wait for AudioTrack underrun snapshots before final drain (not proof of completion)")
    parser.add_argument("--web-url", help="production server URL as seen by Android Chrome")
    parser.add_argument("--cdp-url", help="forwarded CDP endpoint for Android Chrome")
    parser.add_argument("--browser-package", default="com.android.chrome")
    parser.add_argument("--adb", default="adb")
    options = parser.parse_args()
    if not 1 <= options.trials <= 50 or not 1 <= options.timeout <= 3600:
        parser.error("trials must be 1–50 and timeout 1–3600 seconds")
    if options.wait_for_underruns and options.mode == "web":
        parser.error("--wait-for-underruns requires native or both mode")
    result = {"schema": 1, "status": "incomplete", "controller_time_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
              "limitations": ["Raw gfxinfo may not capture native SurfaceView GPU frames; inspect platform support.",
                  "PSS is a point-in-time snapshot, not peak memory; browser data can include other Chrome processes/tabs.",
                  "PCM delivery is not audible output; no audio quality, word-boundary accuracy or battery-use claim.",
                  "Device caches, background activity, thermal state, network and models influence results.",
                  "Underrun snapshots are before drain, can include startup, and do not prove uninterrupted or completed playback.",
                  "No user data is cleared; existing library/cache state can change import cost."],
              "requested": {"mode": options.mode, "model": options.model, "trials": options.trials,
                            "wait_for_underruns": options.wait_for_underruns}}
    stream = None
    remote_path = None
    try:
        fixture = Path(options.fixture).resolve(strict=True)
        data = fixture.read_bytes()
        fixture_sha = hashlib.sha256(data).hexdigest()
        result["fixture"] = {"path": str(fixture), "bytes": len(data), "sha256": fixture_sha}
        state = adb(["get-state"], options).strip()
        if state != "device":
            raise BenchmarkError(f"device {options.serial!r} unavailable: {state}")
        result["device"] = metadata(options)
        if options.mode in ("native", "both"):
            if not shell(options, "pm", "path", NATIVE).strip().startswith("package:"):
                raise BenchmarkError(f"native package {NATIVE} is not installed")
            options.activity = resolve_launcher(options)
            result["device"]["native_launcher"] = options.activity
            stream = Events(options)
            # Fail before importing a book if the installed APK lacks explicit
            # benchmark instrumentation. No guessed UI coordinates or sleeps.
            require_capabilities(options, stream)
            remote_path = f"narrator-bench-{uuid.uuid4().hex}.epub"
            push_private_fixture(options, remote_path, data)
            result["native"] = []
            for _ in range(options.trials):
                result["native"].append(native_trial(options, stream, remote_path, fixture_sha))
        if options.mode in ("web", "both"):
            selected_text = result["native"][0]["events"]["synthesis_start"]["text"] if options.mode == "both" else None
            result["web"] = web_trials(options, fixture, fixture_sha, selected_text)
        if options.mode == "both":
            native_texts = {trial["events"]["synthesis_start"]["text"] for trial in result["native"]}
            web_texts = {trial["isolatedSameTextWorker"]["inputText"] for trial in result["web"]["benchmark"]["trials"]}
            if len(native_texts) != 1 or native_texts != web_texts:
                raise BenchmarkError(f"native and web synthesized different text: native={sorted(native_texts)!r}, web={sorted(web_texts)!r}")
        result["status"] = "complete"
    except (BenchmarkError, OSError, ValueError) as exc:
        result["error"] = str(exc)
    finally:
        if stream is not None:
            stream.close()
        if remote_path is not None:
            try:
                shell(options, "run-as", NATIVE, "rm", "-f", f"files/{remote_path}", check=False)
            except BenchmarkError:
                result["limitations"].append(f"Could not remove temporary device fixture {remote_path}")
    print(json.dumps(result, indent=2))
    return 0 if result["status"] == "complete" else 1


if __name__ == "__main__":
    sys.exit(main())
