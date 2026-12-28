#!/usr/bin/env python3
"""python3 -B own_words_test.py: made records, in both forms."""
import base64, contextlib, io, json, os, sys, tempfile, unittest

import own_words

T, U = 9_000_000_000, 1_798_430_000_000
SAID = "It is Monday, the twenty-eighth of December."


def told(lines, plain=True, topics=own_words.WANTED):
    """The lamp says SAID from 10 s to 14 s. `lines`: (when it begins, its words, whether it was taken for the lamp)."""
    rows = [(10.0, "voice/saying", {"of": "a", "at": 0, "words": SAID[:14], "from": 0}), (11.0, "voice/saying", {"of": "a", "at": 14, "words": SAID[14:], "from": 9})]
    rows += [(10 + n / 10, "speaker/played", {"of": "a", "from": n, "to": n + 1, "start_us": T + 10_000_000 + n * 100_000, "end_us": T + 10_100_000 + n * 100_000,
                                             "level": 0.3}) for n in range(40)]
    for n, (at_s, words, called) in enumerate(lines):
        rows += [(at_s + 1, "hearing/line", {"line": f"l{n}", "final": True, "start_us": T + int(at_s * 1e6), "words": words, "sound": {"for_ms": 400, "over_room_db": 5}}),
                 (at_s + 1.5, "call/verdict", {"line": f"l{n}", "called": {"open": True, "why": "name"} if called else {"open": False}, "settled": True})]
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as out:
            for at_s, topic, body in rows:
                if topic in topics:
                    at = U + int(at_s * 1000)
                    out.write(json.dumps({"t": topic, "at": at, "b": body} if plain else {
                        "header": {"topic": topic, "at_unix_ms": at}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()}) + "\n")
            out.write('{"t": "hearing/li')   # a recorder that was stopped
        said, sys.argv = io.StringIO(), ["own_words.py", folder]
        with contextlib.redirect_stdout(said):
            own_words.main()
    return said.getvalue()


class OwnWords(unittest.TestCase):
    def test_its_own_scrap_is_found_in_figures_too_and_no_word_is_printed(self):
        for plain in (True, False):
            out = told([(12.0, "The '20", True), (12.5, "Look to your left, please.", True), (30.0, "The twenty eighth", False)], plain)
            self.assertIn("lines with words: 3; begun while the lamp sounded, or just after: 2; all their words are the lamp's own: 1, of them 0 of one word", out)
            self.assertIn("taken as said to it: 1 of 1", out)
            self.assertIn("l0: 2 word(s), 2.0 s into what it said, 5 dB", out)
            for word in ("twenty", "20'", "left", "December"):
                self.assertNotIn(word, out)

    def test_words_in_another_order_are_somebody_elses(self):
        self.assertIn("the lamp's own: 0", told([(12.0, "December the Monday", True)]))

    def test_one_word_is_told_apart(self):
        self.assertIn("the lamp's own: 1, of them 1 of one word", told([(12.0, "Monday.", False)]))

    def test_a_record_without_what_it_said_tells_nothing(self):
        with self.assertRaises(SystemExit):
            told([(12.0, "Monday.", False)], topics=("hearing/line", "speaker/played", "call/verdict"))


if __name__ == "__main__":
    unittest.main()
