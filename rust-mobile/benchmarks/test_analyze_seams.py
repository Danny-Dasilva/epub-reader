import math
import unittest

from analyze_seams import analyze


class SeamDiagnosticsTest(unittest.TestCase):
    def test_quiet_edges_are_separate_and_threshold_dependent(self):
        # At 10 Hz each frame is 100 ms. Quiet can span the entire chunk.
        result = analyze([0.3, 0.005, 0.0], [0.0, 0.002, 0.3], 10, .001)
        self.assertEqual(result['edge_silence_ms'], 200)
        by_threshold = {x['threshold']: x for x in result['edge_quiet_threshold_sensitivity']}
        self.assertEqual(by_threshold[.001]['left_edge_quiet_ms'], 100)
        self.assertEqual(by_threshold[.001]['right_edge_quiet_ms'], 100)
        self.assertEqual(by_threshold[.01]['combined_edge_quiet_ms'], 400)

    def test_boundary_step_is_ranked_against_local_nonseam_steps(self):
        result = analyze([0., 0., 0.], [1., 1., 1.], 100, .001)
        self.assertEqual(result['seam_step'], 1.)
        self.assertEqual(result['local_100ms_step_p99'], 0.)
        self.assertEqual(result['fraction_local_steps_strictly_smaller_than_seam'], 1.)
        too_short = analyze([0.], [1.], 100, .001)
        self.assertIsNone(too_short['local_100ms_step_p99'])
        self.assertIsNone(too_short['fraction_local_steps_strictly_smaller_than_seam'])
        flat = analyze([0., 0.], [0., 0.], 100, .001)
        self.assertEqual(flat['fraction_local_steps_strictly_smaller_than_seam'], 0.)

    def test_rejects_invalid_inputs(self):
        for args in (([], [0.], 1, .001), ([0.], [], 1, .001),
                     ([0.], [0.], 0, .001), ([0.], [0.], 1, math.nan)):
            with self.assertRaises(ValueError):
                analyze(*args)


if __name__ == '__main__':
    unittest.main()
