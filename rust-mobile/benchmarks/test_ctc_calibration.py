import importlib.util
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("ctc_calibration", Path(__file__).with_name("ctc-calibration.py"))
cal = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cal)


class CalibrationTest(unittest.TestCase):
    def test_batches_enforce_window_and_holdout_cutoff(self):
        data = [{"startTime": 0., "endTime": 1.}, {"startTime": 10., "endTime": 11.},
                {"startTime": 14., "endTime": 15.}]
        self.assertEqual([len(x) for x in cal.batches(data, 12.)], [1, 1])

    def test_metrics_report_observed_errors(self):
        data = [{"reference_end": 1., "predicted_end": .9},
                {"reference_end": 2., "predicted_end": 1.8}]
        result = cal.metrics(data, lambda row: row["predicted_end"])
        self.assertAlmostEqual(result["end_mae_ms"], 150.)
        self.assertAlmostEqual(result["end_p90_ae_ms"], 200.)

    def test_unrepresentable_word_is_rejected(self):
        with self.assertRaises(ValueError):
            cal.clean("42")


if __name__ == "__main__":
    unittest.main()
