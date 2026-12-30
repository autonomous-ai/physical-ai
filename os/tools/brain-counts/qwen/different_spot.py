#!/usr/bin/env python3
"""Can the picture encoder the lamp has already say "this spot looks really different"? (the PM, 8218123857 on #13196, 2)

    python3 -B six_changes.py --dry SIX; python3 -B nothing_changed.py --dry NONE      # the pictures, on a Mac
    python3 -m pip install torch timm pillow
    python3 -B different_spot.py --six SIX --none NONE                                # processor only, a quarter of an hour or more; fetches both encoders once, 460 MB
    python3 -B different_spot.py --test                                               # without encoder and pictures

**Changes:** the 30 steps of `six_changes.py`, each picture against the one before it, both 320 across. **No change:** the 40 pairs of `nothing_changed.py`, `before` against `now-320`.
**Encoders,** in float, at 256 as the lamp has them: `large` PE-Core-B16, which reads what somebody at the desk is doing today; `small` PE-Core-S16, the one before it. How different two pictures are: one less the cosine of their numbers. `brightness` beside them is no encoder: the mean difference of the grey.
**Ways:** `whole`; `piece`, 4 by 3 pieces that overlap by half, the most changed one; `less middle`, that less the middle one of the twelve; and `few`, for the chip: only the three pieces whose brightness changed most, less the one whose brightness changed in the middle.
**Found with N wrong:** the line lies so that N of the 40 are above it, and so many of the 30 are.
**The head turned** is a harder "no change", of our own: the same photo cut twice, the second cut 5 or 10 of 100 of the picture's width aside, as the camera of a head that turned a little. How many of those are above the same line?
**Place by place** is a fourth way, of our own, and takes one pass: the encoder cuts a picture into 16 by 16 places anyway. Their numbers after its first layers, not the one sum at its end; the two pictures laid over each other where they fit best; each place against its nearest neighbours there; and the three most changed less the middle one. `pixels` is the same with no encoder. Beside it the light: the newer picture darker, warmer, lit from one side, and with a camera's noise.

*It can't show* a real camera's noise, the light going on, nor a person who only moves: photos and drawn things, and hands from films. No bar: the PM's list decides."""
import argparse
import pathlib
import random
import statistics
import sys

ENCODERS = {"large": "vit_pe_core_base_patch16_224.fb", "small": "vit_pe_core_small_patch16_384.fb"}
SIDE = 256
ACROSS, DOWN = 4, 3
WAYS = ("whole", "piece", "less middle", "few")
WRONG = (0, 2, 4)
ASIDE = (5, 10)
GRID = 16
LAYERS = (1, 2, 3, 4, 5, 6, 8, 12)
REACH = 4       # places to the side; half as many up and down


def pieces(wide, high):
    """The boxes of 4 by 3 pieces, each beginning in the middle of the one before."""
    w, h = 2 * wide / (ACROSS + 1), 2 * high / (DOWN + 1)
    return [tuple(round(at) for at in (x * w / 2, y * h / 2, x * w / 2 + w, y * h / 2 + h)) for y in range(DOWN) for x in range(ACROSS)]


def ways(whole, twelve, light):
    """{way: how different} by the whole picture's difference, the twelve pieces', and the twelve's in brightness."""
    by_light = sorted(range(len(light)), key=light.__getitem__)
    most, middle = by_light[-3:], by_light[len(light) // 2]
    return {"whole": whole, "piece": max(twelve), "less middle": max(twelve) - statistics.median(twelve), "few": max(twelve[at] for at in most) - twelve[middle]}


def line(calm, wrong):
    """What is above it is called a change: so many of these where nothing changed are, and no more."""
    return sorted(calm, reverse=True)[wrong]


def table(name, changed, calm, turned, kinds):
    for way in WAYS:
        rows, cells = [one[way] for one in calm], []
        for wrong in WRONG:
            found = [one[way] > line(rows, wrong) for one in changed]
            cells.append(str(sum(found)))
        two = line(rows, 2)
        found = [one[way] > two for one in changed]
        hands = [ok for ok, kind in zip(found, kinds) if kind == "hands"]
        aside = " | ".join(f"{sum(one[way] > two for one in turned[share])} of {len(turned[share])}" for share in ASIDE)
        print(f"| {name}, {way} | " + " | ".join(cells) + f" | {sum(hands)} of {len(hands)} | {sum(found) - sum(hands)} of {len(found) - len(hands)} | {aside} |")


def opened(file):
    from PIL import Image
    return Image.open(file).convert("RGB")


def cut_aside(picture, share):
    """(one cut of it, another cut so many hundredths of its width aside), both 320 by 240."""
    from PIL import Image
    wide, high = picture.size
    w, h, off = round(0.85 * wide), round(0.85 * high), round(share / 100 * wide)
    return tuple(picture.crop((x, high - h, x + w, high)).resize((320, 240), Image.BICUBIC) for x in (0, off))


def six(folder):
    """[(kind of change, before, now)]"""
    import six_changes
    import json
    dice, out = random.Random(30), []
    for desk in json.loads((six_changes.HERE / "six_changes.json").read_text(encoding="utf-8")):
        steps = six_changes.play(desk, dice)
        files = [folder / f"{desk['id']}-{n}-small.jpg" for n in range(len(steps))]
        if not all(file.exists() for file in files):
            print(f"{desk['id']}: left out, its pictures aren't there")
            continue
        out += [(steps[n][1], opened(files[n - 1]), opened(files[n])) for n in range(1, len(steps))]
    return out


def calm(folder):
    return [(opened(file), opened(file.with_name(file.name.replace("-before", "-now-320")))) for file in sorted(folder.glob("*-before.jpg"))]


def turned(folder):
    files = sorted(folder.glob("*-0-now-800.jpg"))
    return {share: [cut_aside(opened(file), share) for file in files] for share in ASIDE}


def parts(picture):
    return [picture, *(picture.crop(box) for box in pieces(*picture.size))]


def grey(pairs):
    import numpy
    out = []
    for two in pairs:
        a, b = ([numpy.asarray(part.convert("L"), dtype=float) for part in parts(one)] for one in two)
        out.append([float(numpy.abs(x - y).mean()) for x, y in zip(a, b)])
    return out


def encoder(name):
    """A function of [pictures] -> their numbers, each of length one."""
    import numpy
    import timm
    import torch
    from PIL import Image
    model = timm.create_model(ENCODERS[name], pretrained=True, num_classes=0, img_size=SIDE).eval()
    mean, std = (torch.tensor(model.pretrained_cfg[key]).view(3, 1, 1) for key in ("mean", "std"))

    def read(pictures):
        out = []
        for at in range(0, len(pictures), 26):
            rows = [torch.from_numpy(numpy.array(one.resize((SIDE, SIDE), Image.BICUBIC))).permute(2, 0, 1) / 255 for one in pictures[at:at + 26]]
            with torch.no_grad():
                out.append(torch.nn.functional.normalize(model((torch.stack(rows) - mean) / std), dim=-1))
        return torch.cat(out)
    return read


def differences(pairs, read):
    out = []
    for two in pairs:
        a, b = (read(parts(one)) for one in two)
        out.append([1 - float(value) for value in (a * b).sum(-1)])
    return out


def laid_over(before, now, with_places=False):
    """How different each place of `now` is from the nearest ones of `before`, where the two fit best over each other. Both `GRID * GRID` rows of length one. What lies outside the older picture isn't told."""
    import torch
    before, now, fits = before.view(GRID, GRID, -1), now.view(GRID, GRID, -1), []

    def both(by):
        return slice(max(0, by), GRID + min(0, by)), slice(max(0, -by), GRID + min(0, -by))
    for down in range(-REACH // 2, REACH // 2 + 1):
        for right in range(-REACH, REACH + 1):
            (rows, their_rows), (columns, their_columns) = both(down), both(right)
            fits.append((float((before[rows, columns] * now[their_rows, their_columns]).sum(-1).median()), down, right))
    _, down, right = max(fits)
    out = []
    for y in range(GRID):
        for x in range(GRID):
            y0, x0 = y + down, x + right
            if 0 <= y0 < GRID and 0 <= x0 < GRID:
                near = before[max(0, y0 - 1):y0 + 2, max(0, x0 - 1):x0 + 2].reshape(-1, before.shape[-1])
                far = 1 - float((near @ now[y, x]).max())
                out.append(((y, x), far) if with_places else far)
    assert torch.is_tensor(now) and out
    return out


def most(places):
    return sum(sorted(places)[-3:]) / 3 - statistics.median(places)


def places(name):
    """A function of one picture -> {layer: its 256 places' numbers}."""
    import numpy
    import timm
    import torch
    from PIL import Image

    torch.set_num_threads(1)    # laying over is thousands of tiny sums: more threads only wait for each other

    def square(picture):
        return torch.from_numpy(numpy.array(picture.resize((SIDE, SIDE), Image.BICUBIC))).float() / 255

    def plain(picture):
        each = SIDE // GRID
        rows = square(picture).view(GRID, each, GRID, each, 3).permute(0, 2, 1, 3, 4).reshape(GRID * GRID, -1)
        rows = rows - rows.mean(1, keepdim=True)
        return {"plain": rows / (rows.norm(dim=1, keepdim=True) + 0.5)}
    if name == "pixels":
        return plain
    model = timm.create_model(ENCODERS[name], pretrained=True, num_classes=0, img_size=SIDE).eval()

    def read(picture):
        with torch.no_grad():
            got = model.forward_intermediates((square(picture).permute(2, 0, 1)[None] - 0.5) / 0.5, indices=[layer - 1 for layer in LAYERS], intermediates_only=True, output_fmt="NLC", norm=False)
        out = {}
        for layer, one in zip(LAYERS, got):
            rows = one[0][-GRID * GRID:]
            out[layer] = torch.nn.functional.normalize(rows - rows.mean(0), dim=-1)
        return out
    return read


def lights(pairs):
    """{what is other: the pairs with only that}"""
    import numpy
    from PIL import Image
    dice = numpy.random.default_rng(3)

    def of(picture, by=1.0, noise=0.0):
        rows = numpy.asarray(picture, dtype=float) * by
        return Image.fromarray((rows + dice.normal(0, noise, rows.shape) if noise else rows).clip(0, 255).astype("uint8"))
    side = numpy.linspace(0.6, 1.15, pairs[0][1].size[0])[None, :, None]
    return {
        "a fifth darker": [(a, of(b, 0.8)) for a, b in pairs], "half as bright": [(a, of(b, 0.5)) for a, b in pairs],
        "warmer": [(a, of(b, numpy.array([1.12, 1, 0.8]))) for a, b in pairs], "lit from a side": [(a, of(b, side)) for a, b in pairs],
        "noise": [(of(a, noise=8), of(b, noise=8)) for a, b in pairs],
    }


def by_places(sets, kinds, names):
    """One table more: the fourth way, by encoder and layer."""
    others = [name for name in sets if name not in ("changed", "calm")]
    heads = [f"head {name} of 100 aside" if name in ASIDE else name for name in others]
    print(f"\n| place by place, one pass | found with 0 of {len(sets['calm'])} wrong | with 2 | with 4 | of them hands, with 2 | things, with 2 | " + " | ".join(f"{head}, of {len(sets[name])}" for head, name in zip(heads, others)) + " |\n|---|" + "---:|" * (5 + len(others)))
    for name in ("pixels", *names):
        read = places(name)
        told = {which: [{layer: most(laid_over(a[layer], b[layer])) for layer in a} for a, b in ((read(one), read(two)) for one, two in pairs)] for which, pairs in sets.items()}
        for layer in told["calm"][0]:
            rows = [one[layer] for one in told["calm"]]
            above = {wrong: [one[layer] > line(rows, wrong) for one in told["changed"]] for wrong in WRONG}
            hands = sum(ok for ok, kind in zip(above[2], kinds) if kind == "hands")
            print(f"| {name}, {'' if layer == 'plain' else 'after layer '}{layer} | " + " | ".join(str(sum(above[wrong])) for wrong in WRONG) + f" | {hands} | {sum(above[2]) - hands} | "
                  + " | ".join(str(sum(one[layer] > line(rows, 2) for one in told[which])) for which in others) + " |", flush=True)


def run(given):
    changes, still, aside = six(given.six), calm(given.none), turned(given.none)
    kinds = [kind for kind, *_ in changes]
    sets = {"changed": [two for _, *two in changes], "calm": still, **aside}
    if len(changes) < 24 or len(still) < 36:
        sys.exit(f"{len(changes)} changes and {len(still)} pairs without one: too few")
    print(f"{len(changes)} changes, {len(still)} pairs without one, {len(aside[ASIDE[0]])} photos cut aside\n")
    print(f"| | found with 0 of {len(still)} wrong | with 2 | with 4 | of them hands, with 2 | things, with 2 | the head 5 of 100 aside, called a change | 10 of 100 |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    light = {name: grey(pairs) for name, pairs in sets.items()}
    for name in ("brightness", *given.encoders):
        read = None if name == "brightness" else encoder(name)
        told = {}
        for which, pairs in sets.items():
            rows = light[which] if read is None else differences(pairs, read)
            told[which] = [ways(row[0], row[1:], by[1:]) for row, by in zip(rows, light[which])]
        table(name, told["changed"], told["calm"], {share: told[share] for share in ASIDE}, kinds)
        sys.stdout.flush()
    by_places({**sets, **lights(still)}, kinds, given.encoders)


def test():
    boxes = pieces(320, 240)
    assert len(boxes) == 12 and boxes[0] == (0, 0, 128, 120) and boxes[1] == (64, 0, 192, 120) and boxes[-1] == (192, 120, 320, 240)
    still = [0.1] * 12
    one = [*still[:5], 0.5, *still[6:]]
    got = ways(0.2, one, [1, 2, 3, 4, 5, 90, 6, 7, 8, 9, 10, 11])
    assert got["whole"] == 0.2 and got["piece"] == 0.5 and abs(got["less middle"] - 0.4) < 1e-9 and abs(got["few"] - 0.4) < 1e-9
    # All alike is no spot; and a spot whose brightness says nothing is missed by "few" alone.
    assert ways(0.5, [0.5] * 12, list(range(12)))["less middle"] == 0 and ways(0.2, one, [9, 9, 9, 9, 9, 0, 8, 8, 8, 8, 8, 8])["few"] == 0
    calm_ = [n / 100 for n in range(40)]
    assert [sum(one > line(calm_, wrong) for one in calm_) for wrong in WRONG] == [0, 2, 4]
    assert abs(most([0.1] * 20 + [0.7] * 3) - 0.6) < 1e-9 and most([0.3] * 9) == 0
    try:
        import torch
    except ImportError:
        return print("ok, but for what needs torch")
    # The same places moved by two to the side are nothing new; one that's another is, and at the edge that came into view nothing is told.
    dice = torch.Generator().manual_seed(1)
    far = torch.nn.functional.normalize(torch.randn(GRID, GRID + 2, 32, generator=dice), dim=-1)
    first, then = far[:, :GRID].reshape(-1, 32), far[:, 2:].clone()
    got = laid_over(first, then.reshape(-1, 32))
    assert len(got) == GRID * (GRID - 2) and max(got) < 1e-5
    then[5, 5:8] = -then[5, 5:8]
    assert most(laid_over(first, then.reshape(-1, 32))) > 0.5
    return print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--six", type=pathlib.Path)
    given.add_argument("--none", type=pathlib.Path)
    given.add_argument("--encoders", nargs="+", choices=ENCODERS, default=list(ENCODERS))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not (given.six and given.none):
        sys.exit("--six and --none say where the pictures are")
    return run(given)


if __name__ == "__main__":
    main()
