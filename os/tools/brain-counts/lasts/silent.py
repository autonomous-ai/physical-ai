"""Who fell silent while it ran: for every topic of a day's record the longest time without a word, how that stands to its usual
pace, and how often its writer began anew (the topic's own number falls). Counts, times and topics' names; no word of anybody's.

usage: gzip -dc day.whole.jsonl.gz | python3 -I silent.py [HH:MM:SS HH:MM:SS]...   (each pair: a time to leave out)
"""
import re, sys, time, collections
HEAD = re.compile(rb'"(t|at|by|boot|seq)": ?("[^"]*"|\d+)')
def clock(ms): return time.strftime("%H:%M:%S", time.gmtime(ms / 1000 + 7 * 3600))
def secs(s): h, m, x = s.split(":"); return int(h) * 3600 + int(m) * 60 + int(x)
out = [(secs(a), secs(b)) for a, b in zip(sys.argv[1::2], sys.argv[2::2])]
def left_out(a, b):
    a, b = ((x / 1000 + 7 * 3600) % 86400 for x in (a, b))
    return any(a < q and b > p for p, q in out)
last_any = None; holes = []
T = {}
n = 0
for line in sys.stdin.buffer:
    n += 1
    f = dict(HEAD.findall(line[:400]))
    if b"t" not in f or b"at" not in f: continue
    at = int(f[b"at"].strip(b'"')); t = f[b"t"].strip(b'"').decode(); by = f.get(b"by", b"?").strip(b'"').decode()
    seq = f.get(b"seq"); seq = int(seq) if seq and seq.isdigit() else None
    if last_any and at - last_any > 5000: holes.append((last_any, at))
    last_any = max(last_any or 0, at)
    k = (t, by)
    s = T.setdefault(k, dict(n=0, first=at, last=None, gaps=[], seq=None, anew=[], hist=collections.Counter()))
    if s["last"] is not None:
        d = at - s["last"]
        if d >= 0:
            s["hist"][min(d // 100, 100000)] += 1
            if not left_out(s["last"], at):
                s["gaps"].append((d, s["last"])); 
                if len(s["gaps"]) > 400: s["gaps"] = sorted(s["gaps"], reverse=True)[:8]
    if seq is not None:
        if s["seq"] is not None and seq < s["seq"]: s["anew"].append(at)
        s["seq"] = seq
    s["last"] = at; s["n"] += 1
print(n, "rows; holes of the record itself over 5 s:", [(clock(a), clock(b)) for a, b in holes][:30])
def pct(h, q):
    tot = sum(h.values()); c = 0
    for k in sorted(h):
        c += h[k]
        if c >= q * tot: return k / 10
rows = []
for (t, by), s in T.items():
    if s["n"] < 200: continue
    p = pct(s["hist"], .999); g = sorted(s["gaps"], reverse=True)[:3]
    rows.append((by, t, s["n"], pct(s["hist"], .5), p, [(round(d / 1000, 1), clock(a)) for d, a in g], [clock(a) for a in s["anew"]], clock(s["last"])))
for r in sorted(rows): print(*r, sep=" | ")
