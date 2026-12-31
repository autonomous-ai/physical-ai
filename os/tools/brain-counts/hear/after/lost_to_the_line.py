#!/usr/bin/env python3
"""lost_to_the_line.py [-v] RUN… : of the calls a played list lost, how many fell into seconds in which the lamp had no connection to speech recognition? That is no hearing of the ear's, and no reader's.

RUN: a list's folder with cases and journal. Lost: as strict_calls.py beside this file has it. In a gap: from 2 s before the call to 15 s behind its end (WITHIN=8 for less) `pai-hear` wrote "no connection" (in time, or for a whole line).
Printed: calls, lost, and how many of each fell into a gap; -v names the cases. No word of anybody's."""
import sys, os, re, gzip, json, subprocess, time
HERE = os.path.dirname(os.path.abspath(__file__))
W = int(os.environ.get("WITHIN", 15))  # the ear says so only once it has waited in vain, up to some 10 s
def opened(p): return gzip.open(p + ".gz", "rt", errors="replace") if os.path.exists(p + ".gz") else open(p, errors="replace")
def at(line, year):  # "Dec 31 06:32:04.64 …", the lamp's own clock, the same zone as here
    m = re.match(r"(\w{3} +\d+ \d\d:\d\d:\d\d)", line); return time.mktime(time.strptime(f"{year} {m[1]}", "%Y %b %d %H:%M:%S")) * 1000 if m else None
def main(argv):
    v = "-v" in argv; tot = [0] * 4; print("| list | calls | lost | calls in a gap | **lost in a gap** |\n|---|---:|---:|---:|---:|")
    for r in [os.path.abspath(a) for a in argv if a != "-v"]:
        name = os.path.basename(r.rstrip("/")); C = [json.loads(l) for l in opened(r + "/cases.jsonl")]; J = next((f"{r}/{f}" for f in ("journal.txt", "journal-live.txt") if os.path.exists(f"{r}/{f}") or os.path.exists(f"{r}/{f}.gz")), None)
        if not J: print(f"| {name} | no journal | | | |"); continue
        first = next(s["from"] for c in C for s in c["said"] if s.get("from")); year = time.localtime(first / 1000).tm_year; bad, seen = [], []
        for l in opened(J):
            t = at(l, year)
            if t is None: continue
            seen.append(t)
            if "pai-hear" in l and "no connection" in l: bad.append(t)
        if not seen or min(seen) > first + 60000 or max(seen) < max(s.get("to") or 0 for c in C for s in c["said"]): print(f"| {name} | the journal doesn't cover it | | | |"); continue
        out = subprocess.run([sys.executable, "-B", HERE + "/strict_calls.py", r], capture_output=True, text=True, cwd=HERE); assert not out.returncode and "{" in out.stdout, f"{name}: strict_calls.py failed: {out.stderr[-300:]}"; out = out.stdout; n = int((re.search(r"'calls': (\d+)", out) or [0, 0])[1]); assert n or "{}" in out, f"{name}: no call found"; lost = set(re.findall(r"^\s+(\S+) \S+ (?:not taken|only another line)", out, re.M))
        gap = {c["id"] for c in C if any(s.get("from") and any(s["from"] - 2000 <= b <= (s.get("to") or s["from"]) + W * 1000 for b in bad) for s in c["said"][:1])}
        row = [n, len(lost), len(gap), len(lost & gap)]; tot = [a + b for a, b in zip(tot, row)]; print(f"| {name} | {' | '.join(map(str, row))} |" + (f" {sorted(lost & gap)}" if v else ""))
    print(f"| all | {' | '.join(map(str, tot))} |")
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) > 1 else sys.exit(__doc__)
