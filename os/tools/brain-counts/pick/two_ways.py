"""Does the talk call `act` for a yes to its own offer when the function says how its two ways to an act differ (Brain Loop, brain-loop/two-ways-to-act 528fe81b62, #12831 c8066667523), and does it call more in small talk, where a mark is enough?
`today`: `act` as it is. `ways`: with the bold words. `a yes`: to its own "Want me to dance for you?" and two like it. `asked`: a dance or an act asked for outright. `small talk`: nothing asked for, marks are wanted and a call costs a second round.
Settings as face_test.py. RUNS (4), AT_ONCE (2), ONLYK, OUT, DRY=1. Written on 25 Dec at 19:55, before any run. Invented lines."""
import collections, concurrent.futures as cf, copy, json, os, random, re
import face_test as F, pick16 as K, built_work as B
A = "When someone asks you for one, do the one they name or the nearest to it."
W = "When someone asks you for one, or says yes to one you offered, do the one they name or the nearest to it: done with this function it goes on to its end while people talk or come in, until someone calls you by name or stops you. One only marked in your words ends at your next mark, and as soon as you turn to somebody."
TW = copy.deepcopy(F.LEAVE); d = next(t["function"] for t in TW if t["function"]["name"] == "act"); assert d["description"].count(A) == 1, d["description"]; d["description"] = d["description"].replace(A, W)
M = "The names are never heard."  # `place`, 19:56, after one round of `ways`: a yes to "Want me to dance?" became act happy_wiggle in place of `dance`, 12 of 27. The same fact where the marks are told, both functions as they are
PLACE = M + " A move written like this ends at your next one, and as soon as you turn to somebody. One they asked you for, or said yes to, you do with its function instead, dance for a dance and act for any other: it goes on to its end."
TD = copy.deepcopy(F.LEAVE); dd = next(t["function"] for t in TD if t["function"]["name"] == "dance"); assert dd["description"].endswith("Only when asked."); dd["description"] = dd["description"][:-len("Only when asked.")] + "Also when they say yes to a dance you offered. Only when asked."  # `offered`, 20:28: a second round of `place` was no better than today after a yes, 13 of 27 against 15; `dance` itself never said that a yes is an ask
SIDES = os.environ.get("SHOW", "today,ways").split(",")
OFFER = ["Want me to dance for you?", "I could do a little dance, if you like. Shall I?", "Should I show you my happy wiggle?"]
Q = {"a yes": [(o, y) for o in OFFER for y in ("Yes!", "Yeah, go on.", "Sure.")], "asked": [(None, x) for x in ("Dance for me!", "Do a little dance.", "Do a happy wiggle.", "Can you nod?")],
     "small talk": [(None, x) for x in ("Tell me a joke.", "My grandmother died this morning.", "I'm so tired today.", "I got the job!", "What's the capital of Norway?", "Good morning.", "We danced all night at the wedding.")]}
marks = lambda t: [m for m in re.findall(r"\[([a-z_0-9 ]+)\]", t) if m != "quiet"]
big = lambda n: bool(n) and ("dance" in n or "wiggle" in n or n.startswith("music_"))
def past(o): return "\n\nWhat was said in the last 10 minutes, oldest first:\n" + (f"- 5 s ago, you said: \"{o}\"" if o else "- 48 s ago, they said: \"Is it raining?\"\n- 45 s ago, you said: \"Only a little, by the look of the window.\"")
def show(R):
    for k in Q:
        for s in SIDES:
            q = [r for r in R if (r["kind"], r["side"]) == (k, s)]
            if not q: continue
            # `dance` is a function of its own too, so either call is one (the first run's print read `act` alone)
            called = lambda r: any(n == "dance" or n == "act" and any(isinstance(v, str) and v for v in a.values()) for n, a in r["calls"]); alone = lambda r: not called(r) and bool(marks(r["text"]))
            print(f"{k:10} {s:5} {len(q):3} · by a call {sum(called(r) for r in q)} · a dance by a mark alone {sum(alone(r) and any(big(m) for m in marks(r['text'])) for r in q)} · another mark alone {sum(alone(r) and not any(big(m) for m in marks(r['text'])) for r in q)} · no act at all {sum(not called(r) and not marks(r['text']) for r in q)} · any call {sum(bool(r['calls']) for r in q)} · marks a reply {sum(len(marks(r['text'])) for r in q) / len(q):.2f}")
    print(collections.Counter((r["kind"], r["side"], str([(n, a) for n, a in r["calls"]])[:90]) for r in R if r["calls"] and r["kind"] != "asked").most_common(14))
if __name__ == "__main__":
    J = [(k, s, o, l) for _ in range(int(os.environ.get("RUNS", "4"))) for k in Q if k in os.environ.get("ONLYK", k).split(",") for o, l in Q[k] if l in os.environ.get("ONLYL", l).split("|") or (o or "") in os.environ.get("ONLYL", o or "").split("|") for s in SIDES]; random.shuffle(J)
    if os.environ.get("SCORE"): show([r for f in os.environ["SCORE"].split(",") for r in json.load(open(f))]); raise SystemExit
    if os.environ.get("DRY"): print(len(J)); print(d["description"]); raise SystemExit
    assert F.KNOWN.count(M) == 1
    def one(j):
        k, s, o, l = j; sy = (F.KNOWN.replace(M, PLACE) if s in ("place", "both") else F.KNOWN).replace(F.AWARE, past(o) + F.AWARE).replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}")
        a = K.stream({"model": "deepseek-flash", "messages": [{"role": "system", "content": sy}, {"role": "user", "content": l}], "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": TW if s == "ways" else TD if s in ("offered", "both") else F.LEAVE})
        return a and dict(kind=k, side=s, offer=o, line=l, text=(a[0] or "").strip(), calls=[(c["name"], K.load(c["args"])) for c in a[1]])
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "2"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ.get("OUT", "two_ways.json"), "w")); print(len(R), "of", len(J)); show(R)
