#!/usr/bin/env python3
import json, os, subprocess, sys, tempfile, unittest
import ears_open

def row(at, topic, body):
    return f"{at} {json.dumps({'topic': topic})}{json.dumps(body)}\n"

def day(shut=(), cannot=()):
    """Ten seconds: the gate twice a second, shut in `shut`, World once a second, with a reason in `cannot`."""
    lines = [row(n * 500, "gate/senses", {"open": n not in shut}) for n in range(20)]
    lines += [row(n * 1000 + 100, "world/state", {"signals": {"listening": {"since_us": 1, **({"cannot": dict(cannot)[n]} if n in dict(cannot) else {})}}}) for n in range(10)]
    return sorted(lines, key=lambda line: int(line.split()[0]))

class Counts(unittest.TestCase):
    def of(self, lines):
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "bus.jsonl")
            with open(path, "w") as out:
                out.writelines(lines)
            return ears_open.count(ears_open.rows(path, ("world/state", "gate/senses")))[1]

    def test_shut_with_the_gate_open_is_told_apart_from_a_mute(self):
        self.assertEqual(self.of(day(cannot=((4, "shut"), (5, "starting")))), {"shut": [1, 1, 1000], "starting": [1, 1, 1000]})
        self.assertEqual(self.of(day(shut=(7, 8), cannot=((4, "shut"),))), {"shut": [1, 0, 1000]})

    def test_a_list_of_an_evening_is_read_as_well(self):
        packed = []
        for line in day(cannot=((4, "shut"),)):
            at, rest = line.split(" ", 1)
            header, end = json.JSONDecoder().raw_decode(rest)
            packed.append(json.dumps({"t": header["topic"], "at": int(at), "by": "x", "b": json.loads(rest[end:])}) + "\n")
        self.assertEqual(self.of(packed + ['{"t": "world/state"}\n']), {"shut": [1, 1, 1000]})

    def test_a_file_with_nothing_of_it_gives_no_number(self):
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "bus.jsonl")
            open(path, "w").write("{}\n")
            ran = subprocess.run([sys.executable, "-B", ears_open.__file__, path], capture_output=True, text=True)
        self.assertEqual(ran.returncode, 2)
        self.assertIn("NOT COUNTED", ran.stdout)
        self.assertNotIn("all the while", ran.stdout)

    def test_a_day_with_nothing_and_a_broken_row(self):
        self.assertEqual(self.of(day()), {})
        self.assertEqual(self.of(day() + ["9900 {\"topic\": \"world/state\"}{\"sig\n"]), {})

    def test_a_hole_is_no_time_and_carries_nothing_over(self):
        shift = lambda lines, ms: [f"{int(line.split(' ', 1)[0]) + ms} {line.split(' ', 1)[1]}" for line in lines]
        lines = day(cannot=((9, "shut"),)) + shift(day(cannot=((4, "shut"),)), 900_000)
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "bus.jsonl")
            open(path, "w").writelines(lines[25:] + lines[:25])  # and not in the order of their time
            hours, out, when = ears_open.count(ears_open.rows(path, ("world/state", "gate/senses")))
        self.assertEqual(out, {"shut": [2, 2, 1000]})
        self.assertAlmostEqual(hours, 18 / 3600)
        self.assertEqual([at for at, *_ in when], [9100, 904100])

    def test_what_nobody_says_is_no_shut_ear(self):
        self.assertEqual(self.of([row(0, "gate/senses", {"open": True}), row(100, "world/state", {}), row(1100, "world/state", {})]), {"nobody says": [1, 1, 1000]})

if __name__ == "__main__":
    unittest.main()
