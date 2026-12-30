"""Offline checks. Run python3 -B -m unittest test_setting_six from this folder."""
import gzip
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from setting_six import CASES, LOOK_BACK, day_files, report


def setup():
    bus, day = [], []
    for i, case in enumerate(CASES):
        key = f"typed-secret-{i}"
        call = {"id": "secret-id", "name": "set_setting", "args": {"name": "speech_speed"}}
        result = {"ok": True, "state": "done", "result": {"was": "slow" if i == 0 else "normal", "now": "normal"}}
        if i >= 2:
            call["args"]["name"] = "volume"
            result["result"] = {"was": 50 if i == 2 else 40, "now": 40}
        if i >= 4:
            call.update(name="light", args={"to": "dimmer"})
            result = {"ok": True, "state": "done", "was": "warm at level %d of 5" % (2 if i == 4 else 1),
                      "now": "warm at level 1 of 5"}
        if i % 2:
            result.update(effect="already", changed=False)
        bus.append(dict(t="hearing/line", b=json.dumps(dict(line=key, final=True, words=case["say"][0][1]))))
        bus.append(dict(t="voice/line", b=dict(answers=key, text="Private words. Here.")))

        def row(kind, n, **w):
            return dict(by="mind", what=kind, facts=dict(cause="line", cause_id=key, round=n), words=w)

        tool = dict(role="tool", tool_call_id=call["id"], content=json.dumps(result))
        day.extend([row("asked", 1, messages=[tool]),
                    row("answered", 1, text="[nod] Private words.", calls=[call]),
                    row("result", 1, result=result),
                    row("asked", 2, messages=[tool]),
                    row("answered", 2, text="Here.", calls=[])])
    return bus, day


class SettingSix(unittest.TestCase):
    def setUp(self):
        self.bus, self.day = setup()

    def check_report(self, expected):
        summary = "\n".join(report(self.bus, self.day))
        self.assertNotIn("secret", summary)
        self.assertNotIn("Private", summary)
        self.assertIn(expected, summary)
        return summary

    def test_voice_and_tool_order(self):
        out = self.check_report("R2 received pace done effect=already normal->normal")
        self.assertEqual(out.count("R1 voice words 1-2"), 6)
        self.assertEqual(out.count("R2 voice words 3-3"), 6)
        self.assertEqual(out.count("received"), 6)
        self.assertIn("volume done effect=? 50->40", out)
        self.assertIn("light done effect=already 1->1", out)

    def test_logged_but_not_received(self):
        self.day[3]["words"]["messages"] = []
        self.check_report("unresolved tool receipt")

    def test_foreign_tool(self):
        self.day[3]["words"]["messages"][0] = dict(role="tool", tool_call_id="other", content="{}")
        self.check_report("unresolved tool receipt")

    def test_duplicates_and_cut(self):
        self.day.append(self.day[0])
        self.bus[3]["b"]["cut"] = True
        self.assertIn("unresolved voice", self.check_report("unresolved round"))

    def test_hidden_stays_hidden(self):
        self.day[0]["withheld"] = True
        self.bus[3]["b"]["private_read"] = True
        self.assertEqual(sum("Private" in row for row in report(self.bus, self.day, True)), 4)

    def test_missing_and_unmatched(self):
        self.bus[1]["b"]["text"] = "Different."
        self.check_report("unresolved voice alignment")
        self.bus.pop(0)
        self.check_report("expected exactly the six typed lines")

    def test_look_back_keeps_call_but_not_its_text(self):
        self.day[1]["words"]["text"] = "[nod] Private words. Here."
        call = self.day[1]["words"]["calls"].pop()
        facts = self.day[0]["facts"]
        for row in self.day[3:5]:
            row["facts"]["round"] = 3
        self.day[4]["words"]["text"] = ""
        def entry(what, **words):
            return dict(by="mind", what=what, facts=dict(facts, round=2), words=words)
        self.day.extend([entry("asked", messages=[dict(role="user", content=LOOK_BACK[0])]),
                         entry("answered", text="Private model output", calls=[call]),
                         entry("ended", sent="Private words. Here.")])
        out = self.check_report("R2 look back, unspoken words=3")
        self.assertIn("R2 called pace", out)
        self.assertIn("R3 received pace", out)
        self.assertIn("R1 voice words 1-3", out)
        self.assertNotIn("unresolved voice alignment", out)
        self.day[-3]["words"]["messages"][0]["content"] += " changed"
        out = self.check_report("unresolved voice alignment")
        self.assertIn("R3 received pace", out)
        self.assertNotIn("R1 voice words 1-3", out)

    def test_endings_never_guess(self):
        row = dict(by="mind", what="ended", facts=self.day[0]["facts"], words=dict(sent="Different"))
        self.day.append(row)
        self.check_report("sent differs or ambiguous")
        row["words"]["sent"] = "Private words. Here."
        self.check_report("sent matches voice")
        self.day.append(row)
        self.check_report("sent differs or ambiguous")
        row["withheld"] = True
        self.check_report("unresolved ending or withheld")

    def test_look_back_requires_the_internal_prompt(self):
        self.day[0]["words"]["messages"] = [dict(role="user", content=LOOK_BACK[0])]
        self.day[3]["words"]["messages"].append(dict(role="assistant", content=LOOK_BACK[1]))
        self.assertNotIn("unspoken words", self.check_report("R1 voice words 1-2"))
        self.day[3]["words"]["messages"][-1]["role"] = "user"
        self.check_report("R2 look back, unspoken words=1")

    def test_gzip_and_private_output(self):
        with tempfile.TemporaryDirectory() as folder:
            for name, rows in [("bus", self.bus), ("day.1", self.day)]:
                with gzip.open(Path(folder, name + ".jsonl.gz"), "wt") as f:
                    for row in rows:
                        print(json.dumps(row), file=f)
            cmd = [sys.executable, "-IB", str(Path(__file__).with_name("setting_six.py")),
                   "--bus", folder, "--day", folder]
            self.assertEqual(subprocess.check_output(cmd, text=True).count("R2 received"), 6)
            refused = subprocess.run(cmd + ["--local"], capture_output=True)
            self.assertEqual(refused.returncode, 2)
            self.assertFalse(refused.stdout)

    def test_nearby_and_linked_are_distinct(self):
        nearby = dict(line="bystander-secret", final=True, words="Private speech.")
        self.bus.append(dict(t="hearing/line", b=nearby))

        def decision(key, *also, **opts):
            self.bus.append(dict(t="mind/decision", b=dict(cause="line", cause_id=key,
                                                           also=also, **opts)))

        decision("typed-secret-0")
        decision("typed-secret-1", "bystander-secret")
        decision("bystander-secret", "typed-secret-2")
        decision("typed-secret-3", "unknown")
        decision("typed-secret-4", "typed-secret-5")
        out = self.check_report("other final lines with words in recording=1")
        self.assertEqual(out.count("decision covers this line only"), 1)
        self.assertEqual(out.count("other with words=1"), 2)
        self.assertEqual(out.count("other unresolved=1"), 1)
        self.assertEqual(out.count("other typed=1"), 2)
        nearby["withheld"] = True
        decision("typed-secret-0")
        out = self.check_report("other final lines with words in recording=0")
        self.assertNotIn("other with words=1", out)
        self.assertIn("unresolved decision", out)

    def test_first_and_last_publication(self):
        for i in range(6):
            item = dict(id=f"secret-decision-{i}", cause="line", cause_id=f"typed-secret-{i}")
            self.bus.append(dict(t="mind/decision", b=item))
            self.bus.append(dict(t="mind/decision", b=dict(item, over="whole")))
        out = self.check_report("line decisions=6 linked typed lines=6")
        self.assertEqual(out.count("decision covers this line only"), 6)
        self.bus[-1]["b"]["also"] = ["unknown"]
        self.bus[-3]["b"]["id"] = "another-secret-id"
        self.bus[-5]["b"]["withheld"] = True
        out = self.check_report("2 distinct decisions")
        self.assertEqual(out.count("withheld or conflicting links"), 2)
        self.assertEqual(out.count("decision covers this line only"), 3)

    def test_day_coverage(self):
        self.day = [r for r in self.day if r["what"] != "answered"]
        out = self.check_report("day line round records=12 linked typed lines=6")
        self.assertEqual(out.count("asked=2 answered=0"), 6)
        self.day.clear()
        out = self.check_report("day line round records=0 linked typed lines=0")
        self.assertEqual(out.count("no linked rounds"), 6)

    def test_matching_day_file_selection(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self.assertEqual(day_files([root]), [])
            folder = root / "Record"
            folder.mkdir()
            (root / "bus.jsonl").touch()
            files = [folder / "day.1.jsonl.gz", folder / "day.jsonl"]
            for path in files:
                path.touch()
            self.assertEqual(day_files([root, folder, *files]), sorted(files))

    def test_no_call(self):
        self.day[1]["words"].update(text="Private words. Here.", calls=[])
        del self.day[2:5]
        self.check_report("setting-01 pace\n  unresolved decision: no linked record\n  R1 voice words 1-3\n  no setting call\nsetting-02")


if __name__ == "__main__":
    unittest.main()
