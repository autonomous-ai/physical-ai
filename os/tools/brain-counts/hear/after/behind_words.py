"""Lines in which "Hey Lamp" is written behind other words: were they taken? Played lists alone (cases.jsonl). behind_words.py RUN ... [-v]"""
import sys, os, json, gzip, re, collections
RX = re.compile(r"\b(hey|hi|hello)\W+lamp\b", re.I); SND = r"(um|uh|oh|ah|okay|ok|hey|hi|hello)"
def op(p): return gzip.open(p + ".gz", "rt") if os.path.exists(p + ".gz") else open(p)
R = []
for run in [a for a in sys.argv[1:] if a != "-v"]:
    try: C = [json.loads(l) for l in op(run + "/cases.jsonl")]
    except Exception: continue
    for c in C:
        W, V, A = {}, {}, set(); first = {}
        for e in c.get("events", []):
            b = e["b"] or {}
            if e["t"] == "hearing/line" and b.get("words"): W[b["line"]] = b["words"]; first.setdefault(b["line"], e["at"])
            if e["t"] == "call/verdict" and b.get("settled"): V[b["line"]] = b["called"]
            if e["t"] == "mind/decision" and (b.get("said") or b.get("acts")): A.add(b.get("cause_id"))
        for l, w in W.items():
            m = RX.search(w)
            if not m or l not in V: continue
            before = re.sub(r"\W+", " ", w[:m.start()]).strip()
            if not before or re.fullmatch(rf"({SND} ?)+", before, re.I): kind = "at the start"
            else: kind = "behind other words"
            say = [s["words"] for s in c.get("said", []) if s["from"] - 3000 < first[l] < s["to"] + 3000]; played = bool(say) and any(before.lower().split()[0] in re.sub(r"\W+", " ", x.lower()).split()[:3] and not re.match(r"\W*(hey|hi|hello)?\W*lamp", x, re.I) for x in say) if before else False
            R.append((os.path.basename(run), c["id"], kind, "really said" if played else "nobody said them", bool(V[l].get("open")), V[l].get("why"), l in A, w[:90], say[-1][:60] if say else ""))
for k in ("at the start", "behind other words"):
    X = [r for r in R if r[2] == k]; print(k, len(X), "taken", sum(r[4] for r in X), "answered", sum(r[6] for r in X), dict(collections.Counter(r[5] for r in X)))
    if k != "at the start": [print("    ", h, len(Y), "taken", sum(r[4] for r in Y)) for h in ("really said", "nobody said them") for Y in [[r for r in X if r[3] == h]]]
if "-v" in sys.argv: [print("  ", r) for r in R if r[2] != "at the start" and not r[4]]
