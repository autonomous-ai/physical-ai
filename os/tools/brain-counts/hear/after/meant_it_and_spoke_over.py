#!/usr/bin/env python3
"""Voices that began while an answer of the lamp's was sounding: which meant the lamp, when was that known, and what had the line before been? Numbers alone.

    meant_it_and_spoke_over.py [-v] MARKS.json OURS.json LINE VERDICT PLAYED VOICE_LINE STOP_HEARD"""
import bisect, collections, json, os, statistics as st, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from who_was_it_for import rows
v = "-v" in sys.argv; a = [x for x in sys.argv if x != "-v"]
M, OURS = json.load(open(a[1])), json.load(open(a[2])); L, F = {}, collections.defaultdict(list)
for h, b in rows(a[3]):
    F[b["line"]].append((h["at_us"] / 1e6, b))
    if b.get("final"): L[b["line"]] = b
V = collections.defaultdict(list)
for h, b in rows(a[4]):
    if b.get("line"): V[b["line"]].append((h["at_us"] / 1e6, bool((b.get("called") or {}).get("open")), b.get("settled"), b.get("said_to"), (b.get("called") or {}).get("why")))
reply = {b.get("ask") for h, b in rows(a[6]) if b.get("source") == "reply"}
bits = {}
for h, b in rows(a[5]):
    if (b.get("level") or 0) > .001 and b.get("of") in reply:
        t = h["at_us"] / 1e6; q = bits.setdefault(b["of"], [])
        if q and t - q[-1][1] < .3: q[-1][1] = t
        else: q.append([t, t])
on = sorted((x, y, of) for of, q in bits.items() for x, y in q); X = [o[0] for o in on]
stops = sorted(h["at_us"] / 1e6 for h, b in rows(a[7]))
order = sorted(L.values(), key=lambda b: b["start_us"]); S = [b["start_us"] / 1e6 for b in order]
C, B = collections.Counter(), collections.Counter(); K = []
for i, b in enumerate(order):
    s, l = S[i], b["line"]; j = bisect.bisect(X, s) - 1
    if j < 0 or on[j][1] < s or OURS.get(l, "nobody") != "nobody": continue
    # settled for the lamp?
    last = [x for x in V[l] if x[2]]; open_ = bool(last and last[-1][1]); m = M.get(l, [None])[0]
    side = "the lamp took it" if open_ else "for others" if last and last[-1][3] in ("person", "radio", "phone") else "nobody's or not known"
    C[side] += 1; pp = order[i - 1] if i else None; pz = [x for x in V[pp['line']] if x[2]] if pp else []
    B[(side, 'after others' if pz and not pz[-1][1] and pz[-1][3] in ('person', 'radio', 'phone') else 'after one of nobody known' if pz and not pz[-1][1] else 'after one for the lamp')] += 1
    if m and m not in "SO": C["marked as for it"] += 1
    if not (open_ or (m and m not in "SO")): continue
    first = min([t for t, o, *_ in V[l] if o] or [0]); of = on[j][2]; q = bits[of]
    p = order[i - 1] if i else None; pv = [x for x in V[p["line"]] if x[2]] if p else []
    stop = [t for t in stops if s - .2 <= t <= s + 6]
    near = [order[k] for k in range(max(0, i - 12), i) if s - S[k] < 30]; oth = sum(1 for k in near if (lambda z: z and not z[-1][1] and z[-1][3] == "person")([x for x in V[k["line"]] if x[2]]))
    end = max(y for x, y in q if x <= s); K.append((first - s if first else None, end - s))
    print(f"  {'taken' if open_ else 'let go'} mark {m} | known for it after {first - s:.1f} s" if first else f"  {'taken' if open_ else 'let go'} mark {m} | never known", f"| by {[x[4] for x in V[l] if x[1]][:1]} | words {len((b.get('words') or '').split())} | line before: {pv[-1][1:4:2] if pv else None}, {s - S[i-1]:.0f} s earlier | lines to a person in 30 s before: {oth} | the lamp fell silent {end - s:.1f} s in | stop heard {[round(t - s, 1) for t in stop][:2]} | line lasted {sum(1 for _ in [0]) and round(F[l][-1][0] - s, 1)}")
print(dict(C), "| line before was somebody else's talk, by its verdict:", dict(B))
k = [x for x, _ in K if x]
if k: print("known for it after, middle", round(st.median(k), 1), "all", sorted(round(x, 1) for x in k), "over 2 s", sum(x > 2 for x in k))
