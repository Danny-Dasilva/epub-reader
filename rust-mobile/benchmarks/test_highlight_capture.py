import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import unittest


HERE = Path(__file__).resolve().parent


class HighlightCaptureTest(unittest.TestCase):
    def test_log_triggered_capture_keeps_event_and_hash(self):
        # Fake ADB models the two independent commands: a streaming logcat and
        # an asynchronous screencap. It does not assert that their content is
        # simultaneous or that any pixel represents a word.
        with tempfile.TemporaryDirectory(prefix="highlight-capture-test-") as tmp:
            root = Path(tmp)
            fake = root / "adb"
            fake.write_text('''#!/usr/bin/env python3
import base64, json, sys, time
if "logcat" in sys.argv:
    for value in [
        {"event":"reader_ready","run_id":"r","monotonic_ns":1,"fixture_sha256":"a"*64},
        {"event":"ui_highlight_session","run_id":"r","monotonic_ns":2,"session":1,"phase":"start","chapter":0,"sentence":0},
        {"event":"ui_highlight_observation","run_id":"r","monotonic_ns":3,"session":1,"chapter":0,"sentence":0,"observed_segment":[0,0],"frame":10,"paused":False,"source_start":0,"source_end":3,"word_start_frame":1,"word_end_frame":20}]:
        print(json.dumps(value), flush=True)
    time.sleep(2)
elif "screencap" in sys.argv:
    sys.stdout.buffer.write(base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="))
else:
    raise SystemExit(2)
''')
            fake.chmod(0o755)
            expected = root / "expected.json"
            expected.write_text(json.dumps({"fixture_sha256": "a" * 64,
                "sentences": [{"chapter": 0, "sentence": 0, "source_ranges": [[0, 3]]}]}))
            output = root / "output"
            process = subprocess.Popen([sys.executable, str(HERE / "capture-highlight-observations.py"),
                "--adb", str(fake), "--port", "12345", "--serial", "test", "--expected", str(expected),
                "--output", str(output), "--timeout", "5", "--max-captures", "2", "--min-free-bytes", "0"],
                stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, env=os.environ.copy())
            deadline = time.monotonic() + 5
            while time.monotonic() < deadline and not (output / "capture-000.png").is_file():
                time.sleep(.01)
            if process.poll() is None:
                process.terminate()
            _, stderr = process.communicate(timeout=15)
            self.assertEqual(process.returncode, 0, stderr)
            receipt = json.loads((output / "captures.json").read_text())
            self.assertEqual(receipt["run_id"], "r")
            self.assertEqual(receipt["status"], "stopped")
            self.assertEqual(receipt["captures"][0]["event"]["source_end"], 3)
            self.assertEqual((receipt["captures"][0]["width"], receipt["captures"][0]["height"]), (1, 1))
            result = subprocess.run([sys.executable, str(HERE / "validate-highlight-observations.py"),
                str(output / "events.json"), str(expected), "--run-id", "r", "--require-all"],
                capture_output=True, text=True, timeout=5)
            self.assertEqual(result.returncode, 0, result.stderr)

    def test_stale_observation_never_triggers_capture(self):
        with tempfile.TemporaryDirectory(prefix="highlight-stale-test-") as tmp:
            root = Path(tmp)
            fake = root / "adb"
            fake.write_text('''#!/usr/bin/env python3
import json, sys, time
if "logcat" in sys.argv:
    for value in [
        {"event":"reader_ready","run_id":"r","monotonic_ns":1,"fixture_sha256":"a"*64},
        {"event":"ui_highlight_session","run_id":"r","monotonic_ns":2,"session":1,"phase":"start","chapter":0,"sentence":0},
        {"event":"ui_highlight_session","run_id":"r","monotonic_ns":3,"session":2,"phase":"start","chapter":0,"sentence":0},
        {"event":"ui_highlight_observation","run_id":"r","monotonic_ns":4,"session":1,"chapter":0,"sentence":0,"observed_segment":[0,0],"frame":10,"paused":False,"source_start":0,"source_end":3,"word_start_frame":1,"word_end_frame":20}]:
        print(json.dumps(value), flush=True)
    time.sleep(2)
elif "screencap" in sys.argv:
    open(sys.argv[0] + ".unexpected", "w").close()
    raise SystemExit(1)
else:
    raise SystemExit(2)
''')
            fake.chmod(0o755)
            expected = root / "expected.json"
            expected.write_text(json.dumps({"fixture_sha256": "a" * 64,
                "sentences": [{"chapter": 0, "sentence": 0, "source_ranges": [[0, 3]]}]}))
            output = root / "output"
            result = subprocess.run([sys.executable, str(HERE / "capture-highlight-observations.py"),
                "--adb", str(fake), "--port", "12345", "--serial", "test", "--expected", str(expected),
                "--output", str(output), "--timeout", "5", "--min-free-bytes", "0"],
                capture_output=True, text=True, timeout=15, env=os.environ.copy())
            self.assertNotEqual(result.returncode, 0)
            self.assertFalse((root / "adb.unexpected").exists())
            receipt = json.loads((output / "captures.json").read_text())
            self.assertEqual(receipt["status"], "error")
            self.assertIn("stale", receipt["error"])


if __name__ == "__main__":
    unittest.main()
