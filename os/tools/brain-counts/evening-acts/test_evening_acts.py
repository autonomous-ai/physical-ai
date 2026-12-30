import base64
from contextlib import redirect_stdout
import gzip
import io
import json
from pathlib import Path
import runpy
import tempfile
import unittest

lib = runpy.run_path(str(Path(__file__).with_name("evening_acts.py")))
Q, P = lib["Q"], lib["P"]


def ask(t=10, key="private", kind="body", **more):
    return t, Q, {"id": key, "from": "talk", "at_us": t * 1000,
                  "action": {"kind": kind, "what": "private"}, **more}


def progress(t, status, key="private", **more):
    return t, P, dict(id=key, status=status, at_us=t * 1000, **more)


def trace(*events):
    return lib["analyze"](sorted(events, key=lambda r: r[0]), 10, 50)


class Evening(unittest.TestCase):
    def test_retry_wait_and_finish_over_boundary(self):
        table, _, _, rows = trace(ask(), ask(12), progress(13, "waits"), progress(14, "waits"),
                                  progress(20, "started"), progress(55, "done"))
        c = table["talk", "body"]
        self.assertEqual([c[k] for k in ("ids", "retries", "waited", "started", "done", "after-window")], [1]*6)
        self.assertEqual(rows[0][-1], "-")

    def test_instant_and_stopped_without_a_start(self):
        table, _, _, _ = trace(ask(), progress(12, "done"), ask(14, "b"), progress(17, "stopped", "b", began=False))
        c = table["talk", "body"]
        self.assertEqual((c["done"], c["stopped"], c["never-began"], c["flagged"]), (1, 1, 1, 0))

    def test_multiple_and_lost(self):
        table, _, _, _ = trace(ask(), progress(12, "done"), progress(12, "done"), ask(14, "b"),
                                progress(18, "started", "b"), progress(21, "failed", "another"))
        c = table["talk", "body"]
        self.assertEqual((c["multiple"], c["done"], c["unresolved"]), (1, 0, 1))

    def test_controls_and_unasked(self):
        table, excluded, other, _ = trace(ask(kind="stop"), ask(12, "b", "light", cause="feeling"),
                                          progress(15, "done", "voice"), ask(50, "after"),
                                          ask(3, "earlier"), ask(24, "earlier"))
        self.assertEqual((table, dict(excluded), other), ({}, {"stop": 1, "feeling-light": 1}, 1))

    def test_uncertain_and_wrong_order(self):
        table, _, _, rows = trace(ask(), progress(22, "started"), progress(20, "failed", why="uncertain", began=False))
        self.assertEqual(table["talk", "body"]["uncertain"], 1)
        self.assertIn("progress-after-end", rows[0][-1])
        self.assertIn("started-and-not-begun", rows[0][-1])

    def test_anon_outputs(self):
        out = io.StringIO()
        with redirect_stdout(out):
            lib["report"]([ask(), progress(19, "failed", why="private"), ask(20, "private2")], {}, 10, 50, True)
        self.assertNotIn("private", out.getvalue())
        self.assertIn("exactly one end 1 of 2", out.getvalue())

    def test_flat_string_body(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp, "bus.jsonl")
            rows = [ask(), progress(12, "done")]
            path.write_text("".join(json.dumps(dict(t=t, at=at, b=json.dumps(b)))+"\n"
                                    for at, t, b in rows))
            got, issues = lib["load"]([path], 100)
            self.assertEqual(got, rows)
            self.assertNotIn("unreadable rows", issues)

    def test_packed_and_flat(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)
            t, topic, body = ask()
            (path / "bus.jsonl").write_text(json.dumps(dict(at=t, t=topic, b=body))+"\n")
            t, topic, body = progress(20, "done")
            with gzip.open(path / "progress.jsonl", "wt") as out:
                print(json.dumps(dict(topic=topic, declaration={})), file=out)
                for seq in [1, 1, 3]:
                    h = dict(at_unix_ms=t, topic=topic, source="test", boot=1, seq=seq)
                    print(json.dumps(dict(header=h, payload_b64=base64.b64encode(json.dumps(body).encode()).decode())), file=out)
            rows, issues = lib["load"]([path], 100)
            self.assertEqual((len(rows), issues["repeated capture"]), (3, 1))
            self.assertEqual(issues["act/progress sequence holes"], 1)
            self.assertEqual(trace(*rows)[0]["talk", "body"]["multiple"], 1)

    def test_id_conflict(self):
        _, _, _, rows = trace(ask(), ask(11, kind="light"), progress(12, "done"))
        self.assertIn("request-conflict", rows[0][-1])


if __name__ == "__main__":
    unittest.main()
