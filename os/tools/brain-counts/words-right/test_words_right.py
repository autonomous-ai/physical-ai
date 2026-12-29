import io, json, os, tempfile, unicodedata, unittest
from contextlib import redirect_stdout

import words_right as w


def line(at, line, words, by="parakeet", **more):
    return {"at": at, "t": "hearing/line", "b": {"line": line, "words": words, "sound": {"heard_by": by}, **more}}


class Words(unittest.TestCase):
    def test_what_counts_as_right(self):
        for heard, said, why, named in [
            ("Hey Lamp, what's the time?", "Hey Lamp, what is the time?", "right", True),
            ("Set a timer for 25 minutes.", "set a timer for twenty five minutes", "right", True),
            ("Wake me at 7 a.m.", "Wake me at seven am", "right", True),
            ("Is the Wi-Fi on?", "is the wifi on", "right", True),
            ("Hey ma'am, what time is it?", "Hey Lamp, what time is it?", "right", False),
            ("What time is it?", "Hey Lamp, what time is it?", "right", False),
            ("Hey Lamp, what time is it in Hannah?", "Hey Lamp, what time is it in Hanoi?", "another word", True),
            ("Hey Lamp, what time?", "Hey Lamp, what time is it?", "words missing", True),
            ("Turn it off and on.", "Turn it off.", "more words", True),
            ("", "Turn it off.", "no words", True),
            ("Hey Lamp.", "Hey Lamp", "right", True),
            ("Hello.", "Hey Lamp", "the name", False),
        ]:
            got = w.judge(heard, said)
            self.assertEqual((got[0], got[3]), (why, named), (heard, said))

    def test_the_kinds_that_a_list_names(self):
        for case, said, kind in [("loud12-tv-01", "Hey Lamp, how far away is the moon?", "over a television"), ("loud12-many-12", "Hey Lamp, how far away is the moon?", "beside others who talk"),
                                 ("soft15-2-10", "Hey Lamp, what time is it?", "a soft voice"), ("soft15-2-00", "Hey Lamp, what time is it?", "a call at rest"), ("vi-1", "mấy giờ rồi", "another language"), ("x", "Hey Lamp", "its bare name")]:
            self.assertEqual(w.kind(None, said, 60_000, False, case), kind, case)

    def test_words_that_came_behind_the_pause(self):
        case = {"id": "1", "said": [{"from": 100_000, "to": 102_000, "words": "I saw him yesterday.", "voice": "Moira"}], "events": [
            line(102_300, "a", "I saw him yesterday.", until_us=1), line(103_000, "a", "I saw him yesterday. Yeah.", final=True)]}
        with tempfile.TemporaryDirectory() as folder:
            with open(folder + "/cases.jsonl", "w") as out:
                out.write(json.dumps(case))
            told = io.StringIO()
            with redirect_stdout(told):
                w.main([folder])
        self.assertIn("| right, and wrong in the end | the last by parakeet, at its end | 1 |", told.getvalue())
        self.assertIn("right at a pause and longer at the end: 1, too long at the pause already: 0, never told before the end: 0", told.getvalue())

    def test_beside_a_television_only_what_the_lamp_took_as_said_to_it_counts(self):
        call = {"from": 100_000, "to": 102_000, "words": "Hey Lamp, how far away is the moon?", "voice": "Moira"}
        for_it = lambda at, line, open_=True: {"at": at, "t": "call/verdict", "b": {"line": line, "settled": True, "called": {"open": open_, "why": "name"}}}
        news = [line(95_000, "tv", "And now the weather.", until_us=1), line(104_500, "tv-2", "It will rain in the north.", final=True), for_it(104_600, "tv-2", False)]
        # In the television's own line, cut out behind it; with its words in it; and never taken for a call.
        cases = [{"id": "loud12-tv-01", "said": [call], "events": news + [line(103_000, "tv", "Hey Lamp, how far away is the moon?", "nova", final=True), for_it(103_100, "tv")]},
                 {"id": "loud12-tv-02", "said": [call], "events": news + [line(116_000, "tv", "Hey Lamp, how far away is the moon? It will rain in the north.", "nova", final=True), for_it(116_100, "tv")]},
                 {"id": "loud12-many-03", "said": [call], "events": news}]
        with tempfile.TemporaryDirectory() as folder:
            with open(folder + "/cases.jsonl", "w") as out:
                out.write("\n".join(map(json.dumps, cases)))
            told = io.StringIO()
            with redirect_stdout(told):
                w.main([folder])
        told = told.getvalue()
        self.assertIn("3 played lines in 1 lists; 1 with no line at all, 0 heard as two or more", told)
        self.assertRegex(told, r"\| over a television \| 2 \| 1 \(50\) \|")
        self.assertRegex(told, r"\| beside others who talk \| 1 \| 0 \(0\) \|")
        self.assertIn("more words 1", told)

    def test_what_was_typed_is_no_line_that_nobody_heard(self):
        said = lambda n, words, voice: {"from": n, "to": n + 2_000, "words": words, "voice": voice}
        case = {"id": "1", "said": [said(100_000, "I saw him yesterday.", "Moira"), said(200_000, "write a poem about rain", w.TYPED)],
                "events": [line(102_300, "a", "I saw him yesterday.", final=True)]}
        with tempfile.TemporaryDirectory() as folder:
            with open(folder + "/cases.jsonl", "w") as out:
                out.write(json.dumps(case))
            told = io.StringIO()
            with redirect_stdout(told):
                w.main([folder])
        self.assertIn("1 lines were typed and not played: left out\n1 played lines in 1 lists; 0 with no line at all", told.getvalue())

    def test_a_real_word_behind_the_pause_is_seen(self):
        said = lambda n, words: {"from": n, "to": n + 2_000, "words": words, "voice": "Moira"}
        line = lambda at, line_, words, long=900, **more: {"at": at, "t": "hearing/line", "b": {"line": line_, "words": words, "sound": {"heard_by": "parakeet", "for_ms": long}, **more}}
        turn = lambda at, line_, state: {"at": at, "t": "hearing/turn", "b": {"line": line_, "state": state}}
        cases = [{"id": "real", "said": [said(100_000, "I will bring it. Okay.")], "events": [turn(100_100, "a", "speaking"), line(102_300, "a", "I will bring it.", until_us=1), line(103_000, "a", "I will bring it. Okay.", final=True)]},
                 {"id": "noise", "said": [said(200_000, "I saw him.")], "events": [turn(200_100, "b", "speaking"), line(202_300, "b", "I saw him.", until_us=1), line(203_000, "b", "I saw him. Yeah.", final=True)]},
                 {"id": "went on", "said": [said(300_000, "I saw him there.")], "events": [turn(300_100, "c", "speaking"), line(301_300, "c", "I saw him.", until_us=1), turn(301_500, "c", "resumed"), line(303_000, "c", "I saw him there.", final=True)]},
                 {"id": "twice", "said": [said(500_000, "Stop it, stop, stop.")], "events": [turn(500_100, "e", "speaking"), line(502_300, "e", "It.", until_us=1), line(503_000, "e", "Stop it.", final=True)]},
                 {"id": "grew", "said": [said(600_000, "I will bring it. Okay.")], "events": [turn(600_100, "f", "speaking"), line(602_300, "f", "I will bring it.", 2_000, until_us=1), line(603_000, "f", "I will bring it. Okay.", 2_380, final=True)]},
                 {"id": "no turns", "said": [said(400_000, "I saw him.")], "events": [line(402_300, "d", "I saw him.", until_us=1), line(403_000, "d", "I saw him.", final=True)]}]
        with tempfile.TemporaryDirectory() as folder:
            with open(folder + "/cases.jsonl", "w") as out:
                out.write("\n".join(map(json.dumps, cases)))
            told = io.StringIO()
            with redirect_stdout(told):
                w.main([folder])
        text = told.getvalue()
        self.assertIn("after the pause: 3, and 1 whose turns aren't in the record, 1 where the turns and the length of the speech disagree\nchanged by what came behind: 3", text)
        self.assertRegex(text, r"real \| really said, and only behind it: ok \| words nobody said in the end: 0")
        self.assertRegex(text, r"twice \| really said, and only behind it: stop \|")
        self.assertRegex(text, r"noise \| nothing that was said \| words nobody said in the end: 1")

    def test_what_was_too_many(self):
        self.assertEqual(list(w.extra("Hey Lamp, what time what time is it?", "Hey Lamp, what time is it?")), ["in front, played words again, 2"])
        self.assertEqual(list(w.extra("Hey Lamp, what time is it? Yes.", "Hey Lamp, what time is it?")), ["behind, other words, 1"])
        self.assertEqual(list(w.extra("Hey Lamp, what time is it? Hey Lamp.", "Hey Lamp, what time is it?")), ["behind, the lamp's name again, 2"])

    def test_vietnamese(self):
        two_ways = unicodedata.normalize("NFD", "Mấy giờ rồi?")
        for heard, said, why in [(two_ways, "mấy giờ rồi", "right"), ("Hẹn 7 giờ sáng.", "hẹn bảy giờ sáng", "right"), ("Hoà bình", "hòa bình", "right"),
                                 ("Hey Lamp, mấy giờ rồi?", "Hey Lamp, mấy giờ rồi?", "right"), ("mây giờ rồi", "mấy giờ rồi", "another word"), ("may gio roi", "mấy giờ rồi", "another word")]:
            self.assertEqual(w.judge(heard, said)[0], why, (heard, said))

    def test_what_was_lost(self):
        self.assertEqual(w.lost("Hey ma'am, how warm is it in Hannah now?", "Hey Lamp, how warm is it in Hanoi?"), ("hanoi", 2))
        self.assertEqual(w.lost("", "Turn it off."), ("turn it off", 0))
        self.assertEqual((w.gone_of("I have.", "I have none."), w.gone_of("I have none.", "I have none.")), ((["none"], 0), ([], 0)))
        self.assertIn("nine in ten by 0.30", w.middle([100, 300]))

    def test_a_list(self):
        said = lambda a, b, words: {"from": a, "to": b, "words": words, "voice": "Karen"}
        cases = [
            # First words wrong, the better ones right and later; a line from before is nobody's.
            {"id": "1", "said": [said(100_000, 102_000, "Hey Lamp, what time is it?")], "events": [
                line(99_000, "old", "something else"), line(102_400, "a", "Hey Lamb, what time is?", again="coming", final=True),
                line(103_000, "old", "something else still"), line(103_200, "a", "Hey Lamp, what time is it?", "nova", again="better", final=True),
                {"at": 103_300, "t": "call/verdict", "b": {"line": "a", "kind": "pause", "settled": True}},
                {"at": 104_000, "t": "mind/decision", "b": {"cause": "line", "cause_id": "a", "over": "cut"}}]},
            # Into its own words, heard as two lines; the second play has none.
            {"id": "2", "said": [said(110_000, 112_000, "turn the light down a little"), said(120_000, 121_000, "thank you")], "events": [
                {"at": 109_000, "t": "voice/state", "b": {"state": "speaking"}}, {"at": 115_000, "t": "voice/state", "b": {"state": "listening"}},
                line(111_000, "b", "turn the light", final=True), line(112_500, "c", "down a little", final=True)]},
        ]
        with tempfile.TemporaryDirectory() as folder:
            os.mkdir(folder + "/one")
            with open(folder + "/one/cases.jsonl", "w") as out:
                out.write("\n".join(map(json.dumps, cases)) + "\nnot a case\n")
            plays = [p for name, file in w.lists([folder]) for p in w.played(name, file)]
            self.assertEqual([p["kind"] for p in plays], ["a call at rest", "into its own words", "a word or two"])
            self.assertEqual(plays[0]["ends"], ("Hey Lamp, what time is it?", 1_200))
            self.assertEqual(plays[0]["parakeet"], ("Hey Lamb, what time is?", 400))
            self.assertEqual(plays[1]["ends"], ("turn the light down a little", 500))
            self.assertEqual((plays[1]["lines"], plays[2]["lines"], plays[2]["ends"][0]), (2, 0, ""))
            told = io.StringIO()
            with redirect_stdout(told):
                w.main([folder])
            self.assertIn("| all | 3 | 2 (66)", told.getvalue())
            self.assertIn("| 1 of 1 | 1 | 0.85 s", told.getvalue())
            self.assertNotIn("and wrong in the end |", told.getvalue())
            self.assertIn("| one 2 | Karen | a word or two | 0 | thank you | 0 | - | - |", told.getvalue())
            self.assertIn("of 1 calls by name: judged a stop or a wait 1, answered aloud 1, that answer broken off 1", told.getvalue())
            self.assertNotIn("light down", told.getvalue())


if __name__ == "__main__":
    unittest.main()
