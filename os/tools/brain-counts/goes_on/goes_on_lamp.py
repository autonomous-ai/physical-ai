#!/usr/bin/env python3
"""Does a line go on with the one before it, as the lamp itself asked and answered it: `goes-on30.json`, typed, read from the play's folder.

    goes_on_lamp.py make            writes goes-on30.json from the new lines of goes_on.py
    goes_on_lamp.py FOLDER          the table; no model, no line of anybody's printed but the list's own
    goes_on_lamp.py test

Ten halved questions with their rest, and twenty whole ones with somebody else's words 1.2 s behind them, all typed: so none has a number
for a voice, and the words are all there is to go by. `pai-mind` writes to its journal what the question gave and how long it took.

Bars, set before any play:
 - `rest`: a yes in 9 of 10
 - `neighbour`: no yes in 20. Each takes along an answer that somebody is owed
 - nine in ten within 0.8 s
Asked in fewer than 8 of the ten or 16 of the twenty (somebody alone at the desk, or an answer that had already begun): no verdict."""
import gzip
import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).parent
SAID = re.compile(r"pai-mind: line (\S+): whether it is the rest of \S+: (yes|no) \((\d+) ms\)")


def make():
    sys.path.insert(0, str(HERE))
    import goes_on
    pairs = [("neighbour", *pair) for pair in goes_on.NEW_NEIGHBOUR[:20]]
    for at, pair in enumerate(goes_on.NEW_REST[:10]):
        pairs.insert(at * 3 + 1, ("rest", *pair))
    return [{"id": f"goes-{at:02}", "row": "It answers without a wait", "kind": kind, "want": {"rest": "one answer, to both", "neighbour": "the first one's answer stays"}[kind],
             "say": [[1.0, first], [1.2, then]], "voice": "Samantha", "max": 30, "quiet": 3, "begin": 9, "talk": False} for at, (kind, first, then) in enumerate(pairs, 1)]


def read(folder):
    folder = pathlib.Path(folder)
    found = {}
    for line in gzip.open(folder / "journal.txt.gz", "rt", errors="replace"):
        if hit := SAID.search(line):
            found[hit[1]] = (hit[2], int(hit[3]))
    rows = []
    for line in gzip.open(folder / "cases.jsonl.gz", "rt"):
        case = json.loads(line)
        if not case["id"].startswith("goes-") or len(case["said"]) < 2:
            continue
        second = case["said"][1]["words"]
        its = {event["b"]["line"] for event in case["events"] if event["t"] == "hearing/line" and event["b"].get("words") == second and event["b"].get("opened") == "typed"}
        rows.append((case["id"], case["kind"], next((found[one] for one in its if one in found), None)))
    return rows


def tell(rows):
    print("| | played | asked | yes | no |\n|---|---:|---:|---:|---:|")
    n = {}
    for kind in ("rest", "neighbour"):
        its = [got for _, one, got in rows if one == kind]
        said = [got[0] for got in its if got]
        n[kind] = (len(said), said.count("yes"))
        print(f"| {kind} | {len(its)} | {len(said)} | {said.count('yes')} | {said.count('no')} |")
    for case, kind, got in rows:
        if got is None or got[0] != {"rest": "yes", "neighbour": "no"}[kind]:
            print(f"{case}, {kind}: {'not asked' if got is None else got[0]}")
    if n["rest"][0] < 8 or n["neighbour"][0] < 16:
        return "NO VERDICT: asked too seldom"
    took = sorted(got[1] for _, _, got in rows if got)
    ninth = took[len(took) * 9 // 10]
    print(f"{took[len(took) // 2]} ms in the middle, {ninth} nine in ten, {took[-1]} the longest")
    held = n["rest"][0] - n["rest"][1] <= 1 and n["neighbour"][1] == 0 and ninth <= 800
    return "HELD" if held else "MISSED"


def test():
    cases = make()
    assert json.loads((HERE / "goes-on30.json").read_text()) == cases
    assert [sum(case["kind"] == kind for case in cases) for kind in ("rest", "neighbour")] == [10, 20]
    for wrong, ends in ((None, "HELD"), ("neighbour", "MISSED"), ("silent", "NO VERDICT: asked too seldom")):
        with tempfile.TemporaryDirectory() as folder:
            folder = pathlib.Path(folder)
            with gzip.open(folder / "journal.txt.gz", "wt") as journal, gzip.open(folder / "cases.jsonl.gz", "wt") as out:
                for at, case in enumerate(cases):
                    word = "yes" if case["kind"] == "rest" or (wrong == "neighbour" and at == 0) else "no"
                    if wrong != "silent" or at % 2:
                        journal.write(f"Dec 30 lamp pai-mind[1]: pai-mind: line typed-{at}: whether it is the rest of typed-x: {word} (400 ms)\n")
                    event = {"t": "hearing/line", "b": {"line": f"typed-{at}", "opened": "typed", "words": case["say"][1][1]}}
                    out.write(json.dumps({**case, "said": [{"words": words} for _, words in case["say"]], "events": [event]}) + "\n")
            assert tell(read(folder)) == ends
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["make"]:
        (HERE / "goes-on30.json").write_text("[\n" + ",\n".join(map(json.dumps, make())) + "\n]\n")
    elif sys.argv[1:] == ["test"]:
        test()
    else:
        print(tell(read(sys.argv[1])))
