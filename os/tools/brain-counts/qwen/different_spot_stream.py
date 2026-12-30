#!/usr/bin/env python3
"""`different_spot.py`'s fourth way over a stream of pictures: is this one another than all that was seen of this spot? (PM, 8219375993, 1)

    python3.12 -m venv v && v/bin/pip install torch==2.2.2 "numpy<2" timm pillow      # an Intel Mac: torch 2.2.2 is the last that runs there, and wants Python 3.8 to 3.12
    v/bin/python -B different_spot_stream.py --fetch                                  # once: the small encoder, from Hugging Face
    SOURCE | HF_HUB_OFFLINE=1 v/bin/python -B different_spot_stream.py > numbers.txt
    v/bin/python -B different_spot_stream.py --test

**In,** for each picture: eight bytes of time (little-endian double), four of length (little-endian, unsigned), the JPEG. **Length 0 and no JPEG says "the head has turned": it forgets all it kept.** Send it once the head rests again; no line comes out for it. **Out,** a line of JSON for each, numbers alone:
- `t` its time · `another` 1 or 0 · `far` how different, a change above `line`. *That's all there is to "how sure": how far from the line, no probability.*
- `places` the three most different, the first first, as [row, column, how different]: 16 by 16, from the upper left, [0, 0] to [15, 15]
- `middle` the middle place's difference, which `far` has taken off · `unseen` how many of the 256 places lie where no kept picture reaches: nothing is told of those
- `kept` against how many it was held · `ms` how long it took · `left_out` how many pictures before this one it left out because it was behind
- the first picture, and the first after a turn, is `another` with `kept` 0 and no `far`; one that can't be read has `unreadable` 1 and no `another`

**Kept** is the first picture and each that was another: 256 places of 384 numbers, 0.4 MB, in memory alone, gone when it ends. At most `--kept` of them, 100; then the one goes that last fitted longest ago, *so a spot last seen long ago can be new again.* It writes no file and sends nothing. One thread, lowest priority.
**The way and the line are the first set's,** small encoder, after layer 4; nothing is chosen here.

**It does NOT notice by itself that the camera looks elsewhere.** Up to a quarter of the picture aside it lays the pictures over each other. In a view that's wholly another, every place is different, the middle one as well, and that is taken off: it may say 0. `middle` is there to see it by, without a line. So tell it of turns by length 0, or set them apart afterwards by their times. *It forgets the view it turned from as well: back there, all is new once.*

**Read, 30 Dec, on a server's processor, torch 2.2.2, no Mac tried.** The first set comes out as before: 2 of 38 and 29 of 30. Some 60 ms a picture on one thread, some 110 ms more with 100 kept; 420 MB of memory.
- **A wholly other view, 19 photos, each after another: a change in 0 of 19.** The middle was 0.77 to 0.85 there; for the same photo a fifth darker 0.01 to 0.06, cut 10 of 100 aside 0.31 to 0.52, 40 of 100 aside 0.51 to 0.77.
- **Something small,** a box drawn into each of 19 photos, in the upper third and on the desk, by its share of the picture's width: 6 of 100 found 19 and 19 · 5 of 100, 17 and 19 · 3 of 100, 9 and 15 · 2 of 100, 5 and 7. `far` wants three places, and something small fills one.
  Its place was still the first of `places` in 19 of 19 down to 2 of 100: *so read `places` where `another` is 0, too.*
"""
import argparse
import io
import json
import os
import statistics
import struct
import sys
import threading
import time

GRID, SIDE, LAYER, REACH = 16, 256, 4, 4
NAME = "vit_pe_core_small_patch16_384.fb"
LINE = 0.372
HEAD = struct.Struct("<dI")
LARGEST = 20_000_000


def pictures(source):
    """(time, JPEG) until the stream ends; a picture cut off at the end is none."""
    def whole(count):
        parts = []
        while count:
            part = source.read(count)
            if not part:
                return None
            parts.append(part)
            count -= len(part)
        return b"".join(parts)
    while (head := whole(HEAD.size)) is not None:
        at, length = HEAD.unpack(head)
        if length > LARGEST:
            sys.exit(f"a picture of {length} bytes: the stream isn't time, length, JPEG")
        if (jpeg := whole(length)) is None:
            return
        yield at, jpeg


class Newest:
    """Holds one picture, the newest, how many went by unread, and whether the head turned before it."""

    def __init__(self, source):
        self.next, self.out, self.turned, self.over, self.woken = None, 0, False, False, threading.Condition()
        threading.Thread(target=self.read, args=(source,), daemon=True).start()

    def read(self, source):
        try:
            for one in pictures(source):
                with self.woken:
                    self.out += self.next is not None
                    # A picture from before the turn that nobody has read yet goes with what was kept.
                    self.next = one if one[1] else None
                    self.turned |= not one[1]
                    self.woken.notify()
        except SystemExit as why:
            print(why, file=sys.stderr)
        finally:
            with self.woken:
                self.over = True
                self.woken.notify()

    def __iter__(self):
        while True:
            with self.woken:
                self.woken.wait_for(lambda: self.next is not None or self.over)
                if self.next is None:
                    return
                (at, jpeg), out, turned = self.next, self.out, self.turned
                self.next, self.out, self.turned = None, 0, False
            yield at, jpeg, out, turned


class Known:
    """What was seen of this spot: the same sums as `different_spot.laid_over`, for all the kept ones at once."""

    def __init__(self, most):
        import torch
        self.torch, self.most, self.rows, self.used, self.count = torch, most, [], [], 0
        self.shifts, self.near = [], []
        cells = range(GRID)
        for down in range(-REACH // 2, REACH // 2 + 1):
            for right in range(-REACH, REACH + 1):
                self.shifts.append((down, right))
                pairs, near = [], []
                for y in cells:
                    for x in cells:
                        y0, x0 = y + down, x + right
                        if y0 in cells and x0 in cells:
                            pairs.append((y0 * GRID + x0) * GRID * GRID + y * GRID + x)
                            around = [b * GRID + a for b in range(max(0, y0 - 1), min(GRID, y0 + 2)) for a in range(max(0, x0 - 1), min(GRID, x0 + 2))]
                            near.append((y * GRID + x, around + around[:1] * (9 - len(around))))
                self.near.append((torch.tensor(pairs), torch.tensor([place for place, _ in near]), torch.tensor([around for _, around in near])))

    def apart(self, now):
        """[how different each place is from the nearest in any kept one, 9 where none reaches], and which kept one fits best"""
        torch = self.torch
        alike = torch.stack(self.rows) @ now.T
        flat = alike.reshape(len(self.rows), -1)
        fits = torch.stack([flat[:, pairs].median(dim=1).values for pairs, _, _ in self.near], dim=1)
        out, apart = torch.full((GRID * GRID,), 9.0), []
        for n, fit in enumerate(fits.tolist()):
            _, _, at = max((one, shift, at) for at, (one, shift) in enumerate(zip(fit, self.shifts)))
            _, places, around = self.near[at]
            far = 1 - alike[n][around, places[:, None]].max(dim=1).values
            out[places] = torch.minimum(out[places], far)
            apart.append(float(far.mean()))
        return out.tolist(), apart.index(min(apart))

    def forget(self):
        self.rows, self.used = [], []

    def told(self, now):
        self.count += 1
        if not self.rows:
            self.rows, self.used = [now], [self.count]
            return {"another": 1, "kept": 0}
        kept = len(self.rows)
        places, best = self.apart(now)
        seen = sorted(((far, place) for place, far in enumerate(places) if far < 9), reverse=True)
        middle = statistics.median(far for far, _ in seen)
        far = sum(far for far, _ in seen[:3]) / 3 - middle
        if far > LINE:
            if kept >= self.most:
                oldest = self.used.index(min(self.used))
                del self.rows[oldest], self.used[oldest]
            self.rows.append(now)
            self.used.append(self.count)
        else:
            self.used[best] = self.count
        return {"another": int(far > LINE), "far": round(far, 3), "line": LINE, "places": [[*divmod(place, GRID), round(one, 3)] for one, place in seen[:3]],
                "middle": round(middle, 3), "unseen": GRID * GRID - len(seen), "kept": kept}


def encoder():
    """A function of a JPEG -> its 256 places' numbers after layer 4."""
    import timm
    import torch
    from PIL import Image
    model = timm.create_model(NAME, pretrained=True, num_classes=0, img_size=SIDE).eval()

    def read(jpeg):
        picture = Image.open(io.BytesIO(jpeg)).convert("RGB")
        if picture.width > 320:
            picture = picture.resize((320, round(320 * picture.height / picture.width)), Image.BOX)
        flat = torch.frombuffer(bytearray(picture.resize((SIDE, SIDE), Image.BICUBIC).tobytes()), dtype=torch.uint8).float().view(SIDE, SIDE, 3) / 255
        with torch.no_grad():
            got, = model.forward_intermediates((flat.permute(2, 0, 1)[None] - 0.5) / 0.5, indices=[LAYER - 1], intermediates_only=True, output_fmt="NLC", norm=False, stop_early=True)
        rows = got[0][-GRID * GRID:]
        return torch.nn.functional.normalize(rows - rows.mean(0), dim=-1)
    return read


def run(source, read, known, out=sys.stdout):
    for at, jpeg, left_out, turned in source:
        begun = time.perf_counter()
        if turned:
            known.forget()
        try:
            now = read(jpeg)
        except (OSError, ValueError, SyntaxError):
            said = {"unreadable": 1}
        else:
            said = known.told(now)
        print(json.dumps({"t": at, **said, "ms": round(1000 * (time.perf_counter() - begun)), "left_out": left_out}), file=out, flush=True)


def test():
    def packed(*some):
        return b"".join(HEAD.pack(at, len(one)) + one for at, one in some)
    assert HEAD.size == 12 and list(pictures(io.BytesIO(packed((1.5, b"ab"), (2.5, b"")) + b"cut"))) == [(1.5, b"ab"), (2.5, b"")]
    assert list(pictures(io.BytesIO(packed((1.0, b"abcd"))[:-1]))) == []
    # Behind: only the newest is left, and how many went by is said.
    newest = Newest(io.BytesIO(packed((1, b"a"), (2, b"b"), (3, b"c"))))
    with newest.woken:
        assert newest.woken.wait_for(lambda: newest.over, 5)
    assert list(newest) == [(3, b"c", 2, False)]
    # A turn isn't lost with the pictures left out, and what was seen before it doesn't count after it.
    newest = Newest(io.BytesIO(packed((1, b"a"), (2, b""), (3, b"c"), (4, b"d"))))
    with newest.woken:
        assert newest.woken.wait_for(lambda: newest.over, 5)
    assert list(newest) == [(4, b"d", 2, True)]
    try:
        import torch
    except ImportError:
        return print("ok, but for what needs torch")
    import different_spot as first
    dice = torch.Generator().manual_seed(1)

    def some(count):
        return torch.nn.functional.normalize(torch.randn(count, 32, generator=dice), dim=-1)
    wide = some(GRID * (GRID + 3)).view(GRID, GRID + 3, 32)
    room, turned = wide[:, :GRID].reshape(-1, 32), wide[:, 3:].reshape(-1, 32)
    thing = room.clone()
    thing[[100, 101, 117]] = some(3)
    # The same sums as in the first file, turned or not.
    for now in (thing, turned, some(256)):
        known = Known(5)
        known.told(room)
        said = known.told(now)
        assert abs(said["far"] - first.most(first.laid_over(room, now))) < 0.002, said
    # A thing is new once, at its place; the same again isn't, nor is the room without it. Turned aside nothing is new, and the strip is counted.
    known = Known(5)
    read = [known.told(one) for one in (room, thing, thing, room, turned)]
    assert [one["another"] for one in read] == [1, 1, 0, 0, 0] and {tuple(place[:2]) for place in read[1]["places"]} == {(6, 4), (6, 5), (7, 5)}
    assert read[4]["unseen"] == 3 * GRID and [one["kept"] for one in read] == [0, 1, 2, 2, 2]
    # What it can't: everything another is no change, and only the middle shows it.
    other = Known(5)
    other.told(room)
    said = other.told(some(256))
    assert said["another"] == 0 and said["middle"] > 0.4
    # No more are kept than allowed, and the one that fitted longest ago goes.
    few = Known(2)
    for one in (thing, room, thing):
        few.told(one)
    third = room.clone()
    third[[30, 31, 47]] = some(3)
    assert few.told(third)["another"] == 1 and len(few.rows) == 2 and few.used == [3, 4] and few.told(thing)["another"] == 0
    out = io.StringIO()

    def fake(jpeg):
        if jpeg == b"broken":
            raise OSError
        return room
    run([(1.0, b"x", 0, False), (2.0, b"broken", 3, False), (3.0, b"x", 0, False), (4.0, b"x", 0, True), (5.0, b"x", 0, False)], fake, Known(2), out)
    lines = [json.loads(line) for line in out.getvalue().splitlines()]
    assert [line.get("another") for line in lines] == [1, None, 0, 1, 0] and lines[3]["kept"] == 0 and lines[1]["unreadable"] == 1 and lines[1]["left_out"] == 3
    return print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--kept", type=int, default=100)
    given.add_argument("--fetch", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.kept < 1:
        sys.exit("--kept is one or more")
    os.nice(19)
    try:
        import torch
        torch.set_num_threads(1)
        torch.set_num_interop_threads(1)
    except ImportError:
        if not given.test:
            sys.exit("torch isn't installed: how, stands at the top of this file")
    if given.test:
        return test()
    read = encoder()
    if given.fetch:
        return print("the encoder is there")
    # Asked for its first pass before the stream is read, so that the first picture isn't the slow one.
    from PIL import Image
    blank = io.BytesIO()
    Image.new("RGB", (320, 240)).save(blank, "JPEG")
    read(blank.getvalue())
    return run(Newest(sys.stdin.buffer), read, Known(given.kept))


if __name__ == "__main__":
    main()
