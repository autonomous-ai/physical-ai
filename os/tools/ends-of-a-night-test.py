#!/usr/bin/env python3
"""python3 -B ends-of-a-night-test.py: a small recording for each thing `ends_of_a_night.py` says of an end."""

import base64
import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ends_of_a_night as ends


class Recording:
    def __init__(self):
        self.rows, self.seqs = [json.dumps({"recording": {"format": 1}})], {}

    def say(self, topic, skip=0, **payload):
        self.seqs[topic] = seq = self.seqs.get(topic, 0) + 1 + skip
        header = {"topic": topic, "source": "it", "boot": "b", "seq": seq, "at_us": 1000 * len(self.rows)}
        coded = base64.b64encode(json.dumps(payload).encode()).decode()
        self.rows.append(json.dumps({"n": len(self.rows), "header": header, "payload_b64": coded}, separators=(",", ":")))
        return self

    def asks(self, ident="a1", kind="body", what="nod", **more):
        return self.say("act/request", id=ident, **{"from": "talk"}, action={"kind": kind, "what": what}, **more)

    def goes(self, status, ident="a1", kind="move", what="move.nod", **more):
        return self.say("act/progress", id=ident, status=status, kind=kind, what=what, **{"at_us": 7, **more})

    def judged(self):
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "rec.jsonl")
            with open(path, "w", encoding="utf-8") as out:
                out.write("\n".join(self.rows) + "\n" + '{"topic":"act/progress", cut')
            night, said = ends.Night(), []
            for row in ends.lines(path):
                night.take(row)
            wrong = ends.table(night, said.append)
        return {one.id: night.judge(one) for one in night.asks.values()}, wrong, "\n".join(said)


class EndsOfANight(unittest.TestCase):
    def is_(self, recording, verdict, why="", ident="a1"):
        judged, wrong, _ = recording.judged()
        self.assertEqual(judged[ident], (verdict, why))
        self.assertEqual(wrong, int(verdict == "wrong"))

    def test_one_end_is_right_and_so_is_the_same_one_told_again(self):
        self.is_(Recording().asks().goes("started").goes("done"), "right")
        self.is_(Recording().asks().goes("started").goes("done").goes("done"), "right")
        self.is_(Recording().asks().goes("stopped", why="busy", began=False), "right")
        self.is_(Recording().goes("done", kind="light", what="light.warm"), "right")

    def test_no_end_is_wrong_unless_it_goes_on_or_the_recorder_missed_it(self):
        self.is_(Recording().asks().goes("started"), "wrong", "no end, and no turn told")
        self.is_(Recording().asks().say("act/turns", id="a1", turn="passed", why="busy"), "wrong", "no end, its turn: passed busy")
        self.is_(Recording().asks().say("body/now", ask="a1"), "going")
        self.is_(Recording().asks().say("act/now", head={"now": None, "waiting": [{"id": "a1"}]}), "going")
        self.is_(Recording().say("act/holds/voice", asks=[{"id": "a1", "who": "voice", "what": "say"}]), "going")
        lost = Recording().goes("done", "a0").asks().say("act/progress", 1, id="a2", status="done", kind="move", what="move.nod", at_us=9)
        self.is_(lost, "not recorded")
        self.assertIn("Missed by the recorder: act/progress 1", lost.judged()[2])
        # What it missed before the ask hides no end of it.
        self.is_(Recording().goes("done", "a0").goes("done", "a3").say("act/progress", 2, id="a4", status="done", kind="move", what="x", at_us=1).asks(), "wrong", "no end, and no turn told")
        self.is_(Recording().asks().say("robot/outcome", ask="a1", outcome="did"), "wrong", "an end on robot/outcome alone")

    def test_two_ends_that_differ_and_one_that_goes_on_after_it_are_wrong(self):
        self.is_(Recording().asks().goes("done").goes("failed", why="stall"), "wrong", "two ends that differ")
        self.is_(Recording().asks().goes("done").goes("started"), "wrong", "goes on after its end")
        self.is_(Recording().asks().say("body/now", ask="a1").goes("done"), "wrong", "ended, and still on body/now")
        self.is_(Recording().asks().say("body/now", ask="a1").goes("done").say("body/now", ask=None), "right")

    def test_an_end_says_why_and_somebody_knows_how(self):
        self.is_(Recording().asks().goes("failed", why="not_known"), "wrong", "nobody knows how it ended")
        self.is_(Recording().asks().goes("failed"), "wrong", "failed, and not why")
        self.is_(Recording().asks().goes("stopped", by="hand"), "right")

    def test_what_the_other_topics_show_is_what_the_end_says(self):
        def words(status, played, **more):
            said = Recording().asks(kind="talk", what="say")
            if played:
                said.say("speaker/played", of="a1", **{"from": 0, "to": 480}, ended=None)
                said.say("speaker/played", of="a1", **{"from": 480, "to": 480}, ended=played)
            return said.goes(status, kind="speech", what="say", **more)
        self.is_(words("done", "whole"), "right")
        self.is_(words("done", "dropped"), "wrong", "done, it says, and it didn't sound to its end")
        self.is_(words("stopped", "dropped", why="spoken_stop"), "right")
        self.is_(words("stopped", None, why="held", began=False), "right")
        self.is_(words("stopped", "dropped", why="held", began=False), "wrong", "never begun, it says, and it was")
        work = lambda number: Recording().asks(kind="work", what="run").say("tasks/progress", tasks=[{"task": 3}]).goes("done", kind="work", what="run", task=number)
        self.is_(work(3), "right")
        self.is_(work(4), "wrong", "done, it says, and there is no such work")

    def test_what_no_part_does_is_no_ask_and_is_counted_beside_them(self):
        quiet = Recording().asks("f", "feel", "calm").asks("n", "note").asks("s", "stop", "voice").asks("l", "light", "warm", cause="feeling")
        judged, _, said = quiet.asks("w", "withdraw", "a1").judged()
        self.assertEqual(judged, {})
        self.assertIn("No acts, so with no end: feel 1, note 1, stop 1, a feeling's light 1, withdraw 1", said)

    def test_it_prints_no_word_that_was_said(self):
        said = Recording().say("act/request", id="a1", **{"from": "talk"}, action={"kind": "talk", "what": "say", "args": {"text": "a secret"}})
        self.assertNotIn("secret", said.judged()[2])
        self.assertIn("1 times: no end, and no turn told: speech `say` of talk", said.judged()[2])


if __name__ == "__main__":
    unittest.main()
