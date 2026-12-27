"""python3 -B -I what_else_test.py: a made night with a cause hidden in it, and one with none."""
import base64, contextlib, importlib.util, io, json, os, random, tempfile

here = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("what_else", os.path.join(here, "what_else.py"))
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)


def night(cause, recorded=False):
    r, rows = random.Random(4), []
    begins = sorted(5_000 + r.uniform(0, 300) for _ in range(10))
    for s in range(10_000):
        rows.append((s, "ears/level", {"level_db": -50 + r.gauss(0, 1) + (6 if cause and 4_990 < s < 5_310 else 0)}))
        rows.append((s + 0.3, "hearing/line", {"words": f"a secret {s}", "n": s}))
    charging = False
    for at in sorted([r.uniform(0, 10_000) for _ in range(60)] + ([b - 0.4 for b in begins] if cause else [])):
        charging = not charging
        rows.append((at, "robot/power", {"charging": charging}))
    head = lambda mask, at=None: {"sources": [{"source": "head", "active_mask": mask, "observed_us": at and round(at * 1e6)}]}
    rows += [(0, "controls/touch_state", head(0))]
    for b in begins:
        rows += [(b + 0.02, "controls/touch_state", head(3, b)), (b + 0.12, "controls/touch_state", head(0, b + 0.046))]
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as out:
            for at, topic, body in sorted(rows, key=lambda x: x[0]):
                unix_ms = round((1.79e9 + at) * 1000)
                if recorded:  # as `pai-bus record` writes it
                    payload = base64.b64encode(json.dumps(body).encode()).decode()
                    row = {"header": {"topic": topic, "at_us": round(at * 1e6), "at_unix_ms": unix_ms}, "payload_b64": payload}
                    if at == 0:  # a kept value, said hours before
                        out.write(json.dumps({**row, "header": {**row["header"], "topic": "setup/place", "at_unix_ms": unix_ms - 40_000_000}}) + "\n")
                    out.write(json.dumps(row) + "\n")
                else:
                    out.write(json.dumps({"t": topic, "at": unix_ms, "b": body}) + "\n")
        said = io.StringIO()
        with contextlib.redirect_stdout(said):
            tool.main([folder], 1.5)
    return said.getvalue()


found, none = night(True), night(False)
assert night(True, recorded=True) == found, "read another way it says something else"
first = found.split("**A field changed**")[1].split("|---|---:|---:|---:|\n")[1].splitlines()[0]
assert "`robot/power` .charging | 10 |" in first, first
assert "`ears/level` .level_db" in found.split("**The minutes")[1], found
assert "10 touches" in found and "0: 3, 46: 0" in found, found
assert ".charging | 10" not in none and "level_db" not in none.split("**The minutes")[1], none
assert "secret" not in found + none
print("ok")
