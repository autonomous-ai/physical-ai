"""How often does the quick, or the better, reading at a stop sound have a stop word that nobody said? invented.py RUN...  By the played lines; the lamp's own words are looked up in voice/line."""
import sys, os, json, re, statistics as st, collections
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from onset import op, there, rows, C
W = re.compile(r"\b(stop|wait|enough|quiet|hold on|shut up|never ?mind|hush|silence|cancel|be quiet)\b", re.I); T = collections.defaultdict(collections.Counter); ex = []
for r in sys.argv[1:]:
    if "tv" in r or not there(C + r + "/cases.jsonl"): continue
    d = C + r + "/lamp/"; w = [(a, u, json.loads(p)) for a, u, p in rows(d + "hearing_word.jsonl")]
    if not w: continue
    off = st.median(u - a / 1000 for a, u, _ in w); S = [s for l in op(C + r + "/cases.jsonl") for s in json.loads(l).get("said", [])]; V = [(a / 1000 + off, json.loads(p)) for a, _, p in rows(d + "voice_state.jsonl")]
    own = [(a / 1000 + off, json.dumps(json.loads(p))) for a, _, p in rows(d + "voice_saying.jsonl")]
    for word in sorted({b["word_us"] for _, _, b in w}):
        B = [b for _, _, b in w if b["word_us"] == word]; q = next((b for b in B if b.get("first")), None); g = next((b for b in B if not b.get("first")), None); a, z = B[0]["from_us"] / 1000 + off, B[0]["until_us"] / 1000 + off
        near = [s for s in S if s["from"] < z + 300 and s["to"] + 1200 > a]; said = any(W.search(s["words"]) for s in near); me = any(z - 30000 < t < z + 500 and W.search(x) for t, x in own); sp = [b.get("state") for t, b in V if t < z]; over = bool(sp) and sp[-1] == "speaking"
        k = "said" if said else "not said"; T[k]["moments"] += 1
        for n, b in (("quick", q), ("better", g)):
            if b is None: T[k][n + " not there"] += 1; continue
            if (b.get("words") or "").strip(): T[k][n + " has words"] += 1
            m = W.search(b.get("words") or "")
            if m: T[k][n + " has a stop word"] += 1; T[k][n + ": " + m[0].lower()] += 1
            if m and not said: ex.append((r, n, "speaking" if over else "still", "lamp said one" if me else "", b["words"], "| other:", (g if n == "quick" else q or {}) and ((g if n == "quick" else q) or {}).get("words"), "| played:", [s["words"][:40] for s in near]))
for k, v in T.items(): print(k, dict(sorted(v.items())))
for x in ex: print(*x)
