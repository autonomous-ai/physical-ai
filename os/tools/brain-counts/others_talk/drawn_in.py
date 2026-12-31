#!/usr/bin/env python3
"""Lines of others in our own played lists: taken for the lamp or let go, by what the lamp's last answer before them was an answer to.
No model; prints cases, numbers and seconds, never words.   python3 -I drawn_in.py RUN..."""
import bisect, collections, gzip, json, re, sys
T = collections.defaultdict(lambda: [0, 0]); A = collections.defaultdict(lambda: [0, 0]); seq = []
for run in sys.argv[1:]:
    cases = [json.loads(l) for l in gzip.open(run + "/cases.jsonl.gz", "rt")]
    said = sorted([dict(s, case=c["id"], kind=c["kind"], want=c["want"], i=i, call=bool(re.search(r"\blamps?\b", s["words"], re.I)), first=next((j for j, x in enumerate(c["said"]) if re.search(r"\blamp\b", x["words"], re.I)), None))
                   for c in cases for i, s in enumerate(c.get("said") or [])], key=lambda s: s["from"])
    ver, dec, spoke, lines = {}, {}, [], {}
    for l in gzip.open(run + "/bus.jsonl.gz", "rt"):
        if not re.search(r'"t": ?"(call/verdict|mind/decision|voice/line|hearing/line)"', l[:60]): continue
        m = json.loads(l); b = m["b"]
        if not isinstance(b, dict): continue
        t = m["t"]
        if t == "call/verdict" and b.get("line"): ver.setdefault(b["line"], []).append((m["at"], b))
        elif t == "mind/decision" and b.get("cause") == "line":
            for x in [b.get("cause_id")] + (b.get("also") or []): dec[x] = b
        elif t == "voice/line" and (b.get("text") or b.get("words")): spoke.append((m["at"], b))
        elif t == "hearing/line" and b.get("final") and b.get("start_us"): lines[b["line"]] = (m["at"], b)
    offs = sorted(at - b["at_us"] / 1000 for v in ver.values() for at, b in v if b.get("at_us")); off = offs[len(offs) // 2]
    talk = []
    for x, (at, b) in lines.items():
        v = ver.get(x, []); ends = [y[1]["ended_us"] for y in v if y[1].get("ended_us")]
        if not ends: continue
        s, e = b["start_us"] / 1000 + off, ends[-1] / 1000 + off
        over = [(min(e, p["to"]) - max(s, p["from"]), p) for p in said]
        over = [(o, p) for o, p in over if o > 400]
        if not over: continue
        has_call = any(p["call"] and p["i"] == p["first"] for _, p in over)
        p = max(over, key=lambda o: o[0])[1]
        why = [y[1].get("called", {}).get("why") for y in v if y[1].get("called", {}).get("open")]
        d = dec.get(x); ans = bool(d and (d.get("said") or d.get("acts")))
        talk.append((s, x, p, why[-1] if why else None, ans, has_call))
    talk.sort(key=lambda t: t[0]); last = None
    for s, x, p, why, ans, has_call in talk:
        called = has_call
        if not called and p["want"].startswith("let go") or not called and p["first"] is not None and p["i"] > p["first"] and "among" in run:
            ago = (s - last[0]) / 1000 if last else None
            k = "no answer in the minute before" if last is None or ago > 60 else "behind an answer to a call" if last[1] == "name" else "behind an answer to a line it only took"
            b = "" if last is None or ago > 60 else " · 0-10 s" if ago < 10 else " · 10-60 s"
            T[k + b][1] += 1; T[k + b][0] += bool(why or ans)
            A[p["kind"]][1] += 1; A[p["kind"]][0] += bool(why or ans)
            if why or ans: seq.append((run.split("/")[-1], p["case"], p["i"], k + b, why, "answered" if ans else "-"))
        if ans: last = (s, "name" if called or why == "name" else "taken")
for k, v in sorted(T.items()): print(f"{k:55} taken {v[0]:3} of {v[1]}")
print({k: tuple(v) for k, v in A.items()})
for s in seq[-45:]: print(*s)
