"""python3 -B -I test_until_the_find.py"""
import contextlib, importlib.util, io, json, os, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


U, D = load("find", "until_the_find.py"), load("day", "test_voice_among_people.py")


def is_find(day, name, talk):
    """As on a lamp: the talk is called `found-…`, and its words sound under the decision's own id."""
    for row in day.rows:
        if row["t"] == "mind/decision" and row["b"]["id"] == f"d-{name}":
            row["b"] |= {"cause_id": talk, "says": [f"d-{name}-s1"], "said": True}


def day(*before, find=14, build=lambda day: None, tells="found-9"):
    """They ask from 5 to 8 s. It sounds in each of `before`, and tells what it found from `find` on."""
    day = D.Day()
    day.somebody("ask", 5, 8, lamp=True)
    day.tell(8.5, "talk/state", looking=[{"line": "ask", "since_us": int(8.4 * D.S), "what": ["secret"]}])
    day.tell(12, "talk/state", looking=[{"line": "ask", "since_us": int(8.4 * D.S), "what": ["secret"], **({"ask": tells} if tells else {})}])
    for n, (since, to) in enumerate(before):
        day.lamp(f"b{n}", since, to, "secret look")
    if find:
        day.lamp("find", find, find + 2, "secret find")
        is_find(day, "find", "found-9")
    build(day)
    return [(row["at"], row["t"], row["b"]) for row in day.rows]


class Find(unittest.TestCase):
    def one(self, *before, **more):
        (one,) = U.looks(day(*before, **more))
        return U.kind(one), *(one[name] and round(one[name], 1) for name in ("first", "hole", "before", "find"))

    def test_its_silences(self):
        self.assertEqual(self.one((9, 12)), ("right", 1.0, 2.0, 2.0, 6.0))
        self.assertEqual(self.one((9, 10)), ("over 3 s", 1.0, 4.0, 4.0, 6.0))
        # The hole lies inside "Let me check the … weather", and the find comes right behind.
        self.assertEqual(self.one((9, 9.4), (13, 13.5)), ("over 3 s", 1.0, 3.6, 0.5, 6.0))
        # It goes from the one into the other with no break.
        self.assertEqual(self.one((9, 14)), ("right", 1.0, 0.0, 0.0, 6.0))

    def test_nothing_before_and_nothing_heard(self):
        self.assertEqual(self.one(), ("said nothing before", None, 6.0, 6.0, 6.0))
        self.assertEqual(self.one((9, 10), find=None)[0], "never heard")
        # Its ask was never told: known by its kind of id.
        self.assertEqual(self.one((9, 12), tells=None)[0], "right")
        # What it says later is no find, if the bus doesn't tell that ask as one.
        self.assertEqual(self.one((9, 10), tells="found-1")[0], "never heard")

    def test_somebody_speaks_in_it(self):
        self.assertEqual(self.one((9, 10), build=lambda day: day.somebody("other", 11, 12))[0], "somebody spoke in it")
        self.assertEqual(self.one((9, 10), build=lambda day: day.somebody("noise", 11, 12, words=False))[0], "over 3 s")
        # Over its words, not in the silence.
        self.assertEqual(self.one((9, 10), build=lambda day: day.somebody("other", 9.2, 9.8))[0], "over 3 s")

    def test_by_the_finds_own_id_it_comes_to_the_same(self):
        """Where talk/state wasn't recorded. A second find for the same line isn't a second look, and a line that wasn't for the lamp is no question."""
        def more(day):
            day.somebody("aside", 8.2, 8.6, lamp=False)
            day.lamp("rest", 30, 32, "secret rest")
            is_find(day, "rest", "found-10")
        for before in (((9, 12),), ((9, 9.4), (13, 13.5)), ((9, 10),)):
            told = day(*before, build=more)
            (state,), (ids,) = U.looks(told), U.looks([row for row in told if row[1] != "talk/state"], by_id=True)
            self.assertEqual({name: state[name] for name in state if name != "by id"}, {name: ids[name] for name in ids if name != "by id"})

    def test_the_question_ends_with_their_last_word(self):
        """And not where the line was closed, 0.9 s later (print 3705 had each find a second too soon)."""
        def paused(day):
            day.tell(7.3, "hearing/turn", line="ask", state="pausing", since_us=int(7.1 * D.S))
        self.assertEqual(self.one((9, 12), build=paused), ("right", 1.9, 2.0, 2.0, 6.9))
        def line(day):
            paused(day)
            day.tell(8.2, "hearing/line", line="ask", final=True, words="secret", start_us=5 * D.S, sound={"for_ms": 2000})
        self.assertEqual(self.one((9, 12), build=line), ("right", 2.0, 2.0, 2.0, 7.0))

    def test_the_rest_of_a_find_cannot_answer_the_next_question(self):
        def more(day):
            # They finish asking again as the first find is still playing (14 to 16).
            day.somebody("next", 14.25, 14.95, lamp=True)
            day.tell(15.5, "talk/state", looking=[{"line": "next", "since_us": 15 * D.S, "ask": "found-10"}])
            day.lamp("second", 21, 23, "secret second")
            is_find(day, "second", "found-10")

        told = day(build=more)
        by_id = [row for row in told if row[1] != "talk/state"]
        first = [row for row in by_id if row[0] < D.WALL + 20_000]
        self.assertEqual([one["find"] for one in U.looks(first, by_id=True)], [6.0])
        self.assertEqual([one["find"] for one in U.looks(by_id, by_id=True)], [6.0, 6.05])
        self.assertEqual(U.looks(by_id, by_id=True), U.looks(told))

    def test_it_prints_no_word_and_wants_the_topic(self):
        def printed(rows):
            with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
                with open(os.path.join(folder, "bus.jsonl"), "w") as file:
                    file.writelines(json.dumps({"t": topic, "at": at, "b": body}) + "\n" for at, topic, body in sorted(rows, key=lambda row: row[0]))
                sys.argv = ["until_the_find.py", folder]
                U.main()
            return out.getvalue()
        out = printed(day((9, 10)))
        self.assertNotIn("secret", out)
        self.assertIn("looks on the web: 1; over 3 s 1", out)
        # Said, and its sound can't be found: no print that says "0".
        with self.assertRaises(SystemExit):
            printed([(at, topic, {**body, "says": []} if topic == "mind/decision" else body) for at, topic, body in day((9, 10))])
        with self.assertRaises(SystemExit):
            printed([row for row in day((9, 10)) if row[1] != "talk/state"])


if __name__ == "__main__":
    unittest.main()
