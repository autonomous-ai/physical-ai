"""A free picture as the lamp's talk would get it: cut to the camera's 4:3, 640 by 480, dark where asked, JPEG at 75.
Or 1280 by 960, all the camera has; or one part of it alone, half as wide and half as high, at 640 by 480.

Fetched from its source when the count runs and never kept in the repo: some show people. Python's own library and
macOS's `sips` alone. The shrinking and the lifting are the eyes' own sums (`eyes/src/glimpse.rs`, `eyes/src/dark.rs`).
"""
import hashlib
import random
import struct
import subprocess
import urllib.request

WIDE, HIGH = 640, 480
# msgs/src/camera_glimpse.rs, `Part::ALL`: where each begins, in quarters of the picture's width and height.
PARTS = {f"{high} {wide}".strip() or "middle": (x, y)
         for y, high in enumerate(("top", "", "bottom")) for x, wide in enumerate(("left", "", "right"))}
QUALITY = 75  # eyes/src/glimpse.rs, QUALITY
MOST_BYTES = 30_000_000


def fetched(picture, folder):
    """The source's own file, by its checksum: from `folder`, or its address."""
    kept = folder / f"{picture['sha256']}.jpg"
    if not kept.exists():
        request = urllib.request.Request(picture["url"], headers={"user-agent": "see-count"})
        with urllib.request.urlopen(request, timeout=60) as answer:
            data = answer.read(MOST_BYTES)
        if hashlib.sha256(data).hexdigest() != picture["sha256"]:
            raise ValueError("the source gives another file than the one the question was written for")
        part = folder / f"{picture['sha256']}.part"
        part.write_bytes(data)
        part.rename(kept)
    return kept


def _sips(*args):
    subprocess.run(["sips", *map(str, args)], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def _read_bmp(path):
    """(width, height, rows of (blue, green, red) bytes, the top one first)."""
    data = path.read_bytes()
    start, = struct.unpack_from("<I", data, 10)
    width, height = struct.unpack_from("<ii", data, 18)
    bits, = struct.unpack_from("<H", data, 28)
    if data[:2] != b"BM" or bits not in (24, 32):
        raise ValueError("not a BMP of 24 or 32 bits")
    step, tall = bits // 8, abs(height)
    stride = (width * step + 3) // 4 * 4
    rows = []
    for y in range(tall):
        row = data[start + y * stride:start + y * stride + width * step]
        if step == 4:
            row = bytes(value for at, value in enumerate(row) if at % 4 != 3)
        rows.append(row)
    return width, tall, rows if height < 0 else rows[::-1]


def _write_bmp(path, rows):
    wide, high = len(rows[0]) // 3, len(rows)
    size = wide * 3 * high
    head = b"BM" + struct.pack("<IHHI", 54 + size, 0, 0, 54)
    head += struct.pack("<IiiHHIIiiII", 40, wide, high, 1, 24, 0, size, 2835, 2835, 0, 0)
    path.write_bytes(head + b"".join(bytes(row) for row in reversed(rows)))


def _cut(width, height, cut):
    """The 4:3 part: as large as fits, at `cut['at']` between the left and right, the top and bottom sides."""
    wide = min(width, height * WIDE / HIGH) * cut["share"]
    high = wide * HIGH / WIDE
    return (width - wide) * cut["at"][0], (height - high) * cut["at"][1], wide, high


def _shrunk(width, height, rows, cut, longest=WIDE, part=None):
    """`longest` by three quarters of it, each pixel the mean of those it covers; of that part of the cut alone."""
    left, top, wide, high = _cut(width, height, cut)
    if part:
        left, top = left + wide * PARTS[part][0] / 4, top + high * PARTS[part][1] / 4
        wide, high = wide / 2, high / 2
    across, down = longest, longest * HIGH // WIDE
    columns = []
    for x in range(across):
        first = min(int(left + x * wide / across), width - 1)
        columns.append((first, min(max(int(left + (x + 1) * wide / across), first + 1), width)))
    out = []
    for y in range(down):
        first = min(int(top + y * high / down), height - 1)
        last = min(max(int(top + (y + 1) * high / down), first + 1), height)
        some = rows[first:last]
        row = bytearray()
        for start, end in columns:
            count = (end - start) * len(some)
            for channel in range(3):
                total = sum(sum(line[start * 3 + channel:end * 3:3]) for line in some)
                row.append((total + count // 2) // count)
        out.append(row)
    return out


def light(rows):
    """The picture's mean brightness, 0 to 255 (BT.601), from every second row and column as the eyes take it."""
    total = count = 0
    for row in rows[::2]:
        blue, green, red = row[0::6], row[1::6], row[2::6]
        total += 0.114 * sum(blue) + 0.587 * sum(green) + 0.299 * sum(red)
        count += len(blue)
    return total / count


def darkened(rows, to, seed):
    """As in an evening room, where the camera's exposure runs out: every value scaled to a mean of `to`, with noise
    that grows with the light, as a sensor's does. How much of it a lamp's camera has was not measured here."""
    share, chance = to / light(rows), random.Random(seed)
    near = [[chance.gauss(0, 1) for _ in range(4096)] for _ in range(8)]
    out = []
    for row in rows:
        noise, at = near[chance.randrange(8)], chance.randrange(4096)
        dark = bytearray()
        for value in row:
            value *= share
            at = (at + 1) & 4095
            dark.append(max(0, min(255, round(value + noise[at] * (1.0 + 0.06 * value) ** 0.5))))
        out.append(dark)
    return out


def lifted(rows):
    """The eyes' own lift of a dark picture (`dark::Lift`): times 110 over its light, at most 8, from 1 to under 70."""
    now = light(rows)
    if not 1 <= now < 70:
        return rows
    by = min(110 / now, 8)
    table = bytes(min(255, round(value * by)) for value in range(256))
    return [row.translate(table) for row in rows]


def as_the_lamp_sees(question, folder, lift=False, longest=WIDE, part=None):
    """The question's picture as the talk gets it (JPEG bytes), and its mean brightness."""
    source = fetched(question["picture"], folder)
    name = "-".join([question["id"], str(longest), *(part or "").split(), *(["lifted"] if lift else [])])
    ready, plain = folder / f"{name}.jpg", folder / f"{name}.bmp"
    _sips("-s", "format", "bmp", source, "--out", plain)
    rows = _shrunk(*_read_bmp(plain), question["cut"], longest, part)
    if question.get("dark"):
        rows = darkened(rows, question["dark"], question["id"])
        if lift:
            # What the camera gives is a JPEG already when the eyes lift it.
            _write_bmp(plain, rows)
            _sips("-s", "format", "jpeg", "-s", "formatOptions", 90, plain, "--out", ready)
            _sips("-s", "format", "bmp", ready, "--out", plain)
            rows = lifted([bytearray(row) for row in _read_bmp(plain)[2]])
    _write_bmp(plain, rows)
    _sips("-s", "format", "jpeg", "-s", "formatOptions", QUALITY, plain, "--out", ready)
    plain.unlink()
    return ready.read_bytes(), light(rows)
