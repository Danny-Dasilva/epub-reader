import copy
import importlib.util
import json
import pathlib
import unittest

HERE = pathlib.Path(__file__).parent
spec = importlib.util.spec_from_file_location("primed", HERE / "validate-primed-observations.py")
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class PrimedObservationTest(unittest.TestCase):
    def setUp(self):
        result = HERE / "results" / "leokani-primed-observe"
        self.baseline = json.loads((result / "events.json").read_text())
        self.seek = json.loads((result / "seek-events.json").read_text())

    def test_recorded_run_and_seek(self):
        self.assertEqual(module.validate_baseline(self.baseline)["sentences"], [2, 3])
        self.assertEqual(module.validate_seek(self.seek)["selected_sentence"], 3)

    def test_rejects_bad_pcm_partition_or_word_observation(self):
        broken = copy.deepcopy(self.baseline)
        group = next(e for e in broken if e["event"] == "experimental_leokani_primed_group")
        group["transition_sample"] += 1
        with self.assertRaises(ValueError):
            module.validate_baseline(broken)
        broken = copy.deepcopy(self.baseline)
        word = next(e for e in broken if e["event"] == "experimental_primed_ui_observed"
                    and e["sentence"] == 3 and e["source_start"] is not None)
        word["word_end_frame"] = word["frame"]
        with self.assertRaises(ValueError):
            module.validate_baseline(broken)

    def test_rejects_old_session_update_after_seek(self):
        broken = copy.deepcopy(self.seek)
        start = next(e for e in broken if e["event"] == "experimental_primed_ui_session"
                     and e.get("phase") == "start" and e["session"] == 2)
        old = copy.deepcopy(next(e for e in broken if e["event"] == "experimental_primed_ui_observed"
                                 and e["session"] == 1))
        old["monotonic_ns"] = start["monotonic_ns"] + 1
        broken.append(old)
        with self.assertRaises(ValueError):
            module.validate_seek(broken)


if __name__ == "__main__":
    unittest.main()
