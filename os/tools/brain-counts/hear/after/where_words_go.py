#!/usr/bin/env python3
"""Lines with 1.9 s of speech and more that end without a word: what became of each? Numbers alone.

    where_words_go.py [--from HH:MM] [--to HH:MM] [--hours] OURS.json LINE [JOURNAL of pai-hear]      # the journal's whole-line readings carry no line, so they're matched by time"""
import argparse, bisect, collections, datetime, json, os, re, statistics as st, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from who_was_it_for import rows
g = argparse.ArgumentParser(); g.add_argument("--from", dest="a", default="00:00"); g.add_argument("--to", dest="z", default="24:00"); g.add_argument("--hours", action="store_true"); g.add_argument("rest", nargs="+")
G = g.parse_args(); sys.argv[1:] = G.rest; ZONE = datetime.timezone(datetime.timedelta(hours=7)); HOUR = collections.defaultdict(lambda: [0, 0])
OURS = json.load(open(sys.argv[1])); F = collections.defaultdict(list)
for h, b in rows(sys.argv[2]): F[b["line"]].append((h["at_unix_ms"] / 1e3, h["at_us"] / 1e6, b))
J, N = [], collections.defaultdict(list)
if len(sys.argv) > 3:
    for l in open(sys.argv[3], errors="replace"):
        m = re.match(r"(\d+\.\d+) .*?pai-hear: a whole line of ([\d.]+) s(.*)", l)
        if m: J.append((float(m[1]), "given up" if m[3].startswith(", given up") else "not read" if m[3].startswith(", not read") else "read"))
        for i in re.findall(r"[0-9a-f]{16}-line-\d+", l): N[i].append(re.sub(r"\d+", "N", l.split("pai-hear: ")[-1].split(": ", 1)[-1]).strip()[:60])
J.sort(); JT = [j[0] for j in J]
w = lambda b: len((b.get("words") or "").split())
K, X, all_, D, sec = collections.Counter(), collections.defaultdict(collections.Counter), 0, collections.defaultdict(list), [0, 0]
for l, m in F.items():
    f = [x for x in m if x[2].get("final")]
    if not f or OURS.get(l, "nobody") not in ("nobody", "beside"): continue
    b0, b = f[0][2], f[-1][2]; ms = (b.get("sound") or b0.get("sound") or {}).get("for_ms") or 0
    at = datetime.datetime.fromtimestamp(f[0][0], ZONE).strftime("%H:%M")
    if ms < 1900 or not G.a <= at < G.z: continue
    HOUR[at[:2]][0] += 1; HOUR[at[:2]][1] += not w(b)
    all_ += 1; sec[0] += ms / 1e3
    if w(b): continue
    sec[1] += ms / 1e3
    by = (b0.get("sound") or {}).get("heard_by"); piece = any(w(x[2]) for x in m if not x[2].get("final"))
    k = ("1 read, then emptied by the second reading" if w(b0) else "2 told: not known, reading failed" if b.get("words_unknown") or b0.get("words_unknown")
         else f"3 words in its pieces, none at its end, by {by}" if piece else f"4 never a word, by {by}")
    K[k] += 1; D[k].append((ms / 1e3, b.get("person_sure") or 0, (b.get("sound") or {}).get("over_room_db")))
    s, e = f[0][0] - (f[0][1] - b0["start_us"] / 1e6), f[-1][0] + 1.5; ks = {j[1] for j in J[bisect.bisect(JT, s):bisect.bisect(JT, e)]}
    X[k][("journal by id: " + N[l][0]) if N[l] else "whole reading tried: " + ("read" if "read" in ks else "given up" if "given up" in ks else "not read" if ks else "none")] += 1
print("lines with 1.9 s and more:", all_, "· without a word:", sum(K.values()), f"· seconds of speech {sec[1]:.0f} of {sec[0]:.0f}")
for k in sorted(K):
    d = D[k]; db = [x[2] for x in d if x[2] is not None]
    print(f"{K[k]:4}  {k} | speech middle {st.median(x[0] for x in d):.1f} s | person sure 90+: {sum(x[1] >= 90 for x in d)} | over the room {st.median(db) if db else None}")
    if J: print("        ", X[k].most_common(5))
if G.hours: print("by the hour, without a word of all:", " · ".join(f"{h}:00 {n} of {a} ({100 * n / a:.0f})" for h, (a, n) in sorted(HOUR.items())))
