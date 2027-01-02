#!/usr/bin/env python3
"""Who was it, across: which face belongs to which voice, from all turns of a meeting together (turns.tsv, mouths-GROUP.tsv).

    python3 -I tie.py [GROUP…]        by the corpus' notes of who talks; and with voices-of-turns.tsv beside it by the voice model's word as well
    python3 -I tie.py --test

**The rule, fixed on ES2002 and IS1000 and pushed before the three groups that count were looked at:**
- Each face by its own measure: how far its mouth moves in this turn over what it does in all turns, in spreads of its own. *Somebody who always chews or nods isn't taken for the one who talks.* A turn in which a face isn't seen says nothing about it.
- For each voice and each face the mean of that over the voice's turns. Four voices, four faces, one each: of the 24 ways the one with the largest sum. No line is drawn; how far it's ahead of the next way is printed beside it.
- By the voice model's word: a turn belongs to the voice that is nearest, if it's over Hear 2's line; else the turn isn't used.
**Bar, set before the run:** of the 12 people who count at least 10 tied to their own face. By chance it's 3.
**What it says then:** whoever is tied rightly is known by face in the third meeting as well as if they had been introduced by it (both.py), and whoever isn't is called by another's name, each time. So a wrong tie is worse than none."""
import collections, itertools, pathlib, statistics, sys  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import both  # noqa: E402

COUNTED = ("ES2011", "IS1008", "TS3004")


def tied(turns):
    """[(voice, {face: moves})] -> ({voice: face}, how far ahead of the next way, {voice: turns with its face seen…})"""
    faces = sorted({face for _, of in turns for face in of})
    of = {face: [m[face] for _, m in turns if face in m] for face in faces}
    mean, apart = {f: statistics.mean(v) for f, v in of.items()}, {f: statistics.pstdev(v) or 1. for f, v in of.items()}
    voices = sorted({voice for voice, _ in turns})
    fits = collections.defaultdict(float)
    for voice in voices:
        its = [m for who, m in turns if who == voice]
        for face in faces:
            fits[voice, face] = sum((m[face] - mean[face]) / apart[face] for m in its if face in m) / len(its)
    ways = sorted((sum(fits[pair] for pair in zip(voices, way)), way) for way in itertools.permutations(faces, len(voices)))
    return dict(zip(voices, ways[-1][1])), ways[-1][0] - (ways[-2][0] if len(ways) > 1 else 0)


def main(*groups):
    turns, seats = {row["turn"]: row for row in both.rows("turns.tsv")}, collections.defaultdict(dict)
    for row in both.rows("introduced.tsv"):
        seats[row["group"]][row["person"]] = row["camera"]
    ways = {"who talks by the corpus' notes": lambda turn: turns[turn]["person"]}
    if (HERE / "voices-of-turns.tsv").exists():
        said = {row["turn"]: both.names(both.near(row, "near"), float(row["line"]), float(row["lead"])) for row in both.rows("voices-of-turns.tsv")}
        ways["who talks by the voice model"] = said.get
    for what, who in ways.items():
        print(f"\n**{what}**\n\n| group | turns used | single turns, the speaker's face seen | … and it moves most | tied to their own face | ahead of the next way by |\n|---|---:|---:|---:|---|---:|")
        right = people = 0
        for group in groups or COUNTED:
            used = [(who(row["turn"]), turns[row["turn"]]["person"], {row[f"camera{n}"]: float(row[f"moves{n}"]) for n in "1234" if row[f"moves{n}"]}) for row in both.rows(f"mouths-{group}.tsv")]
            used = [one for one in used if one[0]]
            to, ahead = tied([(voice, moves) for voice, _, moves in used])
            of = seats[group]
            seen = [(person, moves) for _, person, moves in used if of[person] in moves]
            good = sum(to.get(person) == camera for person, camera in of.items())
            right, people = right + good, people + len(of)
            wrong = [person for person, camera in of.items() if to.get(person) not in (camera, None)]
            print(f"| {group} | {len(used)} | {len(seen)} | {sum(max(m, key=m.get) == of[p] for p, m in seen)} | {good} of {len(of)}{' · wrong: ' + ', '.join(wrong) if wrong else ''} | {ahead:.2f} |")
        print(f"\n**{right} of {people} tied to their own face: {'HELD' if right * 12 >= people * 10 else 'MISSED'}**")


def test():
    made = [("a", {"1": 2., "2": 5., "3": 1.}), ("a", {"1": 2.2, "2": 5.}), ("b", {"1": 1., "2": 6., "3": 1.}), ("b", {"2": 6.1, "1": 1.}), ("c", {"1": 1., "2": 5., "3": 3.})]
    to, ahead = tied(made)
    assert to == {"a": "1", "b": "2", "c": "3"} and ahead > 0, (to, ahead)
    print("test: green")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(*sys.argv[1:])
