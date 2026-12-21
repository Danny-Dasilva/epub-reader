import struct
import unittest
from compare import compare


class CompareTests(unittest.TestCase):
    def test_reports_changed_values(self):
        a = struct.pack("<3f", 0, 1, -2)
        b = struct.pack("<3f", 0, 1.5, -2)
        result = compare(a, b)
        self.assertEqual(result["count"], 3)
        self.assertEqual(result["different_values"], 1)
        self.assertEqual(result["max_abs_difference"], 0.5)
        self.assertAlmostEqual(result["mean_abs_difference"], 1 / 6)

    def test_rejects_invalid_input(self):
        for a, b in [(b"", b""), (b"123", b"123"), (b"1234", b"12345678"),
                     (struct.pack("<f", float("nan")), struct.pack("<f", 0))]:
            with self.assertRaises(ValueError):
                compare(a, b)


if __name__ == "__main__":
    unittest.main()
