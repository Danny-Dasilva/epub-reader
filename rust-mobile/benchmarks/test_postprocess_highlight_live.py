import base64
import hashlib
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest


HERE = Path(__file__).resolve().parent


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


post = load("postprocess_highlight", HERE / "postprocess-highlight-live.py")
android = load("android_device_for_highlight_test", HERE / "android-device.py")


def chunks():
    raw = json.dumps({"event": "ui_highlight_observation", "run_id": "r",
                      "monotonic_ns": 3, "padding": "x" * 3100}, separators=(",", ":")).encode()
    digest = hashlib.sha256(raw).hexdigest()
    parts = [raw[start:start + 1024] for start in range(0, len(raw), 1024)]
    return [{"event": "__chunk", "source_event": "ui_highlight_observation", "run_id": "r",
             "chunk_id": "1", "sha256": digest, "bytes": len(raw), "index": index,
             "total": len(parts), "data": base64.b64encode(part).decode()}
            for index, part in enumerate(parts)]


def stream(packets):
    return ("--------- beginning of main\n" + "\n".join(json.dumps(p) for p in packets)).encode()


class LiveDecodeTest(unittest.TestCase):
    def test_reassembles_complete_relevant_event(self):
        events = post.decode(stream(chunks()), "r", android)
        self.assertEqual(len(events), 1)
        self.assertEqual(events[0]["event"], "ui_highlight_observation")

    def test_refuses_missing_duplicate_or_corrupt_chunks(self):
        packets = chunks()
        with self.assertRaisesRegex(ValueError, "incomplete"):
            post.decode(stream(packets[:-1]), "r", android)
        with self.assertRaisesRegex(ValueError, "duplicate"):
            post.decode(stream([packets[0], packets[0]]), "r", android)
        packets[0]["data"] = "!"
        with self.assertRaisesRegex(ValueError, "transport"):
            post.decode(stream(packets), "r", android)

    def test_capture_hash_and_trigger_identity_must_match(self):
        with tempfile.TemporaryDirectory(prefix="postprocess-highlight-test-") as tmp:
            root = Path(tmp)
            data = b"synthetic screenshot bytes"
            (root / "capture-000.png").write_bytes(data)
            event = {"session": 1, "monotonic_ns": 100, "event": "ui_highlight_observation"}
            record = {"file": "capture-000.png", "bytes": len(data),
                      "sha256": hashlib.sha256(data).hexdigest(), "event": event,
                      "event_received_host_monotonic_ns": 1,
                      "capture_start_host_monotonic_ns": 2,
                      "capture_end_host_monotonic_ns": 3}
            receipt = {"status": "session-ended", "captures": [record]}
            self.assertEqual(post.check_captures(receipt, root, [event]), 1)
            (root / "capture-000.png").write_bytes(data + b"tampered")
            with self.assertRaisesRegex(ValueError, "hash or size"):
                post.check_captures(receipt, root, [event])
            with self.assertRaisesRegex(ValueError, "absent"):
                post.check_captures(receipt, root, [])


if __name__ == "__main__":
    unittest.main()
