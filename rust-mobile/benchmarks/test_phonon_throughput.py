import importlib.util
from pathlib import Path
import unittest

path = Path(__file__).with_name("analyze-phonon-throughput.py")
spec = importlib.util.spec_from_file_location("phonon_throughput", path)
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)

class ThroughputTests(unittest.TestCase):
    def events(self):
        names = module.NAMES
        return [dict(event=name, run_id="a", sentence_index=0, monotonic_ns=i * 1_000_000,
                     **({"samples": 24000, "sample_rate": 24000} if i == 1 else {}))
                for i, name in enumerate(names)]

    def test_speed_and_units(self):
        row = module.analyze(self.events(), 125)["sentences"][0]
        self.assertEqual(row["audio_ms_at_speed"], 800)
        self.assertEqual(row["synthesis_ms"], 1)
        self.assertEqual(row["alignment_ms"], 1)
        self.assertEqual(row["production_minus_audio_ms"], -797)

    def test_rejects_partial_duplicate_and_mixed_runs(self):
        events = self.events()
        for bad in (events[:-1], events + [events[0]], events[:3] + [dict(events[3], run_id="b")]):
            with self.assertRaises(ValueError):
                module.analyze(bad, 100)

    def test_rejects_bad_clock_and_pcm(self):
        events = self.events()
        events[2]["monotonic_ns"] = -1
        with self.assertRaises(ValueError): module.analyze(events, 100)
        events = self.events()
        events[1]["sample_rate"] = 0
        with self.assertRaises(ValueError): module.analyze(events, 100)
        with self.assertRaises(ValueError): module.analyze(self.events(), 0)

if __name__ == "__main__": unittest.main()
