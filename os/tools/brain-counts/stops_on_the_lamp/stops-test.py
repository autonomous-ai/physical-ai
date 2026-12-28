#!/usr/bin/env python3
"""stops.py over cases made here: each outcome once, and the list as make_list.py writes it."""
import contextlib
import io
import json
import pathlib
import subprocess
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import stops  # noqa: E402


def played(begin, end):
    return [{"t": "speaker/played", "at": at, "b": {"level": .5}} for at in range(begin, end, 20)]


def one(at, topic, **body):
    return {"t": topic, "at": at, "b": body}


def case(name, kind, words, events, soft=False, z=40000):
    """Asked at 0; the first word is played from 10000 to 11000, a second from 20000 to 21000."""
    said = [{"voice": "Daniel", "words": "Hey Lamp, tell me a story.", "from": 0, "to": 2000}]
    said += [{"voice": "Karen", "words": ("[[volm 0.5]] " if soft else "") + text, "from": 10000 * (at + 1), "to": 10000 * (at + 1) + 1000} for at, text in enumerate(words)]
    return {"id": name, "kind": kind, "said": said, "z": z, "events": events}


def told(*cases, args=()):
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "cases.jsonl").write_text("".join(json.dumps(case) + "\n" for case in cases))
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            stops.main([*args, folder])
        return out.getvalue()


STOP = [one(10900, "stop/heard", score=.9, over={"words": True}), one(11500, "call/verdict", kind="stop"), one(11900, "call/verdict", kind="stop", settled=True)]


class Stops(unittest.TestCase):
    def test_a_stop_holds_only_if_it_is_silent_and_stays_so(self):
        print_ = told(case("good", "stop", ["Stop."], played(4000, 12000) + STOP),
                      case("again", "stop", ["Stop."], played(4000, 11000) + played(17000, 19000), soft=True),
                      case("on", "stop", ["Stop."], played(4000, 30000)),
                      case("over", "stop", ["Stop."], played(4000, 8000)))
        self.assertIn("| good | Karen, loud | holds | 1.0 s | sound heard, somebody NOT NOTICED, reading not recorded, line none, verdict stop after 0.5 s |", print_)
        self.assertIn("| again | Karen, soft | TALKS ON |", print_)
        self.assertIn("| on | Karen, loud | TALKS ON |", print_)
        self.assertIn("| over | Karen, loud | NOT OVER ITS VOICE |", print_)
        self.assertIn("ended the talk: 1 of 3** (bar 27 of 30), 1 proved nothing", print_)

    def test_a_talk_that_was_over_by_itself_proves_nothing(self):
        over = lambda status: [one(11000, "act/progress", kind="speech", status=status)]
        said = ["Stop."]
        by_itself = told(case("over", "stop", said, played(4000, 11000) + STOP + over("done")))
        self.assertIn("OVER BY ITSELF", by_itself)
        self.assertIn("0 of 0** (bar 27 of 30), 1 proved nothing", by_itself)
        self.assertIn("1 of 1**", told(case("ended", "stop", said, played(4000, 11000) + STOP + over("stopped") + over("done"))))

    def test_whether_the_ears_had_noticed_somebody_is_told(self):
        for at, is_ in ((10600, "noticed"), (11100, "noticed"), (11300, "NOT NOTICED"), (9000, "NOT NOTICED")):
            turn = [one(at, "hearing/turn", state="speaking"), one(10900, "hearing/turn", state="pausing")]
            self.assertIn(f"sound heard, somebody {is_},", told(case("a", "stop", ["Stop."], played(4000, 12000) + STOP + turn)), at)
        self.assertIn("at 1 of them the ears had noticed somebody", told(case("own", "own", [], played(4000, 9000) + STOP + [one(10600, "hearing/turn", state="speaking")])))

    def test_a_line_with_a_word_like_it(self):
        words = ["The bus stop is near.", "Hold on, Ben."]
        on = played(4000, 38000)
        answered = [one(12500, "call/verdict", settled=True, called={"open": True})]
        print_ = told(case("on", "like", words, on), case("cut", "like", words, played(4000, 11500) + STOP),
                      case("mine", "like", words, on + answered), case("ends", "like", words, played(4000, 21200)))
        self.assertIn("goes on 4", print_)
        self.assertIn("FALSE STOP 1 (cutb)", print_)
        self.assertIn("NOT OVER ITS VOICE 1 (cutc)", print_)
        self.assertIn("answered 1 (mineb)", print_)
        self.assertIn("silent after it 1 (endsc)", print_)
        self.assertIn("False stops: 1 in", print_)

    def test_its_own_talk_is_counted_by_the_hour(self):
        print_ = told(case("own", "own", [], played(4000, 40000) + STOP), case("asked", "own", ["Be quiet."], played(4000, 40000) + STOP), args=["--own"])
        self.assertIn("False stops: 1 in 0.6 minutes of its talk, 100.", print_)
        self.assertIn("The sound alone took 1 of them", print_)

    def test_a_wait_nobody_said_ends_its_talk_too(self):
        wait = [one(11500, "call/verdict", kind="pause")]
        self.assertIn("False stops: 1 in", told(case("own", "own", [], played(4000, 40000) + wait), args=["--own"]))
        self.assertIn("verdict NONE", told(case("real", "stop", ["Stop."], played(4000, 11200) + wait)))

    def test_the_list_is_the_one_make_list_writes(self):
        made = subprocess.run([sys.executable, "-I", str(HERE / "make_list.py")], capture_output=True, text=True, check=True).stdout
        self.assertEqual(made, (HERE / "sixty.json").read_text())
        cases = json.loads(made)
        self.assertEqual({kind: sum(case["kind"] == kind for case in cases) for kind in ("stop", "like", "own")}, {"stop": 30, "like": 15, "own": 15})
        self.assertEqual(len({(case["voices"][0], case["say"][1][1]) for case in cases if case["kind"] == "stop"}), 30)

    def test_the_short_list_is_the_one_make_soft_writes(self):
        made = subprocess.run([sys.executable, "-B", str(HERE / "make_soft.py")], capture_output=True, text=True, check=True).stdout
        self.assertEqual(made, (HERE / "soft.json").read_text())
        cases = json.loads(made)
        self.assertEqual([sum(case["soft"] == soft for case in cases) for soft in (True, False)], [8, 4])
        self.assertEqual(len({case["say"][0][1] for case in cases}), 12)


if __name__ == "__main__":
    unittest.main()
