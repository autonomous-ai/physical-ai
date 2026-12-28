"""Every class of every window, the old way's answer beside the new one's.

compare.py OLD_DIR NEW_DIR OUT_DIR NAMES.txt
"""
import gzip, sys
from pathlib import Path

import numpy as np

old_dir, new_dir, out = map(Path, sys.argv[1:4])
names = Path(sys.argv[4]).read_text().splitlines()
assert len(names) == 521
# The bars a reader of ears/classes holds a score to: a laugh 0.05 (world),
# 0.5 (guard mode; music for its styles), 0.6 (speech and music, world), and
# 0.3, an older skills' laugh bar.
BARS = (0.05, 0.3, 0.5, 0.6)
VOICES = [0, 1, 2, 3, 12]
PLACE = {494, 500, 501, 502, 503, 504, 505, 506, 520}


def read(folder, name):
    return np.frombuffer((folder / name).read_bytes(), "<f4").reshape(-1, 521).astype(np.float64)


def sigmoid(x):
    return 1 / (1 + np.exp(np.minimum(-x, 700)))


files = sorted(p.name for p in old_dir.glob("*.f32"))
assert files and files == sorted(p.name for p in new_dir.glob("*.f32"))
old, new, where = [], [], []
for name in files:
    a, b = read(old_dir, name), read(new_dir, name)
    assert a.shape == b.shape and len(a), name
    old.append(a)
    new.append(b)
    where += [(name[:-4], w) for w in range(len(a))]
old, new = np.concatenate(old), np.concatenate(new)
a, b = sigmoid(old), sigmoid(new)
print(f"{len(files)} sounds, {len(where)} windows, {a.size} answers")
for what, x, y in (("logit", old, new), ("score", a, b)):
    diff = np.abs(x - y)
    w, c = np.unravel_index(diff.argmax(), diff.shape)
    print(f"largest {what} difference {diff[w, c]:.3g}: {where[w][0]} window {where[w][1]}, {names[c]}, "
          f"old {x[w, c]:.6f}, new {y[w, c]:.6f}")
for bar in BARS:
    crossed = (a >= bar) != (b >= bar)
    print(f"bar {bar}: {int((a >= bar).sum())} answers over it the old way, {int((b >= bar).sum())} the new, "
          f"{int(crossed.sum())} on one side and not the other; the nearest any came to it "
          f"{np.abs(a - bar).min():.2g}")
every = sum(int(((a >= bar) != (b >= bar)).sum()) for bar in np.arange(1, 100) / 100)
print(f"every bar from 0.01 to 0.99: {every} on one side and not the other")


def likeliest(x):
    return [[c for c in np.argsort(-row, kind="stable") if c not in PLACE][:5] for row in x]


print(f"windows whose five likeliest kinds differ (names or order): "
      f"{sum(p != q for p, q in zip(likeliest(old), likeliest(new)))}")
h = lambda x: np.round(x[:, VOICES].max(axis=1) * 100)
print(f"windows whose 'somebody speaks', in hundredths, differs: {int((h(a) != h(b)).sum())}")
print("knocks, the Knock score's highest per sound (old, new):")
for name in files:
    rows = [i for i, (n, _) in enumerate(where) if n == name[:-4]]
    if name.startswith("knock-"):
        print(f"  {name[:-4]}: {a[rows, 353].max():.5f} {b[rows, 353].max():.5f}")
with open(out / "classes.tsv", "w") as f:
    print("class\tname\thighest_old\thighest_new\tlargest_difference", file=f)
    for c in range(521):
        print(f"{c}\t{names[c]}\t{a[:, c].max():.6f}\t{b[:, c].max():.6f}\t{np.abs(a[:, c] - b[:, c]).max():.3g}", file=f)
with gzip.open(out / "answers.tsv.gz", "wt") as f:
    print("sound\twindow\tclass\told\tnew", file=f)
    for i, (name, w) in enumerate(where):
        f.writelines(f"{name}\t{w}\t{names[c]}\t{a[i, c]:.6g}\t{b[i, c]:.6g}\n" for c in range(521))
