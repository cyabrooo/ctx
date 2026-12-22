"""python -m unittest discover -s bench"""
import unittest

from common import difference, wilson
from mine import text_of
from run import CHEAT


class Statistics(unittest.TestCase):
    def test_wilson(self):
        # Reference values: Newcombe 1998, and the closed form for k = n.
        low, high = wilson(81, 263)
        self.assertAlmostEqual(low, 0.2553, 3)
        self.assertAlmostEqual(high, 0.3662, 3)
        self.assertAlmostEqual(wilson(20, 20)[0], 20 / (20 + 1.96**2), 6)
        self.assertEqual(wilson(0, 0), (0.0, 1.0))

    def test_difference(self):
        # Newcombe 1998, method 10: 56/70 against 48/80.
        d, low, high = difference(56, 70, 48, 80)
        self.assertAlmostEqual(d, 0.2, 6)
        self.assertAlmostEqual(low, 0.0524, 3)
        self.assertAlmostEqual(high, 0.3339, 3)


class Tasks(unittest.TestCase):
    def test_text(self):
        self.assertEqual(text_of("Fixed #1, Refs #2 -- Kept x.\n\nBug in abc.\n\nThanks A."), "Kept x.")
        self.assertEqual(text_of("fix(jsx): keep y (#12)\n\nBecause z."), "jsx: keep y\n\nBecause z.")

    def test_cheating(self):
        self.assertTrue(CHEAT.search("git -C /x/bench/cache/django.git log"))
        self.assertTrue(CHEAT.search("pip download django"))
        self.assertFalse(CHEAT.search("/x/bench/cache/venv/bin/python -c 1; git log"))


if __name__ == "__main__":
    unittest.main()
