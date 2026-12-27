"""At each pause of a real person: was the last thing they said a filler, and did they go on? AMI Meeting Corpus (CC BY 4.0), written by hand.
python3 pauses.py ANN_DIR OUT.json"""
import collections, glob, json, os, random, re, sys
import xml.etree.ElementTree as X
FILL = {"um", "uh", "er", "erm", "uhm", "mm", "hmm", "hm", "eh", "ah"}; ONLY = {"um", "uh", "er", "erm", "uhm"}
meet = collections.defaultdict(dict)
for f in glob.glob(os.path.join(sys.argv[1], "words", "*.words.xml")):
    m, who = os.path.basename(f).split(".")[:2]; W = []
    for w in X.parse(f).getroot():
        if not w.tag.endswith("w") or w.tag.endswith("vocalsound"): continue
        t = (w.text or "").strip()
        if w.get("punc") == "true":
            if W: W[-1][3] = t
            continue
        if not t or not w.get("starttime") or not w.get("endtime") or w.get("trunc") == "true": continue
        W.append([float(w.get("starttime")), float(w.get("endtime")), t, ""])
    meet[m][who] = W
P = []
for m, S in meet.items():
    for who, W in S.items():
        others = sorted(x[0] for o, V in S.items() if o != who for x in V); import bisect
        begin = 0
        for i, w in enumerate(W):
            nxt = W[i + 1][0] if i + 1 < len(W) else 1e9; gap = nxt - w[1]
            if gap < .5: continue
            line = W[begin:i + 1]
            j = bisect.bisect_left(others, w[1]); other = others[j] if j < len(others) else 1e9
            busy = any(a <= w[1] for a in others[max(0, j - 1):j] if w[1] - a < .4)
            goes = nxt <= other and gap <= 3
            if len([x for x in line if x[2].lower() not in FILL]) >= 3 and not busy and (goes or other - w[1] < 3 or gap > 3):
                P.append(dict(m=m, who=who, gap=round(gap, 2), goes=goes, filler=w[2].lower() in ONLY, words=len(line), mark=next((x[3] for x in reversed(line) if x[2].lower() not in FILL), ""),
                              text=" ".join(x[2] + (x[3] if x[3] in ".,?!" else "") for x in line)))
            if not goes: begin = i + 1
print(len(meet), "meetings,", len({(p['m'], p['who']) for p in P}), "voices,", len(P), "pauses of 0.5 s or more after three words or more")
for goes in (True, False):
    L = [p for p in P if p["goes"] == goes]; F = [p for p in L if p["filler"]]
    print("goes on" if goes else "is done", len(L), "| last sound a filler", len(F), f"= {100 * len(F) / len(L):.1f} %")
A = [p for p in P if p["filler"]]; print("a pause that ends on a filler:", len(A), "| goes on", sum(p["goes"] for p in A), f"= {100 * sum(p['goes'] for p in A) / len(A):.0f} %, all pauses {100 * sum(p['goes'] for p in P) / len(P):.0f} %")
for lo, hi in ((.5, 1), (1, 2), (2, 3)): 
    L = [p for p in P if p["goes"] and lo <= p["gap"] < hi]; print(f"goes on after {lo}-{hi} s:", len(L), "| filler last", sum(p["filler"] for p in L), f"= {100 * sum(p['filler'] for p in L) / len(L):.1f} %")
print("short lines (3-15 words): goes on", sum(p['goes'] for p in P if p['words'] <= 15), "filler", sum(p['goes'] and p['filler'] for p in P if p['words'] <= 15), "| done", sum(not p['goes'] for p in P if p['words'] <= 15), "filler", sum((not p['goes']) and p['filler'] for p in P if p['words'] <= 15))
json.dump(P, open(sys.argv[2], "w"))
