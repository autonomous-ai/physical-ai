import tempfile
from pathlib import Path
import unittest
from pace_offer import END, NOTHING, journal_notes, offer, read


def record(number, kind, n, **words):
    return dict(by="mind", what=kind, facts=dict(cause="line", cause_id="private-"+number, round=n), words=words)


class Check(unittest.TestCase):
    def setUp(self):
        self.ids = {"private-"+n:(n, []) for n in ("03", "10", "18")}
        self.day = []
        for k in ("03", "10", "18"):
            self.day += [record(k, "asked", 1, tools=["set_setting"], offered={"part": "hidden"},
                                messages=[{"role":"user", "content":NOTHING+END}]),
                         record(k, "answered", 1, calls=[dict(name="set_setting", args=dict(name="speech_speed"))]
                                if k=="10" else [])]

    def test_first_and_control(self):
        out = list(read(self.ids, self.day, {}))
        self.assertIn("same-tool-part-as-10=yes pace-call=- look=not-recorded", out[0])
        self.assertIn("pace-call=R1", out[1])
        self.assertNotIn("hidden", str(out))
        self.assertNotIn("private", str(out))

    def test_absent_and_unknown(self):
        self.day[0]["words"] = dict(tools=[])
        self.day[4]["words"] = {}
        rows = list(read(self.ids, self.day, {}))
        self.assertIn("set_setting=no", rows[0])
        self.assertIn("set_setting=?", rows[2])
        self.assertEqual(offer(dict(offered=[{"function":{"name":"set_setting",
                         "parameters":{"properties":{"name":{"enum":["volume"]}}}}}]))[1], "no")

    def test_shown_only_in_followup(self):
        self.day.extend([record("03", "asked", 2, messages=[dict(role="user", content=NOTHING+" "+END)]),
                         record("03", "answered", 2, calls=[])])
        self.assertIn("R2:nothing-done", next(read(self.ids, reversed(self.day), {})))

    def test_missing_and_duplicate(self):
        self.day[0]["withheld"] = True
        self.day.append(self.day[2])
        out = list(read(self.ids, self.day, {}))
        self.assertIn("unavailable", out[0])
        self.assertIn("unavailable", out[1])
        self.assertIn("same-tool-part-as-10=?", out[2])

    def test_journal_only_for_exact_id(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp)/"journal"
            p.write_text("pai-mind: line private-03: they count on the answer: no\n"
                         "pai-mind: line private-030: the look back: called set_setting\n"
                         "pai-mind: line private-18: the look back: nothing left to do\n")
            self.assertEqual(dict(journal_notes([p], self.ids)),
                             {"private-03":["counted-on=no"], "private-18":["look-no-call"]})


if __name__ == "__main__":
    unittest.main()
