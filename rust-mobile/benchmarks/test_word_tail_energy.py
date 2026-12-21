import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location("energy", Path(__file__).with_name("inspect-word-tail-energy.py"))
energy = importlib.util.module_from_spec(spec)
spec.loader.exec_module(energy)


class TailEnergyTests(unittest.TestCase):
    def test_partial_window_is_weighted_by_frames(self):
        # At 100 Hz, windows contain two frames. The final quiet one-frame
        # window represents one third of this region, not half of its windows.
        value = energy.measure([3000, 3000, 0], 100, 0, 3)
        self.assertAlmostEqual(value["fraction_frames_in_windows_below_rms"]["0.001"], 1 / 3)
        self.assertAlmostEqual(value["peak_abs"], 3000 / 32768)

    def test_rejects_invalid_ranges(self):
        for start, end in [(0, 0), (-1, 1), (0, 4), (2, 1)]:
            with self.assertRaises(ValueError):
                energy.measure([1, 2, 3], 100, start, end)


if __name__ == "__main__":
    unittest.main()
