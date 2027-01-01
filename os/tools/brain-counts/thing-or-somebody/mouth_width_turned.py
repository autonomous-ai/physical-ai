"""Does a mouth's width lose a smile where the lamp asks at all? As mouth_width_usual.py, `clock` and `before` (pai-thought at 0cdc7cc8f0), but with the lamp's own bounds: nobody is asked about while their head is
turned away, and at once as they turn back.

    python3 mouth_width_turned.py FOLDER smiles_in_films.json [FOLDER smiles_in_new_films.json ...]

FOLDER: smile_number.py's <film>.txt. The turn is `facing.rs`'s, from the eyes' middles and the nose, the middle of the last second, away from 16 degrees on (and from 25, as the lamp goes by the eyes and not by the head).
A smile counts that is marked at a second in which they aren't away; it is asked about if a question falls into the ten seconds before that picture or the five after. No model is asked: Google's smile number over
0.5 stands in for its answer, a second later."""
import math, os, statistics, sys  # noqa: E401
from smile_number_asks import new_smiles, table

SHARE, LEAST, EVERY, TOOK = 0.16, 20, 10, 1.0


def play(film, measured):
    """The seconds at which it asks. film: (second, width, smile number, away)"""
    recent, smiles, usual, asks = [], [], [], []
    wide = under = then = None
    asked = noticed = calm = was_away = False
    sure = had = before = 0
    last, turn = film[0][0] - EVERY, False
    for t, width, smile, away in film:
        if under and t >= under[0] + TOOK:
            smiling, under = under[1], None
            noticed, calm = smiling and not away, calm or not smiling
            if smiling:
                since = then if then is not None else before if sure >= LEAST and wide is not None else None
                sure = sure if since is None else max(sure, min(since, len(usual)))
                del usual[sure:]
            else:
                sure = min(had, len(usual))
        turn, was_away = (turn or was_away) and not away, away
        noticed = noticed and not away
        recent, smiles = (recent + [width])[-3:], (smiles + [smile])[-3:]
        if calm and not noticed:
            usual.append(width)
        if len(usual) >= LEAST:
            now, mid = statistics.median(recent), statistics.median(usual)
            if wide is None and now >= mid * (1 + SHARE):
                wide, asked, before = t, False, max(0, len(usual) - 2)
            elif wide is not None and now < mid * (1 + SHARE / 2):
                wide = None
        silent = measured and sure >= LEAST and not (noticed and wide is None)
        if under is None and not away and (turn or measured and wide is not None and not asked or t - last >= EVERY and not silent):
            asked, last, turn = wide is not None, t, False
            asks.append(t)
            had, then = len(usual), before if sure >= LEAST and wide is not None else None
            under = t, statistics.median(smiles) >= 0.5
    return asks


def read(path, most):
    out, turns = [], []
    with open(path) as f:
        for p in map(str.split, f):
            if p[1] != "-":
                turns = (turns + [math.degrees(math.asin(min(1, abs(float(p[1])) * 2)))])[-4:]
                out.append((float(p[0]), float(p[3]), float(p[5]), statistics.median(turns) >= most))
    return out


if __name__ == "__main__":
    print("| away from | film | with a face, h | not away, h | smiles then | asked about: clock | width | questions: clock | width | missed by the width alone, at second |\n|---:|---|---:|---:|---:|---:|---:|---:|---:|---|")
    for most in (16, 25):
        for folder, marks in zip(sys.argv[1::2], sys.argv[2::2]):
            for name, its in table(marks).items():
                path = os.path.join(folder, name + ".txt")
                if not os.path.exists(path):
                    continue
                film = read(path, most)
                facing = {int(t) for t, _, _, away in film if not away}
                smiles = [(a, b) for a, b in new_smiles(its) if any(at in facing for at in range(a, b + 1, 10))]
                asks = [play(film, measured) for measured in (False, True)]
                found = [[(a, b) for a, b in smiles if any(a - 10 <= t <= b + 5 for t in way)] for way in asks]
                lost = [a for a, b in found[0] if (a, b) not in found[1]]
                print(f"| {most} | {name} | {len(film) / 14400:.2f} | {sum(not one[3] for one in film) / 14400:.2f} | {len(smiles)} | {len(found[0])} | {len(found[1])} | {len(asks[0])} | {len(asks[1])} | {lost or ''} |")
