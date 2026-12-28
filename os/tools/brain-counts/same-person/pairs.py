#!/usr/bin/env python3
"""Row SFace, "never takes one person for another": pairs.py list LFW > LIST | pairs.py count LFW PRINTS.tsv...

LFW is the folder with `lfw/`, `pairs.txt` (the set's own 6,000 pairs), `pair_SLLFW.txt` (look-alikes) and `lfw_attributes.txt`. It prints numbers
alone, never a name. Set on 29 Dec 2026 before any print was made: from 0.363 on it's the same person (`who::SAME_PERSON`); straight ahead is a
nose within 0.15 of the middle between the eyes, turned one 0.35 and more beside it; worn is an attribute over 0.5, not worn one under -0.5.
Bars: at most 1 in 100 taken for somebody else, 9 in 10 known again, in each kind."""
import os, sys  # noqa: E401

SAME, AHEAD, TURNED, WORN = 0.363, 0.15, 0.35, 0.5


def picture(root, name, n):
    return f"{root}/lfw/{name}/{name}_{int(n):04}.jpg"


def standard(root):
    for line in open(f"{root}/pairs.txt").read().splitlines()[1:]:
        f = line.split("\t")
        if len(f) == 3:
            yield picture(root, f[0], f[1]), picture(root, f[0], f[2]), True
        elif len(f) == 4:
            yield picture(root, f[0], f[1]), picture(root, f[2], f[3]), False


def alike(root):
    files = [f"{root}/lfw/{line.strip()}" for line in open(f"{root}/pair_SLLFW.txt") if line.strip()]
    for a, b in zip(files[::2], files[1::2]):
        yield a, b, a.split("/")[-2] == b.split("/")[-2]


def worn(root):
    """1 for glasses, sunglasses or a hat, -1 for surely none of them, else 0."""
    rows = open(f"{root}/lfw_attributes.txt").read().splitlines()
    names = rows[1].split("\t")[1:]
    at = [names.index(name) for name in ("Eyeglasses", "Sunglasses", "Wearing Hat")]
    out = {}
    for row in rows[2:]:
        f = row.split("\t")
        most = max(float(f[i]) for i in at)
        out[picture(root, f[0].replace(" ", "_"), f[1])] = 1 if most > WORN else -1 if most < -WORN else 0
    return out


def main():
    what, root = sys.argv[1], os.path.abspath(sys.argv[2])
    pairs, hard = list(standard(root)), list(alike(root))
    if what == "list":
        print("\n".join(sorted({p for a, b, _ in pairs + hard for p in (a, b)})))
        return
    seen, none = {}, 0
    for name in sys.argv[3:]:
        for line in open(name):
            path, faces, turned, bright, dark = line.rstrip("\n").split("\t")
            if bright == "-":
                none += 1
                continue
            seen[path] = (abs(float(turned)), [float(x) for x in bright.split()], [float(x) for x in dark.split()] if dark != "-" else None)
    like = lambda a, b: sum(x * y for x, y in zip(a, b))  # noqa: E731
    wears = worn(root)
    kinds = {"from the front": [], "from the side": [], "glasses or a hat": [], "in the dark": [], "all of its own pairs": [], "look-alikes": []}
    lost = 0
    for a, b, same in pairs:
        if a not in seen or b not in seen:
            lost += 1
            continue
        (ta, pa, _), (tb, pb, db) = seen[a], seen[b]
        s = like(pa, pb)
        kinds["all of its own pairs"].append((same, s))
        if max(ta, tb) <= AHEAD:
            kinds["from the front"].append((same, s))
            if db:
                kinds["in the dark"].append((same, like(pa, db)))
        if max(ta, tb) >= TURNED:
            kinds["from the side"].append((same, s))
        if wears.get(a, 0) * wears.get(b, 0) == -1:
            kinds["glasses or a hat"].append((same, s))
    for a, b, same in hard:
        if not same and a in seen and b in seen:
            kinds["look-alikes"].append((same, like(seen[a][1], seen[b][1])))
    print(f"pictures {len(seen)}, no face found in {none}; pairs without one {lost}")
    print("| kind | the same person | known again | two people | taken for one | at 0.30 | at 0.42 |")
    for kind, rows in kinds.items():
        yes, no = [s for same, s in rows if same], [s for same, s in rows if not same]
        share = lambda hits, of: f"{hits} of {len(of)} ({100 * hits / len(of):.1f} %)" if of else "-"  # noqa: E731
        at = lambda bar: f"{100 * sum(s >= bar for s in yes) / max(1, len(yes)):.1f} / {100 * sum(s >= bar for s in no) / max(1, len(no)):.1f} %"  # noqa: E731
        print(f"| {kind} | {len(yes)} | {share(sum(s >= SAME for s in yes), yes)} | {len(no)} | {share(sum(s >= SAME for s in no), no)} | {at(0.30)} | {at(0.42)} |")


if __name__ == "__main__":
    main()
