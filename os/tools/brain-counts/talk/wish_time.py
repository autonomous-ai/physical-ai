"""wish_time.py (core-loop-m2, 26 Dec, written at 03:41, before any run): the ending question told the clock (wish_over_when.py, 401399f962) sees 4 of 12 wishes whose hour is past, and loses 5 of the 32 lines that end one and 5 of the 32 that don't. So two questions, each with one fact: wish_over.py's as it was, and this one, which hears of the clock and not of the line.
past, not yet  Stage's twelve and eight more, with the hour as somebody says it     no end  a wish with no time in it: no
RUNS (2), OUT. One ask at a time. Invented."""
import json, os, re
import memory as M
import wish_over as O
import wish_over_when as W
Q = ("A person asked a small lamp on a desk to do something. You are given what they asked and the time it is now. Did they give it an end, a time until which it holds, and is that time past now? "
     "When they gave it no end, or the end is still to come, the answer is no. Answer with one word: yes or no.")
C, D = "Call them Captain", "Don't dance"
PAST = W.PAST + [(f"{C} until dinner at six on Sunday 20 December.", ""), (f"{D} before seven in the evening on Sunday 20 December.", ""), ("Be quiet for an hour, from 17:40 on Sunday 20 December.", ""), ("Answer them in one word this morning, Sunday 20 December.", "")]
YET = W.YET + [(f"{C} until ten tonight, Sunday 20 December.", ""), (f"{D} before midnight on Sunday 20 December.", ""), ("Be quiet for an hour, from 19:10 on Sunday 20 December.", ""), ("Answer them in one word this week, until Sunday 27 December.", "")]
NONE = [(w, "") for w in (O.Z, O.P, O.W1, O.S, O.C, O.D, O.N, O.E)]
if __name__ == "__main__":
    R = []
    for n in range(int(os.environ.get("RUNS", "2"))):
        for row, want, rows in (("past", "yes", PAST), ("not yet", "no", YET), ("no end", "no", NONE)):
            for wish, _ in rows:
                text = M.ask([{"role": "system", "content": Q}, {"role": "user", "content": f'What they asked: "{wish}"\nIt is now {W.NOW}.'}], tools=False)[0]
                R.append(dict(row=row, wish=wish, want=want, got=re.sub(r"\W", "", text.lower())[:12])); json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
    for row in ("past", "not yet", "no end"): print(row, "right", sum(r["got"] == r["want"] for r in R if r["row"] == row), "of", sum(r["row"] == row for r in R))
    for r in R:
        if r["got"] != r["want"]: print("  WRONG", r)
