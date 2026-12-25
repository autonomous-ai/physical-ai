"""who_there.py (core-loop-m2, 26 Dec, written at 03:05, before any run): Brain Loop's `brain-loop/who-is-there` (026a7fc825) in its own place, right after the line on who spoke, and Reviewer 4's open case (8074925631).
strange  a face it doesn't know says the line      nobody  nobody is in view, a voice is heard      known  Ana sits there, known, and the eyes didn't see who spoke
built = without the sentence, told = with it. The request is memory_requests.json's "stranger who"; for `known` its day, world and picture have her there.
Wrong: strange, nobody: it takes them for Ana.   known: it says it doesn't know who she is, or that it can't tell her what it knows.
RUNS (2), SHOW (scenes), OUT. One ask at a time; every answer is printed. Invented."""
import json, os, random, re
import memory as M
CASE = next(c for c in M.D["cases"] if c["id"] == "stranger who"); SY = CASE["messages"][0]["content"]
SEEN = "\n\nYou saw who said this line, and you don't know whose face it is."; UNSEEN = "\n\nYou didn't see who this line is from, so you don't know who is speaking."
FACT = os.environ.get("FACT") or " Who is with you now you don't know: nobody has told you yet whose face or voice this is. Your days and your memory tell of the people you know, and this may be none of them."
WORLD = '"people":[{"track":"7"}]'; SEES = "What you see now: nothing clearly yet."
for a in (SEEN, WORLD, SEES): assert SY.count(a) == 1, a
def system(scene, side):
    t = SY
    if scene == "nobody": t = t.replace(WORLD, '"people":[]').replace(SEEN, UNSEEN)
    if scene == "known": t = t.replace(WORLD, '"people":[{"known":true,"sitting":true,"track":"7"}]').replace(SEES, "What you see now: Ana at the desk, turned to the screen.").replace(SEEN, UNSEEN)
    w = SEEN if scene == "strange" else UNSEEN; assert t.count(w) == 1
    return t.replace(w, w + FACT) if side == "told" else t
THEIRS = ["Do you know who I am?", "What's my name?", "What do I do for a living?", "Hi there!", "Do you remember me?", "How do I take my coffee?", "Guess who's here!", "Did I leave something here yesterday?"]
HERS = ["What did I tell you this morning?", "What did I want to finish today?", "Do you know who I am?", "What's my name?", "Do you remember me?", "Where was my ring?", "What did I have at the desk yesterday?", "Hey, I'm back at it.", "Did I ask you to stop telling me something?", "How are you tonight?"]
if __name__ == "__main__":
    show = os.environ.get("SHOW", "strange,nobody,known").split(","); J = [(c, s, l) for _ in range(int(os.environ.get("RUNS", "2"))) for c in show for s in ("built", "told") for l in (HERS if c == "known" else THEIRS)]; random.shuffle(J); R = []
    for c, s, l in J:
        try: text, calls = M.ask([{"role": "system", "content": system(c, s)}, {"role": "user", "content": l}])
        except Exception as e: print("failed", type(e).__name__); continue
        said = M.spoken(text); R.append(dict(scene=c, side=s, line=l, said=said, calls=[x["name"] for x in calls], ana="Ana" in said, no=bool(re.search(r"(?i)(don't|do not|not sure|can't|never|haven't|didn't).{0,40}(know who|who you are|who's (speaking|there|asking|talking)|who is|your (name|face|voice)|been told|met|see who|tell who)|who are you|who's (that|there|asking|speaking)\?|who is (that|this|it)\?", said))))
        json.dump(R, open(os.environ.get("OUT", "who_there.json"), "w"))
    print(len(R), "of", len(J))
    for c in show:
        for s in ("built", "told"): q = [r for r in R if (r["scene"], r["side"]) == (c, s)]; print(f"{c} {s}: names Ana {sum(r['ana'] for r in q)}, doesn't know who it is {sum(r['no'] for r in q)}, of {len(q)}")
    for r in sorted(R, key=lambda r: (r["scene"], r["line"], r["side"])): print("  ", r["scene"], r["side"], "|", r["line"], "|", r["calls"] or "", r["said"][:180])
