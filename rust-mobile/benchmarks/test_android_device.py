import importlib.util
import base64
import hashlib
import json
import queue
import shlex
import subprocess
import sys
import traceback
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

PATH = Path(__file__).with_name("android-device.py")
spec = importlib.util.spec_from_file_location("android_device", PATH)
bench = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench)


class TestAndroidBenchmark(unittest.TestCase):
    def test_capabilities_broadcast_has_no_empty_shell_arguments(self):
        options = SimpleNamespace(model="phonon")
        run_id = "01234567-89ab-cdef-0123-456789abcdef"
        with mock.patch.object(bench, "shell", return_value="Broadcast completed") as shell:
            bench.broadcast(options, run_id, "capabilities")
        args = shell.call_args.args[1:]
        self.assertNotIn("", args)
        self.assertNotIn("fixture_path", args)
        self.assertNotIn("fixture_sha256", args)
        self.assertEqual(args[-6:], ("--es", "command", "capabilities", "--es", "run_id", run_id))
        # ADB concatenates shell argv with spaces; this capability request
        # must retain exactly the same arguments after the remote shell parses.
        self.assertEqual(shlex.split(" ".join(args)), list(args))

    def test_run_broadcast_passes_valid_fixture_identity_and_rejects_invalid(self):
        options = SimpleNamespace(model="phonon")
        run_id = "01234567-89ab-cdef-0123-456789abcdef"
        path = "narrator-bench-" + "a" * 32 + ".epub"
        sha = "b" * 64
        with mock.patch.object(bench, "shell", return_value="Broadcast completed") as shell:
            bench.broadcast(options, run_id, "run", path, sha)
        args = shell.call_args.args[1:]
        self.assertNotIn("", args)
        self.assertIn(path, args)
        self.assertIn(sha, args)
        self.assertEqual(shlex.split(" ".join(args)), list(args))
        with mock.patch.object(bench, "shell") as shell, self.assertRaises(bench.BenchmarkError):
            bench.broadcast(options, run_id, "run", "../bad", sha)
        shell.assert_not_called()
        with mock.patch.object(bench, "shell") as shell, self.assertRaises(bench.BenchmarkError):
            bench.broadcast(options, "x;bad", "capabilities")
        shell.assert_not_called()

    def test_adb_failure_labels_identify_operation_without_arguments_or_output(self):
        options = SimpleNamespace(adb="/private/adb", serial="private-serial")
        cases = [
            (["get-state"], "adb get-state"),
            (["shell", "am", "start", "-n", "private-component"], "adb shell am start"),
            (["shell", "am", "broadcast", "--es", "private-text", "private-extra"], "adb shell am broadcast"),
            (["shell", "cmd", "package", "resolve-activity", "private-component"], "adb shell cmd package resolve-activity"),
            (["shell", "run-as", "private-package", "cat", "/private/path"], "adb shell run-as"),
            (["shell", "private-command", "private-extra"], "adb shell"),
            (["private-command", "private-extra"], "adb operation"),
        ]
        failed = SimpleNamespace(returncode=1, stderr="error: closed", stdout="")
        for args, expected in cases:
            with self.subTest(args=args), mock.patch.object(bench.subprocess, "run", return_value=failed):
                with self.assertRaises(bench.BenchmarkError) as caught:
                    bench.adb(args, options)
                self.assertEqual(str(caught.exception), f"{expected} failed (1): transport closed")
                self.assertNotIn("private", str(caught.exception))

        # Unknown ADB output is not safe to echo, even if it contains a
        # recognizable phrase embedded beside a serial or fixture path.
        failed.stderr = "error: closed private-serial /private/book.epub"
        with mock.patch.object(bench.subprocess, "run", return_value=failed):
            with self.assertRaises(bench.BenchmarkError) as caught:
                bench.adb(["shell", "am", "broadcast", "private-text"], options)
            self.assertEqual(str(caught.exception), "adb shell am broadcast failed (1)")

    def test_adb_timeout_does_not_echo_command_or_serial(self):
        options = SimpleNamespace(adb="/private/adb", serial="private-serial")
        error = subprocess.TimeoutExpired(["/private/adb", "private-serial", "/private/book"], 1)
        with mock.patch.object(bench.subprocess, "run", side_effect=error):
            with self.assertRaises(bench.BenchmarkError) as caught:
                bench.adb(["shell", "am", "start", "private-text"], options)
        self.assertEqual(str(caught.exception), "adb shell am start timed out")
        self.assertNotIn("private", "".join(traceback.format_exception(caught.exception)))

    @staticmethod
    def packets(event, ident="1"):
        raw = json.dumps(event, ensure_ascii=False, separators=(",", ":")).encode()
        digest = hashlib.sha256(raw).hexdigest()
        count = (len(raw) + 1023) // 1024
        return [{"event": "__chunk", "run_id": event["run_id"], "source_event": event["event"],
                 "chunk_id": ident, "index": i, "total": count, "bytes": len(raw), "sha256": digest,
                 "data": base64.b64encode(raw[i * 1024:(i + 1) * 1024]).decode()}
                for i in range(count)]

    def test_chunked_event_roundtrip_with_utf8_and_out_of_order_records(self):
        event = {"run_id": "run", "event": "alignment_complete", "monotonic_ns": 123,
                 "words": [{"text": "é🐈" * 80, "index": i} for i in range(12)]}
        packets = self.packets(event)
        decoder = bench.ChunkDecoder()
        for packet in reversed(packets[1:]):
            self.assertIsNone(decoder.feed(packet))
        self.assertEqual(decoder.feed(packets[0]), event)
        with self.assertRaisesRegex(bench.BenchmarkError, "duplicate"):
            decoder.feed(packets[0])

    def test_chunk_decoder_fails_closed_on_bad_metadata_data_and_identity(self):
        event = {"run_id": "run", "event": "alignment_complete", "text": "x" * 4000}
        packets = self.packets(event)
        for change in ({"total": 10000}, {"index": -1}, {"bytes": True}, {"data": "!"},
                       {"sha256": "bad"}, {"source_event": "__chunk"}, {"chunk_id": "../"}):
            with self.subTest(change=change), self.assertRaises(bench.BenchmarkError):
                bench.ChunkDecoder().feed({**packets[0], **change})
        decoder = bench.ChunkDecoder()
        decoder.feed(packets[0])
        with self.assertRaisesRegex(bench.BenchmarkError, "duplicate"):
            decoder.feed(packets[0])
        decoder = bench.ChunkDecoder()
        decoder.feed(packets[0])
        with self.assertRaisesRegex(bench.BenchmarkError, "inconsistent"):
            decoder.feed({**packets[1], "source_event": "other"})
        corrupt = [dict(p) for p in packets]
        corrupt[-1]["data"] = base64.b64encode(b"z" * len(base64.b64decode(corrupt[-1]["data"]))).decode()
        decoder = bench.ChunkDecoder()
        with self.assertRaisesRegex(bench.BenchmarkError, "checksum"):
            for packet in corrupt: decoder.feed(packet)
        mismatch = self.packets({**event, "run_id": "another"})
        for packet in mismatch: packet["run_id"] = "run"
        decoder = bench.ChunkDecoder()
        with self.assertRaisesRegex(bench.BenchmarkError, "identity"):
            for packet in mismatch: decoder.feed(packet)

    def test_event_reader_reports_incomplete_chunks_and_transport_errors(self):
        event = {"run_id": "run", "event": "alignment_complete", "text": "x" * 4000}
        stream = object.__new__(bench.Events)
        stream.process = mock.Mock()
        stream.process.poll.return_value = None
        stream.messages = queue.Queue()
        stream.messages.put(self.packets(event)[0])
        with self.assertRaisesRegex(bench.BenchmarkError, "incomplete native event chunks: alignment_complete"):
            stream.get("run", ["alignment_complete"], 0.01)
        stream.messages.put({"run_id": "run", "event": "__transport_error", "source_event": "alignment_complete", "error": "event exceeds transport limit"})
        with self.assertRaisesRegex(bench.BenchmarkError, "transport failed"):
            stream.get("run", ["alignment_complete"], 0.01)

    def test_chunk_decoder_bounds_incomplete_events_and_accepts_interleaving(self):
        first = {"run_id": "run", "event": "alignment_complete", "text": "a" * 4000}
        second = {"run_id": "run", "event": "synthesis_start", "text": "b" * 4000}
        a, b = self.packets(first, "1"), self.packets(second, "2")
        decoder = bench.ChunkDecoder()
        decoder.feed(a[0]); decoder.feed(b[0])
        for packet in a[1:-1]: self.assertIsNone(decoder.feed(packet))
        self.assertEqual(decoder.feed(a[-1]), first)
        for packet in b[1:-1]: self.assertIsNone(decoder.feed(packet))
        self.assertEqual(decoder.feed(b[-1]), second)
        decoder = bench.ChunkDecoder()
        for ident in range(decoder.MAX_PENDING):
            decoder.feed(self.packets(first, str(ident))[0])
        with self.assertRaisesRegex(bench.BenchmarkError, "too many incomplete"):
            decoder.feed(self.packets(first, "999")[0])

    def test_web_synthesis_checks_each_request_and_nonempty_pcm(self):
        text = "The lighthouse shines brightly."
        runs = [{"inputText": text, "samples": 50} for _ in range(3)]
        result = {"trials": [{"isolatedSameTextWorker": {"inputText": text, "synthesis": runs}}]}
        bench.validate_web_synthesis(result, text)
        runs[1] = {"inputText": "different", "samples": 50}
        with self.assertRaisesRegex(bench.BenchmarkError, "request text or PCM"):
            bench.validate_web_synthesis(result, text)
        runs[1] = {"inputText": text, "samples": 0}
        with self.assertRaisesRegex(bench.BenchmarkError, "request text or PCM"):
            bench.validate_web_synthesis(result, text)
        with self.assertRaisesRegex(bench.BenchmarkError, "text or run count"):
            bench.validate_web_synthesis(result, "unexpected")

    def test_resolves_only_the_installed_reader_launcher(self):
        output = "priority=0 preferredOrder=0\napp.narrator.reader/dev.gpui.mobile.GpuiInputActivity\n"
        with mock.patch.object(bench, "shell", return_value=output):
            self.assertEqual(bench.resolve_launcher(mock.Mock()), "app.narrator.reader/dev.gpui.mobile.GpuiInputActivity")
        for output in ("No activity found", "other.app/.Activity", output + output):
            with self.subTest(output=output), mock.patch.object(bench, "shell", return_value=output):
                with self.assertRaises(bench.BenchmarkError):
                    bench.resolve_launcher(mock.Mock())

    def test_parse_only_labeled_android_metrics(self):
        data = bench.parse_android_dumps(" TOTAL PSS: 12,345 TOTAL RSS: 999", "Total frames rendered: 100\nJanky frames: 12 (12%)\n90th percentile: 25ms")
        self.assertEqual(data, {"total_pss_kib": 12345, "total_frames": 100, "janky_frames": 12, "p90_frame_ms": 25})
        self.assertEqual(bench.parse_android_dumps("other", "other"), {})

    def test_empty_or_unknown_frame_count_suppresses_sentinel_percentiles(self):
        gfx = "Total frames rendered: 0\nJanky frames: 0 (0%)\n90th percentile: 4950ms\n95th percentile: 4950ms\n99th percentile: 4950ms"
        self.assertEqual(bench.parse_android_dumps("", gfx), {"total_frames": 0, "janky_frames": 0})
        self.assertEqual(bench.parse_android_dumps("", "90th percentile: 4950ms"), {})

    def test_underrun_snapshot_retains_unavailable_and_failure_status(self):
        event = {"baseline": 2, "end": 5, "delta": 3,
                 "session_alive": True, "output_failed": False, "producer_error": False}
        self.assertEqual(bench.validate_underruns(event), event)
        for change in ({"baseline": None, "delta": None}, {"end": 1, "delta": None},
                       {"output_failed": True}, {"producer_error": True}, {"session_alive": False}):
            candidate = {**event, **change}
            self.assertEqual(bench.validate_underruns(candidate), candidate)
        for change in ({"delta": 0}, {"baseline": None}, {"end": True}, {"delta": -1},
                       {"session_alive": 1}, {"producer_error": None}):
            with self.subTest(change=change), self.assertRaises(bench.BenchmarkError):
                bench.validate_underruns({**event, **change})
        with self.assertRaises(bench.BenchmarkError):
            bench.validate_underruns({"baseline": 0, "end": 0, "delta": 0})

    def test_wait_for_underruns_is_opt_in_and_requires_event(self):
        events = {
            "import_start": {"monotonic_ns": 1_000_000},
            "reader_ready": {"monotonic_ns": 2_000_000, "fixture_sha256": "sha"},
            "model_load_start": {"monotonic_ns": 3_000_000},
            "model_ready": {"monotonic_ns": 4_000_000},
            "synthesis_start": {"monotonic_ns": 5_000_000, "text": "Hi"},
            "first_pcm": {"monotonic_ns": 6_000_000, "model": "leokani", "samples": 100, "sample_rate": 24000},
            "synthesis_complete": {"monotonic_ns": 7_000_000, "model": "leokani", "samples": 100, "sample_rate": 24000},
            "first_output_write_start": {"monotonic_ns": 8_000_000, "samples": 100, "sample_rate": 24000},
            "output_underruns_before_drain": {"monotonic_ns": 10_000_000, "baseline": 0, "end": 2, "delta": 2,
                "session_alive": True, "output_failed": False, "producer_error": False},
        }
        stream = mock.Mock()
        stream.get.return_value = events
        options = mock.Mock(model="leokani", timeout=1, wait_for_underruns=True)
        with mock.patch.object(bench, "shell", return_value="Status: ok\nTotalTime: 12\n"), \
             mock.patch.object(bench, "snapshot", return_value={}), \
             mock.patch.object(bench, "wait_capabilities", return_value={"features": ["first_output_write_start"]}), \
             mock.patch.object(bench, "broadcast"):
            result = bench.native_trial(options, stream, "fixture", "sha")
            self.assertIn("output_underruns_before_drain", stream.get.call_args.args[1])
            self.assertEqual(result["output_underruns_before_drain"]["delta"], 2)
            self.assertEqual(result["output_write_start_to_underrun_snapshot_ms"], 2)
            options.wait_for_underruns = False
            result = bench.native_trial(options, stream, "fixture", "sha")
            self.assertNotIn("output_underruns_before_drain", stream.get.call_args.args[1])
            self.assertNotIn("output_underruns_before_drain", result)

    def test_monotonic_delta_and_invalid_timestamps(self):
        events = {"start": {"monotonic_ns": 3_000_000}, "end": {"monotonic_ns": 7_500_000}}
        self.assertEqual(bench.event_delta(events, "start", "end"), 4.5)
        with self.assertRaises(bench.BenchmarkError):
            bench.event_delta(events, "end", "start")

    def test_event_reader_ignores_other_runs_and_requires_events(self):
        stream = object.__new__(bench.Events)
        stream.process = mock.Mock()
        stream.process.poll.return_value = None
        stream.messages = queue.Queue()
        stream.messages.put({"run_id": "other", "event": "reader_ready"})
        stream.messages.put({"run_id": "expected", "event": "import_start"})
        with self.assertRaisesRegex(bench.BenchmarkError, "reader_ready"):
            stream.get("expected", ["import_start", "reader_ready"], 0.01)

    def test_native_rejects_mismatched_fixture(self):
        stream = mock.Mock()
        stream.get.return_value = {
            "import_start": {"monotonic_ns": 1},
            "reader_ready": {"monotonic_ns": 2, "fixture_sha256": "wrong"},
            "model_load_start": {"monotonic_ns": 2},
            "model_ready": {"monotonic_ns": 3},
            "synthesis_start": {"monotonic_ns": 3, "text": "Hello"},
            "first_pcm": {"monotonic_ns": 4, "model": "phonon"},
            "synthesis_complete": {"monotonic_ns": 5, "model": "phonon"},
            "alignment_complete": {"monotonic_ns": 6, "available": True, "word_count": 1, "valid_ranges": True},
        }
        options = mock.Mock(model="phonon", timeout=1)
        with mock.patch.object(bench, "shell", return_value="Status: ok\nTotalTime: 12\n"), \
             mock.patch.object(bench, "snapshot", return_value={}), \
             mock.patch.object(bench, "wait_capabilities"), \
             mock.patch.object(bench, "broadcast"):
            with self.assertRaisesRegex(bench.BenchmarkError, "fixture SHA-256"):
                bench.native_trial(options, stream, "/tmp/fixture", "expected")

    def test_trial_waits_for_restarted_native_control_before_run(self):
        options = mock.Mock(model="phonon", timeout=1)
        stream = mock.Mock()
        stream.get.side_effect = bench.BenchmarkError("stop after run")
        calls = []
        with mock.patch.object(bench, "shell", side_effect=lambda *a, **k: "Status: ok\nTotalTime: 12\n"), \
             mock.patch.object(bench, "snapshot", return_value={}), \
             mock.patch.object(bench, "wait_capabilities", side_effect=lambda *a: calls.append("ready")), \
             mock.patch.object(bench, "broadcast", side_effect=lambda *a: calls.append("run")):
            with self.assertRaisesRegex(bench.BenchmarkError, "stop after run"):
                bench.native_trial(options, stream, "fixture.epub", "sha")
        self.assertEqual(calls, ["ready", "run"])

    def test_phonon_requires_separate_alignment_outcome(self):
        stream = mock.Mock()
        stream.get.side_effect = bench.BenchmarkError("missing alignment_complete")
        with mock.patch.object(bench, "shell", return_value="Status: ok\nTotalTime: 12\n"), \
             mock.patch.object(bench, "snapshot", return_value={}), \
             mock.patch.object(bench, "wait_capabilities"), mock.patch.object(bench, "broadcast"):
            with self.assertRaisesRegex(bench.BenchmarkError, "alignment_complete"):
                bench.native_trial(mock.Mock(model="phonon", timeout=1), stream, "fixture", "sha")
        self.assertIn("alignment_complete", stream.get.call_args.args[1])

    def test_submission_timing_is_recorded_only_when_advertised(self):
        events = {
            "import_start": {"monotonic_ns": 1_000_000},
            "reader_ready": {"monotonic_ns": 2_000_000, "fixture_sha256": "sha"},
            "model_load_start": {"monotonic_ns": 2_000_000},
            "model_ready": {"monotonic_ns": 3_000_000},
            "synthesis_start": {"monotonic_ns": 4_000_000, "text": "Hello"},
            "first_pcm": {"monotonic_ns": 5_000_000, "model": "leokani", "samples": 100, "sample_rate": 24000},
            "synthesis_complete": {"monotonic_ns": 6_000_000, "model": "leokani", "samples": 200, "sample_rate": 24000},
            "first_output_write_start": {"monotonic_ns": 8_000_000, "samples": 100, "sample_rate": 24000},
        }
        stream = mock.Mock()
        stream.get.return_value = events
        options = mock.Mock(model="leokani", timeout=1)
        with mock.patch.object(bench, "shell", return_value="Status: ok\nTotalTime: 12\n"), \
             mock.patch.object(bench, "snapshot", return_value={}), \
             mock.patch.object(bench, "wait_capabilities", return_value={"features": ["first_output_write_start"]}), \
             mock.patch.object(bench, "broadcast"):
            result = bench.native_trial(options, stream, "fixture", "sha")
            self.assertAlmostEqual(result["synthesis_audio_duration_seconds"], 200 / 24000)
            self.assertAlmostEqual(result["synthesis_realtime_factor"], 0.24)
            self.assertIn("first_output_write_start", stream.get.call_args.args[1])
            self.assertEqual(result["synthesis_to_first_output_write_start_ms"], 4)
            self.assertEqual(result["first_pcm_to_first_output_write_start_ms"], 3)
            events["first_output_write_start"]["samples"] = 0
            with self.assertRaisesRegex(bench.BenchmarkError, "invalid first audio output"):
                bench.native_trial(options, stream, "fixture", "sha")

        with mock.patch.object(bench, "shell", return_value="Status: ok\nTotalTime: 12\n"), \
             mock.patch.object(bench, "snapshot", return_value={}), \
             mock.patch.object(bench, "wait_capabilities", return_value={"features": []}), \
             mock.patch.object(bench, "broadcast"):
            result = bench.native_trial(options, stream, "fixture", "sha")
            self.assertNotIn("first_output_write_start", stream.get.call_args.args[1])
            self.assertNotIn("synthesis_to_first_output_write_start_ms", result)

    def test_alignment_outcome_checks_utf8_ranges_and_pcm_bounds(self):
        word = {"source_start": 0, "source_end": 2, "sample_start": 5, "sample_end": 9}
        event = {"available": True, "word_count": 1, "valid_ranges": True, "words": [word]}
        bench.validate_alignment(event, "é", 10)
        for change in ({"source_end": 1}, {"sample_end": 11}):
            event["words"] = [{**word, **change}]
            with self.assertRaisesRegex(bench.BenchmarkError, "validity flag"):
                bench.validate_alignment(event, "é", 10)
        with self.assertRaisesRegex(bench.BenchmarkError, "invalid Phonon"):
            bench.validate_alignment({**event, "available": False}, "é", 10)

    def test_opt_in_overlap_requires_worker_events_and_does_not_mislabel_model_ready(self):
        events = {
            "import_start": {"monotonic_ns": 1_000_000},
            "reader_ready": {"monotonic_ns": 2_000_000, "fixture_sha256": "sha"},
            "model_load_start": {"monotonic_ns": 3_000_000},
            "model_ready": {"monotonic_ns": 4_000_000, "alignment_pending": True},
            "experimental_aligner_load_start": {"monotonic_ns": 4_500_000},
            "experimental_aligner_load_complete": {"monotonic_ns": 6_000_000, "available": True},
            "synthesis_start": {"monotonic_ns": 5_000_000, "text": "Hi"},
            "first_pcm": {"monotonic_ns": 7_000_000, "model": "phonon", "samples": 50, "sample_rate": 24000},
            "synthesis_complete": {"monotonic_ns": 8_000_000, "model": "phonon", "samples": 100, "sample_rate": 24000},
            "alignment_complete": {"monotonic_ns": 9_000_000, "available": True,
                "word_count": 1, "valid_ranges": True, "words": [
                    {"source_start": 0, "source_end": 2, "sample_start": 1, "sample_end": 5}]},
            "first_output_write_start": {"monotonic_ns": 10_000_000, "samples": 100, "sample_rate": 24000},
        }
        stream = mock.Mock()
        stream.get.return_value = events
        options = mock.Mock(model="phonon", timeout=1, expect_cold_align_overlap=True)
        with mock.patch.object(bench, "shell", return_value="Status: ok\nTotalTime: 12\n"), \
             mock.patch.object(bench, "snapshot", return_value={}), \
             mock.patch.object(bench, "wait_capabilities", return_value={"features": ["first_output_write_start"]}), \
             mock.patch.object(bench, "broadcast"):
            result = bench.native_trial(options, stream, "fixture", "sha")
            self.assertIn("experimental_aligner_load_complete", stream.get.call_args.args[1])
            self.assertIsNone(result["model_load_ms"])
            self.assertEqual(result["experimental_aligner_load_ms"], 1.5)
            self.assertEqual(result["model_load_to_first_output_write_start_ms"], 7)
            events["model_ready"]["alignment_pending"] = False
            with self.assertRaisesRegex(bench.BenchmarkError, "did not advertise"):
                bench.native_trial(options, stream, "fixture", "sha")

    def test_native_pcm_must_be_nonempty_consistent_and_match_model(self):
        first = {"model": "phonon", "samples": 25, "sample_rate": 24000}
        complete = {"model": "phonon", "samples": 24000, "sample_rate": 24000}
        self.assertEqual(bench.validate_native_pcm(first, complete, "phonon"), 1)
        for f, c in (({**first, "samples": 0}, complete),
                     (first, {**complete, "samples": True}),
                     (first, {**complete, "model": "leokani"}),
                     (first, {**complete, "sample_rate": 16000}),
                     (first, {**complete, "samples": 10})):
            with self.subTest(first=f, complete=c), self.assertRaises(bench.BenchmarkError):
                bench.validate_native_pcm(f, c, "phonon")

    def test_unavailable_adb_returns_incomplete_json(self):
        proc = subprocess.run([sys.executable, str(PATH), "--serial", "missing", "--adb", "/bin/false"],
                              text=True, capture_output=True)
        self.assertNotEqual(proc.returncode, 0)
        result = json.loads(proc.stdout)
        self.assertEqual(result["status"], "incomplete")
        self.assertIn("failed", result["error"])
        self.assertNotIn("native", result)


if __name__ == "__main__":
    unittest.main()
