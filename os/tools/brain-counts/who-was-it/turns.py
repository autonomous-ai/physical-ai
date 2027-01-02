#!/usr/bin/env python3
"""Who was it, across: somebody is introduced by voice alone ("that's Anna speaking"), and their face is asked about later. In between the lamp has to have found out which face the voice belongs to: by whose mouth moves while it's heard.

    python3 -I turns.py AMI_ZIP        writes turns.tsv: in which seconds it may find that out. Drawn by the corpus' own notes alone, the same every time
    python3 -I turns.py --test

Each group's first meeting, the seconds of introduced.tsv among them: nobody says there which face is talking, the four are all in view. `while_introduced` tells them apart. Without them several have one turn or none. Pieces of one person's talk of 2 s and more, over which others talk for a fifth at most, twelve of each by lot, or as many as there are. The first 6 s of each.
`person` is for the one who counts, and is never told to the program that looks for the face."""
import pathlib, random, sys, zipfile  # noqa: E401
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import questions as q  # noqa: E402

MANY, LEAST, MOST = 12, 2., 6.


def make(path):
    notes, out = zipfile.ZipFile(path), []
    told = {}
    for row in q.rows("introduced.tsv"):
        told.setdefault(row["person"], []).append((float(row["begins"]), float(row["ends"])))
    for group in q.COUNTED + q.SETTING:
        meeting = group + q.FIRST
        talk, spoken, draw = q.said(notes, meeting), q.words(notes, meeting), random.Random("turns-" + group)
        for person, (agent, _) in sorted(q.people(notes, meeting).items()):
            fit = [(b, min(e, b + MOST)) for b, e in talk[agent] if e - b >= LEAST]
            fit = [(b, e) for b, e in fit if q.others_in(spoken, agent, b, e) <= .2]
            out += [(group, meeting, person, f"{b:.2f}", f"{e:.2f}", int(any(b < e2 and e > b2 for b2, e2 in told[person] if e2 > b2))) for b, e in draw.sample(fit, min(MANY, len(fit)))]
    out.sort(key=lambda row: (row[0], float(row[3])))
    q.write("turns.tsv", ("turn", "group", "meeting", "person", "begins", "ends", "while_introduced"), [(f"t{n:03d}", *row) for n, row in enumerate(out, 1)])
    test()


def test():
    import collections
    turns = q.rows("turns.tsv")
    assert all(LEAST - .01 <= float(t["ends"]) - float(t["begins"]) <= MOST + .01 for t in turns)
    assert len({t["person"] for t in turns}) == 20
    print("test: green;", len(turns), "turns;", dict(collections.Counter(t["person"] for t in turns)))


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else make(sys.argv[1]) if len(sys.argv) == 2 else sys.exit(__doc__)
