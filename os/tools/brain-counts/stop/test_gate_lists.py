#!/usr/bin/env python3
import json, os, tempfile, unittest
import gate_lists

S = 1_000_000

def row(topic, at_s, by="x", **body):
    return {"t": topic, "at": round(at_s * 1000), "by": by, "b": body}

def speech(id, begun, ended, why="user_interrupted", kind="speech"):
    return [row("act/progress", begun, id=id, kind=kind, what="say", status="started", at_us=round(begun * S)),
            row("act/progress", ended, id=id, kind=kind, what="say", status="stopped", why=why, at_us=round(ended * S))]

def sound(begin, end):
    return row("speaker/played", begin, start_us=round(begin * S), end_us=round(end * S), level=0.1)

class Counts(unittest.TestCase):
    def of(self, rows):
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "bus.jsonl")
            with open(path, "w") as out:
                out.writelines(json.dumps(one) + "\n" for one in sorted(rows, key=lambda one: one["at"]))
            return gate_lists.count(path)

    def test_a_stop_says_what_it_ended_and_what_began_after(self):
        stop = row("act/request", 15, by="gate", at_us=15 * S, said_us=13 * S, action={"kind": "stop", "what": "said"})
        told = self.of(speech("a", 10, 15.02, "stopped") + [stop] + speech("b", 18, 19, "done", "light"))[1]
        self.assertEqual(told, [("said", 2000, [("speech", "say", 20)], [("light", "say", 3000)])])

    def test_what_begins_in_a_hold_is_seen_only_if_it_was_held(self):
        hold = [row("gate/hold", 11, scopes=["move"], why="maybe_stop"), row("gate/hold", 13, scopes=[])]
        self.assertEqual(self.of(hold + speech("a", 10, 14) + speech("b", 12, 14, kind="light"))[2], [("maybe_stop", 2000, True, False, [], None)])
        self.assertEqual(self.of(hold + speech("a", 10, 14) + speech("b", 12, 14, kind="move"))[2], [("maybe_stop", 2000, True, False, [("move", "say")], None)])

    def test_talked_over_goes_by_the_whole_line_and_its_own_sound(self):
        line = [row("hearing/turn", 12, line="l", since_us=12 * S, state="speaking"), row("hearing/turn", 13, line="l", since_us=13 * S, state="pausing"),
                row("hearing/turn", 16, line="l", since_us=16 * S, state="ended")]
        rows = speech("a", 10, 16.1) + line + [sound(10, 12.3), sound(16.5, 17)]
        self.assertEqual(self.of(rows)[3], [(300, False)])

if __name__ == "__main__":
    unittest.main()
