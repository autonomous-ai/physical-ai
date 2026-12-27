"""The desk of sixty.py in more ways: the box coming in from the edge, and the desk seen from further left. For two_looks.py."""
import json, os, pathlib, subprocess

import sixty
import pictures


def moved(rows, by):
    """`rows` with everything `by` pixels further right; what comes in at the left repeats the edge's wood."""
    return [bytes(row[:3 * by][::-1][0:0]) + bytes(row[3 * 2:3 * 2 + 3 * by]) + bytes(row[:-3 * by]) for row in rows]


def made(folder):
    question = next(q for q in json.loads((sixty.OS / "tools/see-count/questions.json").read_text()) if q["id"] == sixty.PHOTO)
    source = pictures.fetched(question["picture"], pathlib.Path(os.environ.get("HOUR_PHOTOS") or folder))
    bmp = folder / "drawn.bmp"
    subprocess.run(["sips", "-s", "format", "bmp", str(source), "--out", str(bmp)], check=True, stdout=subprocess.DEVNULL)
    desk = [bytes(row) for row in pictures._shrunk(*pictures._read_bmp(bmp), question["cut"], 800)]
    box = sixty.drawn(desk)
    # The box's own columns, laid over the desk from the edge: a third of it, then two thirds.
    wide = 167
    part = lambda seen: [bytes(b[3 * (wide - seen):3 * wide]) + d[3 * seen:] for b, d in zip(box, desk)]
    # The same box 110 rows nearer: only what differs from the desk is laid over it.
    down = [bytearray(row) for row in desk]
    for y in range(110, len(desk)):
        for at in range(0, 3 * wide, 3):
            if box[y - 110][at:at + 3] != desk[y - 110][at:at + 3]:
                down[y][at:at + 3] = box[y - 110][at:at + 3]
    # Two small things on the bare wood that the eyes' measure hardly sees (`changed_pct`: 0 and 1 %): a red pen, a brown pill box.
    def laid(x, y, wide, high, colour):
        rows = [bytearray(row) for row in desk]
        for row in rows[y:y + high]:
            row[3 * x:3 * (x + wide)] = bytes(colour[::-1]) * wide  # a BMP has blue first
        return [bytes(row) for row in rows]
    pen, pills = laid(20, 330, 100, 8, (200, 30, 30)), laid(45, 330, 42, 27, (165, 125, 85))
    whole = {"at": [0.5, 0.5], "share": 1.0}
    out = {}
    for name, rows in {"desk": desk, "box": box, "edge": part(60), "half": part(118), "left": moved(desk, 90), "down": [bytes(row) for row in down], "pen": pen, "pills": pills}.items():
        out[name] = []
        for size in (320, 800):
            shown = rows if size == 800 else [bytes(row) for row in pictures._shrunk(800, len(rows), rows, whole, size)]
            pictures._write_bmp(bmp, shown)
            to = folder / f"{name}-{size}.jpg"
            subprocess.run(["sips", "-s", "format", "jpeg", "-s", "formatOptions", "75", str(bmp), "--out", str(to)], check=True, stdout=subprocess.DEVNULL)
            out[name].append(str(to))
    return out
