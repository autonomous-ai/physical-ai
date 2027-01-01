#!/usr/bin/env python3
"""Things put down, moved or taken before somebody, inside their box, and those beside them: how soon is a question asked that has each in a picture, where "still again" counts only with something different beside them, or where one cell that differs beside them has lain still
for three seconds, whatever moves elsewhere (Brain Loop on #13392)? By both boxes: theirs now and theirs in the last picture asked of, as whoever leans aside bares what is behind them (Builder 3). No model.

    before_them.py FILMS SHEETS [EN2005a.Closeup3.avi]     with the film of the quiet desk also how many looks an hour each asks there

Where a thing is, is where the picture a second before its moment and the one behind it differ most. The box is theirs as the moment ends, by the small free detector (`boxes.json`). Two ways on: `stands`, behind a film's end its last picture
stands for 40 s, so all comes to rest; `goes on`, its last ten seconds run to and fro for as long, so nobody rests who hadn't."""
import collections, csv, json, pathlib, sys  # noqa: E401

import cv2
import numpy as np

import quiet_desk as q

HERE = pathlib.Path(__file__).parent
BOXES = json.loads((HERE / "boxes.json").read_text())
WAYS = ("today", "30 s", "still, and beside them", "a cell beside them lies still", "the same, by both boxes")


def box(name, share, sure=.4):
    there, frames = np.zeros((12, 16), bool), BOXES[name]
    for x, y, w, h, s in frames[min(len(frames) - 1, int(share * len(frames)))]:
        if s >= sure:
            there[int(max(0, y) * 12):int(np.ceil(min(1, y + h) * 12)), int(max(0, x) * 16):int(np.ceil(min(1, x + w) * 16))] = True
    return there


def asked(cells, boxes, way, each):
    out, last, waits, moved, newest = [(0, [0])], cells[0], [], 0, -99
    lain, was = np.zeros((12, 16), int), boxes[0]
    for t in range(1, len(cells)):
        moved = t if q.differs(cells[t], cells[t - 1]) else moved
        lain = np.where(np.abs(cells[t] - cells[t - 1]) < q.STEP, lain + 1, 0)
        still, due, new = t - moved >= 3, t - out[-1][0] >= 10, q.differs(cells[t], last)
        if way == "today":
            if due and new:
                out.append((t, [t]))
                last = cells[t]
            continue
        if not waits and (not new or t - out[-1][0] < each):
            continue
        differs = np.abs(cells[t] - last) >= q.STEP
        beside, both = differs & ~boxes[t], differs & ~boxes[t] & ~was
        reason = {"30 s": False, "still, and beside them": still and beside.any(), "a cell beside them lies still": (beside & (lain >= 3)).any(), "the same, by both boxes": (both & (lain >= 3)).any()}[way]
        if waits and t - waits[0] >= 30 or due and reason:
            if due:
                out.append((t, waits + [t]))
                last, waits, was = cells[t], [], boxes[t]
            continue
        if t - newest >= each and (not waits or q.differs(cells[t], cells[waits[-1]])):
            waits.append(t)
            newest = t
    return out


def main():
    films, sheets = map(pathlib.Path, sys.argv[1:3])
    rows = collections.defaultdict(list)
    for path in sorted(films.glob("thing-*.mp4")):
        film = cv2.VideoCapture(str(path))
        long = int(film.get(cv2.CAP_PROP_FRAME_COUNT) / film.get(cv2.CAP_PROP_FPS))
        cells = q.read(str(path), 0, long)
        long = len(cells)
        boxes = [box(path.stem, t / long) for t in range(long)]
        back = [*range(long - 2, max(0, long - 11), -1)]
        round_ = (back + back[::-1]) * 9
        ends = {"stands": [long - 1] * 40, "goes on": round_[:40]}
        sheet = next(p for p in (sheets / f"{path.stem}.csv", sheets / f"moves-{path.stem}.csv") if p.exists())
        for row in csv.DictReader(open(sheet)):
            if row["kind"] not in ("new", "gone", "moved", "changed"):
                continue
            begin, end = float(row["from"]), float(row["until"] or float(row["from"]) + 1.5)
            differs = np.abs(cells[max(0, int(begin) - 1)] - cells[min(long - 1, int(end) + 1)])
            if differs.max() < q.STEP:
                continue
            spot = differs >= max(q.STEP, .6 * differs.max())
            where = "inside their box" if boxes[min(long - 1, int(end))][spot].mean() >= .5 else "beside them"
            for how, tail in ends.items():
                all_, theirs = [cells[i] for i in (*range(long), *tail)], [boxes[i] for i in (*range(long), *tail)]
                for each in (10, 5):
                    for way in WAYS:
                        if way == "today" and each == 5:
                            continue
                        late = min((t - begin for t, pictures in asked(all_, theirs, way, each) for p in pictures if begin <= p <= (float(row["until"]) if row["until"] else 999)), default=None)
                        rows[how, where, each, way].append(late)
    for how in ("stands", "goes on"):
        print(f"\nbehind a film's end it {how}\n\n| | a picture each | things | in a picture | asked of within 20 s | the middle | the latest |\n|---|---:|---:|---:|---:|---:|---:|")
        for where in ("inside their box", "beside them"):
            for each in (10, 5):
                for way in WAYS:
                    its = rows.get((how, where, each, way))
                    if its:
                        had = [late for late in its if late is not None]
                        print(f"| {where}, {way} | {each} s | {len(its)} | {len(had)} | {sum(late <= 20 for late in had)} | {np.median(had) if had else 0:.0f} s | {max(had, default=0):.0f} s |")

    for kind, what in (("desk", "somebody at a desk, or several who come and go"), ("thing", "things are put down all the time")):
        # Films are half a minute long: each runs to and fro for five minutes, so that an hour can be reckoned from it.
        all_ = collections.Counter()
        for path in sorted(films.glob(f"{kind}-*.mp4")):
            film = cv2.VideoCapture(str(path))
            cells = q.read(str(path), 0, int(film.get(cv2.CAP_PROP_FRAME_COUNT) / film.get(cv2.CAP_PROP_FPS)))
            once = [*range(len(cells)), *range(len(cells) - 2, 0, -1)]
            way_on = (once * (300 // len(once) + 1))[:300]
            boxes = [box(path.stem, t / len(cells)) for t in range(len(cells))]
            for way in WAYS:
                all_[way] += len(asked([cells[i] for i in way_on], [boxes[i] for i in way_on], way, 5))
            all_["s"] += 300
        print(f"\n{what}, looks an hour: " + " · ".join(f"{way} {all_[way] / all_['s'] * 3600:.0f}" for way in WAYS))
    if len(sys.argv) > 3:
        cells = q.read(sys.argv[3], 1190, 3470)
        theirs = np.zeros((12, 16), bool)
        theirs[int(.48 * 12):, int(.32 * 16):int(np.ceil(.86 * 16))] = True
        print("\n| the quiet desk, 38 minutes | a picture each | looks an hour |\n|---|---:|---:|")
        for each in (10, 5):
            for way in WAYS:
                print(f"| {way} | {each} s | {len(asked(cells, [theirs] * len(cells), way, each)) / len(cells) * 3600:.0f} |")


if __name__ == "__main__":
    main()
