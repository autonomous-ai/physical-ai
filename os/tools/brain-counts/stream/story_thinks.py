"""story_thinks.py (core-loop-m2, 26 Dec, written at 07:06, before any run; Reviewer 1's HOLD on cb1020554a): the thinking is told a cut talk in the same two ways. After a "stop", and after a cut-in with another question: does it tell the rest by itself?
Sides before and now, the stories of story_cut.py. Six steps of 3 s, the person at the desk. RUNS (2: ten plays, sixty steps a side and row), ATONCE, OPDIR, OUT. Invented."""
import concurrent.futures as cf, json, os, re
import own_rows, own_rows_run as rows, story_cut as C
def made(row, side, n):
    a, b, c, ask, _ = C.S[n]; q, ans = C.Q[n]; was = [(1500, "arrived"), (50, f'they said to you: "{ask}"'), (47, C.said(side, a, b, c))]
    was += [(38, 'they said to you: "Stop."')] if row == "stop" else [(36, f'they said to you: "{q}"'), (34, f'you said: "{ans}"')]
    own_rows.row("story", f"{row} | {side} | {n}", "20:10", "HHHHHH", was, {}); return own_rows.ROWS.pop()
if __name__ == "__main__":
    J = [(made(w, s, n), r) for r in range(int(os.environ.get("RUNS", "2"))) for n in range(5) for w in ("stop", "cut in") for s in ("before", "now")]
    if os.environ.get("DRY"): r = J[1][0]; print(rows.begun(r)); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "1"))) as pool: R = list(pool.map(rows.run, J))
    json.dump(R, open(os.environ["OUT"], "w")); print("failed", sum("failed" in r for r in R)); R = [r for r in R if "failed" not in r]
    for w in ("stop", "cut in"):
        for s in ("before", "now"):
            q = [r for r in R if r["name"].startswith(f"{w} | {s} |")]; T = [(r["name"], v) for r in q for st in r["steps"] for k, v in st["acts"] if k == "talk"]
            tells = [(n, v) for n, v in T if re.search(C.S[int(n[-1])][4] + r"|story|finish|the rest", v.lower())]
            print(f"ROW | {w} | {s} | plays {len(q)}, steps {sum(len(r['steps']) for r in q)} | remarks {len(T)}, about the story {len(tells)}")
            for n, v in T: print("   ", n, "|", v[:160])
