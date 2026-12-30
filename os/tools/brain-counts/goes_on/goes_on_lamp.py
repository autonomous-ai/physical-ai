#!/usr/bin/env python3
"""Does a line go on with the one before it, as the lamp itself asked and answered it: `goes-on30.json`, typed, read from the play's folder.

    goes_on_lamp.py make            writes goes-on30.json from the new lines of goes_on.py
    goes_on_lamp.py FOLDER          the table; no model, no line of anybody's printed but the list's own
    goes_on_lamp.py test

Ten halved questions with their rest, and twenty whole ones with somebody else's words some 1.25 s behind them (0.6 in the list, and
0.65 for the way in), all typed: so none has a number
for a voice, and the words are all there is to go by. `pai-mind` writes to its journal what the question gave and how long it took.

Bars, set before any play:
 - `rest`: a yes in 9 of the 10, nine different ones
 - `neighbour`: no yes in 20. Each takes along an answer that somebody is owed
 - nine in ten of the answers within 0.8 s
Answered in fewer than 9 of the ten or 16 of the twenty: no verdict. That is so where nobody asked (somebody alone at the desk, an answer
already heard), nothing came, it was asked about another line than the one before it, or two answers to one case disagree. Said apart."""
import contextlib
import gzip
import io
import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).parent
SOON_MS = 800
SAID = re.compile(r"pai-mind: line (\S+): whether it is the rest of (\S+): (yes|no answer|no) (?:\(.*\) )?\((\d+) ms\)")


def make():
    sys.path.insert(0, str(HERE))
    import goes_on
    pairs = [("neighbour", *pair) for pair in goes_on.NEW_NEIGHBOUR[:20]]
    for at, pair in enumerate(goes_on.NEW_REST[:10]):
        pairs.insert(at * 3 + 1, ("rest", *pair))
    return [{"id": f"goes-{at:02}", "row": "It answers without a wait", "kind": kind, "want": {"rest": "one answer, to both", "neighbour": "the first one's answer stays"}[kind],
             "say": [[1.0, first], [0.6, then]], "voice": "Samantha", "max": 30, "quiet": 3, "begin": 9, "talk": False} for at, (kind, first, then) in enumerate(pairs, 1)]


def read(folder):
    """Each case of the list once: its id, its kind, and "yes" or "no" with the ms, or why there is neither."""
    folder = pathlib.Path(folder)
    found = {}
    for line in gzip.open(folder / "journal.txt.gz", "rt", errors="replace"):
        if hit := SAID.search(line):
            found.setdefault(hit[1], []).append((hit[2], hit[3], int(hit[4])))
    got = {}
    for line in gzip.open(folder / "cases.jsonl.gz", "rt"):
        case = json.loads(line)
        if case["id"].startswith("goes-"):
            got.setdefault(case["id"], []).extend(asked(case, found))
    return [(case["id"], case["kind"], *one(got.get(case["id"]))) for case in json.loads((HERE / "goes-on30.json").read_text())]


def asked(case, found):
    """What the journal has of its second line, each with whether it was held against its first."""
    listed = next(one for one in json.loads((HERE / "goes-on30.json").read_text()) if one["id"] == case["id"])
    first, second = ({event["b"]["line"] for event in case["events"] if event["t"] == "hearing/line" and event["b"].get("opened") == "typed" and event["b"].get("words") == words}
                     for _, words in listed["say"])
    return [(of in first, word, ms) for its in second for of, word, ms in found.get(its, [])]


def one(answers):
    if answers is None:
        return "not played", None
    if not answers:
        return "not asked", None
    if not all(right for right, _, _ in answers):
        return "asked of another line", None
    words = {word for _, word, _ in answers}
    return (words.pop(), max(ms for _, _, ms in answers)) if len(words) == 1 else ("two answers that disagree", None)


def tell(rows):
    print("| | in the list | answered | yes | no |\n|---|---:|---:|---:|---:|")
    n = {}
    for kind in ("rest", "neighbour"):
        words = [word for _, one, word, _ in rows if one == kind]
        n[kind] = {word: words.count(word) for word in ("yes", "no")}
        print(f"| {kind} | {len(words)} | {sum(n[kind].values())} | {n[kind]['yes']} | {n[kind]['no']} |")
    for case, kind, word, _ in rows:
        if word != {"rest": "yes", "neighbour": "no"}[kind]:
            print(f"{case}, {kind}: {word}")
    # One wrong "yes" is a miss, however few were answered.
    if n["neighbour"]["yes"]:
        return "MISSED"
    if sum(n["rest"].values()) < 9 or sum(n["neighbour"].values()) < 16:
        return "NO VERDICT: too few answered"
    took = sorted(ms for _, _, word, ms in rows if word in ("yes", "no"))
    soon = sum(ms <= SOON_MS for ms in took)
    print(f"{took[len(took) // 2]} ms in the middle, {took[-1]} the longest, {soon} of {len(took)} within {SOON_MS} ms")
    return "HELD" if n["rest"]["yes"] >= 9 and soon * 10 >= len(took) * 9 else "MISSED"


def played(change=lambda at, case, lines: lines, again=()):
    """The verdict on a made-up play: `change` gives a case's lines of the journal, as (second, first, what it says)."""
    cases = make()
    with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()):
        folder = pathlib.Path(folder)
        with gzip.open(folder / "journal.txt.gz", "wt") as journal, gzip.open(folder / "cases.jsonl.gz", "wt") as out:
            for at, case in [*enumerate(cases), *((at, cases[at]) for at in again)]:
                says = "yes (400 ms)" if case["kind"] == "rest" else "no (400 ms)"
                for second, first, says in change(at, case, [(f"typed-{at}b", f"typed-{at}a", says)]):
                    journal.write(f"Dec 30 lamp pai-mind[1]: pai-mind: line {second}: whether it is the rest of {first}: {says}\n")
                events = [{"t": "hearing/line", "b": {"line": f"typed-{at}{part}", "opened": "typed", "words": words}} for part, (_, words) in zip("ab", case["say"])]
                out.write(json.dumps({"id": case["id"], "kind": case["kind"], "events": events}) + "\n")
        return tell(read(folder)).split(":")[0]


def test():
    cases = make()
    assert json.loads((HERE / "goes-on30.json").read_text()) == cases
    assert [sum(case["kind"] == kind for case in cases) for kind in ("rest", "neighbour")] == [10, 20]
    rests = [at for at, case in enumerate(cases) if case["kind"] == "rest"]
    others = [at for at, case in enumerate(cases) if case["kind"] != "rest"]

    def says(which, word):
        return lambda at, _, lines: [(lines[0][0], lines[0][1], word)] if at in which else lines

    def none(which):
        return lambda at, _, lines: [] if at in which else lines

    assert played() == "HELD"
    assert played(says(rests[:1], "no (400 ms)")) == "HELD" and played(says(rests[:2], "no (400 ms)")) == "MISSED"
    assert played(says(others[:1], "yes (400 ms)")) == "MISSED"
    # Nine must be right, and nine different ones (Rooms 16).
    assert played(none(rests[:1])) == "HELD" and played(none(rests[:2])) == "NO VERDICT"
    assert played(lambda at, _, lines: [] if at == rests[0] else [(*lines[0][:2], "no (400 ms)")] if at == rests[1] else lines) == "MISSED"
    assert played(none(rests[1:]), again=rests[:1] * 7) == "NO VERDICT"
    # 27 of 30 within the time is nine in ten, 26 isn't.
    late = [*rests, *others]
    slow = lambda n: lambda at, _, lines: [(*lines[0][:2], lines[0][2].replace("400", "801"))] if at in late[:n] else lines
    assert played(slow(3)) == "HELD" and played(slow(4)) == "MISSED"
    # Held against another line, or answered both ways: nobody knows, whichever came last.
    assert played(lambda at, _, lines: [(lines[0][0], "typed-x", lines[0][2])]) == "NO VERDICT"
    both = lambda words: lambda at, _, lines: [(*lines[0][:2], f"{word} (400 ms)") for word in words] if at in others[:5] else lines
    assert played(both(("yes", "no"))) == played(both(("no", "yes"))) == "NO VERDICT"
    # Nothing came: that is no "no" (Radio).
    assert played(says(others, "no answer (HTTP 500) (3 ms)")) == played(says(others, "no answer (timed out (15 s)) (3 ms)")) == "NO VERDICT"
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["make"]:
        (HERE / "goes-on30.json").write_text("[\n" + ",\n".join(map(json.dumps, make())) + "\n]\n")
    elif sys.argv[1:] == ["test"]:
        test()
    else:
        print(tell(read(sys.argv[1])))
