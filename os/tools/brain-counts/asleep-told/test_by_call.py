"""Each way a call can end, one made-up call for each."""
import unittest
from by_call import of_calls

ASLEEP, OPENED, AWAKE = {"open": False, "why": "put_to_sleep"}, {"open": True, "why": "like_its_name"}, {"open": True}


def call(at, *told):
    return {"id": str(at), "kind": "", "voice": "v", "from": at, "to": at + 1_000}, [(at + ms, topic, body) for ms, topic, body in told]


def name(ms, score): return ms, "name/heard", {"score": score}
def gate(ms, body): return ms, "gate/senses", body
def line(ms, words=None): return ms, "hearing/line", {"line": "l", **({"words": words} if words else {})}
def verdict(ms, called, settled=True): return ms, "call/verdict", {"line": "l", "settled": settled, "called": {"open": called}}


# The first ear couldn't read it, and it goes to the better one (since the build of 30 Dec): it is told once more, with what that one had.
def unread(ms): return ms, "hearing/line", {"line": "l", "final": True, "words_unknown": True, "again": "coming"}
def better(ms, words=None): return ms, "hearing/line", {"line": "l", "final": True, **({"words": words, "again": "better"} if words else {"words_unknown": True, "again": "not_read"})}


def ended(ms, **words): return ms, "hearing/turn", {"line": "l", "state": "ended", **words}


HEARD = [name(500, .9), gate(600, OPENED)]
SLEEPS = [verdict(1_600, False), gate(1_700, ASLEEP)]
WAYS = [
    ("woke", [name(500, .7), gate(600, OPENED), line(1_500, "hey lamp"), verdict(1_600, True), gate(1_700, AWAKE)]),
    ("not heard", [name(500, .59)]),
    ("GATE kept shut", [name(500, .6), gate(600, ASLEEP)]),
    ("GATE shut early", [*HEARD, gate(1_400, ASLEEP), line(1_500, "hey"), verdict(1_600, False)]),
    ("GATE slept on", [*HEARD, line(1_500, "hey lamp"), verdict(1_600, True), gate(1_700, ASLEEP)]),
    ("GATE slept on", [*HEARD, ended(1_500, words=False), *SLEEPS]),
    ("no word", [name(500, .8), gate(600, OPENED), ended(1_500, words=False), *SLEEPS]),
    ("not its name", [*HEARD, line(1_500, "hey man"), *SLEEPS]),
    ("not its name", [*HEARD, verdict(700, True, False), ended(1_500, words=True), *SLEEPS]),
    ("lost at its end", [*HEARD, (900, "hearing/turn", {"line": "l", "state": "speaking", "words": True}), ended(1_500), *SLEEPS]),
    ("its name read", [*HEARD, line(1_500, "the lamp"), *SLEEPS]),
    ("woke", [*HEARD, ended(1_400), unread(1_500), better(2_500, "hey lamp"), verdict(2_600, True), gate(2_700, AWAKE)]),
    ("woke", [*HEARD, ended(1_400), unread(1_500), *SLEEPS, better(2_500, "hey lamp"), verdict(2_600, True), gate(2_700, AWAKE)]),
    ("GATE slept on", [*HEARD, ended(1_400), unread(1_500), *SLEEPS, better(2_500, "hey lamp"), verdict(2_600, True)]),
    ("not its name", [*HEARD, ended(1_400), unread(1_500), better(2_500, "hey man"), verdict(2_600, False), gate(2_700, ASLEEP)]),
    ("lost at its end", [*HEARD, ended(1_400), unread(1_500), better(2_500), verdict(2_600, False), gate(2_700, ASLEEP)]),
]


class Ways(unittest.TestCase):
    def test_each_way_is_told_and_none_leaks_into_the_next(self):
        cases, told = [], [(0, "gate/senses", ASLEEP)]
        for n, (_, ways) in enumerate(WAYS):
            case, rows = call(10_000 + n * 20_000, *ways)
            cases.append(case)
            told += [*rows, (case["from"] + 15_000, "gate/senses", ASLEEP)]
        self.assertEqual([one["end"] for one in of_calls(cases, told)], [way for way, _ in WAYS])

    def test_a_silent_name_is_not_heard_and_an_awake_lamp_is_no_case(self):
        case, _ = call(10_000)
        self.assertEqual(of_calls([case], [(0, "gate/senses", ASLEEP)])[0]["end"], "not heard")
        case, told = call(10_000, name(500, .9), gate(600, AWAKE))
        self.assertEqual(of_calls([case], [(0, "gate/senses", AWAKE), *told])[0]["end"], "awake before")

    def test_a_call_ends_where_the_next_begins(self):
        first, told = call(10_000, name(500, .9), gate(600, OPENED), gate(1_700, ASLEEP))
        second, more = call(13_000, name(500, .9), gate(600, OPENED), gate(900, AWAKE))
        self.assertEqual([one["end"] for one in of_calls([first, second], [(0, "gate/senses", ASLEEP), *told, *more])], ["GATE shut early", "woke"])


if __name__ == "__main__":
    unittest.main()
