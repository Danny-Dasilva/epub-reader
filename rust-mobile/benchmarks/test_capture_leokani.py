import importlib.util
import json
import pathlib
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("capture_leokani", pathlib.Path(__file__).with_name("capture-leokani.py"))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class CaptureLeokaniTest(unittest.TestCase):
    def test_captures_hashes_and_rejects_existing_destination(self):
        with tempfile.TemporaryDirectory() as temp:
            root = pathlib.Path(temp)
            g2p = root / "g2p"
            g2p.mkdir()
            for name in ("context.onnx", "oov-encoder.onnx", "oov-decoder.onnx",
                         "leokani-g2p.data", "leokani-g2p-words.data"):
                (g2p / name).write_bytes(name.encode())
            model, config, espeak = (root / name for name in ("model", "config", "espeak"))
            for item in (model, config, espeak):
                item.write_bytes(item.name.encode())
            binary = root / "speak"
            binary.write_text('''#!/usr/bin/env python3
import json, sys, wave
with wave.open(sys.argv[6], "wb") as f:
    f.setnchannels(1); f.setsampwidth(2); f.setframerate(24000); f.writeframes(b"\\0\\0" * 240)
print(json.dumps({"sample_rate":24000,"runs":[{"words":[{"text":sys.argv[5],"samples":[0,240]}]}]}))
''')
            binary.chmod(0o755)
            output = root / "output"
            result = module.capture(binary, model, config, g2p, espeak, "hello", output)
            self.assertEqual(result["audio_sha256"], module.sha256(output / "audio.wav"))
            self.assertEqual(result["frames"], 240)
            self.assertEqual(len(result["g2p_sha256"]), 5)
            self.assertEqual(json.loads((output / "capture.json").read_text())["text"], "hello")
            with self.assertRaises(FileExistsError):
                module.capture(binary, model, config, g2p, espeak, "hello", output)
            self.assertTrue((output / "audio.wav").exists())


if __name__ == "__main__":
    unittest.main()
