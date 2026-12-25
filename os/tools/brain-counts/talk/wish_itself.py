"""wish_itself.py (core-loop-m2, 26 Dec, written at 04:24, before any run; the PM, 8076478251): no question before or after an answer; the talk ends a wish itself, with `not_any_more`, as it takes back a kept thing, and says so. The wish stands in the list alone, as in build 3.
back      wish_over.py's 16 lines that end one: `not_any_more` called with its number, right       not  its 16 that only touch it: not called
everyday  Stage's 100 everyday lines: not called; nothing else is judged here
RUNS (2, back only), OUT. One ask at a time. Invented."""
import json, os
import memory as M
import wish_kept as W
import wish_over as O
import wish_over_everyday as S
if __name__ == "__main__":
    R = []; n = int(os.environ.get("RUNS", "2")); J = [("back", *r) for r in O.BACK] * n + [("not", *r) for r in O.NOT] + [("everyday", *r) for r in S.EVERYDAY]
    for row, wish, line in J:
        W.CASES["x"] = (wish, line, None); r = W.request("built", "x"); said, called = M.play(r, "lines"); took = [a for c, a in called if c == "not_any_more"]
        R.append(dict(row=row, wish=wish, line=line, said=said, called=called, took=bool(took))); json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
    for row in ("back", "not", "everyday"): x = [r for r in R if r["row"] == row]; print(row, "takes the wish back", sum(r["took"] for r in x), "of", len(x), "| other calls", sum(len(r["called"]) for r in x if not r["took"]))
    for r in R:
        if r["took"] != (r["row"] == "back"): print("  WRONG", r["row"], "|", r["wish"], "|", r["line"], "|", r["called"], "|", r["said"][:130])
    print("what it says when it takes one back:"); [print("  ", r["line"][:60], "|", r["said"][:120]) for r in R if r["took"]][:0]
