"""both_ears.py [-v] --today RUN RUN --new RUN RUN     both_ears.py --test
The same calls with today's ear and with the new one, on one evening (`soft20` and `over-talk20`, one play of each with either ear): how many are heard and answered over both lists together, and how often does the lamp take something nobody meant for it?
Heard: a line with at least half of its question's own words is settled as called. A number counts as the same word in letters and in digits: `strict_calls.py` and `soft20.py` lose "seven times eight" once it is written "7 times 8".
Answered: the voice has the first words of an answer to that line within 15 s of the call's last word (`voice/now` without `owed`). `voice/line` comes only once an answer has been played out, so by it a long one is late; it says here whether one was said to its end, beside.
False: a line settled as called, begun or going on while a list ran, that has no half of a call's words and lies beside no call: over before the call began, or begun 2.5 s and more behind it. The others' talk behind the question is in it: that isn't meant for the lamp either. And false wherever it lies: a line with half the words of one of the others' sentences, and neither the name nor half of a question's (hear-m2, 8246867621: in 19 of the 20 cases of `over-talk20` a sentence of theirs begins within those 2.5 s). Any other line over the call that has lost its words is told apart, "its words lost": neither won nor false.
BAR, the PM's of 31 Dec 12:16, before any play: over both lists together more calls heard and answered with the new ear than with today's, and not more false lines. HELD: it acts through the night. MISSED: it only listens.
No verdict: a call played with one ear and not with the other, under 18 of 20 of a list, a topic missing in a record, or the calls of a list 3 dB and more apart at the lamp between the two.
At one or two calls more it's within what a second play of the same ear can bring, and the print says so; the bar isn't moved by it. Numbers and the calls' own names; with -v each call, no word but the list's own."""
import sys, os, re, gzip, json, statistics as st
from bare_greeting import find, LAMP, T
from lines import messages
from soft_or_not import clips, STOP
ONES = "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split(); TENS = "twenty thirty forty fifty sixty seventy eighty ninety".split()
NUM = {w: str(i) for i, w in enumerate(ONES)} | {w: str(20 + 10 * i) for i, w in enumerate(TENS)} | {"hundred": "100", "color": "colour", "x": "times", "×": "times", "*": "times", "+": "plus", "-": "minus", "−": "minus"}
TOPICS = ("hearing/line", "call/verdict", "voice/now", "voice/line"); BEHIND, LATE, WITHIN = 2500, 12000, 15000
def one_way(w):
    """"centimetres" and "centimeters", "colour" and "color", "grey" and "gray": a reader writes them either way (hear-m2, 8249721243)."""
    return re.sub(r"(?<=[a-z]{3})our(s?)$", r"or\1", re.sub(r"(?<=[a-z])tre(s?)$", r"ter\1", w)).replace("gray", "grey")
def own(words):
    words = re.sub(r"\ba hundred\b|\bone hundred\b", "hundred", words.lower()); words = re.sub(r"(?<=\d)\s*([-−+x×*])\s*(?=\d)", r" \1 ", words)
    return {one_way(NUM.get(w, w)) for w in re.findall(r"[a-z0-9']+|(?<=\s)[-−+×*](?=\s)", words)} - STOP
def half(asked, heard): return 2 * len(asked & heard) >= len(asked)
def record(d):
    """The play's own bus file; a topic it leaves out comes from the lamp's files beside it (`lamp/`), if they are there."""
    M = list(messages(find(d), TOPICS)); less = tuple(set(TOPICS) - {m[1] for m in M}); beside = os.path.join(d, "lamp")
    return sorted(M + (list(messages(beside, less)) if less and os.path.isdir(beside) else []), key=lambda m: m[0])
def cases(d):
    p = next(d + n for n in ("/cases.jsonl", "/cases.jsonl.gz") if os.path.exists(d + n))
    with gzip.open(p, "rt") if p.endswith(".gz") else open(p) as f: return [json.loads(l) for l in f if l.strip()]
def read(C, M):
    """({case: (heard, answered after s, said whole, line over it whose words are lost)}, false lines, topics seen)"""
    calls = [(c["id"], s) for c in C for s in c.get("said") or [] if s.get("from") and LAMP.search(s["words"])]; every = [s for c in C for s in c.get("said") or [] if s.get("from")]
    L, begun, whole, seen = {}, {}, {}, set()
    for at, t, b in M:
        seen.add(t)
        if t == "voice/now": b.get("answers") and not b.get("owed") and begun.setdefault(b["answers"], at)
        elif t == "voice/line": b.get("answers") and whole.setdefault(b["answers"], []).append(not b.get("cut"))
        else:
            x = L.setdefault(b["line"], dict(a=at, z=at, w=set(), open=False, name=False))
            if t == "hearing/line": x["z"] = at if not x.get("final") else x["z"]; x["final"] = x.get("final") or b.get("final"); x["w"] |= own(b.get("words") or ""); x["name"] |= bool(LAMP.search(b.get("words") or ""))
            elif b.get("settled"): x["open"] = bool(b["called"].get("open"))
    questions = [own(s["words"]) for _, s in calls]; others = [w for s in every if not LAMP.search(s["words"]) and (w := own(s["words"]))]
    theirs = {l for l, x in L.items() if not x["name"] and any(half(w, x["w"]) for w in others) and not any(half(q, x["w"]) for q in questions)}
    out, meant = {}, set()
    for n, (i, s) in enumerate(calls):
        a, z, q = s["from"], s["to"], own(s["words"]); until = min([z + LATE] + [o["from"] for _, o in calls[n + 1:n + 2]])
        its = {l for l, x in L.items() if x["z"] >= a + 300 and x["a"] <= until and half(q, x["w"])}; over = {l for l, x in L.items() if x["z"] >= a and x["a"] <= z + BEHIND} - theirs; meant |= its | over
        on = [l for l in its if L[l]["open"]]; h = [(begun[l], l) for l in on if begun.get(l, 0) > a]; first = min(h, default=None)
        out[i] = (bool(on), (first[0] - z) / 1000 if first else None, bool(first and whole.get(first[1]) and all(whole[first[1]])), not on and any(L[l]["open"] for l in over))
    lo, hi = (min(s["from"] for s in every) - 1000, max(s["to"] for s in every) + 15000) if every else (0, 0)
    return out, [l for l, x in L.items() if x["open"] and l not in meant and x["z"] >= lo and x["a"] <= hi], seen
def judge(today, new):
    """Each: [(name of the list, read(...), median dB of the calls or None)]. Prints, and gives the verdict's word."""
    won = lambda R: {i for _, (O, _, _), _ in R for i, x in O.items() if x[0] and x[1] is not None and x[1] <= WITHIN / 1000}; no = []
    print("| ear | list | calls | heard | heard, answered in 15 s | said to the end | its words lost | false lines | dB |\n|---|---|---:|---:|---:|---:|---:|---:|---:|")
    for ear, R in (("today's", today), ("the new", new)):
        for n, (O, f, seen), db in R:
            V = list(O.values()); print(f"| {ear} | {n} | {len(V)} | {sum(x[0] for x in V)} | {len(won([(n, (O, f, seen), db)]))} | {sum(x[2] for x in V)} | {sum(x[3] for x in V)} | {len(f)} | {'-' if db is None else f'{db:.1f}'} |")
            if set(TOPICS) - seen: no.append(f"{ear}, {n}: no {', '.join(sorted(set(TOPICS) - seen))}")
            if len(V) < 18: no.append(f"{ear}, {n}: {len(V)} calls played")
    if [n for n, *_ in today] != [n for n, *_ in new]: no.append("not the same lists")
    for (n, (O, _, _), a), (_, (P, _, _), b) in zip(today, new):
        if set(O) != set(P): no.append(f"{n}: not the same calls")
        if a is None or b is None or abs(a - b) >= 3: no.append(f"{n}: not as loud with both, or no level")
    A, B = won(today), won(new); f, g = (sum(len(r[1][1]) for r in R) for R in (today, new))
    print(f"heard and answered: {len(A)} with today's, {len(B)} with the new · only with the new: {', '.join(sorted(B - A)) or 'none'} · only with today's: {', '.join(sorted(A - B)) or 'none'} · false lines {f} and {g}")
    word = "no verdict: " + "; ".join(no) if no else "HELD" if len(B) > len(A) and g <= f else "MISSED"
    print("VERDICT", word + ("" if no or abs(len(B) - len(A)) > 2 else ", but by so few that another play may turn it")); return word.split(":")[0]
def test():
    assert own("Hey Lamp, what is seven times eight?") == own("hey lamp what's 7 x 8") - {"what's"} and own("twelve plus thirty") == own("12 + 30") == own("12+30"), (own("7 x 8"), own("12+30"))
    assert own("a hundred minus one") == own("100 - 1") == own("one hundred minus 1") and "-" not in own("a well-known thing - yes")
    assert own("How many centimetres in a metre, and what colour?") == own("how many centimeters in a meter and what color") and own("four hours") == {"4", "hours"} and own("your neighbour") == own("your neighbor")
    say = lambda n, a, w: {"from": a, "to": a + 3000, "words": w}
    def play(n, wrong=(), more=()):
        C, M = [], []
        for k in range(n):
            a = 100000 + k * 40000; l = f"l{k}"; C.append({"id": f"c-{k:02}", "said": [say(0, a - 5000, "We moved the shelves."), say(0, a, "Hey Lamp, what is seven times eight?"), say(0, a + 4000, "He slept on the train.")]})
            M += [(a + 500, "hearing/line", {"line": l, "words": "hey lamp"}), (a + 3500, "hearing/line", {"line": l, "words": "Hey Lamp, what is 7 times 8?", "final": True}), (a + 3600, "call/verdict", {"line": l, "settled": True, "called": {"open": k not in wrong}})]
            if k not in wrong: M += [(a + 3700, "voice/now", {"answers": l, "owed": True}), (a + 5000, "voice/now", {"answers": l}), (a + 25000, "voice/line", {"answers": l, "text": "56."})]
        for k in more: a = 100000 + k * 40000; M += [(a + 6500, "hearing/line", {"line": f"x{k}", "words": "He slept on the train.", "final": True}), (a + 7000, "call/verdict", {"line": f"x{k}", "settled": True, "called": {"open": True}})]
        return read(C, sorted(M, key=lambda m: m[0]))
    O, f, seen = play(20, wrong=(3,), more=(1, 5)); assert O["c-00"] == (True, 2.0, True, False) and O["c-03"] == (False, None, False, False) and sorted(f) == ["x1", "x5"] and seen == set(TOPICS), (O, f, seen)
    r = lambda *a, **k: [("one", play(*a, **k), -37.0)]
    assert judge(r(20, wrong=(1, 2, 3, 4)), r(20)) == "HELD" and judge(r(20), r(20)) == "MISSED" and judge(r(20, wrong=(1,)), r(20, more=(4,))) == "MISSED" and judge(r(20, wrong=(1,), more=(4,)), r(20, more=(6,))).startswith("HELD")
    assert judge(r(17, wrong=(1,)), r(17)) == "no verdict" and judge(r(20, wrong=(1,)), r(19)) == "no verdict" and judge([("one", play(20, wrong=(1,)), -37.0)], [("one", play(20), -33.0)]) == "no verdict"
    O, f, seen = play(20); assert judge([("one", (O, f, seen - {"voice/now"}), -37.0)], r(20)) == "no verdict"
    # One long line of the others over the call, called, without the question: neither heard nor false. The same over before the call: false.
    C = [{"id": "c-1", "said": [say(0, 10000, "Hey Lamp, what is seven times eight?")]}]; on = lambda a, z: [(a, "hearing/line", {"line": "l", "words": "we moved the"}), (z, "hearing/line", {"line": "l", "words": "we moved the shelves", "final": True}), (z + 100, "call/verdict", {"line": "l", "settled": True, "called": {"open": True}})]
    assert read(C, on(6000, 14000))[:2] == ({"c-1": (False, None, False, True)}, []) and read(C, on(9100, 9800))[1] == ["l"] and read(C, on(15600, 16000))[1] == ["l"]
    # The others' own next sentence, right behind the call, taken as well: false, at whatever distance; with the name in it, it isn't.
    C = [{"id": "c-1", "said": [say(0, 10000, "Hey Lamp, what is seven times eight?"), say(0, 13800, "He slept on the train.")]}]; its = [(12900, "hearing/line", {"line": "c", "words": "Hey Lamp, what is 7 times 8?", "final": True}), (13000, "call/verdict", {"line": "c", "settled": True, "called": {"open": True}})]
    for behind in (800, 1600, 2400, 2600):
        for words, wrong in (("he slept on the train", ["l"]), ("Lamp, he slept on the train", [] if behind <= BEHIND else ["l"])):
            M = its + [(13000 + behind, "hearing/line", {"line": "l", "words": words, "final": True}), (16500, "call/verdict", {"line": "l", "settled": True, "called": {"open": True}})]; O, f, _ = read(C, M); assert O["c-1"][0] and f == wrong, (behind, words, f)
    C = [{"id": "c-1", "said": [say(0, 10000, "Hey Lamp, what is seven times eight?")]}]
    # Taken at first and given back: not heard. A question cut out of a long line, begun behind the call: heard, by its words. Answered behind 15 s: not in time.
    M = on(9900, 13000)[:2]; M[1][2]["words"] = "what is 7 times 8"; M += [(13100, "call/verdict", {"line": "l", "settled": True, "called": {"open": True}}), (14000, "call/verdict", {"line": "l", "settled": True, "called": {"open": False}})]; assert not read(C, M)[0]["c-1"][0]
    M = [(20000, "hearing/line", {"line": "c", "words": "what's 7 times 8", "final": True}), (20100, "call/verdict", {"line": "c", "settled": True, "called": {"open": True}}), (28500, "voice/now", {"answers": "c"})]; O, f, _ = read(C, M); assert O["c-1"] == (True, 15.5, False, False) and f == []
    print("test: all as it should be")
if __name__ == "__main__":
    A = [x for x in sys.argv[1:] if x != "-v"]
    if A == ["--test"]: test(); sys.exit()
    if A[:1] != ["--today"] or "--new" not in A or len(A) < 4: sys.exit(__doc__)
    k = A.index("--new"); both = []
    for part in (A[1:k], A[k + 1:]):
        R = []
        for r in part:
            d = os.path.expanduser(r.rstrip("/")); C = cases(d); got = read(C, record(d)); D = [c["db"] for c in clips(d) if c["call"]]; name = re.sub(r"-?\d+$", "", C[0]["id"]) if C else "?"; name = "soft20" if name in ("soft", "normal") else "over-talk20" if name == "over" else name
            R.append((name, got, st.median(D) if D else None))
            if "-v" in sys.argv: print("\n".join([f"{name}, {len(got[1])} false lines"] + [f"  {i:10} {'heard' if x[0] else 'its words lost' if x[3] else 'not heard':14} {'-' if x[1] is None else f'answer begun after {x[1]:.1f} s'}" for i, x in got[0].items()]))
        both.append(sorted(R, key=lambda x: x[0]))
    judge(*both)
