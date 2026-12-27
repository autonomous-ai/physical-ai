"""python3 -B -I test_took.py: lines as pai-speak writes them (crates/speak/src/took.rs), counted by hand."""
import importlib.util, os, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("took", os.path.join(HERE, "took.py"))
T = importlib.util.module_from_spec(spec)
spec.loader.exec_module(T)


def line(at, connected, answered, first, letters=20, how="elevenlabs, nearer"):
    return (f"{at:.6f} lamp pai-speak[7]: pai-speak: {letters} letters from {how}: connected {connected} ms, answered {answered} ms, "
            f"first sound {first} ms, whole 50 ms; {connected + answered + first + 50} ms in all")


class Took(unittest.TestCase):
    def test_the_part_that_was_late(self):
        lines = [line(100, 80, 150, 20), line(101, 0, 140, 20), line(102, 0, 160, 30), line(150, 1090, 150, 20), line(200, 0, 1200, 20, 9),
                 line(201, 0, 150, 900, how="elevenlabs, nearer, again"),
                 "202.000000 lamp pai-speak[7]: pai-speak: 12 letters from elevenlabs, nearer, Busy: connected 0 ms, answered 90 ms, first sound never, whole never; 90 ms in all",
                 "203.000000 lamp pai-speak[7]: pai-speak: 5 letters from elevenlabs, given up: connected never, answered never, first sound never, whole never; 80 ms in all",
                 "204.000000 lamp pai-speak[7]: pai-speak: a voice can't be asked (Offline)"]
        asked = T.read(lines)
        self.assertEqual(len(asked), 8)
        told = "\n".join(T.told(asked))
        for part in ("8 sentences asked for, 6 came", "late (from 900 ms) 3", "1 Busy", "1 given up", "late by `connected`: 1, of it 1090 to 1090",
                     "late by `answered`: 1, of it 1200", "late by `first sound`: 1, of it 900", "on a new connection: late 1 of 2",
                     "after 15 s or more with none: late 2 of 2", "up to 15 letters: late 1 of 1", "asked for again: late 1 of 1",
                     "up to 15 letters: all of it is here 50 ms after", "more than 15 letters: all of it is here 50 ms after"):
            self.assertIn(part, told)

    def test_where_the_second_was(self):
        lines = [line(10, 0, 150, 20), line(20, 0, 150, 20), line(30, 0, 450, 20), line(100, 0, 1150, 20), line(99.9, 0, 150, 20), line(200, 0, 1150, 20),
                 line(204, 0, 1160, 20)]
        told = "\n".join(T.told(T.read(lines)))
        for part in ("in seconds: 0.3: 1, 1.0: 3", "another sentence was asked at the same door and answered: 1 of 3", "of another late one: 0; within 10 s of one: 2 of 3",
                     "16 to 40: all of it here within 20 ms of its first sound: the late 0 of 3, the others 0 of 4"):
            self.assertIn(part, told)

    def test_without_times_too(self):
        bare = [one.split(": ", 1)[1] for one in (line(1, 0, 150, 20), line(2, 0, 1000, 20))]
        self.assertIn("late by `answered`: 1", "\n".join(T.told(T.read(bare))))


unittest.main()
