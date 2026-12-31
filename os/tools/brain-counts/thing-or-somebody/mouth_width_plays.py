"""How many questions and how many thoughts, if a mouth wider than usual is the reason to look at a face?

    mouth_width_plays.py FOLDER

FOLDER holds smile_number.py's output, one <film>.txt for each film of smiles_in_films.json. Plays three ways:
`clock` once in ten seconds; `narrow` at a wider mouth, a smile over as the mouth is back; `asks` at a wider mouth, and
once in ten seconds whether a smile is over. No model is asked: "smiles" is said where Google's smile number is over a
line, a stand-in for our Qwen's answer, one second later. Nobody turns to anything in it.
"""
import json
import os
import statistics
import sys

SHARE, LEAST, EVERY, TOOK = 0.16, 20, 10, 1.0


def rows(path):
    """(second, None or (the mouth's width, the smile number))"""
    with open(path) as f:
        for line in f:
            p = line.split()
            yield float(p[0]), None if p[1] == "-" else (float(p[3]), float(p[5]))


def play(film, way, line):
    """When it asked, and when a thought began."""
    widths, smiles, questions, thoughts = [], [], [], []
    wide = back = began = under_way = None
    asked = noticed = False
    for t, seen in film:
        if under_way and t >= under_way[0] + TOOK:
            of, smiling = under_way
            if smiling and not noticed:
                thoughts.append(of)
            noticed = smiling and not (way == "narrow" and back is not None and back > of)
            under_way = None
        if seen is None:
            continue
        widths.append(seen[0])
        smiles.append(seen[1])
        tells = way != "clock" and len(widths) >= LEAST
        if tells:
            now, usual = statistics.median(widths[-3:]), statistics.median(widths)
            if wide is None and now >= usual * (1 + SHARE):
                wide, asked = t, False
            elif wide is not None and now < usual * (1 + SHARE / 2):
                wide, back = None, t
                noticed = noticed and way != "narrow"
        clock = (began is None or t - began >= EVERY) and (not tells or noticed and wide is None)
        if under_way is None and (wide is not None and not asked or clock):
            asked, began = True, t
            questions.append(t)
            under_way = t, statistics.median(smiles[-3:]) >= line
    return questions, thoughts


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    with open(os.path.join(here, "smiles_in_films.json")) as f:
        marks = {k: v for k, v in json.load(f).items() if set(v) <= set("s?n-") and len(v) > 20}
    films = {name: list(rows(os.path.join(sys.argv[1], name + ".txt"))) for name in marks}
    hours = sum(map(len, marks.values())) / 360
    print("| smiles from | way | questions an hour | thoughts begun an hour |\n|---:|---|---:|---:|")
    for line in (0.3, 0.5):
        for way in ("clock", "narrow", "asks"):
            played = [play(film, way, line) for film in films.values()]
            questions, thoughts = (sum(len(one[k]) for one in played) for k in (0, 1))
            print(f"| {line} | {way} | {questions / hours:.0f} | {thoughts / hours:.0f} |")


main()
