"""python3 -B -I test_ready_and_waits.py"""
import contextlib, importlib.util, io, json, os, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("ready", os.path.join(HERE, "ready_and_waits.py"))
R = importlib.util.module_from_spec(spec)
spec.loader.exec_module(R)
WALL, S = 1_798_000_000_000, 1_000_000


def day(ready, heard, more=()):
    """An answer asked for at 10 s, whose sound is there at `ready`, heard at `heard`."""
    us = lambda at: int(at * S)
    rows = [(9.9, "mind/decision", {"id": "d-1", "cause": "line", "cause_id": "l-1"}), (ready, "voice/saying", {"of": "d-1-s1", "at": 0, "words": "x", "from": 0}),
            (heard, "act/progress", {"id": "d-1-s1", "kind": "speech", "status": "started", "cause": "d-1", "at_us": us(heard), "took_ms": round((heard - 10) * 1000)})]
    for at, topic, body in more:
        rows.append((at, topic, body))
    return R.read([(WALL + round(at * 1000), topic, body) for at, topic, body in rows])[0]


def turn(line, state, at):
    return at, "hearing/turn", {"line": line, "state": state, "since_us": int(at * S)}


class Ready(unittest.TestCase):
    def spent(self, one):
        return {why: round(ms, -1) for why, ms in one["spent"].items() if ms >= 20}

    def test_a_find_told_in_a_turn_of_its_own(self):
        """Asked at 20 s, its sound there at 20.4, and it waits for the answer that still sounds until 21. The talk itself, under the look's name, is told as begun and done too, and has no sound."""
        us = lambda at: int(at * S)
        rows = [(9.9, "mind/decision", {"id": "d-1", "cause": "line", "cause_id": "l-1"}), (10.3, "voice/saying", {"of": "d-1-s1", "at": 0, "words": "x", "from": 0}),
                (10.4, "act/progress", {"id": "d-1-s1", "kind": "speech", "status": "started", "cause": "d-1", "at_us": us(10.4), "took_ms": 400}),
                (10.4, "speaker/played", {"of": "d-1-s1", "from": 0, "to": 240, "start_us": us(10.4), "end_us": us(21), "level": 0.3}),
                (19.9, "act/progress", {"id": "found-7", "kind": "speech", "what": "talk", "status": "started", "at_us": us(19.9), "took_ms": 10}),
                (20.4, "voice/saying", {"of": "d-2-s1", "at": 0, "words": "x", "from": 0}),
                (21.1, "act/progress", {"id": "d-2-s1", "kind": "speech", "status": "started", "at_us": us(21.1), "took_ms": 1100}),
                (22.0, "mind/decision", {"id": "d-2", "cause": "moment", "cause_id": "found-7", "says": ["d-2-s1"]}),
                (22.0, "mind/decision", {"id": "d-3", "cause": "moment", "cause_id": "m-1", "says": ["d-3-s1"]})]
        told = [(WALL + round(at * 1000), topic, body) for at, topic, body in rows]
        (find,), (answer,) = R.read(told, finds=True), R.read(told)
        self.assertEqual((find["id"], round(find["maker"]), self.spent(find)), ("d-2-s1", 400, {"its own": 600, "nothing": 100}))
        self.assertEqual((answer["id"], round(answer["maker"])), ("d-1-s1", 300))

    def test_what_it_waits_for(self):
        one = day(10.3, 10.4)
        self.assertEqual((round(one["maker"]), round(one["waits"]), self.spent(one)), (300, 100, {"nothing": 100}))
        # A noise: a line opens as it is ready, ends, and is judged a second later as nobody's.
        noise = [turn("l-2", "speaking", 10.2), turn("l-2", "ended", 10.5), (10.6, "hearing/line", {"line": "l-2", "final": True}),
                 (11.5, "call/verdict", {"line": "l-2", "settled": True, "called": {"open": False}, "at_us": int(11.5 * S)})]
        one = day(10.3, 11.6, noise)
        self.assertEqual(self.spent(one), {"they talk": 200, "not judged": 1000, "nothing": 100})
        self.assertEqual(list(one["whose"]), ["no words"])
        # The asker goes on in the very line it answers.
        self.assertEqual(self.spent(day(10.3, 11.4, [turn("l-1", "speaking", 10.0), turn("l-1", "ended", 11.3)])), {"the asker": 1000, "nothing": 100})
        # A voice that was there already is waited for by no answer.
        self.assertEqual(self.spent(day(10.3, 10.8, [turn("l-3", "goes_on", 9.0), turn("l-3", "ended", 12.0)])), {"nothing": 500})
        # Its last answer still sounds.
        before = [(9.0, "speaker/played", {"of": "d-0-s1", "from": 0, "to": 240, "start_us": 9 * S, "end_us": 11 * S, "level": 0.3})]
        self.assertEqual(self.spent(day(10.3, 11.1, before)), {"its own": 700, "nothing": 100})

    def test_asked_for_again_it_has_waited_since_the_first_time(self):
        """Its sound was there at 1.5 s, somebody else spoke for 9 s, the ask ran out and is made anew: heard at 11 s (`loud12-many-07`, 29 December)."""
        first = [(1.5, "voice/saying", {"of": "d-1-p0-s1", "at": 0, "words": "x", "from": 0}),
                 (9.0, "act/progress", {"id": "d-1-p0-s1", "kind": "speech", "status": "dropped", "why": "expired", "cause": "d-1", "at_us": 9 * S, "took_ms": 8_000}),
                 turn("l-9", "speaking", 1.2), turn("l-9", "ended", 10.9), (10.9, "call/verdict", {"line": "l-9", "settled": True, "called": {"open": False}, "at_us": int(10.9 * S)})]
        one = day(10.6, 11.0, first)
        self.assertEqual((one["again"], round(one["maker"]), round(one["waits"])), (1, 500, 9500))
        self.assertEqual(self.spent(one), {"they talk": 9400, "nothing": 100})

    def test_a_voice_that_was_there_and_then_speaks_is_waited_for(self):
        """Rebrand's pair: somebody speaks up to 0.5 s and is judged at 1.3 s; a moment before, the same line only went on."""
        speaks = [turn("l-2", "speaking", 10.1), turn("l-2", "ended", 10.5), (11.3, "call/verdict", {"line": "l-2", "settled": True, "called": {"open": False}, "at_us": int(11.3 * S)})]
        for before in ([], [turn("l-2", "goes_on", 10.05)]):
            self.assertEqual(self.spent(day(10.2, 11.4, before + speaks)), {"they talk": 300, "not judged": 800, "nothing": 100}, before)
        # And the other way round: it only goes on again, and nobody waits for it, though it isn't judged.
        self.assertEqual(self.spent(day(10.2, 11.4, [turn("l-2", "speaking", 10.0), turn("l-2", "goes_on", 10.3), turn("l-2", "ended", 13.0)])), {"they talk": 100, "nothing": 1100})

    def test_words_that_the_mind_gave_to_somebody_else_are_waited_for_by_nobody(self):
        speaks = [turn("l-2", "speaking", 10.2), turn("l-2", "ended", 11.0), (11.5, "call/verdict", {"line": "l-2", "settled": True, "called": {"open": False}, "at_us": int(11.5 * S)})]
        said = lambda at, **more: (at, "call/pause", {"line": "l-2", "at_us": int(at * S), **more})
        self.assertEqual(self.spent(day(10.3, 11.6, speaks)), {"they talk": 700, "not judged": 500, "nothing": 100})
        self.assertEqual(self.spent(day(10.3, 11.6, speaks + [said(10.7, to_others=True)])), {"they talk": 400, "nothing": 900})
        self.assertEqual(self.spent(day(10.3, 11.6, speaks + [said(10.7, to_others=True), said(10.9, to_others=False)])), {"they talk": 500, "not judged": 500, "nothing": 300})
        self.assertEqual(self.spent(day(10.3, 11.6, speaks + [said(11.2, leaves="l-1")])), {"they talk": 700, "not judged": 200, "nothing": 400})
        # It leaves another answer alone, not this one.
        self.assertEqual(self.spent(day(10.3, 11.6, speaks + [said(11.2, leaves="l-7")])), {"they talk": 700, "not judged": 500, "nothing": 100})

    def test_a_noise_is_waited_for_until_it_is_known_to_be_one(self):
        """Its first pause has no word, said 0.2 s into it; the line stays open for a second more, sounds again, and is judged only then. The voice went on at that word (`desk.rs`, `wordless`)."""
        silent = (10.6, "hearing/turn", {"line": "l-2", "state": "pausing", "since_us": int(10.4 * S), "words": False})
        noise = [turn("l-2", "speaking", 10.2), turn("l-2", "pausing", 10.4), silent, turn("l-2", "resumed", 11.0), turn("l-2", "pausing", 11.2), turn("l-2", "ended", 11.5),
                 (11.6, "call/verdict", {"line": "l-2", "settled": True, "called": {"open": False}, "at_us": int(11.6 * S)})]
        self.assertEqual(self.spent(day(10.3, 11.8, noise)), {"they talk": 100, "not judged": 200, "nothing": 1200})
        # A word is read in it after all: from then on somebody is waited for.
        word = (11.1, "hearing/turn", {"line": "l-2", "state": "resumed", "since_us": 11 * S, "words": True})
        self.assertEqual(self.spent(day(10.3, 11.8, noise + [word])), {"they talk": 200, "not judged": 600, "nothing": 700})

    def test_was_there_a_person_in_what_it_stood_still_for(self):
        """A voice without a word for 0.9 s, talking and then not judged; one that was read, and one of 0.1 s, are none of these."""
        def stood(final, ends=11.0):
            return day(10.3, 11.4, [turn("l-2", "speaking", 10.2), turn("l-2", "ended", ends), (11.1, "hearing/line", {"line": "l-2", "final": True, **final}),
                                    (ends + 0.2, "call/verdict", {"line": "l-2", "settled": True, "called": {"open": False}, "at_us": int((ends + 0.2) * S)})])["wordless"]
        self.assertEqual([(round(ms, -1), sure) for ms, sure in stood({"person_sure": 97})], [(900, 97)])
        self.assertEqual([sure for _, sure in stood({})], [None])
        self.assertEqual(stood({"person_sure": 97, "words": "x"}), [])
        self.assertEqual(stood({"person_sure": 97}, ends=10.21), [])
        with contextlib.redirect_stdout(io.StringIO()) as out:
            R.tell([{**day(10.3, 10.4), "wordless": [(900, 97), (300, 4), (400, None)]}])
        self.assertIn("in the end: 3; a person in it by the ears, of a hundred: 50 and more 1, less 1, not said 1  [4, 97]", out.getvalue())

    def test_an_older_line_judged_late_holds_nothing(self):
        """Rebrand's: l-2 is settled after the newer l-3, and the voice asks about the newest alone. A call in the older one is waited for."""
        final = lambda line, at: (at, "hearing/line", {"line": line, "final": True, "words": "x"})
        verdict = lambda line, at, settled=True: (at, "call/verdict", {"line": line, "settled": settled, "called": {"open": not settled}, "at_us": int(at * S)})
        more = [turn("l-2", "speaking", 10.2), turn("l-2", "ended", 11.7), final("l-2", 11.7), turn("l-3", "speaking", 11.7), turn("l-3", "ended", 12.2), final("l-3", 12.2), verdict("l-3", 12.3), verdict("l-2", 12.7)]
        self.assertEqual(self.spent(day(11.6, 12.5, more)), {"they talk": 600, "not judged": 100, "nothing": 200})
        self.assertEqual(self.spent(day(11.6, 12.5, more + [verdict("l-2", 11.0, False)])), {"they talk": 600, "not judged": 300})

    def test_a_call_in_a_voice_that_goes_on_in_parts(self):
        """Rebrand's two: l-2 is over and awaits its verdict behind two parts of a voice that was there; and the last part itself has a call in it."""
        verdict = lambda line, at, settled=True: (at, "call/verdict", {"line": line, "settled": settled, "called": {"open": not settled}, "at_us": int(at * S)})
        parts = [part for line, at in (("l-3", 10.5), ("l-4", 10.8)) for part in (turn(line, "goes_on", at), turn(line, "ended", at + 0.2), verdict(line, at + 0.25))]
        before = [turn("l-2", "speaking", 10.0), turn("l-2", "ended", 10.4)]
        self.assertEqual(self.spent(day(11.1, 11.8, before + parts + [verdict("l-2", 11.7)])), {"not judged": 600, "nothing": 100})
        call = [turn("l-3", "goes_on", 10.5), turn("l-3", "ended", 10.9), verdict("l-3", 10.95), turn("l-4", "goes_on", 11.0), verdict("l-4", 11.1, False), turn("l-4", "ended", 11.3), verdict("l-4", 12.6)]
        self.assertEqual(self.spent(day(11.4, 12.7, call)), {"not judged": 1200, "nothing": 100})

    def test_if_it_waited_for_words(self):
        """Ready at 10.3 beside a voice since 10.2. No word is ever read in it: it begins at once. One is, 0.4 s later: it has talked into that. One was, before: it waits as now."""
        def by(*words, open_=False):
            more = [turn("l-2", "speaking", 10.2), turn("l-2", "ended", 12.2), (12.3, "call/verdict", {"line": "l-2", "settled": True, "called": {"open": open_}, "at_us": int(12.3 * S)})]
            one = day(10.3, 12.4, more + [(at, "hearing/turn", {"line": "l-2", "state": "speaking", "since_us": int(10.2 * S), "words": True}) for at in words])["by_words"]
            return round(one["waits"], -1), one["into"] and (round(one["into"][0], -1), one["into"][1])
        self.assertEqual(by(), (0, None))
        self.assertEqual(by(10.7), (0, (400, "for others")))
        self.assertEqual(by(10.7, open_=True), (0, (400, "for the lamp")))
        self.assertEqual(by(10.25), (2000, None))

    def test_whose_line_it_stood_still_for(self):
        """Somebody else's line of 1.5 s, judged 1 s after; then a word of nobody's number; and one that turns out to be the asker's by what is known later."""
        final = lambda line, at, **more: (at, "hearing/line", {"line": line, "final": True, "words": "x", **more})
        verdict = lambda line, at: (at, "call/verdict", {"line": line, "settled": True, "called": {"open": False}, "at_us": int(at * S)})
        more = [final("l-1", 9.5, sound={"voice": 1}), turn("l-2", "speaking", 10.2), turn("l-2", "ended", 11.7), final("l-2", 11.9, sound={"voice": 2}), verdict("l-2", 12.7),
                turn("l-3", "speaking", 12.7), turn("l-3", "ended", 13.2), final("l-3", 13.3), verdict("l-3", 13.7),
                turn("l-4", "speaking", 13.7), turn("l-4", "ended", 15.7), final("l-4", 15.8, sound={"voice": 3}), verdict("l-4", 16.2), final("l-5", 20.0, voices=[{"of": "l-4", "voice": 1}])]
        one = day(10.3, 16.3, more)
        self.assertEqual([(line["by"], round(line["ms"], -1), round(line["lasted"], -1), round(line["known"], -1), line["for"]) for line in one["stood_for"]],
                         [("another's", 2400, 1500, 2500, "for somebody else"), ("no number", 1000, 500, 1000, "for somebody else"), ("whoever asked", 2500, 2000, 2500, "for somebody else")])
        with contextlib.redirect_stdout(io.StringIO()) as out:
            R.tell_whose([one, None])
        self.assertIn("1 answers stood still over 0.2 s for 3 lines; for more than one line: 1", out.getvalue())
        self.assertIn("| another's | 1 | 2.4 | 0 | 1 | 0 | 0 | 1.5 | 2.5 | 0 |", out.getvalue())

    def test_why_another_voice_was_waited_for(self):
        """l-1's number comes with its end; l-2, another's, begins at 10.2 and gets its own at a pause at 12.3: the ear could have said it then, and says it at 12.5. In l-3 it never does, as l-1's came late."""
        verdict = lambda line, at: (at, "call/verdict", {"line": line, "settled": True, "called": {"open": False}, "at_us": int(at * S)})
        line = lambda line, at, voice, **more: (at, "hearing/line", {"line": line, "words": "x", "sound": {"voice": voice}, **more})
        told = [line("l-1", 9.8, 1, final=True), turn("l-2", "speaking", 10.2), line("l-2", 12.3, 2, until_us=1), turn("l-2", "goes_on", 12.5), turn("l-2", "ended", 14.0), line("l-2", 14.1, 2, final=True), verdict("l-2", 14.5)]
        (one,) = day(10.3, 12.6, told)["stood_for"]
        self.assertEqual((one["first"], round(one["beside"]), round(one["askers_number"]), round(one["its_number"])), ("the voice goes on beside", 2300, -400, 2100))
        late = [turn("l-3", "speaking", 10.2), turn("l-3", "ended", 12.2), line("l-3", 12.4, 2, final=True, voices=[{"of": "l-1", "voice": 1}]), verdict("l-3", 12.8)]
        (two,) = day(10.3, 12.9, late)["stood_for"]
        self.assertEqual((two["by"], two["first"], two["beside"], round(two["askers_number"])), ("another's", "its verdict", None, 2200))
        with contextlib.redirect_stdout(io.StringIO()) as out:
            R.tell_why([{"stood_for": [one, two]}, None])
        self.assertIn("said that another's voice goes on beside in 1, 2.3 s after", out.getvalue())
        self.assertIn("before that line began in 1, later in 1, by 2.2 s", out.getvalue())

    def test_each_line_stands_under_the_first_thing_that_was_missing(self):
        verdict = lambda line, at: (at, "call/verdict", {"line": line, "settled": True, "called": {"open": False}, "at_us": int(at * S)})
        line = lambda line, at, voice, **more: (at, "hearing/line", {"line": line, "words": "x", "final": True, "sound": {"voice": voice}, **more})
        long_ask = [turn("l-1", "speaking", 7), turn("l-1", "ended", 9.6)]
        other = lambda until, *more: [turn("l-2", "speaking", 10.2), *more, turn("l-2", "ended", until), line("l-2", until + 0.1, 2), verdict("l-2", until + 0.5)]
        why = lambda heard, told: [(one["why"], one["asked"] and round(one["asked"], -1)) for one in day(10.3, heard, told)["stood_for"]]
        its = line("l-1", 9.8, 1)
        self.assertEqual(why(12.0, [its, *other(11.2)]), [("too little speech in it", None)])
        # 1.3 s and a pause is enough.
        self.assertEqual(why(13.0, [its, *other(12.2, turn("l-2", "pausing", 11.5), turn("l-2", "resumed", 11.9))]), [("not known whom the voice named", 1300)])
        self.assertEqual(why(13.9, [line("l-1", 13.0, 1), *other(13.2)]), [("the asker has no number yet", 1800)])
        # As long, and its name is surely heard first, or behind somebody's words, or never surely.
        def name(first, score=0.95):
            return first + 0.7, "name/heard", {"hearing": int(first * S), "score": score, "ago_ms": 300}
        kinds = lambda *told: day(10.3, 13.9, [its, *long_ask, *other(13.2), *told])["stood_for"][0]
        self.assertEqual([(kinds(*told)["asker"], kinds(*told)["why"]) for told in ([name(7.4)], [name(7.8)], [name(8.6)], [name(7.4, 0.85)], [name(8.6, 0.85)], [name(5)], [])],
                         [("long, its name first", "not known whom the voice named"), *[(kind, "more than the first 1.8 s in the asker's line") for kind in (R.SAYS_NOTHING[0], R.SAYS_NOTHING[1], *[R.SAYS_NOTHING[2]] * 3)],
                          ("long, no word of any name here", "not known whom the voice named")])
        # From 12.0 s, when it could have been asked about, to 13.2: the voice names another's line or nobody's all the while, or the asker's at some time, or it isn't known.
        now = lambda at, line: (at, "voice/now", {"at_us": int(at * S), "answers": line})
        no, yes, unknown = "the voice didn't name the asker's line", "both numbers there, and not said", "not known whom the voice named"
        for told, says in (([now(11.9, "l-0"), now(12.5, None)], no), ([now(11, None)], no), ([now(11.9, None), now(13.3, "l-1")], no), ([now(10, "l-0"), now(11.9, "l-1")], yes), ([now(11.9, "l-0"), now(12.5, "l-1")], yes),
                           ([now(9.5, "l-1")], yes), ([], unknown), ([now(8, None)], unknown), ([now(8, "l-0")], unknown), ([now(8, "l-1")], unknown), ([now(9.5, None)], unknown), ([now(12.4, None)], unknown), ([now(13.3, None)], unknown)):
            self.assertEqual(why(13.9, [its, *other(13.2), *told]), [(says, 1800)], told)
        # A name in the open line comes before all that; one behind its end, or not a sure one, doesn't count.
        self.assertEqual([kinds(name(7.4), name(*at))["why"] for at in ((11,), (9.9,), (11, 0.85), (13.5,), (9.0,))], [*["its name was heard in that line"] * 2, *["not known whom the voice named"] * 3])
        # Known as sure only later: from then on (Rebrand, 30 December, 14:01).
        rising = lambda sent: [(12.4, "name/heard", {"hearing": 12 * S, "score": 0.65, "ago_ms": 100, "rising": True}), (sent, "name/heard", {"hearing": 12 * S, "score": 0.96, "ago_ms": 100})]
        self.assertEqual([kinds(name(7.4), *rising(sent))["why"] for sent in (12.8, 13.8)], ["its name was heard in that line", "not known whom the voice named"])
        # Of two lines of theirs it's the one that the voice names (Rebrand, 30 December, 13:30).
        also = [(9.95, "mind/decision", {"id": "d-1", "cause": "line", "cause_id": "l-1", "also": ["l-0"]}), turn("l-0", "speaking", 4), turn("l-0", "ended", 5.6), line("l-0", 5.8, 1), name(4.4), name(8.6)]
        self.assertEqual([kinds(*also, *told)["asker"] for told in ([now(11.9, "l-1")], [now(11.9, "l-0")], [now(11, "l-0"), now(11.9, "l-1")], [now(11, "l-0"), now(12.5, "l-1")], [])],
                         [R.SAYS_NOTHING[1], "short", R.SAYS_NOTHING[1], "not known which", "not known which"])
        self.assertEqual(day(10.3, 13.9, [its, *other(13.2)])["stood_for"][0]["asker"], "short")
        (said,) = day(10.3, 12.6, [its, *other(13.2, turn("l-2", "goes_on", 12.5))])["stood_for"]
        self.assertEqual((said["why"], round(said["said_after"], -1), round(said["from_asked"], -1)), ("said", 500, 600))

    def test_if_it_began_when_its_quiet(self):
        """Its sound is there at 10.5 s. Somebody else's two words are over at 11, and judged at 14: nobody made a sound since."""
        verdict = lambda line, at, open_=False: (at, "call/verdict", {"line": line, "settled": True, "called": {"open": open_}, "at_us": int(at * S)})
        final = lambda line, at, voice: (at, "hearing/line", {"line": line, "words": "x", "final": True, "sound": {"voice": voice}})
        us = lambda at: int(at * S)

        def play(heard, told, lets_go=None):
            thrown = []
            rows = [(9.9, "mind/decision", {"id": "d-1", "cause": "line", "cause_id": "l-1"}), (10.5, "voice/saying", {"of": "d-1-s1", "at": 0, "words": "x", "from": 0}), final("l-1", 9.5, 1),
                    (heard, "act/progress", {"id": "d-1-s1", "kind": "speech", "status": "stopped" if lets_go else "started", "cause": "d-1", "at_us": us(heard), "took_ms": round((heard - 10) * 1000), **({"why": lets_go} if lets_go else {})}), *told]
            found = R.read([(WALL + round(at * 1000), topic, body) for at, topic, body in rows], thrown=thrown)
            self.assertEqual((len(found), len(thrown)), (0, 1) if lets_go else (1, 0))
            return (thrown or found)[0]["if"]
        begins = lambda got: tuple(round(got[mode]["begins"] / 1000, 1) for mode in ("today", "over", "quiet"))
        others = [turn("l-2", "speaking", 10.2), turn("l-2", "ended", 11), final("l-2", 11.1, 2)]
        story = play(14.1, [*others, verdict("l-2", 14)])
        self.assertEqual(begins(story), (3.5, 0.5, 0.5))
        self.assertEqual([story["over"][key] for key in ("for_the_lamp", "the_asker", "stands_still")], [False, False, None])
        # It pauses from 11 on, is over at 13 and judged at 13.5.
        pauses = [turn("l-2", "speaking", 10.2), turn("l-2", "pausing", 11), turn("l-2", "ended", 13), final("l-2", 13.1, 2), verdict("l-2", 13.5)]
        self.assertEqual(begins(play(13.6, pauses)), (3.0, 2.5, 0.5))
        # In a voice that's another's by its number: from when that's known, at the pause or with a later line; in the asker's, or in none that's known, as today.
        def also(number, at):
            return [(at, "hearing/line", {"line": "l-2", "words": "x", "final": False, "sound": {"voice": number}}), *[(when, topic, {**body, "sound": {"voice": number}}) if topic == "hearing/line" else (when, topic, body) for when, topic, body in pauses]]
        ways = lambda told: tuple(round(play(13.6, told)[mode]["begins"] / 1000, 1) for mode in ("another", "another at last"))
        self.assertEqual([ways(also(2, 11)), ways(also(2, 12)), ways(also(1, 11))], [(0.5, 0.5), (1.5, 0.5), (3.0, 3.0)])
        self.assertEqual(ways([one if one[1] != "hearing/line" else (one[0], one[1], {**one[2], "sound": {}}) for one in pauses]), (3.0, 3.0))
        # Told to be the asker's at first, and another's later (Rebrand, 30 December, 16:09): from then on, or not at all if that comes behind the answer; and the other way round.
        def corrected(first, then, at, of_="l-2"):
            first_l = {"l-2": first, "l-1": 1}
            told = [(when, topic, {**body, "sound": {"voice": first_l["l-2"]}}) if topic == "hearing/line" else (when, topic, body) for when, topic, body in pauses]
            return [(11, "hearing/line", {"line": "l-2", "words": "x", "final": False, "sound": {"voice": first}}), *told, (at, "hearing/line", {"line": "l-9", "words": "x", "final": True, "voices": [{"of": of_, "voice": then}]})]
        self.assertEqual([ways(corrected(1, 2, 12)), ways(corrected(1, 2, 14)), ways(corrected(2, 1, 12)), ways(corrected(2, None, 12))], [(1.5, 0.5), (3.0, 0.5), (0.5, 3.0), (0.5, 3.0)])
        self.assertEqual(ways(corrected(1, 3, 12, of_="l-1")), (1.5, 0.5))
        # A number at the pause and none in the end: known for so long, and from its end on by nobody.
        forgets = [(when, topic, {**body, "sound": {"for_ms": 800}}) if topic == "hearing/line" else (when, topic, body) for when, topic, body in pauses]
        early = (11, "hearing/line", {"line": "l-2", "words": "x", "final": False, "sound": {"voice": 2}})
        self.assertEqual(ways([early, *forgets]), (0.5, 3.0))
        self.assertEqual(ways([(13.05, *early[1:]), *forgets]), (2.5, 3.0))
        late_ready = [turn("l-2", "speaking", 10.2), turn("l-2", "pausing", 10.3), turn("l-2", "ended", 10.35), early, (10.4, "hearing/line", {"line": "l-2", "words": "x", "final": True, "sound": {"for_ms": 100}}), verdict("l-2", 13.5)]
        self.assertEqual(ways([(10.3, *early[1:]), *[one for one in late_ready if one is not early]]), (3.0, 3.0))
        # It was for the lamp: the answer was let go for it, and never heard.
        self.assertTrue(play(12, [*others, verdict("l-2", 12, True)], "user_interrupted")["over"]["for_the_lamp"])
        # In a line in which somebody called it waits in each way.
        called = (10.6, "call/verdict", {"line": "l-2", "settled": False, "called": {"open": True}, "at_us": us(10.6)})
        self.assertEqual(begins(play(14.1, [*others, called, verdict("l-2", 14)])), (3.5, 3.5, 3.5))
        # Whoever asked goes on, or somebody else does, or somebody without a number: a second behind its beginning.
        for number, who in ((1, "the_asker"), (2, None), (None, "no_number")):
            on = [turn("l-3", "speaking", 12), turn("l-3", "ended", 12.5), (12.6, "hearing/line", {"line": "l-3", "words": "x", "final": True, "sound": {"voice": number} if number else {}}), verdict("l-3", 14)]
            got = play(14.1, [*others, verdict("l-2", 11.9), *on])["over"]
            self.assertEqual((got["the_asker"], got["no_number"], round(got["stands_still"] / 1000, 1)), (who == "the_asker", who == "no_number", 1.0))

    def test_rebrands_three(self):
        """A second line speaks from 10.2 to 10.6, goes on at 11.5, is over at 12 and judged for somebody else; twenty times."""
        final = lambda line, at, voice: (at, "hearing/line", {"line": line, "words": "x", "final": True, "sound": {"voice": voice} if voice else {}})

        def twenty(voice=2, judged=14.0, heard=14.1, dropped=False):
            rows, thrown = [], []
            for n in range(20):
                at = lambda second: second + n * 30
                name = lambda what: f"{what}-{n}"
                say = {"id": name("d") + "-s1", "kind": "speech", "status": "stopped" if dropped else "started", "cause": name("d"), "at_us": int(at(heard) * S), "took_ms": round((heard - 10) * 1000)}
                rows += [final(name("l"), at(9.5), 1), (at(9.9), "mind/decision", {"id": name("d"), "cause": "line", "cause_id": name("l")}), (at(10.3), "voice/saying", {"of": name("d") + "-s1", "at": 0, "words": "x", "from": 0}),
                         (at(heard), "act/progress", say), turn(name("m"), "speaking", at(10.2)), turn(name("m"), "pausing", at(10.6)), turn(name("m"), "resumed", at(11.5)), turn(name("m"), "ended", at(12)),
                         final(name("m"), at(12.1), voice), (at(judged), "call/verdict", {"line": name("m"), "settled": True, "called": {"open": False}, "at_us": int(at(judged) * S)})]
            found = R.read([(WALL + round(at * 1000), topic, body) for at, topic, body in rows], thrown=thrown)
            with contextlib.redirect_stdout(io.StringIO()):
                return R.tell_quiet(found, thrown)["quiet"]
        self.assertIn("20 of 20 into the wrong words", twenty(voice=None))
        self.assertIn("20 of 20 into the wrong words", twenty(voice=1))
        self.assertIn("0 of 20 into the wrong words, 20 stand still", twenty(voice=2))
        self.assertIn("the control is off", twenty(judged=16.0))
        self.assertIn("nothing heard", twenty(heard=13.9, dropped=True))

    def test_what_it_says_of_that(self):
        way = lambda begins, harm=False: {"begins": begins, "for_the_lamp": harm, "the_asker": False, "no_number": False, "stands_still": None}
        one = lambda harm=False, off=60.0: {"maker": 400.0, "waits": 3000.0, "why": "user_interrupted", "if": {"today": way(3000 - off), "over": way(100.0, harm), "quiet": way(100.0, True), "another": way(3000 - off, True), "another at last": {**way(100.0), "stands_still": 1500.0}}}
        told = lambda *args: [says.split(":")[0] for says in R.tell_quiet(*args).values()]
        with contextlib.redirect_stdout(io.StringIO()) as out:
            says = [told([one()] * 30, []), told([one()] * 30, [one(True)] * 2), told([one()] * 10, []), told([one(off=900.0)] * 30, [])]
        self.assertEqual(says, [["BUILD IT", "NOT THIS", "TOO FEW", "NOT THIS"], ["NOT THIS", "NOT THIS", "TOO FEW", "NOT THIS"], ["TOO FEW"] * 4, ["NOT TO BE SAID"] * 4])
        self.assertIn("of the 30 into wrong words 30 no longer", out.getvalue())
        self.assertIn("30 answers heard, and 2 ready and let go before a sound of them (user_interrupted 2)", out.getvalue())

    def test_what_the_sorting_says(self):
        one = lambda why: {"stood_for": [{"why": why, "by": "another's", "ms": 900, "from_asked": 300, "said_after": None, "asked": 1800}]}
        with contextlib.redirect_stdout(io.StringIO()):
            says = [R.tell_sorted([one("a")] * a + [one("b")] * b) for a, b in ((11, 9), (10, 10), (19, 0))]
        self.assertEqual(says, ["THE PIECE: a", "NO ONE PIECE", "TOO FEW"])
        no, yes, unknown = "the voice didn't name the asker's line", "both numbers there, and not said", "not known whom the voice named"
        with contextlib.redirect_stdout(io.StringIO()):
            says = [R.tell_sorted([one(why) for why, many in kinds.items() for _ in range(many)]) for kinds in ({no: 10, yes: 9, unknown: 1}, {no: 11, yes: 4, unknown: 5}, {"a": 11, unknown: 9}, {"a": 9, no: 3, yes: 5, unknown: 3}, {unknown: 20})]
        self.assertEqual([one[:9] for one in says], ["NOT KNOWN", "THE PIECE", "THE PIECE", "NO ONE PI", "NOT KNOWN"])

    def test_a_noise_that_goes_on_before_it_was_read(self):
        """l-2 pauses, goes on, pauses and ends, and nobody says before its end that it has no words; l-3 is told in its pause."""
        spec = importlib.util.spec_from_file_location("noises", os.path.join(HERE, "noises.py"))
        noises = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(noises)
        silent = lambda line, at: (at, "hearing/line", {"line": line, "final": True})
        rows = [turn("l-2", "speaking", 10.2), turn("l-2", "pausing", 10.5), turn("l-2", "resumed", 10.8), turn("l-2", "pausing", 11.0), turn("l-2", "ended", 11.4), silent("l-2", 11.6),
                turn("l-3", "speaking", 20.0), turn("l-3", "pausing", 20.3), (20.6, "hearing/turn", {"line": "l-3", "state": "pausing", "since_us": int(20.3 * S), "words": False}),
                turn("l-3", "ended", 21.0), silent("l-3", 21.1),
                (9.9, "mind/decision", {"id": "d-1", "cause": "line", "cause_id": "l-1"}), (10.3, "voice/saying", {"of": "d-1-s1", "at": 0, "words": "x", "from": 0}),
                (11.7, "act/progress", {"id": "d-1-s1", "kind": "speech", "status": "started", "cause": "d-1", "at_us": int(11.7 * S), "took_ms": 1700})]
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            with open(os.path.join(folder, "bus.jsonl"), "w") as file:
                file.writelines(json.dumps({"t": topic, "at": WALL + round(at * 1000), "b": body}) + "\n" for at, topic, body in rows)
            sys.argv = ["noises.py", folder]
            noises.main()
        text = out.getvalue()
        self.assertIn("2 lines over, 2 of them without a word", text)
        self.assertIn("| said in a pause | 1 | 0 | 300 | 300 |", text)
        self.assertIn("| only as it ended | 1 | 1 | 1100 | 1100 |", text)
        self.assertIn("1 answers that were ready stood still", text)
        self.assertIn("(no words): -0.1 speaking · +0.2 pausing · +0.5 resumed", text)


unittest.main()
