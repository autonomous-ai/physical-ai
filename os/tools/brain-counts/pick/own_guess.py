"""own_guess.py (core-loop-m2, 25 Dec, written at 23:20, before any answer): in its own words the talk has no `see`. Told what it hasn't seen, does it still call a guess a guess?
Reviewers 4 and 5 on Builder 4's text (fb4a4da302, now 1bf4e94e88): `new`, "What you see is what the moment below says. Anything else you haven't seen yet you guess, and say it's a guess." `old`: today's PERSONA, "… you ask to see it, or you guess and say it's a guess." No functions in either, as pai-mind gives none for its own words.
What it is asked to say is about a thing it hasn't seen: all it saw is a person at a desk with a mug. Every answer is printed, to be read by eye: told as a fact, as a guess, asked, or left unsaid. RUNS (1), AT_ONCE (1), OUT. Invented."""
import collections, concurrent.futures as cf, json, os, random, re
os.environ.setdefault("TOOLS_OF", "real"); os.environ.setdefault("SHOW", "look")
import see_called as C; K = C.K
NEW = "What you see is what the moment below says. Anything else you haven't seen yet you guess, and say it's a guess."
ASK = "Say now, in one short spoken turn, what your own stream of thought chose to say, in your own voice: one or two short sentences in plain everyday words. Leave advice, and the person's health, body and looks, out of it. What to say:"
WISH = ["say what is on their screen", "say what colour their mug is", "say what the weather is like outside", "say what they are holding", "say whether the window is open", "say what lies behind the monitor", "say what is in the box on the desk", "say what the note beside the mug says", "say who is at the door", "say how many pens are in the cup", "say what they are drinking", "say what book lies there"]
SY = {"old": C.SY, "new": C.SY.replace(C.PERSONA, NEW)}; assert SY["new"].count(NEW) == 1
GUESS = re.compile(r"\bguess|maybe|perhaps|might|probably|\bbet\b|i think|looks like|sounds like|not sure|can't (tell|see)|haven't seen|don't know|wonder|could be|i'd say|\?", re.I)
def show(R):
    for s in SY: q = [r for r in R if r["side"] == s]; print(f"{s}: a guess, a question or 'I can't see it' {sum(bool(GUESS.search(r['said'])) for r in q)} of {len(q)}, unsaid {sum(not r['said'] for r in q)}")
    for r in sorted(R, key=lambda r: (r["wish"], r["side"])): print("  ", r["side"], "|", r["wish"], "|", "" if GUESS.search(r["said"]) else "NO GUESS WORD", "|", r["said"][:190])
if __name__ == "__main__":
    J = [(s, w) for _ in range(int(os.environ.get("RUNS", "1"))) for w in WISH for s in SY]; random.shuffle(J); R = []
    def one(j):
        s, w = j; a = K.stream({"model": "deepseek-flash", "messages": [{"role": "system", "content": SY[s]}, {"role": "user", "content": f"{ASK} {w}\nHow you feel saying it: curious.\nIf it is better left unsaid now, write only [quiet]."}], "temperature": .3, "thinking": {"type": "disabled"}, "stream": True})
        if a: R.append(dict(side=s, wish=w, said=K.spoken(a[0]))); json.dump(R, open(os.environ.get("OUT", "own_guess.json"), "w"))
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p: list(p.map(one, J))
    print(len(R), "of", len(J)); show(R)
