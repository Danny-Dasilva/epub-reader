import importlib.util
import pathlib
import tempfile
import unittest
import wave

spec = importlib.util.spec_from_file_location("word_timing", pathlib.Path(__file__).with_name("evaluate-word-timing.py"))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class WordTimingTest(unittest.TestCase):
    def test_coverage_and_errors_include_missing_predictions(self):
        data = {"audio_sha256": "abc", "sample_rate": 1000, "words": [
            {"id": "one", "reference": [100, 300], "predicted": [120, 200]},
            {"id": "two", "reference": [400, 500], "predicted": None}]}
        result = module.evaluate(data, "abc")
        self.assertEqual(result["coverage"], .5)
        self.assertEqual(result["start"]["mean_absolute_ms"], 20)
        self.assertEqual(result["end"]["mean_absolute_ms"], 100)

    def test_rejects_mismatched_audio_and_invalid_ranges(self):
        data = {"audio_sha256": "abc", "sample_rate": 1000,
                "words": [{"id": "one", "reference": [100, 200], "predicted": [3, 3]}]}
        with self.assertRaises(ValueError):
            module.evaluate(data, "different")
        with self.assertRaises(ValueError):
            module.evaluate(data, "abc")

    def test_joint_accuracy_accounts_for_both_edges_and_missing_words(self):
        data = {"audio_sha256": "abc", "sample_rate": 1000, "frames": 1000, "words": [
            {"id": "one", "reference": [100, 200], "predicted": [100, 350]},
            {"id": "two", "reference": [400, 500], "predicted": [250, 500]},
            {"id": "three", "reference": [600, 700], "predicted": [650, 750]},
            {"id": "four", "reference": [800, 900], "predicted": None}]}
        result = module.evaluate(data, "abc")
        self.assertEqual(result["coverage"], .75)
        joint = result["both_boundaries_within_ms"]
        self.assertEqual(joint["100"]["passed_words"], 1)
        self.assertEqual(joint["100"]["matched_fraction"], 1 / 3)
        self.assertEqual(joint["100"]["all_reference_fraction"], .25)
        self.assertEqual(joint["200"]["all_reference_fraction"], .75)

    def test_empty_predictions_have_no_matched_fraction(self):
        data = {"audio_sha256": "abc", "sample_rate": 1000, "frames": 200,
                "words": [{"id": "one", "reference": [0, 200], "predicted": None}]}
        joint = module.evaluate(data, "abc")["both_boundaries_within_ms"]["100"]
        self.assertIsNone(joint["matched_fraction"])
        self.assertEqual(joint["all_reference_fraction"], 0)

    def test_signed_bias_distinguishes_systematic_lag_from_mixed_errors(self):
        data = {"audio_sha256": "abc", "sample_rate": 1000, "words": [
            {"id": "one", "reference": [100, 200], "predicted": [120, 220]},
            {"id": "two", "reference": [300, 400], "predicted": [320, 420]},
            {"id": "three", "reference": [500, 600], "predicted": None}]}
        start = module.evaluate(data, "abc")["start"]
        self.assertEqual((start["mean_signed_ms"], start["median_signed_ms"]), (20, 20))
        self.assertEqual((start["early_words"], start["exact_words"], start["late_words"]), (0, 0, 2))
        data["words"][1]["predicted"] = [280, 380]
        start = module.evaluate(data, "abc")["start"]
        self.assertEqual(start["mean_absolute_ms"], 20)
        self.assertEqual(start["mean_signed_ms"], 0)
        self.assertEqual((start["early_words"], start["exact_words"], start["late_words"]), (1, 0, 1))

    def test_rejects_intervals_past_audio_end(self):
        data = {"audio_sha256": "abc", "sample_rate": 1000, "frames": 200,
                "words": [{"id": "one", "reference": [0, 201], "predicted": None}]}
        with self.assertRaises(ValueError):
            module.evaluate(data, "abc")
        data["words"][0].update(reference=[0, 200], predicted=[10, 201])
        with self.assertRaises(ValueError):
            module.evaluate(data, "abc")

    def test_reference_order_and_duplicate_ids_are_rejected(self):
        data = {"audio_sha256": "abc", "sample_rate": 1000, "words": [
            {"id": "one", "reference": [100, 200]},
            {"id": "two", "reference": [150, 300]}]}
        with self.assertRaisesRegex(ValueError, "ordered"):
            module.evaluate(data, "abc")
        data["words"][1] = {"id": "one", "reference": [200, 300]}
        with self.assertRaisesRegex(ValueError, "unique"):
            module.evaluate(data, "abc")

    def test_prediction_order_violations_are_reported_even_across_missing_words(self):
        data = {"audio_sha256": "abc", "sample_rate": 1000, "words": [
            {"id": "one", "reference": [100, 200], "predicted": [300, 400]},
            {"id": "missing", "reference": [200, 300]},
            {"id": "three", "reference": [300, 400], "predicted": [100, 200]}]}
        result = module.evaluate(data, "abc")
        self.assertEqual(result["coverage"], 2 / 3)
        self.assertEqual(result["prediction_order_violations"], [{"previous_id": "one", "id": "three"}])

    def test_pcm_wav_frame_check_does_not_reject_resampled_or_other_formats(self):
        with tempfile.TemporaryDirectory() as temp:
            audio = pathlib.Path(temp) / "audio.wav"
            with wave.open(str(audio), "wb") as output:
                output.setnchannels(1)
                output.setsampwidth(2)
                output.setframerate(24000)
                output.writeframes(b"\0\0" * 100)
            module.validate_wav_frames(audio, {"sample_rate": 24000, "frames": 100})
            with self.assertRaisesRegex(ValueError, "frame count"):
                module.validate_wav_frames(audio, {"sample_rate": 24000, "frames": 99})
            module.validate_wav_frames(audio, {"sample_rate": 48000, "frames": 200})
            module.validate_wav_frames(audio, {"sample_rate": 24000})
            audio.write_bytes(b"not a WAV")
            module.validate_wav_frames(audio, {"sample_rate": 24000, "frames": 100})
if __name__ == "__main__":
    unittest.main()
