import importlib.util
import json
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("sentence_trace", Path(__file__).with_name("analyze_sentence_trace.py"))
trace = importlib.util.module_from_spec(spec)
spec.loader.exec_module(trace)


def event(name, index, time, **data):
    return json.dumps(dict(run_id="run", event=name, sentence_index=index, monotonic_ns=time, **data))


class SentenceTraceTests(unittest.TestCase):
    def test_associates_by_index_and_keeps_partial_sentence(self):
        lines = [event("trace_synthesis_start", 0, 1_000_000, text_sha256="abc", text_bytes=4),
                 event("trace_synthesis_complete", 0, 11_000_000, samples=24000, sample_rate=24000),
                 event("trace_alignment_complete", 0, 16_000_000, available=True, word_count=4, valid_ranges=True),
                 event("trace_synthesis_start", 1, 20_000_000)]
        result = trace.analyze(lines, "run")["sentences"]
        self.assertEqual(result[0]["synthesis_ms"], 10)
        self.assertEqual(result[0]["alignment_ms"], 5)
        self.assertEqual(result[0]["pcm_ms"], 1000)
        self.assertTrue(result[0]["complete"])
        self.assertFalse(result[1]["complete"])

    def test_rejects_duplicate_and_timestamp_regression(self):
        start = event("trace_synthesis_start", 0, 20)
        with self.assertRaises(ValueError):
            trace.analyze([start, start], "run")
        with self.assertRaises(ValueError):
            trace.analyze([start, event("trace_synthesis_complete", 0, 10, samples=1, sample_rate=1)], "run")

    def test_filters_other_runs_and_missing_event_is_not_zero(self):
        lines = [event("trace_synthesis_start", 0, 10)]
        with self.assertRaises(ValueError):
            trace.analyze(lines, "other")
        row = trace.analyze(lines, "run")["sentences"][0]
        self.assertNotIn("alignment_ms", row)

    def test_preserves_outcome_and_input_counts_without_inventing_failure_reason(self):
        lines = [event("trace_synthesis_complete", 0, 10, samples=954240, sample_rate=24000),
                 event("trace_alignment_complete", 0, 20, available=True, word_count=0,
                       valid_ranges=False, outcome="alignment_error", spoken_word_count=156,
                       pcm_frames=954240)]
        row = trace.analyze(lines, "run")["sentences"][0]
        self.assertEqual((row["alignment_outcome"], row["spoken_word_count"], row["pcm_frames"]),
                         ("alignment_error", 156, 954240))
        self.assertNotIn("failure_reason", row)
        with self.assertRaisesRegex(ValueError, "invalid alignment outcome"):
            trace.analyze([lines[0], event("trace_alignment_complete", 0, 20, outcome="invented")], "run")

    def test_pipeline_tracks_actual_overlap_and_worker_wait(self):
        lines = [event("trace_synthesis_start", 0, 0),
                 event("trace_synthesis_complete", 0, 10_000_000, samples=24000, sample_rate=24000),
                 event("trace_alignment_start", 0, 15_000_000),
                 event("trace_synthesis_start", 1, 20_000_000),
                 event("trace_synthesis_complete", 1, 40_000_000, samples=24000, sample_rate=24000),
                 event("trace_alignment_complete", 0, 30_000_000),
                 event("trace_alignment_start", 1, 42_000_000),
                 event("trace_alignment_complete", 1, 50_000_000)]
        first, second = trace.analyze(lines, "run")["sentences"]
        self.assertEqual(first["post_synthesis_to_alignment_ms"], 5)
        self.assertEqual(first["alignment_work_ms"], 15)
        self.assertEqual(first["next_synthesis_overlap_ms"], 10)
        self.assertEqual(second["alignment_work_ms"], 8)
        self.assertNotIn("next_synthesis_overlap_ms", second)

    def test_rejects_bad_pipeline_order(self):
        with self.assertRaises(ValueError):
            trace.analyze([event("trace_synthesis_complete", 0, 20, samples=1, sample_rate=1),
                           event("trace_alignment_start", 0, 10)], "run")
        with self.assertRaises(ValueError):
            trace.analyze([event("trace_alignment_start", 0, 20),
                           event("trace_alignment_complete", 0, 10)], "run")


if __name__ == "__main__":
    unittest.main()
