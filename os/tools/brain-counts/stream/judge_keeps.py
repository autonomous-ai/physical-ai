"""judge_keeps.py (core-loop-m2, 26 Dec, written at 09:31, before any run): person_sure.py's form `odds` changes the judge's question for every line. Does it still tell who a line was said to on the lists it was chosen by (forme.py, tune, held, calls, alone, tells)?
built  the question as it is      odds  the changed question, and after the line "By the sound alone you are 99 of 100 sure that a person spoke just now."      bare  the changed question, no sentence (ears that don't answer)
SIDES, RUNS (1), ATONCE (1), OUT."""
import concurrent.futures as cf, json, os
import person_sure as P
F = P.F; C = F.TUNE + F.HELD + [c for c in F.NEW if not c[0].startswith("ph")] + F.CALL + F.ALONE + F.TELL; S = os.environ.get("SIDES", "built,odds,bare").split(",")
def one(j):
    n, s = j; c = C[n]; t = F.facts(c) + ("\nBy the sound alone you are 99 of 100 sure that a person spoke just now." if s == "odds" else ""); r = F._ask("module" if s == "built" else "both", c, t); return dict(n=n, side=s, want=bool(c[7]), w=r["w"], yes=r["yes"], first=r["first"])
if __name__ == "__main__":
    J = [(n, s) for _ in range(int(os.environ.get("RUNS", "1"))) for n in range(len(C)) for s in S]
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "1"))) as p: R = list(p.map(one, J))
    json.dump(R, open(os.environ["OUT"], "w")); print("failed", sum(r["w"] == "FAILED" for r in R))
    for s in S:
        q = [r for r in R if r["side"] == s]; y, n = [r for r in q if r["want"]], [r for r in q if not r["want"]]; f = sorted(r["first"] for r in q if r["first"]); print(f"ROW | {s} | for the lamp, taken so {sum(r['yes'] for r in y)} of {len(y)} | for others, taken as the lamp's {sum(r['yes'] for r in n)} of {len(n)} | says nobody {sum('nobody' in r['w'] for r in q)} | first word {f[len(f) // 2]:.2f} s")
    for i, c in enumerate(C):
        r = {s: [x["w"] for x in R if x["n"] == i and x["side"] == s] for s in S}
        if any(x["yes"] != x["want"] for x in R if x["n"] == i): print("  ", "LAMP " if c[7] else "other", c[5][:60], "|", r)
