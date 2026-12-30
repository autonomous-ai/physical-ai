#!/usr/bin/env python3
"""A played list, call by call: was the lamp awake as the call began (`gate/senses.open`, the newest before it), and was the call taken (strict_calls.py; "taken late": cut out of a line that ran on)?

    awake_before.py [-v] RUN…      # numbers and the cases' own names; the strict count is run as it is, beside this file"""
import collections, gzip, json, os, re, subprocess, sys
HERE = os.path.dirname(os.path.abspath(__file__))
for r in [a for a in sys.argv[1:] if a != "-v"]:
    d = os.path.expanduser(r.rstrip("/")); p = next(d + x for x in ("/cases.jsonl", "/cases.jsonl.gz") if os.path.exists(d + x))
    C = [json.loads(l) for l in (gzip.open if p.endswith("gz") else open)(p, "rt", errors="replace")]
    out = subprocess.run([sys.executable, "-B", HERE + "/strict_calls.py", d], capture_output=True, text=True); late = set(re.findall(r"'([\w-]+)': \(", out.stderr)); out = out.stdout.splitlines()
    how = {l.split()[0]: "not taken" if " not taken " in l else "only another line" if " only another line " in l else "taken" for l in out[1:] if l.strip()}
    counted = int((re.search(r"'calls': (\d+)", out[0]) or [0, 0])[1]) if out else 0
    if counted < sum(any(s.get("from") and re.search(r"\blamp\b", s["words"], re.I) for s in c["said"]) for c in C): print(os.path.basename(d), f"left out: the strict count knows {counted} of its calls, as the others have no question in them (its name alone, asleep)"); continue
    S = sorted((e["at"], bool(e["b"].get("open"))) for c in C for e in c["events"] if e["t"] == "gate/senses"); T = collections.Counter(); rows = []
    for c in C:
        q = next((s for s in c["said"] if s.get("from") and re.search(r"\blamp\b", s["words"], re.I)), None)
        if not q: continue
        b = [x for x in S if x[0] <= q["from"]][-1:]; age = (q["from"] - b[0][0]) / 1000 if b else None
        st = "not known" if not b or age > 5 else "awake" if b[0][1] else "asleep"; k = "taken late" if c["id"] in late else how.get(c["id"], "taken")
        T[(st, "taken" if k.startswith("taken") else "lost")] += 1; rows.append((c["id"], st, None if age is None else round(age, 1), k))
    print(os.path.basename(d), len(rows), "calls |", " · ".join(f"{s}: {T[(s, 'taken')]} of {T[(s, 'taken')] + T[(s, 'lost')]} taken" for s in ("awake", "asleep", "not known") if T[(s, "taken")] + T[(s, "lost")]))
    if "-v" in sys.argv: [print("    ", *x) for x in rows]
