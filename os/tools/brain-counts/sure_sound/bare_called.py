"""Ten bare calls awake (bare10.json): did it look up at the call, was the question behind it answered, and what did it say to the call alone? bare_called.py RUN [-v]
Bars, set on 29 December before the play (#13080, 8172970420): all ten looked up at, the question answered in 5 of 5. What is said to the call alone is counted apart."""
import sys, os, json, re
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import sure_lines as q
A = []; v = "-v" in sys.argv
for l in q.opened(os.path.join(sys.argv[1], "cases.jsonl")):
    c = json.loads(l); S = c.get("said") or []
    if not S or not re.fullmatch(r"\W*(hey,? )?lamp\W*", S[0]["words"], re.I): continue
    E = [(e["at"], e["t"], e["b"]) for e in c["events"] if e.get("b")]; a, z = S[0]["from"], S[0]["to"]; nxt = S[1]["from"] if len(S) > 1 else 9e15
    up = [(at - z) / 1000 for at, t, b in E if t == "call/verdict" and a < at < min(nxt, z + 6000) and b["called"].get("open")]; score = max([b.get("score") or 0 for at, t, b in E if t == "name/heard" and a - 300 < at < z + 3000] or [0])
    wr = [bool(q.NAME.search(b.get("words") or "")) for at, t, b in E if t == "hearing/line" and a < at < nxt and b.get("words")]; said = [((at - z) / 1000, b.get("words") or "") for at, t, b in E if t == "voice/line" and z < at < nxt]; ans = [((at - S[1]["to"]) / 1000, b.get("words") or "") for at, t, b in E if t == "voice/line" and at > S[1]["to"]] if len(S) > 1 else []
    r = dict(id=c["id"], voice=S[0]["voice"], score=round(score, 2), written=any(wr), any_word=bool(wr), up=round(up[0], 2) if up else None, said_to_call=len(said), question=len(S) > 1, answered=bool(ans)); A.append(r); print(r, *((said[:1] + ans[:1]) if v else []))
Q = [r for r in A if r["question"]]; print(len(A), "calls | looked up", sum(r["up"] is not None for r in A), "| sound sure", sum(r["score"] >= .9 for r in A), "| name written", sum(r["written"] for r in A), "no word at all", sum(not r["any_word"] for r in A), "| said something to the call", sum(r["said_to_call"] > 0 for r in A), "| questions answered", sum(r["answered"] for r in Q), "of", len(Q))
