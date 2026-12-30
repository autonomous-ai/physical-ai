"""python3 -B -I test_why_it_went_on.py"""
import contextlib, importlib.util, io, json, tempfile, unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("why", HERE / "why_it_went_on.py")
W = importlib.util.module_from_spec(spec)
spec.loader.exec_module(W)
T = 1_798_000_000_000


class WhyItWentOn(unittest.TestCase):
    def shown(self, goes_on=True, line=True, words=True, verdict=None, into=False, behind="s-1"):
        """A story from 0 to 20 s; from 6 to 8 s somebody says that it's enough. It falls silent as they speak, and goes on from 10 s, or not."""
        rows, events = [], []

        def tell(at, topic, **body):
            rows.append({"t": topic, "at": T + int(at * 1000), "b": body})
            if topic in ("speaker/played", "act/progress"):
                events.append(rows[-1])

        tell(0, "act/progress", id="s-1", kind="speech", what="say", status="started", cause="d-1", at_us=0)
        if behind != "s-1":
            tell(9.9, "act/progress", id=behind, kind="speech", what="say", status="started", cause="d-2", at_us=9_900_000)
        for tenth in [*range(0, 62), *(range(100, 200) if goes_on else [])]:
            of = "s-1" if tenth < 62 else behind
            tell(tenth / 10, "speaker/played", of=of, to=tenth * 2400 + 2400, start_us=tenth * 100_000, end_us=tenth * 100_000 + 100_000, level=0.3, **{"from": tenth * 2400})
        tell(8.5, "act/progress", id="s-1", kind="speech", what="say", status="stopped", why="user_interrupted", cause="d-1", at_us=8_500_000) if not goes_on or behind != "s-1" else None
        if line:
            tell(6.2, "hearing/turn", line="l-secret", state="speaking", since_us=6_000_000)
            tell(8.0, "hearing/turn", line="l-secret", state="ended", since_us=8_000_000)
            tell(8.2, "hearing/line", line="l-secret", final=True, **({"words": "some secret words"} if words else {}))
        if verdict:
            tell(8.4, "call/verdict", line="l-secret", settled=True, **verdict)
        case = {"id": "enough-01", "said": [{"from": T - 9_000, "to": T - 7_000}, {"from": T + 6_000, "to": T + 8_000, "into": into}], "events": sorted(events, key=lambda one: one["at"])}
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            (Path(folder) / "cases.jsonl").write_text(json.dumps(case) + "\n")
            (Path(folder) / "bus.jsonl").write_text("".join(json.dumps(row) + "\n" for row in sorted(rows, key=lambda one: one["at"])))
            W.main(Path(folder))
        self.assertNotIn("secret", out.getvalue())
        return out.getvalue()

    def test_each_reason(self):
        yes, no = {"open": True, "why": "window"}, {"open": False}
        for given, why in (({"line": False}, "no line"), ({"words": False}, "no words"), ({"verdict": {"called": no}}, "not for the lamp"),
                           ({"verdict": {"called": yes}}, "no stop"), ({"verdict": {"called": yes, "kind": "stop"}}, "told to stop"), ({}, "not settled")):
            text = self.shown(**given)
            self.assertIn(f"enough-01: no   {why};", text)
            self.assertIn(f"{why}: 1 of the wrong ones, 0 of the right ones\n", text)

    def test_what_sounded_behind_it(self):
        self.assertIn("sounded behind it: the same ask", self.shown())
        self.assertIn("the story: stopped (user_interrupted); sounded behind it: a new decision", self.shown(behind="s-2"))

    def test_a_right_one_is_shown_too(self):
        text = self.shown(goes_on=False, verdict={"called": {"open": True, "why": "window"}, "kind": "stop"})
        self.assertIn("enough-01: yes  told to stop; 1 line(s), kind stop; the story: stopped (user_interrupted); sounded behind it: nothing", text)


if __name__ == "__main__":
    unittest.main()
