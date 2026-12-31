"""When would our Qwen be asked, if a mouth wider than usual were the reason, and which smiles would it miss?

    mouth_width_asks.py FOLDER [smiles_in_new_films.json]

FOLDER holds smile_number.py's output, one <film>.txt for each film of smiles_in_films.json. The width is the mesh's,
over the distance between the eyes. "Usual" is the middle of all widths of that face so far, so nothing of what is still
to come. Asks once as a film begins and each time the middle one of three looks is wider than usual by the share, anew
once it is back by half of it. No model is asked. 0.16 was named before this count (8260990126 on #13392).
"Usual" is of the widths themselves, as `face.rs` in pai-thought has it.
"""
import os
import statistics
import sys

from smile_number_asks import new_smiles, table

LEAST = 20  # looks before anything is usual


def looks(path):
    with open(path) as f:
        rows = [line.split() for line in f]
    return [(float(r[0]), float(r[3])) for r in rows if r[1] != "-"]


def asks(seen, share):
    """When it asks, and the seconds at which the mouth is wide."""
    out, wide, up, had = [seen[0][0]], [], False, []
    for t, one in seen:
        had.append(one)
        width = statistics.median(had[-3:])
        if len(had) < LEAST:
            continue
        usual = statistics.median(had)
        if width >= usual * (1 + share):
            wide.append(t)
        if not up and width >= usual * (1 + share):
            out.append(t)
            up = True
        elif up and width < usual * (1 + share / 2):
            up = False
    return out, wide


def main():
    marks, turns = table(sys.argv[2] if len(sys.argv) > 2 else "smiles_in_films.json"), table("smiles_at_turns.json")
    films = [f for f in marks if os.path.exists(os.path.join(sys.argv[1], f + ".txt"))]
    seen = {f: looks(os.path.join(sys.argv[1], f + ".txt")) for f in films}
    hours = sum(len(marks[f]) for f in films) / 360
    for share in (0.12, 0.16, 0.2):
        each, found, new, held, stretches = [], 0, 0, 0, 0
        for f in films:
            at, wide = asks(seen[f], share)
            each.append(len(at))
            for a, b in new_smiles(marks[f]):
                new += 1
                found += any(a - 10 <= t <= b + 5 for t in at)
            for a, b, smile in turns.get(f, {}).get("turned", []):
                if smile:
                    stretches += 1
                    held += any(a <= t <= b + 0.5 for t in wide)
        print(f"wider by {share}: {sum(each)} asks {each} in {hours:.2f} h, {sum(each) / hours:.0f} an hour; "
              f"new smiles {found} of {new}; turned stretches {held} of {stretches}")


if __name__ == "__main__":
    main()
