import importlib.util
import pathlib
import json
import subprocess
import sys
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("merge_annotations", pathlib.Path(__file__).with_name("merge-word-annotations.py"))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class MergeWordAnnotationsTest(unittest.TestCase):
    def test_matches_ids_without_dropping_unpredicted_words(self):
        reference = {"audio_sha256": "a" * 64, "sample_rate": 24000, "words": [
            {"id": "a", "text": "café", "reference": [0, 4], "predicted": None},
            {"id": "b", "text": "dog", "reference": [5, 8], "predicted": None}]}
        predictions = {"audio_sha256": "a" * 64, "sample_rate": 24000,
                       "words": [{"id": "b", "text": "dog", "predicted": [6, 9]}]}
        result = module.merge(reference, predictions)
        self.assertEqual([w["predicted"] for w in result["words"]], [None, [6, 9]])
        self.assertIsNone(reference["words"][1]["predicted"])

    def test_rejects_wrong_audio_and_unknown_or_duplicate_ids(self):
        reference = {"audio_sha256": "a" * 64, "sample_rate": 24000,
                     "words": [{"id": "a", "text": "a", "reference": [0, 4]}]}
        with self.assertRaises(ValueError):
            module.merge(reference, {"audio_sha256": "other", "sample_rate": 24000, "words": []})
        with self.assertRaises(ValueError):
            module.merge(reference, {"audio_sha256": "a" * 64, "sample_rate": 24000,
                                     "words": [{"id": "wrong", "text": "wrong", "predicted": [0, 1]}]})
        with self.assertRaises(ValueError):
            module.merge(reference, {"audio_sha256": "a" * 64, "sample_rate": 24000,
                                     "words": [{"id": "a", "text": "a", "predicted": [0, 1]}, {"id": "a", "text": "a", "predicted": None}]})

    def test_input_order_does_not_change_reference_order_and_duplicate_references_fail(self):
        reference = {"audio_sha256": "a" * 64, "sample_rate": 24000, "words": [
            {"id": "a", "text": "first", "reference": [0, 4]}, {"id": "b", "text": "second", "reference": [5, 8]}]}
        predictions = {"audio_sha256": "a" * 64, "sample_rate": 24000,
                       "words": [{"id": "b", "text": "second", "predicted": [5, 8]}, {"id": "a", "text": "first", "predicted": [0, 4]}]}
        self.assertEqual([w["predicted"] for w in module.merge(reference, predictions)["words"]],
                         [[0, 4], [5, 8]])
        reference["words"][1]["id"] = "a"
        with self.assertRaisesRegex(ValueError, "reference IDs"):
            module.merge(reference, predictions)

    def test_mismatched_or_missing_text_fails_closed_even_with_reused_ids(self):
        reference = {"audio_sha256": "a" * 64, "sample_rate": 24000, "words": [
            {"id": "a", "text": "dog"}, {"id": "b", "text": "cat"}]}
        predictions = {"audio_sha256": "a" * 64, "sample_rate": 24000, "words": [
            {"id": "a", "text": "cat", "predicted": [0, 4]},
            {"id": "b", "text": "dog", "predicted": [5, 8]}]}
        with self.assertRaisesRegex(ValueError, "word text mismatch"):
            module.merge(reference, predictions)
        with self.assertRaisesRegex(ValueError, "word text mismatch"):
            module.merge(reference, predictions, allow_id_only=True)
        del predictions["words"][0]["text"]
        with self.assertRaisesRegex(ValueError, "must include word text"):
            module.merge(reference, predictions)
        # Missing text is an explicit legacy exception, but any remaining
        # supplied label must still match.
        with self.assertRaisesRegex(ValueError, "word text mismatch"):
            module.merge(reference, predictions, allow_id_only=True)
        predictions["words"][1]["text"] = "cat"
        self.assertEqual(module.merge(reference, predictions, allow_id_only=True)["words"][0]["predicted"], [0, 4])
        predictions["words"][0]["text"] = None
        with self.assertRaisesRegex(ValueError, "invalid word text"):
            module.merge(reference, predictions, allow_id_only=True)

    def test_missing_reference_text_and_unmatched_entries(self):
        reference = {"audio_sha256": "a" * 64, "sample_rate": 24000, "words": [{"id": "a"}]}
        predictions = {"audio_sha256": "a" * 64, "sample_rate": 24000,
                       "words": [{"id": "a", "text": "dog", "predicted": None}]}
        with self.assertRaisesRegex(ValueError, "must include word text"):
            module.merge(reference, predictions)
        self.assertIsNone(module.merge(reference, predictions, allow_id_only=True)["words"][0]["predicted"])
        del predictions["words"][0]["text"]
        predictions["words"][0]["predicted"] = [1, 4]
        self.assertEqual(module.merge(reference, predictions, allow_id_only=True)["words"][0]["predicted"], [1, 4])

    def test_cli_legacy_opt_in_and_conflicting_labels(self):
        reference = {"audio_sha256": "a" * 64, "sample_rate": 24000,
                     "words": [{"id": "a", "text": "dog", "reference": [0, 4]}]}
        predictions = {"audio_sha256": "a" * 64, "sample_rate": 24000,
                       "words": [{"id": "a", "predicted": [0, 4]}]}
        with tempfile.TemporaryDirectory() as temp:
            ref_path, pred_path = pathlib.Path(temp) / "reference.json", pathlib.Path(temp) / "predictions.json"
            ref_path.write_text(json.dumps(reference))
            pred_path.write_text(json.dumps(predictions))
            command = [sys.executable, str(pathlib.Path(module.__file__)), str(ref_path), str(pred_path)]
            strict = subprocess.run(command, text=True, capture_output=True)
            self.assertNotEqual(strict.returncode, 0)
            self.assertIn("must include word text", strict.stderr)
            legacy = subprocess.run([*command, "--allow-id-only"], text=True, capture_output=True)
            self.assertEqual(legacy.returncode, 0, legacy.stderr)
            self.assertEqual(json.loads(legacy.stdout)["words"][0]["predicted"], [0, 4])
            predictions["words"][0]["text"] = "cat"
            pred_path.write_text(json.dumps(predictions))
            mismatch = subprocess.run([*command, "--allow-id-only"], text=True, capture_output=True)
            self.assertNotEqual(mismatch.returncode, 0)
            self.assertIn("word text mismatch", mismatch.stderr)


if __name__ == "__main__":
    unittest.main()
