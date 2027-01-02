"""who.py setting | count: "who was it, by voice" (Look-up's page, 8303808966 on #13470). Who was introduced in a group's first meeting, and is asked about by one sentence of the third: a name, the wrong name, or "not sure".
setting: the nine groups drawn by lot for it, every way tried; prints each way and the best one. count: the ways and lines written below as FIXED, over the 20 others, and the twelve people with films apart.
Strangers: for every two asked about one sentence from another group of the same site, so that the room doesn't give them away, and never one of the nine in the count."""
import collections, os, random, sys, zlib
W = os.environ['WHO'] + '/'; sys.path.insert(0, os.environ['AMI'] + '/py')
import numpy as np
# Set on the nine groups, 2 January, before anybody else was asked about: {name: (print, centre, held against others, {length: (line, lead)})}. The bars go by the first.
FIXED = {'the whole sentence': ('all', 'none', False, {'under 1.2 s': (0.3304, 0.0509), 'to 3 s': (0.4413, 0.0222), 'longer': (0.5121, 0.0136)}),
 "its first 1.8 s, as the lamp's own numbers go": ('18',
                                                   'all',
                                                   True,
                                                   {'under 1.2 s': (2.4516, 0.0115), 'to 3 s': (3.0008, 0.0023), 'longer': (3.1557, 0.0212)})}
BINS = ('under 1.2 s', 'to 3 s', 'longer'); WRONG, STRANGER = .02, .05
rows = [dict(zip(('g', 'site', 'part', 'kind', 'p', 'm', 's', 'at', 'n', 'had'), l.rstrip('\n').split('\t'))) for l in open(W + 'pieces.tsv')]
for r in rows: r['s'], r['had'] = float(r['s']), float(r['had'])
P = {k: np.fromfile(W + f'prints{k}.f32', '<f4').reshape(-1, 192) for k in ('18', 'all')}
unit = lambda x: x / np.maximum(np.linalg.norm(x, axis=-1, keepdims=True), 1e-9)
P = {k: unit(v) for k, v in P.items()}
length = lambda s: BINS[0] if s < 1.2 else BINS[1] if s <= 3 else BINS[2]

def asks(parts):
    """(group, index of the sentence, who it is or None for a stranger)"""
    out = []
    for g in sorted({r['g'] for r in rows if r['part'] in parts}):
        site = g[:2]; mine = [i for i, r in enumerate(rows) if r['g'] == g and r['kind'] == 'asked']
        from_ = ('setting',) if parts == ('setting',) else ('counted', 'twelve')
        others = [i for i, r in enumerate(rows) if r['site'] == site and r['g'] != g and r['kind'] == 'asked' and r['part'] in from_]
        out += [(g, i, rows[i]['p']) for i in mine]
        if others: out += [(g, i, None) for i in random.Random(zlib.crc32(g.encode())).sample(others, min(len(others), len(mine) // 2))]
    return out

def scores(asked, kind, centre, norm, known_s):
    """(best likeness, its lead over the next, whether it's the right one, stranger, length)"""
    X = P[kind]; out = []; room = {}
    learnt = {s: X[[i for i, r in enumerate(rows) if r['part'] == 'setting' and r['site'] == s and r['kind'] == 'known']].mean(0) for s in {r['site'] for r in rows} if any(r['part'] == 'setting' and r['site'] == s for r in rows)}
    every = X[[i for i, r in enumerate(rows) if r['part'] == 'setting' and r['kind'] == 'known']].mean(0)
    back = X[[i for i, r in enumerate(rows) if r['part'] == 'setting' and r['kind'] == 'known']]
    for g, i, who in asked:
        if g not in room:
            its = collections.defaultdict(list)
            for j, r in enumerate(rows):
                if r['g'] == g and r['kind'] == 'known' and r['had'] < known_s: its[r['p']].append(j)
            people = sorted(its); M = np.array([X[its[p]].mean(0) for p in people])
            c = {'none': 0, 'all': every, 'table': M.mean(0)}[centre]
            room[g] = people, unit(M - c), c, unit(back - c)
        people, M, c, B = room[g]; q = unit(X[i] - c); like = M @ q
        if norm:  # held against voices that are none of theirs, both ways round; in the setting a group's own are left out
            keep = np.array([r['g'] != g and not (who is None and r['g'] == rows[i]['g']) for r in rows if r['part'] == 'setting' and r['kind'] == 'known'])
            b = np.sort(B[keep] @ q)[-100:]; t = np.sort(M @ B[keep].T, axis=1)[:, -100:]
            like = ((like - b.mean()) / b.std() + (like - t.mean(1)) / t.std(1)) / 2
        o = np.argsort(-like); out.append((like[o[0]], like[o[0]] - like[o[1]], people[o[0]] == who, who is None, length(rows[i]['s'])))
    return out

def told(its, line, lead):
    yes = [x for x in its if x[0] >= line and x[1] >= lead]; known = sum(not x[3] for x in its); strange = len(its) - known
    return sum(x[2] for x in yes), sum(not x[2] and not x[3] for x in yes), sum(x[3] for x in yes), known, strange

def draw(its):
    """For a length: the line and the lead that name most rightly, a wrong name and a stranger's within the bars."""
    best = (0, float('inf'), 0.)
    for line in np.quantile([x[0] for x in its], np.linspace(0, 1, 81)):
        for lead in np.quantile([x[1] for x in its], np.linspace(0, .8, 33)) * 1.:
            right, wrong, strange, k, s = told(its, line, lead)
            if wrong <= WRONG * k and strange <= STRANGER * s and right > best[0]: best = right, float(line), float(lead)
    return best[1:]

def table(name, its, lines):
    print(f'\n{name}\n| | right name | wrong name | not sure | a stranger given a name |\n|---|---:|---:|---:|---:|'); all_ = np.zeros(5, int)
    for b in BINS:
        x = np.array(told([i for i in its if i[4] == b], *lines[b])); all_ += x
        print(f'| {b} | {x[0]} of {x[3]} | {x[1]} | {x[3]-x[0]-x[1]} | {x[2]} of {x[4]} |')
    r, w, s, k, n = all_; print(f'| **all** | **{r} of {k}** | **{w}** | {k-r-w} | **{s} of {n}** |'); return all_

if __name__ == '__main__':
    if sys.argv[1:] == ['setting']:
        A = asks(('setting',)); tried = []
        for kind in P:
            for centre in ('none', 'all', 'table'):
                for norm in (False, True):
                    its = scores(A, kind, centre, norm, 60); lines = {b: draw([i for i in its if i[4] == b]) for b in BINS}
                    x = sum(np.array(told([i for i in its if i[4] == b], *lines[b])) for b in BINS); first = np.mean([i[2] for i in its if not i[3]])
                    tried.append((int(x[0]), kind, centre, norm, lines)); print(kind, centre, 'held against others' if norm else '', '| right', x[0], 'of', x[3], '| wrong', x[1], '| strangers', x[2], 'of', x[4], f'| the right one is the likest {100*first:.0f} of 100')
        best = max(tried, key=lambda t: t[0]); print('\nthe best:', repr(best[1:]))
    elif sys.argv[1:] == ['count'] and FIXED:
        for way, (kind, centre, norm, lines) in FIXED.items():
          for name, parts in (('the 20 other groups', ('counted',)), ('the twelve with films', ('twelve',))):
            for s in (60, 10): table(f'{way}: {name}, introduced by {s} s', scores(asks(parts), kind, centre, norm, s), lines)
    else: sys.exit(__doc__)
