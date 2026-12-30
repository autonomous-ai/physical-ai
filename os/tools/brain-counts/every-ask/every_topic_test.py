"""python3 every_topic_test.py"""
import contextlib, gzip, io, json, os, tempfile, unittest

import every_topic
from delivered_test import said


def printed(files, *args, cut=0):
    """`files`: {name: (declaration or None, rows)}, as `pai-bus record` writes them; a name that ends in .gz is packed, without its last `cut` bytes."""
    with tempfile.TemporaryDirectory() as folder:
        for name, (declaration, rows) in files.items():
            path = os.path.join(folder, name)
            os.makedirs(os.path.dirname(path), exist_ok=True)
            topic = rows[0]["header"]["topic"] if rows else name.split(".")[0].replace("_", "/")
            lines = [json.dumps({"topic": topic, "declaration": declaration})] if declaration is not None else []
            text = "".join(line + "\n" for line in lines + [json.dumps(row, separators=(",", ":")) for row in rows]).encode()
            with open(path, "wb") as file:
                packed = gzip.compress(text) if name.endswith(".gz") else text
                file.write(packed[:len(packed) - cut] if name.endswith(".gz") and cut else packed)
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            every_topic.main([folder, *args])
    return out.getvalue()


STEADY = {"type": "pai_msgs/X", "version": 1, "kind": "latest", "period_ms": 1000}
RARE = {"type": "pai_msgs/Y", "version": 1, "kind": "event"}


def steady(topic, seconds, without=(), source="p", boot="b1", since=0):
    return [said(topic, source, n + 1, since + n, {"words": "SECRET"}, boot) for n in range(seconds) if n not in without]


class EveryTopic(unittest.TestCase):
    def test_whole_missing_late_and_out_of_order(self):
        swapped = steady("d/e", 10)
        swapped[3], swapped[4] = swapped[4], swapped[3]
        # The writer of `h/i` sent nothing for 5 s: late and not missing.
        silent = [said("h/i", "p", n + 1, n if n < 5 else n + 5, {}) for n in range(10)]
        text = printed({"a_b.jsonl": (STEADY, steady("a/b", 60)), "b_c.jsonl.gz": (STEADY, steady("b/c", 60, (7, 8, 20))), "d_e.jsonl": (RARE, swapped), "h_i.jsonl": (STEADY, silent)})
        self.assertIn("| `a/b` | p, 1 starts | 60 | 60 | 0 | 0 | 1000 ms | 0 | 1.0 s,", text)
        self.assertIn("| `b/c` | p, 1 starts | 60 | 57 | 3 | 0 | 1000 ms | 1 | 3.0 s, 10:00:06 |", text)
        self.assertIn("| `d/e` | p, 1 starts | 10 | 10 | 0 | 1 | - | - |", text)
        self.assertIn("| `h/i` | p, 1 starts | 10 | 10 | 0 | 0 | 1000 ms | 1 | 6.0 s,", text)
        self.assertIn("**2 whole and in order, 2 not.**", text)
        self.assertIn("- `b/c`: 3 in 2 holes: 2 behind 10:00:06, 1 behind 10:00:19", text)
        self.assertNotIn("SECRET", text)

    def test_two_copies_that_overlap_are_one_record(self):
        rows = steady("a/b", 60, (7,))
        text = printed({"one/a_b.jsonl": (STEADY, rows[:40]), "two/a_b.jsonl.gz": (STEADY, rows[30:])})
        self.assertIn("| `a/b` | p, 1 starts | 60 | 59 | 1 | 0 |", text)
        # What one of them lacks and the other has is not missing.
        text = printed({"one/a_b.jsonl": (STEADY, steady("a/b", 60, (7,))), "two/a_b.jsonl": (STEADY, steady("a/b", 60, (9,)))})
        self.assertIn("| `a/b` | p, 1 starts | 60 | 60 | 0 | 0 |", text)
        self.assertIn("| `a/b` | 60 of 60, 1 |", text)

    def test_a_second_file_that_begins_in_the_middle_of_a_line_is_the_same_topic(self):
        rows = steady("a/b", 120)
        with tempfile.TemporaryDirectory() as folder:
            lines = [json.dumps(row, separators=(",", ":")) + "\n" for row in rows]
            for name, text in (("a_b.jsonl", "".join(lines[:60])), ("a_b.2.jsonl", lines[59][50:] + "".join(lines[60:]))):
                with open(os.path.join(folder, name), "w") as file:
                    file.write(text)
            # And the same topic beside it in a file with many, with one more that nobody else has.
            with open(os.path.join(folder, "bus.jsonl"), "w") as file:
                file.writelines(json.dumps({"n": n, "recv_us": n, **row}) + "\n" for n, row in enumerate(rows[100:] + steady("a/b", 121)[120:] + steady("b/c", 3)))
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                every_topic.main([folder])
        self.assertIn("| `a/b` | p, 1 starts | 121 | 121 | 0 | 0 |", out.getvalue())
        self.assertIn("| `b/c` | p, 1 starts | 3 | 3 | 0 | 0 |", out.getvalue())

    def test_it_says_how_far_each_topic_goes(self):
        talk = [said("hearing/turn", "hear", n + 1, n / 10, {"line": "l", "state": "speaking"}) for n in range(100)]
        text = printed({"a_b.jsonl": (STEADY, steady("a/b", 600)), "hearing_turn.jsonl": (RARE, talk)})
        self.assertIn("What went on goes by `hearing/turn`, to 10:00:09; the record goes to 10:09:59.", text)
        self.assertRegex(text, r"\| `hearing/turn` .* \| 10:00:00, 10:00:09 \| - \|\n")

    def test_one_file_with_all_topics(self):
        rows = steady("a/b", 5) + steady("b/c", 5, (2,))
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "bus.jsonl")
            with open(path, "w") as file:
                print(json.dumps({"recording": {"format": 1, "boot": None, "recv_us": 1, "recv_unix_ms": 2}}), file=file)
                for n, row in enumerate(rows):
                    if n in (0, 5):
                        print(json.dumps({"topic": row["header"]["topic"], "declaration": STEADY}), file=file)
                    print(json.dumps({"n": n, "recv_us": n, **row}), file=file)
                skipped = said("mic/audio", "ears", 1, 1, {})["header"]
                print(json.dumps({"n": 99, "recv_us": 99, "header": skipped, "payload_skipped": 640}), file=file)
                print(json.dumps({"n": 100, "recv_us": 100, "topic": "a/b", "notice": "late"}), file=file)
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                every_topic.main([path])
        self.assertIn("| `a/b` | p, 1 starts | 5 | 5 | 0 | 0 |", out.getvalue())
        self.assertIn("| `b/c` | p, 1 starts | 5 | 4 | 1 | 0 |", out.getvalue())
        self.assertIn("| `mic/audio` | ears, 1 starts | 1 | 1 | 0 | 0 |", out.getvalue())
        self.assertNotIn("without a writer's number", out.getvalue())

    def test_a_file_that_was_full_one_nobody_spoke_on_and_one_cut_short(self):
        text = printed({"a_b.jsonl": (STEADY, steady("a/b", 600)), "b_c.jsonl": (STEADY, steady("b/c", 100)), "q_r.jsonl": (RARE, []), "z_z.jsonl.gz": (STEADY, steady("z/z", 200))}, cut=20)
        self.assertRegex(text, r"\| `z/z` .* \| read to 10:0\d:\d\d \|\n")
        self.assertRegex(text, r"\| `a/b` .* \| - \|\n")
        self.assertRegex(text, r"\| `b/c` .* \| \*\*stops 10:01:39\*\* \|\n")
        self.assertIn("**Listened to, and nobody said anything:** `q/r`", text)
        self.assertIn("**z_z.jsonl.gz ends in the middle of its packing:**", text)

    def test_a_topic_whose_file_was_cut_before_the_stretch_is_not_told_as_silent(self):
        text = printed({"a_b.jsonl": (STEADY, steady("a/b", 600)), "q_r.jsonl": (RARE, []), "z_z.jsonl.gz": (STEADY, steady("z/z", 100))}, "--from", "10:05", cut=20)
        self.assertIn("**Listened to, and nobody said anything:** `q/r`\n", text)
        self.assertRegex(text, r"\*\*Not known, as the packed file .*:\*\* `z/z`\n")

    def test_lines_without_a_number_are_told(self):
        with tempfile.TemporaryDirectory() as folder:
            for name, lines in (("a_b.jsonl", steady("a/b", 3)), ("bus.jsonl", [{"t": "a/b", "at": 1, "b": {}}] * 4)):
                with open(os.path.join(folder, name), "w") as file:
                    file.writelines(json.dumps(line) + "\n" for line in lines)
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                every_topic.main([folder])
        self.assertIn("4 lines without a writer's number", out.getvalue())

    def test_the_score_goes_by_occasions(self):
        # Two hours of quiet are twelve stretches; ten switches two minutes apart; and twelve talks.
        talks = [said("hearing/turn", "hear", 10 * talk + n + 1, 600 * talk + 5 + n / 10, {"line": "l", "state": "speaking"}) for talk in range(12) for n in range(10)]
        files = {"a_b.jsonl": (STEADY, steady("a/b", 7200, (9,))), "hearing_turn.jsonl": (RARE, talks),
                 "b_c.jsonl": (STEADY, [row for start in range(11) for row in steady("b/c", 120, boot=f"b{start}", since=120 * start)])}
        text = printed(files, "--build", "abc123")
        self.assertRegex(text, r"\| `a/b` \| 7175 of 7176, 12 \| 24 of 24, 12 \| 0 of 0, 0 \| 0 of 0, 0 \| not in a record \| 0 of 0, 0 \| 3\.3\d \|")
        self.assertRegex(text, r"\| `b/c` \| .* \| 10 of 10, 10 \| not in a record \| 0 of 0, 0 \| 1\.67 \|")
        self.assertIn("`ROW | a/b | 7199 of 7200 reached the recorder, 0 out of order | test lamp, virtual 0, lamp, 29 Dec 10:00 to 11:59 |", text)
        self.assertIn("`SCORE | a/b | 3 | 3.3", text)

    def test_it_says_when_a_program_was_begun_anew(self):
        both = lambda topic, second: (STEADY, steady(topic, 100, source="cloud") + steady(topic, 100, source="cloud", boot="b2", since=second))
        text = printed({"a_b.jsonl": both("a/b", 102), "b_c.jsonl": both("b/c", 104), "c_d.jsonl": (STEADY, steady("c/d", 200))})
        self.assertIn("- cloud: 10:01:42, 3.0 s behind its last on `a/b`\n\n", text)
        self.assertNotIn("Begun anew, by", printed({"c_d.jsonl": (STEADY, steady("c/d", 200))}))

    def test_eight_hours_on_end(self):
        sparse = lambda topic, hours, without=(): [said(topic, "p", n + 1, n * 10, {}) for n in range(hours * 360 + 1) if n not in without]
        files = {"a_b.jsonl": (STEADY, sparse("a/b", 10)), "b_c.jsonl": (STEADY, sparse("b/c", 10, (700,))),
                 # One that hardly says anything: only in the hours in which it did is there something to be right.
                 "c_d.jsonl": (RARE, [said("c/d", "p", n + 1, n * 7200, {}) for n in range(5)])}
        text = printed(files)
        self.assertRegex(text, r"\| `a/b` .* \| 10 of 10, 10 \| 3\.33 \|")
        self.assertRegex(text, r"\| `b/c` .* \| 9 of 10, 10 \| 3\.17 \|")
        self.assertRegex(text, r"\| `c/d` .* \| 5 of 5, 5 \| 0\.00 \|")
        self.assertRegex(printed(files, "--from", "12:30"), r"\| `a/b` .* \| 0 of 0, 0 \| 1\.67 \|")

    def test_a_stretch_left_out_and_topics_chosen(self):
        files = {"a_b.jsonl": (STEADY, steady("a/b", 100)), "b_c.jsonl": (STEADY, [said("b/c", "p", n + 1, n if n < 50 else n + 300, {}) for n in range(100)])}
        self.assertRegex(printed(files, "--only", "b/c"), r"1 topics")
        self.assertIn("| 1000 ms | 1 | 301.0 s", printed(files))
        self.assertIn("| 1000 ms | 0 | 1.0 s", printed(files, "--without", "10:00-10:05"))
        self.assertIn("| thinned | 100 | - | - |", printed(files, "--thinned", "a/b"))

    def test_two_lamps_are_refused_and_a_program_begun_anew_is_not(self):
        both = lambda topic, source: steady(topic, 200, source=source) + steady(topic, 200, source=source, boot="b2")
        with self.assertRaises(SystemExit) as refused:
            printed({"A/a_b.jsonl": (STEADY, both("a/b", "p")), "A/b_c.jsonl": (STEADY, both("b/c", "q"))})
        self.assertIn("two lamps in one count: p, q", str(refused.exception))
        # One program that opened its topic twice is no second lamp: it is told of, and counted.
        text = printed({"a_b.jsonl": (STEADY, both("a/b", "p")), "b_c.jsonl": (STEADY, steady("b/c", 200, source="q"))})
        self.assertIn("Twice at the same time: p, on `a/b`", text)
        self.assertIn("| `a/b` | p, 2 starts | 400 | 400 |", text)
        again = lambda topic, source: steady(topic, 100, source=source) + steady(topic, 100, source=source, boot="b2", since=103)
        text = printed({"a_b.jsonl": (STEADY, again("a/b", "p")), "b_c.jsonl": (STEADY, again("b/c", "q"))})
        self.assertNotIn("Twice at the same time", text)
        self.assertIn("**2 whole and in order, 0 not.**", text)


if __name__ == "__main__":
    unittest.main()
