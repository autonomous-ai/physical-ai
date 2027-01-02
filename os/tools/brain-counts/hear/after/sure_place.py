#!/usr/bin/env python3
"""sure_place.py [calls=RUN…] [people=BUSFOLDER…]     sure_place.py --test
Does a sure hearing of the name lie on a greeting in the words, in calls that were lost and not in lines among people? No model. Counts, line numbers and places; no word of anybody's.
The lines are the ones sure_unwritten.py picks (0.9 and more, no "lamp" in the last reading, by the same arguments), so a play that isn't in sure_unwritten.jsonl can be added.
The place is the lamp's own: `name_in_line.word` of the first running reading that carries it (the first word not over as the name sounded, by the reader's word times). A line without one is counted as not placed.
"On a greeting": that word, the one before or the one behind is hey, hi, hello or "good morning/evening". A greeting run into the name as one word isn't seen.
By chance: the same "that word or one beside it" tried at every word of the same reading; the share that lands on a greeting, summed over the lines.
Bar, written before any run: of the lost calls that are placed at least 3 in 4 on a greeting and at least 1 in 4 of them more than by chance, and of the placed lines among people not taken today at most 1 in 5.
No verdict with fewer than 5 lost calls or 10 lines among people placed."""
import sys, os, re
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sure_unwritten import cases, folder, rows, one
GREET = {"hey", "hi", "hello"}
bare = lambda w: re.sub(r"[^a-z]", "", w.lower())
def greetings(words):
    w = [bare(x) for x in words]
    good = [i for i, x in enumerate(w[:-1]) if x == "good" and w[i + 1] in ("morning", "evening")]
    return sorted({i for i, x in enumerate(w) if x in GREET} | set(good) | {i + 1 for i in good})
def place(M, line):
    """(word, words in that reading, places of greetings in it) or None"""
    for at, t, b in M:
        if t == "hearing/line" and b["line"] == line and b.get("name_in_line") and b.get("words"):
            w = b["words"].split(); return b["name_in_line"]["word"], len(w), greetings(w)
    return None
def final_greets(M, line):
    got = [b["words"] for at, t, b in M if t == "hearing/line" and b["line"] == line and b.get("words")]
    return greetings(got[-1].split()) if got else []
def kind(p):
    if p is None: return "not placed"
    k, n, g = p
    return "on a greeting" if any(abs(i - k) <= 1 for i in g) else "greeting elsewhere" if g else "no greeting"
def by_chance(p):
    k, n, g = p
    return sum(any(abs(i - j) <= 1 for i in g) for j in range(n)) / n
KINDS = ("on a greeting", "greeting elsewhere", "no greeting", "not placed")
def sums(R):
    out = ["| | lines | " + " | ".join(KINDS) + " |", "|---|---:|" + "---:|" * len(KINDS)]
    groups = (("calls by name, lost", [r for r in R if r["call"] and not r["taken"]]), ("calls by name, taken", [r for r in R if r["call"] and r["taken"]]),
              ("among people, not taken", [r for r in R if not r["call"] and not r["taken"]]), ("among people, taken", [r for r in R if not r["call"] and r["taken"]]))
    for name, g in groups: out.append(f"| {name} | {len(g)} | " + " | ".join(str(sum(r["kind"] == k for r in g)) for k in KINDS) + " |")
    for name, g in groups:
        P = [r for r in g if r["kind"] != "not placed"]
        out.append(f"{name}: placed {len(P)} of {len(g)}, on a greeting {sum(r['kind'] == 'on a greeting' for r in P)}, by chance {sum(r['chance'] for r in P):.1f}")
    lost, people = ([r for r in groups[i][1] if r["kind"] != "not placed"] for i in (0, 2))
    (a, c), (b, d) = ((sum(r["kind"] == "on a greeting" for r in P), len(P)) for P in (lost, people))
    if c < 5 or d < 10: return out + [f"NO VERDICT: too few placed (lost {c}, need 5; among people {d}, need 10)"]
    over = a - sum(r["chance"] for r in lost)
    word = lambda ok: "held" if ok else "missed"
    return out + [f"lost calls on a greeting {a} of {c} (bar 3 in 4: {word(4 * a >= 3 * c)}) · over chance by {over:.1f} lines (bar a quarter of {c}: {word(4 * over >= c)}) · among people {b} of {d} (bar 1 in 5: {word(5 * b <= d)})"]
def test():
    E = lambda t, **b: (0, t, b); N = lambda l, w, k: E("hearing/line", line=l, words=w, name_in_line=dict(word=k))
    M = [N("a", "Hey man what", 1), E("hearing/line", line="a", words="Hey man what time", final=True), N("b", "I said hello to them and left", 6), N("c", "the man is here", 1), E("hearing/line", line="d", words="x y")]
    assert [kind(place(M, l)) for l in "abcd"] == list(KINDS)
    assert greetings("Good morning, and good luck".split()) == [0, 1] and final_greets(M, "a") == [0]
    assert kind((2, 5, greetings("good morning man are you".split()))) == "on a greeting"
    assert by_chance((1, 8, [0])) == 0.25 and by_chance((0, 2, [0])) == 1
    call, other = dict(call="c", taken=False, kind="on a greeting", chance=0.25), dict(call=None, taken=False, kind="no greeting", chance=0.0)
    got = sums([call] * 5 + [other] * 10)[-1]
    assert "5 of 5 (bar 3 in 4: held)" in got and "by 3.8 lines" in got and got.count("held") == 3
    assert "missed" in sums([dict(call, chance=1.0)] * 5 + [other] * 10)[-1]
    assert "NO VERDICT" in sums([call] * 4 + [other] * 10)[-1] and "NO VERDICT" in sums([call] * 5 + [other] * 9 + [dict(other, kind="not placed")])[-1]
    print("test: all as it should be")
def main():
    if "--test" in sys.argv: return test()
    R = []
    for arg in sys.argv[1:]:
        kind_, d = arg.split("=", 1); d = d.rstrip("/"); name = d.split("/")[-2] if kind_ == "people" else os.path.basename(d); C = []
        if kind_ == "calls":
            C = [(c["id"], s["from"], s["to"]) for c in rows(one(d, "cases.jsonl")) for s in c.get("said") or [] if s.get("from") and re.match(r"\W*((hey|hi|hello)\W+)?lamp\b", s["words"], re.I)]
            M = folder(d + "/lamp")
        else: M = folder(d)
        seen = set()
        for r in cases(M, C):
            if r["line"] in seen or (kind_ == "calls" and not r["call"]): continue
            seen.add(r["line"]); p = place(M, r["line"]); r = dict(r, at=name, kind=kind(p), chance=by_chance(p) if p else 0.0); R.append(r)
            print(name, r["line"].rsplit("-", 1)[-1], r["call"] or "-", r["kind"], "| word", "%d of %d, greetings at %s" % p if p else "-", "| greetings in the last reading at", final_greets(M, r["line"]))
    print("\n".join(sums(R)))
if __name__ == "__main__": main()
