"""From when a line of a sleeping lamp is opened to its first words, and to its end: first_words.py RUN..."""
import sys, json, base64, gzip, os
from datetime import datetime
def op(p): return gzip.open(p + ".gz", "rt") if os.path.exists(p + ".gz") else open(p)
def rows(p):
    for l in op(p):
        try: r = json.loads(l); yield r["header"]["at_unix_ms"], json.loads(base64.b64decode(r["payload_b64"]))
        except Exception: pass
for run in sys.argv[1:]:
    A = []; L = {}; on = None
    for t, b in rows(run + "/lamp/gate_senses.jsonl"):
        n = b.get("open") and b.get("why") == "like_its_name"
        if n and on is None: on = t
        if not n and on is not None: A.append((on, t)); on = None
    for t, b in rows(run + "/lamp/hearing_line.jsonl"):
        o = L.setdefault(b["line"], [t, None, None, b.get("sound", {})]); o[1] = o[1] or (b.get("words") and t)
        if b.get("final") and not o[2]: o[2] = t; o[3] = b.get("sound") or {}
    print(run)
    for l, (t, w, z, s) in L.items():
        if any(a - 300 < t < e + 200 for a, e in A): print("  ", datetime.fromtimestamp(t / 1000).strftime("%T"), l[-3:], "first words after", round((w - t) / 1000, 2) if w else None, "| over after", round((z - t) / 1000, 2) if z else None, s.get("for_ms"), s.get("heard_by"))
