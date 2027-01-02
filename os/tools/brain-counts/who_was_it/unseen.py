"""unseen.py FOLDER: who was it, by voice, where no face stood before the camera in that whole sentence (Look-up's faces.tsv and faces-twelve.tsv: `faces` is 0), and where one did. FOLDER: os/tools/brain-counts/who-was-it. Lines as they stood in the two counts; nothing set here."""
import collections, pathlib, sys
D = pathlib.Path(sys.argv[1]); rd = lambda f: [l.split('\t') for l in (D / f).read_text().splitlines() if l[0] != '#'][1:]
say = lambda v, l, d: (lambda v: v[0][1] if v[0][0] >= l and v[0][0] - v[1][0] >= d - 1e-12 else None)(sorted(v, reverse=True))
A = {r[0]: r for r in rd('asked.tsv')}; F = {(r[0], r[1]): int(r[2]) for r in rd('faces.tsv') + rd('faces-twelve.tsv')}
L = {'60': (.42, .18), '10': (.28, .14)}; rows = []
for r in rd('voices.tsv'):
    a = A[r[0]]
    if a[1] == 'counted': rows.append(("Look-up's 180, its line", r[1], F[r[0], r[1]], None if a[3] == 'stranger' else a[3], say([(float(r[i + 1]), r[i]) for i in range(2, 10, 2)], *L[r[1]]), max((float(r[i + 1]), r[i]) for i in range(2, 10, 2))[1]))
for r in rd('twelve.tsv'):
    v = [(float(r[i + 1]), r[i]) for i in range(9, 17, 2)]
    rows.append(("my 180, my line", r[0], F[f'{r[1]} {r[2]} {r[3]} {r[5]}', r[0]], None if r[6] == '1' else r[5], say(v, float(r[7]), float(r[8])), max(v)[1]))
print('| | introduced | face | right name | wrong name | not sure | a stranger given a name |\n|---|---|---|---:|---:|---:|---:|')
for name in ("Look-up's 180, its line", "my 180, my line"):
    for s in ('60', '10'):
        for seen in (False, True):
            its = [x for x in rows if x[0] == name and x[1] == s and (x[2] > 0) == seen]; k = [x for x in its if x[3]]; st = [x for x in its if not x[3]]
            r = sum(x[4] == x[3] for x in k); w = sum(x[4] not in (None, x[3]) for x in k)
            print(f"| {name} | {s} s | {'seen' if seen else '**none**'} | {r} of {len(k)} | {w} | {len(k) - r - w} | {sum(x[4] is not None for x in st)} of {len(st)} |")
