"""Synthetic conversations only, on the product's memory schema."""

import contextlib
import datetime as dt
import json
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from zoneinfo import ZoneInfo

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from day import read, render

DAY = "2026-12-25"
ZONE = ZoneInfo("Asia/Ho_Chi_Minh")
AT = int(dt.datetime(2026, 12, 25, 0, 5, tzinfo=ZONE).timestamp() * 1000)


def event(kind, what, *quotes):
    return {"kind": kind, "what": what, "cites": [{"id": i, "quote": q} for i, q in quotes]}


class Day(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.home = Path(tmp.name)
        self.path = self.home / "copy.db"
        with contextlib.closing(sqlite3.connect(self.path)) as db:
            db.executescript((HERE / "../../crates/memory/src/days.sql").read_text())

            def add(rid, heard, said="", who="everyone", active=1, at=AT, day=DAY, kept="", cat=None):
                db.execute(
                    """INSERT INTO entries(rid,person,id,kind,at_unix_ms,day,heard,said,text,category,used_unix_ms,active)
                   VALUES (?,?,?,?,?,?,?,?,?,?,?,?)""",
                    (
                        rid,
                        who,
                        rid,
                        "kept" if kept else "exchange",
                        at,
                        day,
                        heard,
                        said,
                        kept,
                        cat,
                        at,
                        active,
                    ),
                )

            add(1, "I'm Dora.", "Hello.")
            add(2, "I'm Sami.", at=AT + 60000)
            add(3, "Remember the blue gate.", "I'll send the map.", at=AT + 120000)
            add(4, "Keep the blue gate in mind.", at=AT + 180000)
            add(5, "", kept="the blue gate", day="2026-12-24", at=AT - 86400000)
            db.execute("INSERT INTO said_again VALUES (5,?,4)", (AT + 180000,))
            add(6, "inactive", active=0)
            add(7, "forgotten")
            db.execute("INSERT INTO speakers VALUES (7,'p-test')")
            db.execute("INSERT INTO nightly_forgets VALUES ('p-test',?,?)", (DAY, AT))
            add(8, "not an exchange", cat="agent_task")
            add(9, "rule", who="r-everyone")
            add(10, "other", who="p-second")
            db.execute("INSERT INTO speakers VALUES (3,'p-first')")
            add(11, "", kept="from an app")
            db.execute("INSERT INTO app_facts VALUES (11,'app',?)", (DAY,))
            add(12, "", kept="an active item")
            db.commit()
        self.rows = read(self.path, DAY, ZONE)
        self.items = [
            event("promise", "I promised to send a map.", (3, "I'll send the map.")),
            event("visit", "Dora came by.", (1, "I'm Dora.")),
            event("visit", "Sami came by.", (2, "I'm Sami.")),
            event("keep", "I was asked to remember the blue gate.", (3, "blue gate"), (4, "blue gate")),
        ]

    def test_one_day_only(self):
        self.assertEqual(list(self.rows), [1, 10, 12, 2, 3, 4])
        self.assertNotIn("speaker", self.rows[1])
        self.assertTrue(self.rows[4]["kept_again"])
        self.assertNotIn("p-first", json.dumps(self.rows))
        self.assertRaises(ValueError, read, self.path, DAY, ZoneInfo("UTC"))
        self.path.with_name("copy.db-wal").touch()
        self.assertRaises(ValueError, read, self.path, DAY, ZONE)

    def test_evidence(self):
        for bad in (
            event("visit", "wrong side", (1, "Hello.")),
            event("keep", "missing", (6, "inactive")),
            event("promise", "no evidence"),
            event("promise", "wrong side", (3, "gate")),
            event("keep", "combined", (3, "blue"), (10, "other")),
            event("keep", "x\ny", (4, "blue")),
        ):
            self.assertRaises((ValueError, KeyError), render, DAY, self.rows, [bad])
        self.assertRaises(ValueError, render, DAY, self.rows, self.items * 2)
        again = event("visit", "DORA    came by.", (1, "Dora"))
        self.assertRaises(ValueError, render, DAY, self.rows, [*self.items, again])

    def test_no_private_words_in_diagnostics(self):
        selection = self.home / "review.json"
        selection.write_text(json.dumps([event("visit", "Dora came by.", (1, "Private example"))]))
        out = self.home / "fresh"
        cli = [sys.executable, "-BI", HERE / "day.py", self.path, DAY, ZONE.key, out, "--review", selection]
        result = subprocess.run(cli, check=False, capture_output=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(out.exists())
        for word in (b"Dora", b"Private example"):
            self.assertNotIn(word, result.stdout + result.stderr)

    def test_from_copy(self):
        before = self.path.read_bytes()
        out = self.home / "review"
        cli = [sys.executable, "-BI", str(HERE / "day.py"), str(self.path), DAY, ZONE.key]
        result = subprocess.run(cli + [out], capture_output=True, check=True)
        self.assertNotIn(b"Dora", result.stdout)
        self.assertEqual(out.stat().st_mode & 0o777, 0o700)
        self.assertEqual((out / "records.jsonl").stat().st_mode & 0o777, 0o600)
        selection = out / "items.json"
        selection.write_text(json.dumps(self.items))
        output = self.home / "result"
        result = subprocess.run(cli + [output, "--review", selection], capture_output=True, check=True)
        self.assertEqual(result.stdout, b"visit=2 keep=1 promise=1\n")
        page = (output / (DAY + ".md")).read_text()
        self.assertIn("- 00:05 Dora", page)
        self.assertEqual(page.count("blue gate"), 1)
        self.assertIn("- 00:07 I promised", page)
        self.assertEqual(self.path.read_bytes(), before)
        self.assertNotEqual(subprocess.run(cli + [output], check=False, capture_output=True).returncode, 0)


if __name__ == "__main__":
    unittest.main()
