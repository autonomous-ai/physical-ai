import base64, io, json, os, tempfile, unittest
from contextlib import redirect_stdout

import held_open as h


def turn(at, state, since, line="a"):
    return {"at": at, "t": "hearing/turn", "b": {"line": line, "state": state, "since_us": since}}


def pause(at, until, finished, line="a"):
    return {"at": at, "t": "call/pause", "b": {"line": line, "until_us": until, "finished": finished}}


class Held(unittest.TestCase):
    # Played until 10 000. They pause at 10 200, are asked about at 10 400, "in the middle" at 10 700, a beep at 12 000, a pause again, over.
    EVENTS = [turn(8_000, "speaking", 1), turn(10_200, "pausing", 2), pause(10_400, 2, "asked"), pause(10_700, 2, "no"), turn(12_000, "resumed", 3),
              turn(12_300, "pausing", 4), pause(12_500, 2, "no"), turn(12_900, "ended", 5)]

    def test_each_piece_of_time_goes_to_what_held_it(self):
        over, parts = h.held(self.EVENTS, "a", 10_000)
        self.assertEqual(over, 2_900)
        # An answer about the first pause says nothing of the second.
        self.assertEqual(dict(parts), {"sounds": 500, "silence": 800, "asked": 300, "middle": 1_300})
        self.assertEqual(sum(parts.values()), over)
        self.assertIsNone(h.held(self.EVENTS[:-1], "a", 10_000))

    def test_a_list_with_its_record_beside_it(self):
        case = {"id": "one", "said": [{"from": 7_900, "to": 10_000, "words": "x"}], "events": [e for e in self.EVENTS if e["t"] == "hearing/turn"]}
        for kept in (True, False):
            with tempfile.TemporaryDirectory() as folder:
                with open(os.path.join(folder, "cases.jsonl"), "w") as out:
                    out.write(json.dumps(case))
                if kept:
                    # The lamp's clock is 5 s behind the player's.
                    with open(os.path.join(folder, "bus.jsonl"), "w") as out:
                        out.write("\n".join(json.dumps({"header": {"topic": e["t"], "at_unix_ms": e["at"] - 5_000}, **({"payload": e["b"]} if e["t"] == "hearing/turn" else {"payload_b64": base64.b64encode(json.dumps(e["b"]).encode()).decode()})}) for e in self.EVENTS))
                told = io.StringIO()
                with redirect_stdout(told):
                    h.main([folder])
            text = told.getvalue()
            self.assertEqual("no call/pause in the record of" in text, not kept)
            self.assertRegex(text, r"one \(1\) \| 2\.9 \| 1 \| 0\.5 \| 1\.3 \| 0\.3 \| 0\.8 \|" if kept else r"one \(1\) \| 2\.9 \| 1 \| 0\.5 \| 0\.0 \| 0\.0 \| 2\.4 \|")

    def test_nothing_read_is_no_result(self):
        with tempfile.TemporaryDirectory() as folder, self.assertRaises(SystemExit):
            h.main([folder])


if __name__ == "__main__":
    unittest.main()
