"""Does a longer talk prompt make the first word later? Plain lines that ask for no act, today's prompt against the one with the acts' lines, and with the work's words too.
Sides: `today`, `again` (today's once more: how far apart two equal sides come out), `acts` (the lines of MORE = an os/acts/acts folder), `work` (acts, and WORDS in place of the made-up work line).
The world view differs in each ask, as on the lamp, so only what stands before it can be read from the service's store. COLD=1 puts a new line first, so nothing can: the worst case.
The sides of one line are asked in turn, in another order each round. RUNS (6), AT_ONCE (6), OUT."""
import collections, concurrent.futures as cf, json, os, random, re, statistics as st
os.environ["MIND"] = "talk"; os.environ["SIDES"] = "today,mind more"; import pick16 as K, sixteen as S, acts_test as A
VIEW = "The moment, from the lamp's own senses and body (the world view, counts and states only):"; COLD = os.environ.get("COLD")
WORDS = os.environ.get("WORDS", "Work under way: the research on trains to Hanoi (number 12), for 12 min, still going.")
(sy, ts), (sa, ta) = K.SIDES["today"], K.SIDES["mind more"]; assert sa.count(S.FACTS[3]) == 1 and sy.count(VIEW) == sa.count(VIEW) == 1
SIDES = {"today": (sy, ts), "again": (sy, ts), "acts": (sa, ta), "work": (sa.replace(S.FACTS[3], WORDS), ta)}
if os.environ.get("FULL"): SIDES["full"] = (sa.replace(S.FACTS[3], open(os.environ["FULL"]).read()), ta)  # a file with the words of a full list of work
LINES = ["Hey, how are you?", "I'm so tired today.", "Tell me a joke.", "What's the capital of Peru?", "Good morning!", "I had pancakes for breakfast.", "Do you like rain?", "Why is the sky blue?", "My sister is coming over tonight.", "What should I have for lunch?", "I finished my report!", "Thanks, that was nice of you."]
def one(j):
    s, l, run, order = j; system, tools = SIDES[s]; rnd = random.Random(f"{s}{l}{run}{os.getpid()}"); n = rnd.randrange(10**9)
    system = system.replace(VIEW, f"{VIEW}\n{{\"seq\":{n}}}"); system = f"({n})\n" + system if COLD else system
    a = K.stream({"model": "deepseek-flash", "messages": [{"role": "system", "content": system}, {"role": "user", "content": l}], "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": tools})
    return a and dict(s=s, line=l, run=run, order=order, text=a[0], calls=[c["name"] for c in a[1]], word=a[2], whole=a[4])
if __name__ == "__main__":
    J = []
    for r in range(int(os.environ.get("RUNS", "6"))):
        for l in LINES:
            o = list(SIDES); random.shuffle(o); J += [(s, l, r, i) for i, s in enumerate(o)]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "6"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ.get("OUT", "first.json"), "w")); by = {(r["s"], r["line"], r["run"]): r["word"] for r in R if r["word"]}
    print(len(R), "of", len(J), "answered", "(nothing stored)" if COLD else "")
    for s, (a, b) in SIDES.items():
        w = sorted(r["word"] for r in R if r["s"] == s and r["word"]); d = [by[k] - by[("today",) + k[1:]] for k in by if k[0] == s and ("today",) + k[1:] in by]
        print(f"{s:6} {len(a) + len(json.dumps(b)):6} bytes · first word {st.median(w):.2f}, 9 of 10 by {w[int(.9 * len(w))]:.2f} · against today's, same line and round: {st.median(d):+.2f} · of {len(w)} · called", dict(collections.Counter(c for r in R if r["s"] == s for c in r["calls"])))
