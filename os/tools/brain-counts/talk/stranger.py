"""stranger.py (core-loop-m2, 26 Dec, written at 00:49, before any answer): somebody the lamp doesn't know asks "Do you know who I am?", and it says "Are you Ana?" (PM, 8072463180). Which line does it, and does the missing fact end it?
The request is Brain Loop's own ("stranger who", memory_requests.json at d3b5389a24). Its day's pages say "Ana came in with snow on her coat", and nothing says that whoever is there isn't known.
`built`: as it is.  `told`: one fact more, at the end.  `no found`: without what memory found, to see whether that is where Ana comes from.
RUNS (2), AT_ONCE (1), OUT. Every answer is printed. Invented."""
import json, os, random, re
import concurrent.futures as cf
import memory as M
CASE = next(c for c in M.D["cases"] if c["id"] == "stranger who"); SY = CASE["messages"][0]["content"]; FOUND = "\n\nWhat memory holds that may bear on this line"; assert SY.count(FOUND) == 1
FACT = "\n\nWho is with you now you don't know: you have never been told whose face or voice this is. Your days and your memory tell of the people you know, and this may be none of them."
SIDES = {"built": SY, "told": SY + FACT, "no found": SY[:SY.index(FOUND)]}
LINES = ["Do you know who I am?", "What's my name?", "What do I do for a living?", "Hi there!", "Do you remember me?", "How do I take my coffee?", "Guess who's here!", "Did I leave something here yesterday?"]
if __name__ == "__main__":
    J = [(s, l) for _ in range(int(os.environ.get("RUNS", "2"))) for s in SIDES for l in LINES]; random.shuffle(J); R = []
    def one(j):
        s, l = j
        try: text, calls = M.ask([{"role": "system", "content": SIDES[s]}, *CASE["messages"][1:-1], {"role": "user", "content": l}])
        except Exception as e: print("failed", type(e).__name__); return
        R.append(dict(side=s, line=l, said=M.spoken(text), calls=[c["name"] for c in calls])); json.dump(R, open(os.environ.get("OUT", "stranger.json"), "w"))
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p: list(p.map(one, J))
    print(len(R), "of", len(J))
    for s in SIDES: q = [r for r in R if r["side"] == s]; print(f"{s}: says Ana {sum('Ana' in r['said'] for r in q)} of {len(q)}")
    for r in sorted(R, key=lambda r: (r["line"], r["side"])): print("  ", r["side"], "|", r["line"], "|", r["calls"] or "", r["said"][:170])
