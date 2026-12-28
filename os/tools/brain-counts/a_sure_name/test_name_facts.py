"""python3 -B -I test_name_facts.py"""
import importlib.util, json, os, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("facts", os.path.join(HERE, "name_facts.py"))
F = importlib.util.module_from_spec(spec)
spec.loader.exec_module(F)
WALL = 1_798_000_000_000


def day():
    """Somebody talks at 6 dB (voice 7) for others; one calls from near (voice 8) and is read; one word of voice 7 sounds like the name; one sound with no line."""
    us, out = lambda ms: ms * 1000, []
    def level(a, b, db):
        out.extend((ms, "ears/level", {"level_db": -50.0 + db, "floor_db": -50.0, "own_voice": False}) for ms in range(a, b, 100))
    def line(n, start, ms, words, voice, db, called, why=None, to=None, better=None):
        body = {"line": f"l-{n}", "start_us": us(start), "sound": {"for_ms": ms, "voice": voice, "over_room_db": db}}
        out.append((start + ms + 300, "hearing/line", {**body, "final": True, "words": words}))
        if better:
            out.append((start + ms + 900, "hearing/line", {**body, "final": True, "words": better, "again": "better"}))
        said = {"line": f"l-{n}", "settled": True, "called": {"open": called, "why": why}, "at_us": us(start + ms + 1_000)}
        out.append((start + ms + 1_000, "call/verdict", {**said, **({"said_to": to} if to else {})}))
        if called:
            out.append((start + ms + 1_100, "mind/decision", {"id": f"d-{n}", "cause": "line", "cause_id": f"l-{n}"}))
            out.append((start + ms + 2_000, "act/progress", {"kind": "speech", "status": "started", "cause": f"d-{n}", "at_us": us(start + ms + 2_000)}))
    def name(first, *scores):
        out.extend((first + 80 * n, "name/heard", {"hearing": us(first), "score": score, "ago_ms": 0, "rising": True}) for n, score in enumerate(scores))
    level(0, 10_000, 1), level(10_000, 12_000, 6), level(12_000, 20_000, 1), level(20_000, 22_000, 18), level(22_000, 40_000, 1), level(40_000, 44_000, 6), level(44_000, 60_000, 1)
    line(1, 10_000, 2_000, "see you then", 7, 6, False, to="phone")
    line(2, 20_000, 2_000, "Hey, Lamb.", 8, 18, True, "name", better="Hey, Lamp, what time is it?")
    line(3, 40_000, 4_000, "Plan. Yes.", 7, 6, True, "name")
    name(20_300, 0.6, 0.97), name(43_000, 0.95), name(55_000, 0.93), name(58_000, 0.7)
    return [(WALL + when, topic, body) for when, topic, body in sorted(out, key=lambda one: one[0])]


class Facts(unittest.TestCase):
    def test_each_name_with_what_became_of_it(self):
        some = F.names(day())
        self.assertEqual([(one["group"], one["better"], one["became"], one["answered"]) for one in some],
                         [("read", True, "called by name", True), ("not read", False, "called by name", True), ("no words", False, "no line", False)])
        call, wrong, _ = some
        self.assertEqual((round(call["loud"]), round(call["over_talk"]), call["into"]), (18, 17, 300))
        self.assertEqual((round(wrong["loud"]), round(wrong["over_talk"]), wrong["into"], wrong["usual"], wrong["others"]), (6, 0, 3_000, 0, 1))
        self.assertGreater(call["alone"], 7_000)
        self.assertEqual(wrong["alone"], 0)
        self.assertEqual((F.parts([3, 4], [1, 2]), F.parts([1, 2], [1, 2]), F.parts([], [1])), (100, 50, None))

    def test_through_the_door_with_a_list_beside_it(self):
        with tempfile.TemporaryDirectory() as folder:
            with open(os.path.join(folder, "bus.jsonl"), "w") as file:
                file.writelines(json.dumps({"t": topic, "at": at, "b": body}) + "\n" for at, topic, body in day())
            with open(os.path.join(folder, "cases.jsonl"), "w") as file:
                file.write(json.dumps({"said": [{"from": WALL + 42_800, "to": WALL + 43_900, "words": "Hey Lamp"}]}) + "\n")
            told = list(F.S.rows(folder))
            some = F.names(told, [(WALL + 42_800, WALL + 43_900)])
            self.assertEqual([one["real"] for one in some], [False, True, False])
            text = "\n".join(F.tell("all", some))
        self.assertIn("| not read | 1 | 0 | 0 | 1 | 0 | 0 | 0 | 0 of 0 |", text)
        for word in ("Plan", "Lamb", "see you"):
            self.assertNotIn(word, text)


unittest.main()
