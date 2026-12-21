import importlib.util
import pathlib
import unittest

spec = importlib.util.spec_from_file_location("capture_predictions", pathlib.Path(__file__).with_name("leokani-capture-predictions.py"))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)
merge_spec = importlib.util.spec_from_file_location("merge_annotations", pathlib.Path(__file__).with_name("merge-word-annotations.py"))
merge_module = importlib.util.module_from_spec(merge_spec)
merge_spec.loader.exec_module(merge_module)


class CapturePredictionsTest(unittest.TestCase):
    def setUp(self):
        self.reference = {"audio_sha256": "a" * 64, "sample_rate": 24000, "frames": 100,
                          "words": [{"id": "word-0001", "text": "café"}, {"id": "word-0002", "text": "dog"}]}
        self.capture = {"audio_sha256": "a" * 64, "sample_rate": 24000, "frames": 100, "text": "café dog!",
                        "synthesis": {"runs": [{"words": [{"text": "café", "source": [0, 5], "samples": [2, 20]},
                                                          {"text": "dog", "source": [6, 9], "samples": [24, 40]}]}]}}

    def test_preserves_exact_utf8_source_and_frames(self):
        result = module.convert(self.reference, self.capture)
        self.assertEqual(result["words"], [{"id": "word-0001", "text": "café", "predicted": [2, 20]},
                                           {"id": "word-0002", "text": "dog", "predicted": [24, 40]}])

    def test_rejects_wrong_word_split_unicode_and_missing_prediction(self):
        self.reference["words"][0]["text"] = "wrong"
        with self.assertRaises(ValueError):
            module.convert(self.reference, self.capture)
        self.reference["words"][0]["text"] = "café"
        self.capture["synthesis"]["runs"][0]["words"][0]["source"] = [0, 4]
        with self.assertRaises(ValueError):
            module.convert(self.reference, self.capture)
        self.capture["synthesis"]["runs"][0]["words"].pop()
        with self.assertRaises(ValueError):
            module.convert(self.reference, self.capture)

    def test_predictions_cannot_be_reused_with_changed_reference_labels(self):
        predictions = module.convert(self.reference, self.capture)
        self.assertEqual(merge_module.merge(self.reference, predictions)["words"][0]["predicted"], [2, 20])
        # Editing or reordering labels without changing IDs must fail, even
        # though the audio hash and sample rate still match.
        self.reference["words"][0]["text"], self.reference["words"][1]["text"] = "dog", "café"
        with self.assertRaisesRegex(ValueError, "word text mismatch"):
            merge_module.merge(self.reference, predictions)


if __name__ == "__main__":
    unittest.main()
