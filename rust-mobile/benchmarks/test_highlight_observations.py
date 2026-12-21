import copy
import importlib.util
import pathlib
import unittest


spec = importlib.util.spec_from_file_location(
    "highlight_observations", pathlib.Path(__file__).with_name("validate-highlight-observations.py"))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class HighlightEvidenceTest(unittest.TestCase):
    def setUp(self):
        self.fixture = "a" * 64
        self.expected = {"fixture_sha256": self.fixture, "sentences": [
            {"chapter": 0, "sentence": 0, "sentence_bounds": [0, 11], "source_ranges": [[0, 3], [4, 10]]}]}
        self.events = [
            {"event": "reader_ready", "run_id": "run", "monotonic_ns": 1,
             "fixture_sha256": self.fixture},
            {"event": "ui_highlight_session", "run_id": "run", "monotonic_ns": 2,
             "session": 1, "phase": "start", "chapter": 0, "sentence": 0},
            {"event": "ui_highlight_observation", "run_id": "run", "monotonic_ns": 3,
             "session": 1, "frame": 20, "paused": False, "chapter": 0, "sentence": 0,
             "observed_segment": [0, 0], "source_start": 0, "source_end": 3,
             "word_start_frame": 10, "word_end_frame": 30},
            {"event": "ui_highlight_observation", "run_id": "run", "monotonic_ns": 4,
             "session": 1, "frame": 40, "paused": False, "chapter": 0, "sentence": 0,
             "observed_segment": [0, 0], "source_start": 4, "source_end": 10,
             "word_start_frame": 30, "word_end_frame": 50},
            {"event": "ui_highlight_session", "run_id": "run", "monotonic_ns": 5,
             "session": 1, "phase": "end"},
        ]

    def test_valid_independent_expected_ranges_and_coverage(self):
        result = module.validate(self.events, self.expected, "run", require_all=True)
        self.assertEqual(result["distinct_expected_words_observed"], 2)
        self.assertTrue(result["all_expected_observed"])

    def test_spoken_ranges_stay_within_sentence_and_before_active_word(self):
        events = copy.deepcopy(self.events)
        events[2].update(spoken_start=None, spoken_end=None)
        events[3].update(spoken_start=0, spoken_end=4)
        self.assertEqual(module.validate(events, self.expected, "run")["spoken_range_observations"], 1)
        for patch in ({"spoken_start": 1}, {"spoken_end": 5}, {"spoken_end": 10}):
            invalid = copy.deepcopy(events); invalid[3].update(patch)
            with self.subTest(patch=patch), self.assertRaises(ValueError):
                module.validate(invalid, self.expected, "run")
        missing = copy.deepcopy(events); del missing[3]["spoken_end"]
        with self.assertRaisesRegex(ValueError, "incomplete spoken"):
            module.validate(missing, self.expected, "run")

    def test_rejects_stale_session_after_replacement(self):
        events = copy.deepcopy(self.events[:3])
        events.append({"event": "ui_highlight_session", "run_id": "run", "monotonic_ns": 4,
                       "session": 2, "phase": "start", "chapter": 0, "sentence": 0})
        stale = copy.deepcopy(self.events[3]); stale["monotonic_ns"] = 5
        events.append(stale)
        with self.assertRaisesRegex(ValueError, "stale"):
            module.validate(events, self.expected, "run")

    def test_rejects_mismatched_fixture_source_and_outside_frame(self):
        for field, value in (("source_start", 1), ("word_end_frame", 19),
                             ("observed_segment", [False, 0]), ("paused", 1)):
            events = copy.deepcopy(self.events); events[2][field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                module.validate(events, self.expected, "run")
        events = copy.deepcopy(self.events); events[0]["fixture_sha256"] = "b" * 64
        with self.assertRaisesRegex(ValueError, "fixture"):
            module.validate(events, self.expected, "run")

    def test_frame_count_at_word_boundary_selects_last_presented_frame(self):
        events = copy.deepcopy(self.events)
        events[2]["frame"] = 30
        events[3]["frame"] = 31
        self.assertTrue(module.validate(events, self.expected, "run", require_all=True)["all_expected_observed"])
        events[3]["frame"] = 30
        with self.assertRaisesRegex(ValueError, "word interval"):
            module.validate(events, self.expected, "run")

    def test_older_traces_require_explicit_legacy_frame_semantics(self):
        events = copy.deepcopy(self.events)
        events[2]["frame"] = 29
        events[3]["frame"] = 30
        with self.assertRaisesRegex(ValueError, "word interval"):
            module.validate(events, self.expected, "run")
        result = module.validate(events, self.expected, "run", frame_semantics="legacy-next-frame")
        self.assertEqual(result["frame_semantics"], "legacy-next-frame")
        with self.assertRaisesRegex(ValueError, "frame semantics"):
            module.validate(events, self.expected, "run", frame_semantics="unknown")

    def test_rejects_missing_words_and_regressed_frame(self):
        with self.assertRaisesRegex(ValueError, "not all"):
            module.validate(self.events[:3], self.expected, "run", require_all=True)
        events = copy.deepcopy(self.events); events[3]["frame"] = 19
        with self.assertRaisesRegex(ValueError, "regressed"):
            module.validate(events, self.expected, "run")


if __name__ == "__main__":
    unittest.main()
