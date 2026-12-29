"""Self-check of the ask plays' seed plan: 1-80 as counted on 4-m, then quiet."""
import runpy, tempfile
from collections import Counter
from pathlib import Path

ask = runpy.run_path(str(Path(__file__).with_name("play-ask.py")))
with tempfile.TemporaryDirectory() as d:
    got = Counter((c["topic"], c["kind"]) for c in (ask["scripts"](Path(d), s) for s in range(1, 161)))
for topic in ("tasks/request", "search/ask"):
    assert [got[topic, k] for k in ("talk", "dance", "quiet")] == [20, 20, 40], got
print("ok")
