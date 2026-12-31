"""When would our Qwen be asked, if a rising smile number were the reason, and which smiles would it miss?

    smile_number_asks.py FOLDER

FOLDER holds smile_number.py's output, one <film>.txt for each film of smiles_in_films.json.
Asks once as a film begins and each time the number (the middle one of three looks) rises to the
line, anew once it has been under half of it. No model is asked. The line was looked for on these
same films, so another set has to confirm it.
"""
import json
import os
import statistics
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


def table(name):
    with open(os.path.join(HERE, name)) as f:
        return json.load(f)


def looks(path):
    with open(path) as f:
        rows = [line.split() for line in f]
    seen = [(float(r[0]), float(r[5])) for r in rows if r[1] != "-"]
    return [(t, statistics.median(s for _, s in seen[max(0, i - 2):i + 1])) for i, (t, _) in enumerate(seen)]


def asks(seen, line):
    out, up = [seen[0][0]], False
    for t, smile in seen:
        if not up and smile >= line:
            out.append(t)
            up = True
        elif up and smile < line / 2:
            up = False
    return out


def new_smiles(marks):
    i = 0
    while i < len(marks):
        j = i
        while marks[i] == "s" and j + 1 < len(marks) and marks[j + 1] == "s":
            j += 1
        if marks[i] == "s":
            yield i * 10, j * 10
        i = j + 1


def main():
    marks, turns = table("smiles_in_films.json"), table("smiles_at_turns.json")
    films = [f for f in marks if f in turns and isinstance(turns[f], dict)]
    seen = {f: looks(os.path.join(sys.argv[1], f + ".txt")) for f in films}
    hours = sum(len(marks[f]) for f in films) / 360
    for line in (0.3, 0.5):
        asked = found = new = held = stretches = 0
        for f in films:
            at = asks(seen[f], line)
            asked += len(at)
            for a, b in new_smiles(marks[f]):
                new += 1
                found += any(a - 10 <= t <= b + 5 for t in at)
            for a, b, smile in turns[f]["turned"]:
                if smile:
                    stretches += 1
                    held += any(a <= t <= b + 0.5 and s >= line for t, s in seen[f])
        print(f"line {line}: {asked} asks in {hours:.2f} h, {asked / hours:.0f} an hour; "
              f"new smiles {found} of {new}; turned stretches {held} of {stretches}")


if __name__ == "__main__":
    main()
