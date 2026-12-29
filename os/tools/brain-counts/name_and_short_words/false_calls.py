"""Among people: lines taken for a call while they were still being said, and what became of them. Numbers alone, no word. false_calls.py DAY.bus.jsonl[.gz] [FROM HH:MM:SS] [TO HH:MM:SS]"""
import sys, re, datetime, collections, statistics as st, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from lines import messages
T = lambda a: datetime.datetime.fromtimestamp(a / 1000).strftime("%H:%M:%S"); L = {}; N = []; first = last = None; V = collections.defaultdict(list); shape = set()
for at, t, b in messages(sys.argv[1], ("hearing/line", "call/verdict", "name/heard")):
    first = first or at; last = at
    if t == "hearing/line":
        x = L.setdefault(b["line"], dict(at=at, w="", n=0, s=b.get("start_us") or 0)); x["n"] += 1
        if b.get("words"): x["w"] = b["words"]; x["all"] = x.get("all", "") + " " + b["words"]
        if b.get("final"): x["end"] = at
    elif t == "name/heard": N.append((at, b.get("score") or 0, b.get("hearing")))
    else: V[b["line"]].append((at, b["called"].get("open"), b["called"].get("why"), bool(b.get("settled")), b.get("stop_sound")))
F, G = (sys.argv[2:4] + ["00:00:00", "23:59:59"][len(sys.argv) - 2:])[:2] if len(sys.argv) < 4 else sys.argv[2:4]
h = (last - first) / 3.6e6; print("record", T(first), "to", T(last), f"{h:.2f} h, lines", len(L), "with a verdict", len(V)); C = collections.Counter(); R = []
for k, v in V.items():
    if k not in L or not F <= T(v[0][0]) <= G: continue
    x = L[k]; e = next((q for q in v if q[1]), None); s = next((q for q in v if q[3]), None)
    if not e: continue
    end = s[0] if s else None; kind = "never settled" if not s else "called" if s[1] else "taken back"; snd = max([q[1] for q in N if x["at"] - 2500 < q[0] < (end or v[-1][0]) + 200] or [0]); w = x.get("all", "")
    has = "hey lamp" if re.search(r"\bhey,? lamp\b", w, re.I) else "lamp" if re.search(r"\blamps?\b", w, re.I) else "like it" if re.search(r"\b(lamb|land|lan|lam|heyland)\b", w, re.I) else "no name" if w.strip() else "no word"
    early = not e[3]; C[("early" if early else "at the end", kind)] += 1; R.append((T(e[0]), kind, "early" if early else "end", e[2], round(snd, 2), has, round((end - e[0]) / 1000, 1) if end else None, s[2] if s else None, w.strip()[-0:][:0] or x["w"]))
for k, n in sorted(C.items()): print(k, n, f"{n / h:.1f} an hour")
for kind in ("taken back", "never settled", "called"):
    X = [r for r in R if r[1] == kind]; E = [r for r in X if r[2] == "early"]
    if X: print(kind, len(X), "early", len(E), "| why", dict(collections.Counter(r[3] for r in E)), "| words", dict(collections.Counter(r[5] for r in E)), "| sound 0.9+", sum(r[4] >= .9 for r in E), "| lasts, middle", st.median([r[6] for r in E if r[6] is not None] or [0]), "longest", max([r[6] or 0 for r in E] or [0]))
if "-v" in sys.argv:
    for r in R:
        print(*r, sep=" | ") if "words" in sys.argv else print(*r[:-1], sep=" | ")
