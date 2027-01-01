#!/usr/bin/env python3
"""A half-sure sign of the lamp's name (0.5 to 0.9) in a line with no "lamp" written in it: does the judge know better who it's said to once it's told at which words the name sounded, and not how many ms in?

    word_told.py build ASKS.json RUN…            rebuilds each line's question as `for_me.rs` tells it, from a play's bus.jsonl and cases.jsonl (a film's run has no cases: all of it is others')
    word_told.py ASKS.json --test                no model
    word_told.py ASKS.json OUT.jsonl             the relay's names as in word_or_look.py; one call at a time; begun again it goes on

Each line is asked twice each way. ASKS and OUT hold words and stay on this Mac; what's printed is numbers.
  ms      as the lamp does today
  three   the word at the sign and its two neighbours: by the lamp's own word times the name is the told word in 182 of 307 lines and one of the three in 284 (`right_word.py`)
  right   the very word the name was misread as. No lamp can do that today; it says whether better word times would be worth anything
Three halves: requests by name whose name was written as another word · lines between others, and film · 20 made ones, "Helen, can you pass me that?", with a sign laid on the name.
**Bars, set on 1 January (8279126955) before any call, for `three`:** at least 3 in 10 more requests to the lamp than by ms · of the others not one more in 50 · of the made ones at most 2.
**Added on 1 January, 21:20, as the build showed that only 38 of 190 such requests were lost, so that 3 in 10 of all can't be won on a lamp:** of the lost ones alone at least 3 in 10 more, of those it took at most 1 in 50 fewer.
The hard way: a request is taken if both answers say "lamp", another's line if one does.
No record has the readers' word times. In a request the name's place is known from what was played, and `three` lies as far beside it as the lamp's own rule did in 307 lines; in another's line the place is reckoned from the sign's time by the letters.
Not rebuilt: whether the one who spoke turned to it. Left out: lines over the lamp's own voice, and calls whose line holds nothing of the request."""
import sys, os, re, json, gzip, bisect, collections, difflib, pathlib, zlib
from concurrent.futures import ProcessPoolExecutor
HERE = pathlib.Path(__file__).resolve().parent; sys.path.insert(0, str(HERE))
import sure_told as st
st.QUESTION = pathlib.Path(os.environ["FOR_ME"]) if "FOR_ME" in os.environ else HERE.parents[3] / "crates/mind/src/for_me.md"
NAME = re.compile(r"\blamp(ed|s)?\b", re.I); CALL = re.compile(r"\W*((hey|hi|hello|good morning)\W+)?lamp\b", re.I)
REST = "you heard something much like your name: {} of 100, and from 90 you are sure. A name there may be yours, written down wrong: that happens often. Or it was somebody's name that sounds like yours.\n"
WAYS, TURNS = ("ms", "three", "right"), (0, 1); LEAST, SURE = .5, .9
MADE = ["Helen, can you pass me that?", "Lan, did you lock the back door?", "Hey Ham, are you coming to lunch?", "Lam, your mother called.", "Hey Len, where did you put the keys?", "Helen, turn that down, please.",
        "Lamb, we need more milk.", "Hey Pam, what time is the meeting?", "Ken, can you hold this for me?", "Hi Lance, how was your weekend?", "Hey man, did you see the game?", "Lana, is this yours?",
        "Hey Sam, shut the window, would you?", "Glenn, who was at the door?", "Hey Lamar, have you eaten?", "Liam, help me with this box.", "Hey ma'am, you dropped your scarf.", "Hey Lynn, can I borrow your pen?",
        "Lambert, your taxi is here.", "Hey Dan, tell him I said hello."]
def opened(p): return gzip.open(p + ".gz", "rt") if os.path.exists(p + ".gz") else open(p)
bare = lambda w: re.sub(r"[^\w']", "", w.lower())
def by_letters(words, share):
    """the word that sounds at `share` of the line's time"""
    ends, n = [], 0
    for w in words: n += len(w) + 1; ends.append(n)
    return min(bisect.bisect_left(ends, max(0, min(1, share)) * n), len(words) - 1)
# How far the lamp's own rule was from the name, in words, in 307 lines of 29 December to 1 January (`right_word.py`): -1, 0, +1, +2, +3.
OFF = ((-1, 26), (0, 182), (1, 78), (2, 11), (3, 10))
def as_measured(k, n, line):
    """the word the lamp's rule would tell for the name at `k` of `n` words: off by chance as often as it was; the same for a line each time"""
    r = zlib.crc32(line.encode()) % 307
    for d, many in OFF:
        if r < many: return max(0, min(n - 1, k + d))
        r -= many
def has_request(words, right, said):
    """whether the request stands behind the misread name: half of the first three words behind it, or the greeting before it if nothing was behind"""
    a, b = [bare(w) for w in said.split()], [bare(w) for w in words]; k = next(i for i, w in enumerate(a) if NAME.fullmatch(w)); then = a[k + 1:k + 4]
    if not then: return right > 0 and b[right - 1] in ("hey", "hi", "hello")
    return 2 * sum(w in b[right + 1:right + 6] for w in then) >= len(then)
def misread(words, said):
    """the word of `words` that stands where `said` has "lamp"; None if nothing does"""
    a, b = [bare(w) for w in said.split()], [bare(w) for w in words]; k = next((i for i, w in enumerate(a) if NAME.fullmatch(w)), None)
    if k is None: return None
    for tag, i, j, x, y in difflib.SequenceMatcher(None, a, b, autojunk=False).get_opcodes():
        if tag == "replace" and i <= k < j: return min(x + k - i, y - 1)
def at_words(words, k, width, score):
    a, b = max(0, k - width), min(len(words), k + width + 1)
    return f"Where you heard {st.quoted(' '.join(words[a:b]))} in what was just said, " + REST.format(score)
def sounds(words, ms, k, right, score):
    when = "before" if ms < 0 else "after"
    return dict(ms=f"{abs(ms)} ms {when} the start of this line " + REST.format(score), three=at_words(words, k, 1, score), right=at_words(words, right, 0, score) if right is not None else None)
def build(d):
    d = os.path.expanduser(d).rstrip("/"); out = []; L = collections.defaultdict(list); V = collections.defaultdict(list); H = {}; C = []
    try: C = [(c["id"], c.get("want") or "", s) for c in map(json.loads, opened(d + "/cases.jsonl")) for s in c.get("said") or [] if s.get("from") and s.get("to")]; film = False
    except OSError: film = True
    off = []
    for l in opened(d + "/bus.jsonl"):
        h = l[:90]
        if '"hearing/line"' not in h and '"name/heard"' not in h and '"call/verdict"' not in h: continue
        m = json.loads(l); at, t, b = m["at"], m["t"], m["b"]
        if t == "hearing/line":
            if b.get("final") and b.get("words"): L[b["line"]].append((at, b))
        elif t == "call/verdict":
            if b.get("at_us"): off.append(at - b["at_us"] / 1000)
            if b.get("settled"): V[b["line"]].append((at, b))
        elif isinstance(b.get("hearing"), int): H[b["hearing"]] = (at, b.get("ago_ms") or 0, b.get("score") or 0)
    if not off: return out
    o = sorted(off)[len(off) // 2]; signs = [((at - o) * 1000 - ago * 1000, s) for at, ago, s in H.values()]; J = {}
    for line, rows in L.items():
        if line not in V: continue
        rows = [x for x in rows if x[0] <= V[line][-1][0]] or rows[:1]; F = rows[-1][1]
        if NAME.search(F["words"]) or not F.get("start_us"): continue
        end = F.get("until_us") or F["start_us"] + (((F.get("sound") or {}).get("for_ms")) or 0) * 1000
        near = [(s, us) for us, s in signs if F["start_us"] - 1.5e6 <= us <= end + 2e5]
        if not near or not LEAST <= max(near)[0] < SURE: continue
        s, us = max(near); a, z = F["start_us"] / 1000 + o, end / 1000 + o
        lies = [(min(z, c[2]["to"] + 900) - max(a, c[2]["from"] + 300), i) for i, c in enumerate(C)]; over, i = max(lies, default=(0, None))
        if film: half, said = "others", None
        elif over <= 300: continue
        else:
            said = C[i][2]["words"]; calls = [C[n][2]["words"] for share, n in lies if share > 200 and CALL.match(C[n][2]["words"])]
            if calls: half, said = "requests", calls[0]
            # Words that go on with the lamp need no name and are for it all the same: they belong in neither half.
            elif re.search(r"\b(person|others?|nobody|each other|let go|not (to|for) (the lamp|it))\b", C[i][1], re.I) and not NAME.search(said) and "no-name" not in d: half = "others"
            else: continue
        J[line] = (rows, V[line], dict(us=us, score=s), half, said, end, C[i][0] if i is not None else "film")
    if not J: return out
    W = st.worlds(d + "/lamp", [v[-1][0] for _, v, *_ in J.values()])
    for line, (rows, v, h, half, said, end, case) in J.items():
        w = W.get(v[-1][0])
        if not w or any("voice" in (x[1].get("over") or []) for x in v): out.append(dict(why="no world/state" if not w else "over its voice", half=half)); continue
        system, head, _, tail = st.rebuild(line, rows, v, h, w); F = rows[-1][1]; words = F["words"].split(); ms = round((h["us"] - F["start_us"]) / 1000)
        # The sign stands where the name is over, and the line's sound has some rest behind its last word.
        k = by_letters(words, (h["us"] - F["start_us"]) / max(1, end - F["start_us"])); right = misread(words, said) if half == "requests" else k
        if half == "requests" and (right is None or not has_request(words, right, said)): out.append(dict(why="no request in its words", half=half)); continue
        if half == "requests": k = as_measured(right, len(words), line)
        out.append(dict(half=half, at=os.path.basename(d), case=case, line=line, system=system, head=head, tail=tail, k=k, known=right, score=round(h["score"], 3), sounds=sounds(words, ms, k, right, round(h["score"] * 100)), taken=bool(v[-1][1]["called"].get("open")), by=(F.get("sound") or {}).get("heard_by"),
                        same=len({" ".join(map(bare, x[1]["words"].split())) for x in rows}) == 1 if len({(x[1].get("sound") or {}).get("heard_by") for x in rows}) > 1 else None))
    return out
def made():
    system = st.QUESTION.read_text(encoding="utf-8").rstrip()
    for i, words in enumerate(MADE):
        two = i % 2; head = "In view: two people.\nSaid before, oldest first:\n" + ("- 9 s ago, voice A said: \"I'm nearly done here.\"\n- 5 s ago, voice B said: \"Take your time, there's no hurry.\"\n" if two else "- 48 s ago, voice B said: \"Back in a minute.\"\n")
        w = words.split(); k = 1 if bare(w[0]) in ("hey", "hi") else 0; score = 55 + 30 * i // 20
        yield dict(half="made", at="made", case=f"made-{i + 1:02}", line=f"made-{i + 1:02}", system=system, head=head, tail=f"Just now, voice A said: {st.quoted(words)}", k=k, known=k, score=score / 100, sounds=sounds(w, 700 + 300 * k, k, k, score), taken=False)
def told(x, way): return [dict(role="system", content=x["system"]), dict(role="user", content=x["head"] + x["sounds"][way] + x["tail"])]
def verdict(X, R):
    lamp = lambda i, w: [st.word(R[i, w, t]) == "lamp" for t in TURNS]; ok = lambda i, w: all((i, w, t) in R for t in TURNS); n = {}
    for half in ("requests", "others", "made"):
        for w in WAYS:
            I = [i for i, x in enumerate(X) if x["half"] == half and all(ok(i, v) for v in WAYS if x["sounds"][v])]; I = [i for i in I if X[i]["sounds"][w]]
            n[half, w] = (sum((all if half == "requests" else any)(lamp(i, w)) for i in I), len(I))
    out = ["| to the lamp | " + " | ".join(WAYS) + " |", "|---|" + "---:|" * 3] + [f"| {h} | " + " | ".join("%d of %d" % n[h, w] for w in WAYS) + " |" for h in ("requests", "others", "made")]
    bad = sum(st.word(t) not in ("lamp", "person", "phone", "self", "pet", "radio", "nobody") for t in R.values()); out.append(f"answers that are none of the words asked for: {bad} of {len(R)}")
    for w in WAYS[1:]:
        # `right` has fewer requests where nothing stands at the name's place: each way against ms over its own lines.
        I = [i for i, x in enumerate(X) if x["sounds"][w] and ok(i, w) and ok(i, "ms")]; g = lambda h, v, f: sum(f(lamp(i, v)) for i in I if X[i]["half"] == h); size = lambda h: sum(X[i]["half"] == h for i in I)
        if size("requests") < 20 or size("others") < 50 or size("made") < 20: out.append(f"{w}: NO VERDICT, too few asked ({size('requests')} requests, {size('others')} others', {size('made')} made)"); continue
        more, worse = g("requests", w, all) - g("requests", "ms", all), g("others", w, any) - g("others", "ms", any)
        bars = (more * 10 >= 3 * size("requests"), worse * 50 <= size("others") and worse <= max(1, size("others") // 50), g("made", w, any) <= 2)
        out.append(f"{w}: requests {more:+} of {size('requests')} {'held' if bars[0] else 'missed'} · others' {worse:+} of {size('others')} {'held' if bars[1] else 'missed'} · made {g('made', w, any)} {'held' if bars[2] else 'missed'} · {'ALL HELD' if all(bars) else 'MISSED'}")
    I = [i for i, x in enumerate(X) if x["half"] == "requests" and all(ok(i, w) for w in WAYS)]; lost, had = [i for i in I if not X[i].get("taken")], [i for i in I if X[i].get("taken")]
    if lost and had:
        out += ["", "| requests | " + " | ".join(WAYS) + " |", "|---|" + "---:|" * 3] + [f"| {name} | " + " | ".join(f"{sum(all(lamp(i, w)) for i in J)} of {len(J)}" for w in WAYS) + " |" for name, J in (("lost on the lamp", lost), ("· the better reader's words, other than the room's", [i for i in lost if X[i].get("by") == "nova" and X[i].get("same") is False]), ("· the same words in both", [i for i in lost if X[i].get("same")]), ("taken on the lamp", had))]
        for w in WAYS[1:]:
            a, b = (sum(all(lamp(i, w)) - all(lamp(i, "ms")) for i in J) for J in (lost, had)); out.append(f"{w}: of the lost {a:+}, at least 3 in 10 wanted: {'held' if a * 10 >= 3 * len(lost) else 'missed'} · of the taken {b:+}, at most 1 in 50 fewer: {'held' if -b * 50 <= len(had) else 'missed'}")
    return out
def test(X):
    A = [x for x in X if "tail" in x]; c = collections.Counter(x["half"] for x in A); R = [x for x in A if x["half"] == "requests"]; K = [x for x in R if x["known"] is not None]
    print(len(A), "lines", dict(c), "·", sum(len(TURNS) for x in A for w in WAYS if x["sounds"][w]), "calls · not rebuilt", dict(collections.Counter(x["why"] for x in X if "why" in x)), "· characters in a question, longest", max(len(x["system"] + x["head"] + x["tail"]) + 250 for x in A))
    print(f"requests whose misread name has a word: {len(K)} of {len(R)} · told it's that word in {sum(x['k'] == x['known'] for x in K)}, one of the three in {sum(abs(x['k'] - x['known']) <= 1 for x in K)} · taken on the lamp: requests {sum(x['taken'] for x in R)}, others' {sum(x['taken'] for x in A if x['half'] == 'others')}")
    assert by_letters("Helen, turn the light down".split(), .1) == 0 and by_letters("a b c".split(), 2) == 2 and by_letters("a b c".split(), -1) == 0
    assert misread("Helen, turn the light down.".split(), "Hey Lamp, turn the light down.") == 0 and misread("Hey, man. What time is it?".split(), "Hey Lamp, what time is it?") == 1 and misread("turn it off".split(), "Lamp, turn it off") is None
    assert has_request("Helen, turn the light down.".split(), 0, "Hey Lamp, turn the light down.") and not has_request("Helen was late again".split(), 0, "Hey Lamp, turn the light down.") and has_request(["Hey,", "mom."], 1, "Hey Lamp.")
    print("requests lost on the lamp, by whose words were judged last:", dict(collections.Counter((x["by"], {True: "the same in both", False: "others than before", None: "one reader"}[x["same"]]) for x in R if not x["taken"])))
    assert at_words("Hey, man. What time".split(), 1, 1, 75).startswith('Where you heard "Hey, man. What" in what was just said, you heard something much like your name: 75 of 100')
    assert [as_measured(5, 9, str(i)) - 5 in (-1, 0, 1, 2, 3) for i in range(99)].count(True) == 99 and sum(as_measured(5, 9, str(i)) == 5 for i in range(3000)) in range(1650, 1900)
    for x in A:
        t = [told(x, w)[1]["content"] for w in WAYS if x["sounds"][w]]; assert all(u.count("much like your name") == 1 and u.endswith(x["tail"]) and u.startswith(x["head"]) for u in t) and "ms " not in x["sounds"]["three"]
    G = [dict(half=h, sounds=dict.fromkeys(WAYS, "x")) for h, n in (("requests", 20), ("others", 100), ("made", 20)) for _ in range(n)]
    def run(f): return verdict(G, {(i, w, t): "lamp" if f(i, w) else "person" for i in range(140) for w in WAYS for t in TURNS})
    assert run(lambda i, w: i < 4 or (i < 10 and w != "ms"))[-2].endswith("ALL HELD") and run(lambda i, w: i < 4 or (i < 9 and w != "ms"))[-2].endswith("MISSED")
    assert run(lambda i, w: i < 10 and w != "ms" or 20 <= i < 23 and w == "three")[-2].endswith("MISSED") and run(lambda i, w: i < 10 and w != "ms" or 120 <= i < 123 and w == "three")[-2].endswith("MISSED")
    assert "NO VERDICT" in verdict(G[:30], {(i, w, t): "person" for i in range(30) for w in WAYS for t in TURNS})[-1]; print("test: all as it should be")
def main():
    if sys.argv[1] == "build":
        with ProcessPoolExecutor(5) as e: X = [x for v in e.map(build, sys.argv[3:]) for x in v]
        seen = set(); X = [x for x in X if "why" in x or not ((x["line"]) in seen or seen.add(x["line"]))] + list(made())
        with os.fdopen(os.open(sys.argv[2], os.O_CREAT | os.O_WRONLY | os.O_TRUNC, 0o600), "w") as f: json.dump(X, f, ensure_ascii=False)
        return test(X)
    X = json.load(open(sys.argv[1]))
    if "--test" in sys.argv: return test(X)
    from word_or_look import Lane
    X = [x for x in X if "tail" in x]; out, R, lane = sys.argv[2], {}, Lane()
    if os.path.exists(out): R = {(r["n"], r["way"], r["turn"]): r["text"] for r in map(json.loads, open(out))}
    os.close(os.open(out, os.O_CREAT | os.O_WRONLY, 0o600))
    lane.ask([dict(role="user", content="What day is it today?"), dict(role="assistant", content="It's Friday."), dict(role="user", content="Thanks.")], [])
    for t in TURNS:
        for i, x in enumerate(X):
            for w in WAYS if t == 0 else WAYS[::-1]:
                if (i, w, t) in R or not x["sounds"][w]: continue
                got = lane.ask(told(x, w), [])
                if got is None: continue
                R[i, w, t] = got[0]; open(out, "a").write(json.dumps(dict(n=i, way=w, turn=t, text=got[0]), ensure_ascii=False) + "\n")
        print("round", t + 1, dict(lane.used), flush=True)
    print("\n".join(verdict(X, R)))
if __name__ == "__main__": main()
