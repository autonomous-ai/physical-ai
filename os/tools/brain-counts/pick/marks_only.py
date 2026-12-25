"""One way to an act: the talk's list with the function `act` and without it (marks in its words alone), asked for acts by name and in everyday words, on Build B's list. Is the right act done, once, and is anything said with it?
`both`: the list as it is, its first round only (a call is one act; the closing words' second mark is counted in same_act.py). `marks`: no `act` function, nothing else changed. RUNS (3), OUT. Written on 25 Dec at 17:15, before any run."""
import collections, concurrent.futures as cf, json, os, random
import act_lines as L, act_heard as H, build_b as X, same_act as M
WANT = {"Say goodbye to them!": {"goodbye"}, "Lean over a bit.": {"lean"}, "Tilt your head for me.": {"tilt"}, "Look confused.": {"confused"}, "Look scared!": {"fear", "shrink", "cower"}, "Do a bob.": {"bob"}, "Dance to some hip-hop.": {"music_hiphop"}, "Do a happy wiggle.": {"happy_wiggle"}, "Can you nod?": {"nod"}, "Hide!": {"hide"}, "Have a stretch.": {"stretching"}, "Show me how you look when you're curious.": {"curious"},
        "Do the 529 dance.": {"dance_529"}, "Do the bumblebee.": {"bumblebee"}, "Give us a light show, it's a party!": {"light_show", "light_show_music", "light_show_calm"}, "Do cower.": {"cower"}, "Act shy, please.": {"shy"}, "Laugh with your body, please.": {"laugh"}, "Please play the music chill act now.": {"music_chill"}, "Do your party lights!": {"light_show", "light_show_music", "light_show_calm"}}
QUIET = ["What's the capital of Norway?", "I'm so tired today.", "We danced all night at the wedding.", "Don't dance now, please.", "How long is your 529 dance?"]
LISTS = {"both": X.TS, "marks": [t for t in X.TS if t["function"]["name"] != "act"]}
def one(j):
    side, line, _ = j; sy = X.SY.replace(X.S.FACTS[3], "\n" + X.NONE).replace(X.B.VIEW, f"{X.B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}")
    a = X.K.stream(M.body([{"role": "system", "content": sy}, {"role": "user", "content": line}], tools=LISTS[side]))
    return a and dict(side=side, line=line, text=a[0], marks=M.marks(a[0]), calls=[(c["name"], X.K.load(c["args"])) for c in a[1]], word=a[2], act=a[3])
if __name__ == "__main__":
    J = [(s, l, r) for r in range(int(os.environ.get("RUNS", "3"))) for l in list(WANT) + QUIET for s in LISTS]; random.shuffle(J)
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ["OUT"], "w")); BIG = {"dance_529", "bumblebee", "light_show", "light_show_music", "light_show_calm"} | {n for n in X.K.ACTS if n.startswith("music_")}
    for s in LISTS:
        q = [r for r in R if r["side"] == s and r["line"] in WANT]; n = lambda r: r["marks"] + [c[1].get("name") for c in r["calls"] if c[0] == "act"]; ok = [bool(set(n(r)) & WANT[r["line"]]) for r in q]
        print(s, "the act asked for", sum(ok), "of", len(q), "· by a call", sum(any(c[0] == "act" for c in r["calls"]) for r in q), "· the same one twice in this round", sum(max(collections.Counter(n(r)).values(), default=0) > 1 for r in q), "· another function called", collections.Counter(c[0] for r in q for c in r["calls"] if c[0] != "act"), "· words with it", sum(bool(X.K.spoken(r["text"]).strip()) for r in q))
        for r, k in zip(q, ok):
            if not k: print("     ", r["line"], "->", r["text"][:90].replace("\n", " "), r["calls"])
        z = [r for r in R if r["side"] == s and r["line"] in QUIET]; print("     a dance or a light show nobody asked for:", sum(bool(set(n(r)) & BIG) for r in z), "of", len(z), [r["line"] for r in z if set(n(r)) & BIG])
