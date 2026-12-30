#!/usr/bin/env python3
"""The second set for `different_spot.py`'s fourth way: people who move. (PM, 8218784265; piece 5 of 8218945541)

    git worktree add /tmp/apart origin/quiet-2/same-result && cd /tmp/apart/os/tools/brain-counts/thing-or-somebody
    python3 -B apart.py --all --dry PEOPLE && python3 -B apart.py --dry CAME                                        # Quiet 2's pairs, free films; asks nobody
    python3 -B different_spot_people.py --six SIX --none NONE --people PEOPLE --came CAME                    # SIX and NONE as in different_spot.py
    python3 -B different_spot_people.py --test

**Fixed before any of these pictures was seen:** the way (one pass, the places after layer 4, laid over each other, the three most changed less the middle one) and its line, both from the first set: the line that lets 2 of its no-changes through. The stricter one, 0 of them, stands beside it. Nothing is chosen here.
The pairs are `apart.py`'s: two stills 22 s apart of somebody who sits and speaks before a standing camera; a box or a screen drawn in; before a plain wall the person taken out.
- `moved`, 45: somebody only moved. **A change there isn't false, for something does look different, but each one would be a look.**
- `came`, `gone`, `lit`: the person moved as well. *So "called a change" alone proves nothing: the last column says whether the place that's most different is the thing's.*
- `same` is the same picture twice, and must be 0.
**Read, 30 Dec, 18:24, called a change:** small, moved 19 of 45, came 45, gone 42, lit 33, at the thing's place 44, 42 and 26; somebody came 4 of 6, went 5 of 6; same 0. Large: moved 25, came 45, gone 44, lit 39, at its place 44, 39 and 33.
So it finds things and where they are; it is too lively for somebody who only shifts, and it mustn't be what notices people: that is pai-seen's.
*It can't show* a person at a desk who works, a lamp that turned, or real things: the box and the screen are drawn. No picture is kept or written by this; it prints counts."""
import argparse
import pathlib
import sys

import different_spot as first

LAYER = 4
CASES = {"moved": ("first", "second"), "came": ("first", "second-box"), "gone": ("second-box", "first"), "lit": ("first-dark", "second-lit"), "same": ("first", "first")}
WHO = {"somebody came": ("without", "with"), "somebody went": ("with", "without")}
DRAWN = 366, 190    # apart.py draws into the lowest 366 less 206 rows, and up to 190 across, of a picture 800 wide


def where(before, now):
    """The place, as (row, column), that is most different; the same laying over as `different_spot.laid_over`."""
    grid, best = first.GRID, (-1.0, None)
    far = first.laid_over(before, now, with_places=True)
    for place, one in far:
        best = max(best, (one, place))
    assert 0 <= best[1][0] < grid
    return best[1]


def on_the_thing(place, wide, high):
    """Whether that place touches the lower left corner in which the thing is drawn."""
    rows = high * 800 / wide
    top, bottom, left = place[0] * rows / first.GRID, (place[0] + 1) * rows / first.GRID, place[1] * 800 / first.GRID
    return bottom > rows - DRAWN[0] + 206 and top < rows - DRAWN[0] + 366 and left < DRAWN[1]


def pairs(folder, cases):
    """{case: [(number, before, now)]}"""
    out = {}
    for case, (older, newer) in cases.items():
        numbers = sorted((int(file.name.split("-")[0]) for file in folder.glob(f"*-{older}.jpg") if file.name.split("-", 1)[1] == f"{older}.jpg"))
        out[case] = [(n, first.opened(folder / f"{n}-{older}.jpg"), first.opened(folder / f"{n}-{newer}.jpg")) for n in numbers if (folder / f"{n}-{newer}.jpg").exists()]
    return out


def run(given):
    still, changes = first.calm(given.none), first.six(given.six)
    sets = {**pairs(given.people, CASES), **pairs(given.came, WHO)}
    if [len(sets[case]) for case in (*CASES, *WHO)] != [45] * 5 + [6] * 2:
        sys.exit(f"not all the pictures are there: { {case: len(some) for case, some in sets.items()} }")
    for name in given.encoders:
        whole = first.places(name)

        def read(picture):
            return whole(picture)[LAYER]

        def told(a, b):
            return first.most(first.laid_over(a, b))
        calm = [told(read(a), read(b)) for a, b in still]
        lines = first.line(calm, 2), first.line(calm, 0)
        again = [sum(told(read(a), read(b)) > line for _, a, b in changes) for line in lines]
        print(f"\n**{name}, after layer {LAYER}.** Lines of the first set: {lines[0]:.3f} (finds {again[0]} of its {len(changes)}) and {lines[1]:.3f} ({again[1]})\n")
        print("| the pair | called a change | by the stricter line | the most different place is the thing's | how different: least, middle, most |\n|---|---:|---:|---:|---|")
        for case, some in sets.items():
            rows, right = [], 0
            for _, a, b in some:
                before, now = read(a), read(b)
                rows.append(told(before, now))
                right += case in ("came", "gone", "lit") and on_the_thing(where(before, now), *b.size)
            for title, part in ((case, rows), *(((f"{case}, only Quiet 2's nine of 03:34", rows[-9:]),) if case in ("came", "gone", "lit") else ())):
                order = sorted(part)
                print(f"| {title} | {sum(one > lines[0] for one in part)} of {len(part)} | {sum(one > lines[1] for one in part)} | "
                      + (f"{right} of {len(rows)}" if part is rows and case in ("came", "gone", "lit") else "") + f" | {order[0]:.2f}, {order[len(order) // 2]:.2f}, {order[-1]:.2f} |", flush=True)


def test():
    assert on_the_thing((13, 1), 320, 180) and not on_the_thing((13, 9), 320, 180) and not on_the_thing((2, 1), 320, 180)
    assert set(CASES) & set(WHO) == set()
    try:
        import torch
    except ImportError:
        return print("ok, but for what needs torch")
    dice = torch.Generator().manual_seed(1)
    room = torch.nn.functional.normalize(torch.randn(256, 32, generator=dice), dim=-1)
    other = room.clone()
    other[13 * 16 + 1] = -other[13 * 16 + 1]
    assert where(room, other) == (13, 1) and first.most(first.laid_over(room, room)) < 1e-5
    return print("ok")


def main():
    given = argparse.ArgumentParser()
    for name in ("six", "none", "people", "came"):
        given.add_argument("--" + name, type=pathlib.Path)
    given.add_argument("--encoders", nargs="+", choices=first.ENCODERS, default=["small", "large"])
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not (given.six and given.none and given.people and given.came):
        sys.exit("--six, --none, --people and --came say where the pictures are")
    return run(given)


if __name__ == "__main__":
    main()
