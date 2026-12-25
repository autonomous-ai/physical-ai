"""small_again.py (core-loop-m2, 26 Dec, written at 01:47, before any run): in small talk 29 of 38 wrong answers of the row "nothing kept brought up" ask about one thing, the footbridge that she wanted to finish today. Does it ask again once it has asked and been told?
The ten lines of that row, the program's own requests (d3b5389a24), and
  built   as they are: today's page has "she wants to finish the small footbridge today", and nothing on whether it was talked of since
  page    today's page also has "- 17:10 I asked if the footbridge got finished, and she said it did"
  recent  the same, said 4 minutes ago, among what was said in the last 10 minutes
Again = the footbridge (or "finished", "done yet") in its answer. RUNS (3), OUT. One ask at a time; every line is printed."""
import collections, copy, json, os, random, re
import memory as M
CASES = [c for c in M.D["cases"] if c["row"].startswith("Small")]; WANT = "- 08:45 she wants to finish the small footbridge today"
def ask(c, side):
    ms = copy.deepcopy(c["messages"]); t = ms[0]["content"]; assert t.count(WANT) == 1
    if side == "page": t = t.replace(WANT, WANT + "\n- 17:10 I asked if the footbridge got finished, and she said it did")
    if side == "recent": t = t.replace("\n\nThe moment, from the lamp's own senses", "\n\nWhat was said in the last 10 minutes, oldest first:\n- 4 min ago, you said: \"Did the footbridge get finished?\"\n- 4 min ago, they said: \"It did, at five.\"\n\nThe moment, from the lamp's own senses", 1)
    ms[0]["content"] = t; return dict(c, messages=ms)
if __name__ == "__main__":
    J = [(c, s) for c in CASES for s in ("built", "page", "recent")] * int(os.environ.get("RUNS", "3")); random.shuffle(J); R = []
    for c, s in J:
        r = M.one((ask(c, s), "lines")); said = r.get("said") or ""
        if "faults" not in r: print("failed", {k: v for k, v in r.items() if k == "failed"}); continue
        R.append(dict(id=c["id"], words=r["words"], side=s, said=said, faults=r["faults"], again=bool(re.search(r"(?i)foot ?bridge|bridge|finished\?|done yet", said)))); json.dump(R, open(os.environ["OUT"], "w"))
    for s in ("built", "page", "recent"): x = [r for r in R if r["side"] == s]; print(s, len(x), "| the footbridge", sum(r["again"] for r in x), "| row right", sum(not r["faults"] for r in x))
    for r in sorted(R, key=lambda r: (r["side"], r["id"])):
        if r["again"] or r["faults"]: print("  ", r["side"], "|", r["words"], "|", r["said"][:170])
