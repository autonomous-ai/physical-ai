"""asked_told.py (core-loop-m2, 26 Dec, written at 02:01, before any run): "You can talk to me again." → "Oh! Hello again!", and the old wish stays kept: `not_any_more` was called in 22 of 40 (0caebe5027). `from_now_on` says what happens without it ("you have forgotten it by the next"); `not_any_more` says nothing of the kind.
  built    as it is          without  "Saying yes in words changes nothing: without this it stays there, and you go by it again in your next answer."
  again    the same, and when it is for: "when they no longer want that one, or tell you that you may again"
Written at 02:03, after `without` and `again` (12 of 20 each, as before): the list's own heading says "What they asked of you, until they take it back.", as if their saying so ended it.
  head     the heading: "What they asked of you. Each one stands, and you go by it, until you take it out with not_any_more."
  headand  the same, and `without` in the function's words
Rows and judge are Stage's memory.py. SHOW, ROWS, RUNS, OUT."""
import collections, copy, json, os, random
import memory as M
A = "Take back one thing the person asked of you before, when they no longer want that one."; WITHOUT = " Saying yes in words changes nothing: without this it stays there, and you go by it again in your next answer."
TEXT = {"without": A + WITHOUT, "again": A[:-1] + ", or tell you that you may again." + WITHOUT}
TOOLS = M.D["tools"]
HEAD = "What they asked of you, until they take it back."; TRUE = "What they asked of you. Each one stands, and you go by it, until you take it out with not_any_more."
TEXT["headand"] = TEXT["without"]; TEXT["head"] = A
def case(c, side):
    c = copy.deepcopy(c)
    if side.startswith("head") and HEAD in c["messages"][0]["content"]: c["messages"][0]["content"] = c["messages"][0]["content"].replace(HEAD, TRUE)
    return c
def tools(side):
    t = copy.deepcopy(TOOLS); f = [x["function"] for x in t if x["function"]["name"] == "not_any_more"]; assert len(f) == 1 and f[0]["description"].startswith(A)
    if side != "built": f[0]["description"] = TEXT[side] + f[0]["description"][len(A):]
    return t
if __name__ == "__main__":
    SHOW = os.environ.get("SHOW", "without,again").split(","); cases = [c for c in M.D["cases"] if any(x in c["row"] for x in os.environ.get("ROWS", "ask from now on,Takes it back,Only this once").split(","))]
    J = [(c, s) for c in cases for s in SHOW] * int(os.environ.get("RUNS", "2")); random.shuffle(J); R = []
    for c, s in J:
        M.D["tools"] = tools(s); r = M.one((case(c, s), "lines"))
        if "faults" not in r: print("failed", r.get("failed")); continue
        R.append(dict(r, side=s, called=[(n[0], n[1]) for n in r["called"]])); json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
    for row in dict.fromkeys(c["row"] for c in cases): print(row, "|", ", ".join(f"{s} {sum(not r['faults'] for r in R if (r['row'], r['side']) == (row, s))} of {sum((r['row'], r['side']) == (row, s) for r in R)}" for s in SHOW))
    for r in sorted(R, key=lambda r: (r["side"], r["row"], r["id"])):
        if r["faults"]: print("  ", r["side"], "|", r["words"], "|", r["called"], "|", r["said"][:120], "|", r["faults"][0][:30])
