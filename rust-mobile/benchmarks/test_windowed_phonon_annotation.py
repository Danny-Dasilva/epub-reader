import hashlib
import importlib.util
import json
from pathlib import Path
import struct
import tempfile
import unittest
import wave

spec = importlib.util.spec_from_file_location("annotation", Path(__file__).with_name("windowed-phonon-annotation.py"))
annotation = importlib.util.module_from_spec(spec)
spec.loader.exec_module(annotation)


class WindowedPhononAnnotationTest(unittest.TestCase):
    def test_audio_identity_transcript_and_frame_ranges(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            pcm = root / "audio.f32"
            pcm.write_bytes(struct.pack("<8f", 0, .1, -.1, .2, -.2, .3, -.3, 0))
            raw = {"sample_rate": 8, "cases": [{"pcm_path": str(pcm), "samples": 8, "text": "one two",
                   "words": [{"spoken": "one", "full_start": .125, "full_end": .375, "window_start": .125, "window_end": .25},
                             {"spoken": "two", "full_start": .5, "full_end": .75, "window_start": .5, "window_end": .875}]}]}
            raw_path = root / "raw.json"
            raw_path.write_text(json.dumps(raw))
            out = root / "prepared"
            annotation.prepare(raw_path, 0, out)
            manifest = json.loads((out / "manifest.json").read_text())
            with wave.open(str(out / "audio.wav")) as wav:
                self.assertEqual((wav.getnchannels(), wav.getsampwidth(), wav.getframerate(), wav.getnframes()), (1, 2, 8, 8))
            self.assertEqual(manifest["audio_sha256"], hashlib.sha256((out / "audio.wav").read_bytes()).hexdigest())
            self.assertEqual((out / "spoken.txt").read_text(), "one\ntwo\n")
            reference = {k: manifest[k] for k in ("audio_sha256", "sample_rate", "frames")}
            reference["words"] = [{"id": "1", "text": "one"}, {"id": "2", "text": "two"}]
            self.assertEqual([x["predicted"] for x in annotation.predictions(reference, manifest, raw, "full")["words"]], [[1, 3], [4, 6]])
            self.assertEqual([x["predicted"] for x in annotation.predictions(reference, manifest, raw, "window")["words"]], [[1, 2], [4, 7]])
            reference["words"][0]["text"] = "other"
            with self.assertRaises(ValueError): annotation.predictions(reference, manifest, raw, "full")
            reference["words"][0]["text"] = "one"
            reference["audio_sha256"] = "f" * 64
            with self.assertRaises(ValueError): annotation.predictions(reference, manifest, raw, "full")

    def test_rejects_nonfinite_pcm_before_export(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            pcm = root / "audio.f32"
            pcm.write_bytes(struct.pack("<f", float("nan")))
            raw = {"sample_rate": 8, "cases": [{"pcm_path": str(pcm), "samples": 1, "text": "x", "words": []}]}
            raw_path = root / "raw.json"
            raw_path.write_text(json.dumps(raw))
            with self.assertRaises(ValueError): annotation.prepare(raw_path, 0, root / "out")
            self.assertFalse((root / "out").exists())


if __name__ == "__main__": unittest.main()
