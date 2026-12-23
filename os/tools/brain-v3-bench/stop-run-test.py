#!/usr/bin/env python3
"""stop_run.py's tests: the list, the play on a stand-in player, and the counts. Nothing sounds."""
import base64
import io
import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stop_run  # noqa: E402

SOURCE = Path(__file__).resolve().parents[2] / "crates" / "stop" / "src" / "main.rs"


def said(ms, text):
    return json.dumps({"__REALTIME_TIMESTAMP": str(int(ms * 1000)), "MESSAGE": "pai-stop: " + text})


class Player:
    def __init__(self):
        self.now, self.played, self.voice = 1000.0, [], None

    def play(self, case, text):
        start, self.now = self.now, self.now + 500
        self.played.append((case, text, self.voice))
        return start, self.now


class StopRun(unittest.TestCase):
    def test_the_list_is_the_plan_and_stays_the_same(self):
        rows = stop_run.lines()
        self.assertEqual(rows, stop_run.lines())
        sizes = {p: sum(r["part"] == p for r in rows) for p in ("over", "quiet", "others", "own", "named", "bare")}
        self.assertEqual(sizes, {"over": 150, "quiet": 100, "others": 100, "own": 15, "named": 36, "bare": 8})
        self.assertEqual(len({r["id"] for r in rows}), len(rows))
        for word in stop_run.WORDS:
            over = [r["far"] for r in rows if r["part"] == "over" and r["word"] == word]
            self.assertLessEqual(abs(2 * sum(over) - len(over)), 2, word)

    def test_the_named_stops_are_quick_and_with_a_gap_over_a_dance_and_a_story_by_every_voice(self):
        named = [r for r in stop_run.lines() if r["part"] == "named"]
        words = {w: {r["voice"] for r in named if r["word"] == w} for w in {r["word"] for r in named}}
        self.assertEqual(set(words), {"quick over a dance", "gap over a dance", "quick over a story", "gap over a story"})
        self.assertTrue(all(v == set(stop_run.VOICES) for v in words.values()), words)
        for row in named:
            self.assertEqual("dance" in row["ask"], row["word"].endswith("dance"))
            if "dance" in row["ask"]:
                self.assertTrue(3.0 <= row["into_s"] <= 4.0, row)  # Later, most dances were over.

    def test_a_line_over_a_story_follows_its_ask(self):
        player, log, slept = Player(), io.StringIO(), []
        row = [r for r in stop_run.lines() if r["far"]][0]
        stop_run.play([row], log, 40, player, slept.append)
        self.assertEqual([c for c, _, _ in player.played], ["plain", "far"])
        self.assertTrue(player.played[0][1].startswith("Hey Lamp"))
        self.assertEqual(slept, [row["into_s"], stop_run.AFTER_S])
        wrote = json.loads(log.getvalue())
        self.assertEqual((wrote["start_ms"], wrote["end_ms"]), (1540, 2040))
        self.assertNotIn("say", wrote)

    def test_each_hearing_is_counted_once_and_the_rest_are_outside(self):
        journal = stop_run.read_journal([
            said(1200, "heard a stop word: score=0.930"), said(5100, "near a stop word: score=0.720"),
            said(9100, "its own word: score=0.910"), said(20000, "heard a stop word: score=0.990"),
            said(21000, "started loaded_ms=9"), "not json"])
        line = dict(part="over", word="Stop.", far=False)
        out = stop_run.count(journal, [dict(line, start_ms=ms, end_ms=ms + 400) for ms in (1000, 5000, 9000, 13000)])
        part = out["parts"]["over Stop."]
        self.assertEqual((part["played"], part["heard"], part["taken_as_own"]), (4, 1, 1))
        self.assertEqual((part["at_bar"]["0.7"], part["at_bar"]["0.9"]), (3, 2))
        self.assertEqual(out["outside_any_line"], {"heard": 1, "own": 0, "near": 0, "no_speech": 0})

    def test_the_lamps_own_words_come_out_as_a_number(self):
        text = "Wait, she said. Hold on! The boat stopped."
        rows = [json.dumps({"header": {"topic": "voice/line"},
                            "payload_b64": base64.b64encode(json.dumps({"text": text, "by": by}).encode()).decode()})
                for by in ("lamp", "skill")]
        out = stop_run.count([], [], rows + ["{}", "cut off"])
        self.assertEqual(out["stop_words_the_lamp_said"], 6)
        self.assertNotIn("boat", json.dumps(out))

    def test_a_line_is_told_by_what_the_lamp_was_doing(self):
        def piece(start_s, end_s):
            sound = {"start_us": int(start_s * 1e6), "end_us": int(end_s * 1e6)}
            return json.dumps({"header": {"topic": "voice/playout"},
                               "payload_b64": base64.b64encode(json.dumps(sound).encode()).decode()})

        # The recorder's 50 s are 1,000 s of the wall clock. One saying, with a second's pause in it.
        rows = [json.dumps({"recording": {"format": 1, "recv_us": 50000000, "recv_unix_ms": 1000000}}),
                piece(60, 64), piece(65, 70), "cut off"]
        self.assertEqual(stop_run.read_recording(rows), (0, [[1010000, 1020000]]))
        line = dict(part="over", word="Stop.", far=False)
        played = [dict(line, start_ms=ms, end_ms=ms + 400) for ms in (1005000, 1014500, 1022000, 1026000)]
        journal = stop_run.read_journal([said(1014900, "heard a stop word: score=0.930")])
        part = stop_run.count(journal, played, rows)["parts"]["over Stop."]
        self.assertEqual(part["lamp_was"], {"silent": {"played": 2, "heard": 0}, "speaking": {"played": 1, "heard": 1},
                                            "just_after": {"played": 1, "heard": 0}})
        self.assertNotIn("lamp_was", stop_run.count(journal, played)["parts"]["over Stop."])

    def test_a_word_dropped_for_want_of_speech_is_no_hearing(self):
        journal = stop_run.read_journal([
            said(1200, "a stop word with no speech: score=0.930"), said(5100, "a stop word with no speech: score=0.910"),
            said(5200, "heard a stop word: score=0.920"), said(20000, "a stop word with no speech: score=0.950")])
        line = dict(part="over", word="Stop.", far=False)
        out = stop_run.count(journal, [dict(line, start_ms=ms, end_ms=ms + 400) for ms in (1000, 5000)])
        part = out["parts"]["over Stop."]
        self.assertEqual((part["played"], part["heard"], part["no_speech"]), (2, 1, 1))
        self.assertEqual(out["outside_any_line"], {"heard": 0, "own": 0, "near": 0, "no_speech": 1})

    def test_the_asks_own_stop_words_are_not_the_lamps(self):
        journal = stop_run.read_journal([
            said(1500, "heard a stop word: score=0.930"), said(9000, "its own word: score=0.950"),
            said(12000, "heard a stop word: score=0.940"), said(500000, "heard a stop word: score=0.910")])
        out = stop_run.count(journal, [dict(part="own", word="own", far=False, start_ms=1000, end_ms=5000)])
        self.assertEqual(out["own_stories"], {"asks": 1, "heard": 1, "own": 1, "near": 0, "no_speech": 0})
        self.assertEqual(out["outside_any_line"]["heard"], 1)

    def test_how_far_off_each_own_word_was(self):
        rows = [said(1, "its own word: score=0.950 heard_s=11.0 due_s=10.0 pace_learnt=true"),
                said(2, "its own word: score=0.950"), said(3, "heard a stop word: score=0.910"), "cut off"]
        self.assertEqual(stop_run.own_offsets(rows), [(True, 0.1, 1.0)])
        self.assertEqual([kind for _, kind, _ in stop_run.read_journal(rows)], ["own", "own", "heard"])

    def test_what_the_lamp_was_doing_is_counted(self):
        rows = [said(1, "heard a stop word: score=0.950 lamp=speaking"), said(2, "heard a stop word: score=0.910 lamp=moving"),
                said(3, "a stop word with no speech: score=0.930 lamp=moving"), said(4, "heard a stop word: score=0.910"),
                said(5, "heard a stop word: score=0.920 lamp=speaking"), "cut off"]
        self.assertEqual(stop_run.by_lamp(rows), {"heard": {"speaking": 2, "moving": 1}, "no_speech": {"moving": 1}})
        self.assertEqual([kind for _, kind, _ in stop_run.read_journal(rows)],
                         ["heard", "heard", "no_speech", "heard", "heard"])

    def test_the_journals_words_are_the_programs(self):
        source = SOURCE.read_text("utf-8")
        for kind in stop_run.KINDS:
            self.assertIn('"%s: score={' % kind, source)


if __name__ == "__main__":
    unittest.main()
