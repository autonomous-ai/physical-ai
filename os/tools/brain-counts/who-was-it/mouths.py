#!/usr/bin/env python3
"""Who was it, across: in each turn of turns.tsv, at which of the four cameras does the mouth move most?

    uv run --no-project --with opencv-python-headless python -B mouths.py FILMS MODELS [GROUP…]        writes mouths-GROUP.tsv for each: numbers alone
    python3 -I mouths.py --test

Every picture of the turn, 25 a second. YuNet finds the face and the corners of the mouth in every fifth; in between it's taken to stay. Of each two pictures in a row: how much the field about the mouth has changed, against how much the eyes' half of the same face has, as a head that turns moves both.
For a camera the number is the mean over the turn; without a face in at least half of it, none. No picture and no print is kept."""
import pathlib, sys  # noqa: E401
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import faces  # noqa: E402

EVERY, SIDE = 5, 32


def fields(face):
    """(mouth, eyes) as x, y, w, h about the five marks that YuNet tells."""
    x = [float(one) for one in face[:14]]
    wide, mouth, eyes = x[2], ((x[10] + x[12]) / 2, (x[11] + x[13]) / 2), ((x[4] + x[6]) / 2, (x[5] + x[7]) / 2)
    box = lambda at, w, h: tuple(round(v) for v in (at[0] - w / 2, at[1] - h / 2, w, h))  # noqa: E731
    return box(mouth, wide * .55, wide * .4), box(eyes, wide * .8, wide * .4)


def moves(eyes, meeting, camera, begins, ends):
    import cv2
    import numpy
    film = cv2.VideoCapture(str(eyes.films / f"{meeting}.{camera}.avi"))
    if not film.isOpened():
        sys.exit(f"mouths: {meeting}.{camera}.avi isn't there")
    film.set(cv2.CAP_PROP_POS_MSEC, begins * 1000)
    last, where, out, seen, many = None, None, [], 0, max(round((ends - begins) * film.get(cv2.CAP_PROP_FPS)), 2)
    for n in range(many):
        there, picture = film.read()
        if not there:
            break
        if n % EVERY == 0:
            eyes.finder.setInputSize((picture.shape[1], picture.shape[0]))
            _, found = eyes.finder.detect(picture)
            where, last = None if found is None else fields(max(found, key=lambda one: one[2] * one[3])), None
        if where is None:
            continue
        seen += 1
        grey, now = cv2.cvtColor(picture, cv2.COLOR_BGR2GRAY), []
        for x, y, w, h in where:
            part = grey[max(y, 0):y + h, max(x, 0):x + w]
            now.append(None if min(part.shape) < 4 else cv2.resize(part, (SIDE, SIDE), interpolation=cv2.INTER_AREA).astype("float32"))
        if last is not None and not any(one is None for one in now + last):
            mouth, top = (float(numpy.abs(a - b).mean()) / max(float(a.std()), 4.) for a, b in zip(now, last))
            out.append(mouth - top)
        last = now
    return sum(out) / len(out) if out and seen >= many / 2 else None


def main(films, models, *groups):
    eyes = faces.Eyes(films, models)
    for group in groups:
        cameras, lines = {row["camera"]: row["person"] for row in faces.rows("introduced.tsv") if row["group"] == group}, []
        for row in faces.rows("turns.tsv"):
            if row["group"] == group:
                lines.append([row["turn"]] + [cell for camera in sorted(cameras) for number in [moves(eyes, row["meeting"], camera, float(row["begins"]), float(row["ends"]))] for cell in (camera, "" if number is None else f"{number:.4f}")])
        (HERE / f"mouths-{group}.tsv").write_text("# how much more the mouth moves than the eyes' half, at each camera; written by mouths.py\nturn\t" + "\t".join(f"camera{n}\tmoves{n}" for n in "1234") + "\n" + "".join("\t".join(line) + "\n" for line in lines), encoding="utf-8")
        print(group, len(lines), "turns", flush=True)


def test():
    mouth, top = fields([100, 50, 80, 100, 120, 80, 160, 80, 140, 100, 125, 120, 155, 120])
    assert mouth == (118, 104, 44, 32) and top == (108, 64, 64, 32), (mouth, top)
    print("test: green")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(*map(pathlib.Path, sys.argv[1:3]), *sys.argv[3:]) if len(sys.argv) > 3 else sys.exit(__doc__)
