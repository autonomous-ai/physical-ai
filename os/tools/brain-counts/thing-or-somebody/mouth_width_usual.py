"""What is somebody's usual mouth, so that no smile hides the next one? Replays face.rs's rules for one person near, who never turns, over the widths smile_number.py read from four films.

    python3 mouth_width_usual.py FOLDER [smiles_in_new_films.json]        FOLDER: <film>.txt; beside it smiles_in_films.json and smile_number_asks.py

clock: no width, every ten seconds. once: all widths count, the clock silent once an answer has seen the usual (113db99db2). anew: the same, and the usual begins anew when a smile is over that never showed in the
width. calm: a width counts only after an answer that saw no smile, and not while the last one saw one. both: calm, and silent only once an answer has seen the usual. back: calm, an answer with a smile takes back all widths since the last one without, and silent once twenty widths have been
borne out by one without (660e71e2d7). since: the same, but where the mouth is wide it takes back only those since it became so. before: as 0cdc7cc8f0 has it: what was there before the mouth became wider counts as borne out, by the moment of the question or of the answer. A stand-in for our Qwen's answer: Google's smile number over 0.5 (and 0.3), a second later."""
import multiprocessing, os, statistics, sys  # noqa: E401
from smile_number_asks import new_smiles, table

SHARE, LEAST, EVERY, TOOK = 0.16, 20, 10, 1.0
WAYS = ("clock", "once", "anew", "calm", "both", "back", "since", "before")


def play(film, way, line, last=None):
    """(the questions, the thoughts begun)"""
    last = film[0][0] - EVERY if last is None else last
    recent, smiles, usual, asks, begun = [], [], [], [], []
    wide = usual_at = under = None
    asked = noticed = answered = showed = calm = False
    then, sure, had, from_wide = None, 0, 0, 0        # the widths an answer has borne out, and how many there were as it was asked
    for t, width, smile in film:
        if under and t >= under[0] + TOOK:
            of, smiling = under
            under = None
            answered |= usual_at is not None and of >= usual_at
            if smiling and not noticed:
                begun.append(of)
                showed = False
            showed |= wide is not None
            if way == "anew" and noticed and not smiling and not showed:
                usual, usual_at, answered, wide = [], None, False, None
            noticed, calm = smiling, calm or not smiling
            if way == "before" and smiling:
                since = then if then is not None else from_wide if sure >= LEAST and wide is not None else None
                sure = sure if since is None else max(sure, min(since, len(usual)))
                del usual[sure:]
            elif way == "before":
                sure = min(had, len(usual))
            if way in ("back", "since") and smiling:
                del usual[from_wide if way == "since" and wide is not None else sure:]
                sure = min(sure, len(usual))
            elif way in ("back", "since"):
                sure = min(had, len(usual))
        recent, smiles = (recent + [width])[-3:], (smiles + [smile])[-3:]
        if way not in ("calm", "both", "back", "since", "before") or calm and not noticed:
            usual.append(width)
        tells = way != "clock" and len(usual) >= LEAST
        if tells:
            usual_at = usual_at or t
            now, mid = statistics.median(recent), statistics.median(usual)
            if wide is None and now >= mid * (1 + SHARE):
                wide, asked, from_wide = t, False, max(0, len(usual) - 2)
            elif wide is not None and now < mid * (1 + SHARE / 2):
                wide = None
            showed |= wide is not None
        silent = tells and (way == "calm" or (sure >= LEAST if way in ("back", "since", "before") else answered)) and not (noticed and wide is None)
        if under is None and (wide is not None and not asked or t - last >= EVERY and not silent):
            asked, last = wide is not None, t
            asks.append(t)
            had, then = len(usual), from_wide if sure >= LEAST and wide is not None else None
            under = t, statistics.median(smiles) >= line
    return asks, begun


def one(job):
    film, marks, way, line = job
    start, end = film[0][0], film[-1][0]
    asks, begun = play(film, way, line)
    its = [(a, b) for a, b in new_smiles(marks) if a >= start + 10 and b <= end]
    return way, line, (end - start) / 3600, len(asks), len(begun), sum(any(a - 10 <= t <= b + 5 for t in asks) for a, b in its), len(its)


def made(smiling):
    return [(k / 4, *((1.0, 1.0) if any(a <= k / 4 < b for a, b in smiling) else (0.8, 0.0))) for k in range(1, 800)]


if __name__ == "__main__":
    for smiling in ([(2, 28)], [(2, 28), (41, 49)], [(2, 28), (60, 68)], [(2, 62), (80, 92)], [(2, 62), (100, 112)], [(30, 90), (110, 122)], [(2, 9), (12, 40)], [(11, 40), (55, 75)], [(11, 40), (44, 70)], [(40, 100), (115, 130), (150, 153)]):
        print(smiling, *(f"{way} {[round(t) for t in begun]} {len(asks)} asked;" for way in WAYS for asks, begun in [play(made(smiling), way, 0.5, 0)]))
    marks, films = {name: one for name, one in table(sys.argv[2] if len(sys.argv) > 2 else "smiles_in_films.json").items() if os.path.exists(os.path.join(sys.argv[1], name + ".txt"))}, {}
    for name in marks:
        with open(os.path.join(sys.argv[1], name + ".txt")) as f:
            films[name] = [(float(p[0]), float(p[3]), float(p[5])) for p in map(str.split, f) if p[1] != "-"]
    whole = [(films[n], marks[n], way, line) for n in marks for way in WAYS for line in (0.3, 0.5)]
    cuts = [[r for r in films[n] if a <= r[0] < a + 300] for n in marks for a, _ in new_smiles(marks[n])]
    names = [n for n in marks for _ in new_smiles(marks[n])]
    cuts = [(cut, marks[n], way, line) for cut, n in zip(cuts, names) if cut and cut[-1][0] - cut[0][0] > 60 for way in WAYS for line in (0.3, 0.5)]
    with multiprocessing.Pool(4) as pool:
        for what, jobs in (("whole films", whole), (f"begun at each smile, 5 minutes, {len(cuts) // (2 * len(WAYS))} cuts", cuts)):
            out = {}
            for way, line, *more in pool.map(one, jobs, 1):
                out[way, line] = [x + y for x, y in zip(out.get((way, line), [0] * 5), more)]
            print(f"\n{what}\n| smiles from | way | asked an hour | thoughts an hour | new smiles asked about |\n|---|---|---:|---:|---:|")
            for (way, line), (hours, asks, begun, found, all_) in sorted(out.items(), key=lambda o: (o[0][1], WAYS.index(o[0][0]))):
                print(f"| {line} | {way} | {asks / hours:.0f} | {begun / hours:.0f} | {found} of {all_} |")
