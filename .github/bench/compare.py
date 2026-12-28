"""main's and the branch's name_replay --scores outputs, score by score."""
import sys


def read(path):
    steps, hearings, highest, grids = {}, {}, {}, []
    for text in open(path):
        f = text.rstrip("\n").split("\t")
        if f[0] == "G":
            grids.append((f[1], f[2], float(f[3])))
            continue
        name = f[0].rsplit("/", 1)[-1]
        if f[1] == "step":
            steps.setdefault(name, []).append((f[2], float(f[3]), f[4]))
        elif f[1] == "hearing":
            hearings.setdefault((name, f[2]), []).append((f[3], f[4], f[5]))
        elif f[1] == "highest":
            highest[name] = float(f[3])
    return steps, hearings, highest, grids


a, b = read(sys.argv[1]), read(sys.argv[2])
assert a[0].keys() == b[0].keys() and a[2].keys() == b[2].keys(), "files differ"
count = differ = 0
worst = (0.0, None)
for name, rows in a[0].items():
    assert len(rows) == len(b[0][name]), f"{name}: {len(rows)} against {len(b[0][name])} scores"
    for x, y in zip(rows, b[0][name]):
        assert (x[0], x[2]) == (y[0], y[2]), f"{name}: step {x} against {y}"
        count += 1
        d = abs(x[1] - y[1])
        differ += d > 0
        if d > worst[0]:
            worst = (d, (name, x[0], x[1], y[1]))
print(f"scores compared: {count}; differing in the 4th decimal or more: {differ}; furthest apart: {worst[0]:.4f} {worst[1] or ''}")
for bar in ("0.5", "0.9"):
    for kind in ("call-", "near-", "long"):
        files = [n for n in a[2] if n.startswith(kind)]
        heard = [sum((n, bar) in side[1] for n in files) for side in (a, b)]
        said = [sum(len(side[1].get((n, bar), [])) for n in files) for side in (a, b)]
        split = [n for n in files if ((n, bar) in a[1]) != ((n, bar) in b[1])]
        print(f"bar {bar} {kind:5} files {len(files):3}: main heard {heard[0]} ({said[0]} hearings), "
              f"branch {heard[1]} ({said[1]}); heard by one only: {split or 'none'}")
assert len(a[3]) == len(b[3]) and all(x[:2] == y[:2] for x, y in zip(a[3], b[3])), "grid scores differ in number or order"
apart = [abs(x[2] - y[2]) for x, y in zip(a[3], b[3])]
print(f"every grid's own score, one for each 10 ms of sound: {len(apart)} compared, by grid {[sum(x[0] == str(g) for x in a[3]) for g in range(8)]}; "
      f"not equal to 6 decimals: {sum(d > 0 for d in apart)}; over 0.0001: {sum(d > 0.000101 for d in apart)}; furthest apart: {max(apart):.6f}")
for way in ("hey", "oi", "bare"):
    files = [n for n in a[2] if n.startswith(f"call-{way}-")]
    print(f"calls by way, {way:4}: files {len(files)}, heard at 0.5 main {sum((n, '0.5') in a[1] for n in files)} branch "
          f"{sum((n, '0.5') in b[1] for n in files)}, at 0.9 main {sum((n, '0.9') in a[1] for n in files)} branch {sum((n, '0.9') in b[1] for n in files)}")
keys = set(a[1]) | set(b[1])
other = [k for k in keys if a[1].get(k) != b[1].get(k)]
print(f"hearings not identical (begin, score, said): {len(other)}")
for k in sorted(other)[:20]:
    print(" ", k, a[1].get(k), b[1].get(k))
