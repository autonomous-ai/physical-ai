#!/usr/bin/env python3
"""A cup put down right before somebody at the quiet desk, drawn into the cells of the picture at twelve times and three places inside their box, two cells by two, and left there for two minutes; a hand is in the cells about it for the two seconds before. After how many seconds is a
question asked that has it in its newest picture, and how many looks an hour does each reason cost without any cup? No model.

    cup_before.py EN2005a.Closeup3.avi [--shown]

The reasons, each beside "something lies still where nobody is": a cell inside their box that differs from the last picture asked of and has lain still for three seconds, `same` seconds unchanged before it changed, with at least `around` of the eight about it moved in those three, and the same in the last `shown` pictures that were asked
of: a desk that looked so each time it looked, without a number of minutes (`--shown`, these alone)."""
import sys
import numpy as np
import quiet_desk as q

BODY = np.zeros((12, 16), bool); BODY[int(.48 * 12):, int(.32 * 16):int(np.ceil(.86 * 16))] = True
PLACES = {"before the chest": (10, 8), "at the elbow": (10, 11), "beside the head": (7, 12)}


def asked(C, same, around, off=False, shown=1):
    out, last, w, new, had_shown = [(0, [0])], C[0], [], -99, [C[0]]
    lain, had = np.zeros((12, 16), int), np.zeros((12, 16), int)
    for t in range(1, len(C)):
        mv = np.abs(C[t] - C[t - 1]) >= q.STEP
        had = np.where(mv, np.maximum(had * (lain < 3), lain), had)
        lain = np.where(mv, 0, lain + 1)
        d, due = np.abs(C[t] - last) >= q.STEP, t - out[-1][0] >= 10
        if not w and (not d.any() or t - out[-1][0] < 5):
            continue
        reason = (d & ~BODY & (lain >= 3)).any()
        inside = d & BODY & (lain >= 3) & (had >= same)
        if shown > 1:
            inside &= (len(had_shown) >= shown) & (np.ptp(had_shown[-shown:], axis=0) < q.STEP)
        if not off and not reason and inside.any():
            m = np.pad(lain < 3, 1); n = sum(m[1 + a:13 + a, 1 + b:17 + b] for a in (-1, 0, 1) for b in (-1, 0, 1) if a or b)
            reason = (inside & (n >= around)).any()
        if w and t - w[0] >= 30 or due and reason:
            if due:
                out.append((t, w + [t])); last, w = C[t], []; had_shown.append(last)
            continue
        if t - new >= 5 and (not w or q.differs(C[t], C[w[-1]])):
            w.append(t); new = t
    return out


def main():
    C = q.read(sys.argv[1], 1190, 3470); r = np.random.default_rng(1)
    ways = (("no such reason", (0, 0, True)), ("0 · 0", (0, 0)), ("0 · 3", (0, 3)), ("60 · 0", (60, 0)), ("60 · 3", (60, 3)), ("120 · 0", (120, 0)), ("120 · 3", (120, 3)))
    if "--shown" in sys.argv:
        ways = (ways[0], ways[3], *((f"the same in the last {n} asked of", (0, 0, False, n)) for n in (2, 3, 4, 6)), *((f"the same in the last {n}, 3 around it moved", (0, 3, False, n)) for n in (2, 3)))
    print("| same before, s · around it moved | looks an hour | " + " | ".join(f"{p}: middle · within 10 s, of 12" for p in PLACES) + " |\n|---|---:|" + "---|" * len(PLACES))
    for name, a in ways:
        cells = []
        for row, col in PLACES.values():
            late = []
            for k in range(12):
                at = 180 + k * 170; D = [c.copy() for c in C[:at + 120]]
                for t in (at - 2, at - 1):
                    D[t][row - 1:row + 3, col - 1:col + 3] = r.uniform(20, 220, D[t][row - 1:row + 3, col - 1:col + 3].shape)
                for t in range(at, at + 120):
                    D[t][row:row + 2, col:col + 2] = 235
                late.append(next((t - at for t, _ in asked(D, *a) if t >= at), 120))
            cells.append(f"{np.median(late):.0f} s · {sum(x <= 10 for x in late)}")
        print(f"| {name} | {len(asked(C, *a)) / len(C) * 3600:.0f} | " + " | ".join(cells) + " |", flush=True)


if __name__ == "__main__":
    main()
