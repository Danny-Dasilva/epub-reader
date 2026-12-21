import unittest

import numpy as np
import unmodified_probe as probe


class AlignmentTests(unittest.TestCase):
    def setUp(self):
        t = np.arange(2 * probe.RATE) / probe.RATE
        self.signal = (0.4 * np.sin(2 * np.pi * (120 * t + 210 * t * t))).astype(np.float32)

    def test_identical_audio_follows_diagonal(self):
        mapping, cost = probe.align(self.signal, self.signal, 1.0)
        np.testing.assert_array_equal(mapping, np.arange(len(mapping)))
        self.assertLess(cost, 1e-8)

    def test_finds_inserted_silence_after_a_known_boundary(self):
        at = round(0.8 * probe.RATE)
        shifted = np.concatenate((self.signal[:at], np.zeros(round(0.2 * probe.RATE), dtype=np.float32), self.signal[at:]))
        mapping, _ = probe.align(self.signal, shifted, 1.0)
        before = round(0.5 * probe.RATE / probe.HOP)
        after = round(1.5 * probe.RATE / probe.HOP)
        self.assertLess(abs(mapping[before] - before), 3)
        self.assertLess(abs(mapping[after] - after - 20), 4)

    def test_accepts_a_piecewise_expected_path(self):
        # Exercise the time-map routing independently of the Sonic wrapper.
        # This signal contains a 200 ms inserted pause at a known location.
        at = round(0.8 * probe.RATE)
        shifted = np.concatenate((self.signal[:at], np.zeros(round(0.2 * probe.RATE), dtype=np.float32), self.signal[at:]))
        pause_frame = at / probe.HOP
        mapping, _ = probe.align(self.signal, shifted, 1.0, expected_mapping=lambda i: i + (20 if i >= pause_frame else 0))
        before = round(0.5 * probe.RATE / probe.HOP)
        after = round(1.5 * probe.RATE / probe.HOP)
        self.assertLess(abs(mapping[before] - before), 3)
        self.assertLess(abs(mapping[after] - after - 20), 4)


if __name__ == '__main__':
    unittest.main()
