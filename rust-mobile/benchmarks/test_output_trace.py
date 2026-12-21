import importlib.util
import json
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location('output_trace', Path(__file__).with_name('analyze_output_trace.py'))
trace = importlib.util.module_from_spec(spec)
spec.loader.exec_module(trace)


def segment(index, boundary, head, count):
    return {'run_id':'r', 'event':'trace_output_segment', 'monotonic_ns':index + 1,
            'segment_index':index, 'segment_frames':24000, 'boundary_frame':boundary,
            'sample_rate':24000, 'head_frame':head, 'underruns':count}


def run(items):
    return trace.analyze([json.dumps(x) for x in items], 'r')


class OutputTraceTests(unittest.TestCase):
    def test_separate_observations_and_headroom(self):
        result = run([segment(0, 0, None, None), segment(1, 24000, 12000, 2), segment(2, 48000, 48000, 4)])
        self.assertIsNone(result['snapshots'][1]['underruns_since_previous_snapshot'])
        self.assertEqual(result['snapshots'][1]['estimated_unpresented_ms'], 500)
        self.assertEqual(result['snapshots'][2]['underruns_since_previous_snapshot'], 2)
        self.assertFalse(result['final_snapshot_seen'])

    def test_missing_observations_are_not_zero(self):
        a, b, c = segment(0, 0, None, 0), segment(1, 24000, None, None), segment(2, 48000, 48001, 3)
        rows = run([a,b,c])['snapshots']
        self.assertIsNone(rows[1]['estimated_unpresented_ms'])
        self.assertIsNone(rows[2]['underruns_since_previous_snapshot'])
        self.assertIsNone(rows[2]['estimated_unpresented_ms'])
        self.assertTrue(rows[2]['head_past_boundary'])

    def test_invalid_counts_discontinuity_and_duplicate_fail(self):
        for bad in [segment(1, 23999, 1, 1), segment(0, 24000, 1, 1), segment(1, 24000, 1, -1)]:
            with self.assertRaises(ValueError): run([segment(0,0,None,0), bad])

    def test_final_snapshot_and_counter_regression(self):
        first = segment(0,0,None,None)
        end = {'run_id':'r', 'event':'trace_output_end', 'monotonic_ns':2, 'boundary_frame':24000,
               'sample_rate':24000,'head_frame':23000,'underruns':1,
               'session_alive':True,'output_failed':False,'producer_error':False}
        self.assertTrue(run([first,end])['final_snapshot_seen'])
        with self.assertRaises(ValueError): run([first,end,end])
        with self.assertRaises(ValueError): run([segment(0,0,None,2),segment(1,24000,1,1)])


if __name__ == '__main__': unittest.main()
