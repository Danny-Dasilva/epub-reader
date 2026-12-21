import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("chapter_pair", Path(__file__).with_name("capture-chapter-pair.py"))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class ChapterPairTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.model = self.root / "model"
        self.model.mkdir()
        for name in ("model.q8.gguf", "config.json", "tokenizer.json", "default-voice.safetensors"):
            (self.model / name).write_bytes(name.encode())
        self.aligner, self.vocab, self.binary = (self.root / x for x in ("aligner", "vocab", "binary"))
        self.aligner.write_bytes(b"aligner")
        self.vocab.write_bytes(b"vocab")
        self.binary.write_text('''#!/usr/bin/env python3
import json, sys, wave
for path, count in [(sys.argv[5], 100), (sys.argv[6], 80)]:
    with wave.open(path, "wb") as out:
        out.setnchannels(1); out.setsampwidth(2); out.setframerate(24000); out.writeframes(b"\\0\\0" * count)
print(json.dumps({"source":"Chapter 42.", "tts_text":"Chapter forty two.", "sample_rate":24000, "frames":100, "original_frames":80,
 "spoken_provenance":[{"spoken":"chapter","source":[0,7],"source_text":"Chapter"},{"spoken":"forty","source":[8,10],"source_text":"42"},{"spoken":"two","source":[8,10],"source_text":"42"}],
 "words":[{"source":[0,7],"text":"Chapter","samples":[1,20]},{"source":[8,10],"text":"42","samples":[25,90]}]}))
''')
        self.binary.chmod(0o755)

    def capture(self, output):
        return module.capture(self.binary, self.model, self.aligner, self.vocab, "Chapter 42.", output)

    def test_pair_hashes_and_shared_source_provenance(self):
        output = self.root / "pair"
        result = self.capture(output)
        self.assertEqual(result["original_sha256"], module.digest(output / "original.wav"))
        self.assertEqual(result["rewritten_sha256"], module.digest(output / "rewritten.wav"))
        self.assertEqual(json.loads((output / "capture.json").read_text()), result)
        with self.assertRaises(FileExistsError):
            self.capture(output)

    def test_rejects_missing_source_group_and_out_of_bounds_pcm(self):
        original = self.binary.read_text()
        for before, after in [('[25,90]', '[25,101]'),
                              (',{"source":[8,10],"text":"42","samples":[25,90]}', '')]:
            self.assertIn(before, original)
            self.binary.write_text(original.replace(before, after))
            out = self.root / "bad"
            with self.assertRaises(ValueError):
                self.capture(out)
            self.assertFalse(out.exists())


if __name__ == "__main__":
    unittest.main()
