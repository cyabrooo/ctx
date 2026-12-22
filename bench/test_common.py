"""python -m unittest discover -s bench"""
import unittest

import json

from common import difference, wilson
from mine import text_of
from run import CHEAT, broken, outcome
import ledger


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


def _round(id, tokens, out, tools=(), done=True):
    u = {"input_tokens": tokens[0], "cache_read_input_tokens": tokens[1], "cache_creation_input_tokens": tokens[2],
         "cache_creation": {"ephemeral_1h_input_tokens": tokens[2]}, "output_tokens": 1}
    es = [{"type": "stream_event", "event": {"type": "message_start", "message": {"id": id, "usage": u}}},
          {"type": "assistant", "message": {"id": id, "usage": u, "content": [
              {"type": "tool_use", "name": n, "id": n, "input": {}} for n in tools]}}]
    if done:
        es.append({"type": "stream_event", "event": {"type": "message_delta", "usage": {"output_tokens": out}}})
    return [json.dumps(e) for e in es]


class Costs(unittest.TestCase):
    BLOCK = json.dumps({"type": "user", "message": {"content": [{"type": "text", "text": "Stop hook feedback:\nctx"}]}})

    def test_rounds(self):
        lines = ["no json", *_round("a", (2, 1000, 500), 40, ["Read", "Edit"]), self.BLOCK, *_round("b", (2, 1500, 0), 7)]
        a, b = ledger.rounds(lines)
        self.assertEqual((a["tools"], a["block"], a["out"], b["block"]), (["Read", "Edit"], 0, 40, 1))
        t = ledger.total([a, b])
        self.assertEqual([t[k] for k in ledger.KEYS], [4, 47, 2500, 0, 500])
        self.assertAlmostEqual(t["usd"], (4 * 0.1 + 47 * 0.5 + 2500 * 0.01 + 500 * 0.2) / 1e6, 12)

    def test_a_stopped_run_is_not_free(self):
        lines = _round("a", (2, 1000, 500), 40) + _round("b", (2, 1500, 0), 7, done=False)
        rs = ledger.rounds(lines)
        self.assertIsNone(ledger.bill(lines))
        self.assertEqual((ledger.total(rs)["read"], ledger.total(rs)["out"], rs[1]["cut"]), (2500, 40, True))
        self.assertFalse(broken(lines, timed_out=True))
        self.assertTrue(broken(lines, timed_out=False))

    def test_long_prompts_cost_more(self):
        r = {"in": 0, "out": 0, "read": 100_001, "write5m": 0, "write1h": 0}
        self.assertAlmostEqual(ledger.usd(r), 100_001 * 0.05 / 1e6, 12)

    def test_outcomes(self):
        self.assertEqual(outcome(True, "success", "verified"), "success")
        self.assertEqual(outcome(True, "success", "none"), "success")
        for status in ("unverified", "no_bundle", "unchanged"):
            self.assertEqual(outcome(True, "success", status), "unverified")
        self.assertEqual(outcome(False, "success", "verified"), "fail")
        self.assertEqual(outcome(True, "timeout", "verified"), "abort")


if __name__ == "__main__":
    unittest.main()
