import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("capture_phonon", Path(__file__).with_name("capture-phonon.py"))
capture_phonon = importlib.util.module_from_spec(spec)
spec.loader.exec_module(capture_phonon)


class PhononCaptureTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.model = self.root / "model"
        self.model.mkdir()
        for name in ("model.q8.gguf", "config.json", "tokenizer.json", "default-voice.safetensors"):
            (self.model / name).write_bytes(name.encode())
        self.aligner = self.root / "aligner"
        self.vocab = self.root / "vocab"
        self.aligner.write_bytes(b"aligner")
        self.vocab.write_bytes(b"vocab")
        self.binary = self.root / "capture"
        self.binary.write_text('''#!/usr/bin/env python3
import json, sys, wave
with wave.open(sys.argv[5], "wb") as out:
    out.setnchannels(1); out.setsampwidth(2); out.setframerate(24000); out.writeframes(b"\\0\\0" * 100)
words = [{"text":"Hi", "source":[0,2], "samples":[10,30]}]
print(json.dumps({"sample_rate":24000, "frames":100, "runs":[{"words":words, "alignment_error":None}]}))
''')
        self.binary.chmod(0o755)

    def run_capture(self, output):
        return capture_phonon.capture(self.binary, self.model, self.aligner, self.vocab, "Hi", output)

    def test_capture_identity_and_exclusive_output(self):
        output = self.root / "capture-output"
        manifest = self.run_capture(output)
        self.assertEqual(manifest["audio_sha256"], capture_phonon.sha256(output / "audio.wav"))
        self.assertEqual(json.loads((output / "capture.json").read_text()), manifest)
        self.assertEqual(manifest["synthesis"]["runs"][0]["words"][0]["samples"], [10, 30])
        with self.assertRaises(FileExistsError):
            self.run_capture(output)
        self.assertEqual(json.loads((output / "capture.json").read_text()), manifest)

    def test_out_of_bounds_predictions_are_not_published(self):
        content = self.binary.read_text().replace('"samples":[10,30]', '"samples":[10,101]')
        self.binary.write_text(content)
        output = self.root / "bad-output"
        with self.assertRaisesRegex(ValueError, "invalid or unordered"):
            self.run_capture(output)
        self.assertFalse(output.exists())


if __name__ == "__main__":
    unittest.main()
