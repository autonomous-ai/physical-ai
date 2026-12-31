"""lost_at_which_step.py [-v] RUN…     lost_at_which_step.py --test
"I call it, and it's there": of every played call by name that wasn't answered in time, the first step at which it was lost (hear-m2, 8246642519 on #13331, 31 December). By the record alone, whatever anybody has read out of it before. In the order in which a call goes:

| step | lost there, if |
|---|---|
| no line | the ear made no line of that time: it heard nobody, was shut, or the record has a hole |
| no sign, no name | the name's ear gave no sign of 0.5 and more, or took it back, and no reading of a line there has "Lamp" |
| a sign, no name | it had a sign, sure (0.9) or not, and no reading has "Lamp" |
| read, not taken | "Lamp" was read, and the line wasn't settled as called; beside it whom it was taken to be said to |
| taken without its question | only a line without half of the question's words was taken; not for a call that asks nothing |
| taken, not answered | the voice never had the first words of an answer to it |
| late | they came more than 15 s behind the call's last word |

What isn't lost is answered, with its seconds. Beside each step, how many of these calls lay under the lamp's own voice. A call is a played line that begins with "Lamp", or a greeting and "Lamp".
The beginning of an answer is `voice/now` without `owed`. A record without that topic (all before 31 December) has `voice/line`, which comes when the answer has been played out: then it's the first sound that left the speaker (`speaker/played`), or the first of the lamp's own voice in `ears/level`, between the
line's last word on whom it was for and that end; and only where neither is told, the end itself. The print says which, and how often. Names of cases, times and counts; with -v every call; no word of anybody's."""
import sys, os, re, statistics as st, collections
from bare_greeting import find, LAMP, T
from both_ears import cases, own, half, BEHIND, LATE, WITHIN
from lines import messages
TOPICS = ("hearing/line", "call/verdict", "voice/now", "voice/line", "name/heard", "ears/level", "speaker/played"); SIGN, SURE = .5, .9
CALL = re.compile(r"^\W*((hey|hi|hello|ok|okay|good (morning|evening|afternoon|night))\W+)?lamp\b", re.I)
STEPS = ("no line", "no sign, no name", "a sign, no name", "read, not taken", "taken without its question", "taken, not answered", "late", "answered")
def record(d):
    """The play's own bus file; a topic it leaves out comes from the lamp's files beside it."""
    M = list(messages(find(d), TOPICS)); less = tuple(set(TOPICS) - {m[1] for m in M}); beside = os.path.join(d, "lamp")
    return sorted(M + (list(messages(beside, less)) if less and os.path.isdir(beside) else []), key=lambda m: m[0])
def read(C, M):
    """[(case, when, step, the surest sign, said to, seconds to the answer or None, under its own voice)], and by what an answer's beginning is known"""
    calls = [(c["id"], s) for c in C for s in c.get("said") or [] if s.get("from") and CALL.search(s["words"])]
    L, now, whole, N, O, has = {}, {}, {}, {}, [], False
    for n, (at, t, b) in enumerate(M):
        if t == "voice/now": has = True; b.get("answers") and not b.get("owed") and now.setdefault(b["answers"], at)
        elif t == "voice/line": b.get("answers") and whole.setdefault(b["answers"], at)
        elif t == "ears/level": b.get("own_voice") and O.append(at)
        elif t == "speaker/played": b.get("of") and (b.get("level") or 0) > .001 and O.append(at)
        elif t == "name/heard":
            # One hearing is told several times, and its last word may take it back with a 0.
            x = N.setdefault(b.get("hearing") or -n, [at - (b.get("ago_ms") or 0), 0]); x[1] = 0 if not b.get("score") else max(x[1], b["score"])
        else:
            x = L.setdefault(b["line"], dict(a=at, z=at, w=set(), name=False, open=False, to=None, final=False))
            if t == "hearing/line": x["z"] = x["z"] if x["final"] else at; x["final"] = x["final"] or bool(b.get("final")); x["w"] |= own(b.get("words") or ""); x["name"] |= bool(LAMP.search(b.get("words") or ""))
            elif b.get("settled"): x["known"] = at; x["open"] = bool(b["called"].get("open")); x["to"] = b.get("said_to")
    # Without `voice/now`: from the first of its own voice on, behind the verdict and before the answer's end.
    first = {l: next((at for at in O if L.get(l, {}).get("known", end) <= at <= end), end) for l, end in whole.items()}; begun, out = now if has else first, []
    for n, (i, s) in enumerate(calls):
        a, z, q = s["from"], s["to"], own(s["words"]); until = min([z + LATE] + [o["from"] for _, o in calls[n + 1:n + 2]])
        over = {l for l, x in L.items() if x["z"] >= a and x["a"] <= z + BEHIND}
        its = {l for l, x in L.items() if x["z"] >= a + 300 and x["a"] <= until and half(q, x["w"])} if q else over
        sign = max((v for at, v in N.values() if a - 300 <= at <= z + 500), default=0); name = any(L[l]["name"] for l in its | over)
        on, other = [l for l in its if L[l]["open"]], [l for l in over - its if L[l]["open"]]; wait = min(((begun[l] - z) / 1000 for l in on if begun.get(l, 0) > a), default=None)
        if on: step = "taken, not answered" if wait is None else "late" if wait > WITHIN / 1000 else "answered"
        elif other: step = "taken without its question"
        elif name: step = "read, not taken"
        else: step = "a sign, no name" if sign >= SIGN else "no sign, no name" if its | over else "no line"
        out.append((i, a, step, sign, next((L[l]["to"] for l in its | over if L[l]["name"] and L[l]["to"]), None) if step == "read, not taken" else None, wait, any(a <= at <= z for at in O)))
    return out, "voice/now" if has else f"its first sound, {sum(first[l] < whole[l] for l in whole)} of {len(whole)} answers, the others by their end"
def show(name, R, by, all_=False):
    n = collections.Counter(x[2] for x in R); waits = [x[5] for x in R if x[5] is not None]
    print(f"\n**{name}: {len(R)} calls, {n['answered']} answered in time, {len(R) - n['answered']} lost**" + (f" · from the call's last word to its answer's first words, not yet heard, {st.median(waits):.1f} s in the middle" if waits else "") + ("" if by == "voice/now" else f" · NO `voice/now` in this record: an answer's beginning by {by}"))
    if len(R) > n["answered"]: print("| lost at | calls | of these, sure of the name | under its own voice | which |\n|---|---:|---:|---:|---|")
    for step in STEPS[:-1]:
        X = [x for x in R if x[2] == step]
        if X: print(f"| {step} | {len(X)} | {sum(x[3] >= SURE for x in X)} | {sum(x[6] for x in X)} | " + ", ".join(x[0] + (f" ({x[4]})" if x[4] else "") + (f" {x[5]:.0f} s" if step == "late" else "") for x in X) + " |")
    if all_: print("\n".join(f"  {T(x[1])} {x[0]:12} {x[2]:27} name {x[3]:.2f}{'' if x[5] is None else f'  {x[5]:.1f} s'}{'  under its own voice' if x[6] else ''}" for x in R))
    return n
def test():
    A, ASK = 100000, "Hey Lamp, what is seven times eight?"; C = lambda w=ASK: [{"id": "c-1", "said": [{"from": A - 6000, "to": A - 1000, "words": "The lamp stood by the window."}, {"from": A, "to": A + 3000, "words": w}]}]
    line = lambda w, l="l", at=A + 3300, **k: (at, "hearing/line", {"line": l, "words": w, "final": True} | k); sign = lambda v, at=A + 900, **k: (at, "name/heard", {"score": v, "ago_ms": 200} | k)
    verdict = lambda o, l="l", **k: (A + 3500, "call/verdict", {"line": l, "settled": True, "called": {"open": o}} | k); now = lambda s, l="l", **k: (A + 3000 + int(s * 1000), "voice/now", {"answers": l} | k)
    step = lambda *M, w=ASK: read(C(w), sorted(M, key=lambda m: m[0]))[0]
    good = "Hey Lamp, what is 7 times 8?"
    for M, want in (((), "no line"), ((sign(.95),), "a sign, no name"), ((line("what is 7 times 8"), verdict(False)), "no sign, no name"), ((line("what is 7 times 8"), sign(.6), verdict(False)), "a sign, no name"),
                    ((line(good), verdict(False, said_to="somebody")), "read, not taken"), ((line("they moved the shelves"), verdict(True)), "taken without its question"), ((line(good), verdict(True)), "taken, not answered"),
                    ((line(good), verdict(True), now(.1, owed=True)), "taken, not answered"), ((line(good), verdict(True), now(.1, owed=True), now(16)), "late"), ((line(good), verdict(True), now(1.4)), "answered")):
        got = step(*M, (1, "voice/now", {})); assert len(got) == 1 and got[0][2] == want, (want, got)
    assert step(line(good), verdict(False, said_to="somebody"))[0][4] == "somebody" and step(line(good), verdict(True), now(1.4))[0][5] == 1.4
    # A sign taken back is none; told twice it's one; long before the call it's another's.
    assert step(line("hm"), sign(.95, hearing=7), sign(0, at=A + 1500, hearing=7))[0][2] == "no sign, no name" and step(line("hm"), sign(.4, hearing=7), sign(.7, at=A + 1200, hearing=7))[0][2:4] == ("a sign, no name", .7) and step(line("hm"), sign(.95, at=A - 4000))[0][2] == "no sign, no name"
    # A call and no more: whatever line lies over it is its line. Good morning calls; "the lamp stood" doesn't.
    assert step(line("Hey Lamp."), verdict(True), now(.8), w="Hey Lamp.")[0][2] == "answered" and step(line("Hey Lamp."), verdict(False), w="Hey Lamp.")[0][2] == "read, not taken" and step(w="Good morning, Lamp.")[0][2] == "no line"
    # Taken at first and given back; answered by an earlier answer of the same line's id: no.
    assert step(line(good), (A + 2000, "call/verdict", {"line": "l", "settled": True, "called": {"open": True}}), verdict(False))[0][2] == "read, not taken" and step(line(good), verdict(True), now(-4))[0][2] == "taken, not answered"
    M = [line(good), verdict(True), (A + 9000, "voice/line", {"answers": "l"}), (A + 1000, "ears/level", {"level_db": -40, "floor_db": -55, "own_voice": True})]; R, has = read(C(), sorted(M, key=lambda m: m[0])); assert "0 of 1" in has and R[0][2] == "answered" and R[0][5] == 6 and R[0][6]
    # Its voice begins at 2 s behind the call and goes on for twenty; what it said before the line was known isn't the answer.
    M = [line(good), verdict(True), (A + 25000, "voice/line", {"answers": "l"})] + [(A + at, "ears/level", {"level_db": -40, "floor_db": -55, "own_voice": True}) for at in (3400, 5000, 9000, 24000)]; R, by = read(C(), sorted(M, key=lambda m: m[0])); assert "1 of 1" in by and R[0][2] == "answered" and R[0][5] == 2, (R, by)
    # The same by the speaker alone; silence it plays is no sound.
    M = [line(good), verdict(True), (A + 25000, "voice/line", {"answers": "l"})] + [(A + at, "speaker/played", {"of": "x", "level": v}) for at, v in ((4000, 0), (6500, .02), (20000, .03))]; R, by = read(C(), sorted(M, key=lambda m: m[0])); assert "1 of 1" in by and R[0][5] == 3.5, (R, by)
    n = show("made up", [x for M in ((), (line(good), verdict(True), now(1)), (line(good), verdict(False, said_to="somebody"))) for x in step(*M)], "voice/now", True); assert n["answered"] == 1 and sum(n.values()) == 3
    print("test: all as it should be")
if __name__ == "__main__":
    A = [x for x in sys.argv[1:] if x != "-v"]
    if A == ["--test"]: test(); sys.exit()
    if not A: sys.exit(__doc__)
    total = collections.Counter()
    for r in A:
        d = os.path.expanduser(r.rstrip("/")); R, by = read(cases(d), record(d)); total += show(os.path.basename(d), R, by, "-v" in sys.argv)
    if len(A) > 1: print(f"\n**together: {sum(total.values())} calls, {total['answered']} answered in time** · " + " · ".join(f"{step} {total[step]}" for step in STEPS[:-1] if total[step]))
