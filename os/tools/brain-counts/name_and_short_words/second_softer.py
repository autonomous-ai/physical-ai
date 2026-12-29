"""How often one line had a sure sound of the name and then a softer sure one behind words: what `is_named` over any sound (Builder 4, e1e2426aca) calls anew. second_softer.py RECORD
Numbers and line ids alone."""
import sys, os, json, gzip, re, collections
L, S = {}, {}
for l in gzip.open(sys.argv[1], 'rt'):
    if '"name/heard"' not in l and '"hearing/line"' not in l: continue
    try: r = json.loads(l)
    except ValueError: continue
    b, wall = r['b'], (lambda us: r['at'] * 1000 - (r['at_us'] - us))
    if r['t'] == 'name/heard':
        k = (r.get('boot'), b.get('hearing')); old = S.get(k); S[k] = (None, old[1] if old else wall(b.get('hearing') or r['at_us']), max(b.get('score', 0), old[2] if old else 0), r['at'])
    elif r['t'] == 'hearing/line' and b.get('line'):
        x = L.setdefault((None, b['line']), dict(start=wall(b['start_us']), end=0, words=[], at=r['at'], w=''))
        x['end'] = max(x['end'], r['at'] * 1000); w = b.get('words') or ''
        if w: x['words'].append(r['at'] * 1000); x['w'] = w if len(w) >= len(x['w']) else x['w']
N = list(S.values())
sure = [n for n in N if n[2] >= .9]; per = collections.defaultdict(list)
for boot, at, s, t in sure:
    own = [(x['start'], k) for k, x in L.items() if k[0] == boot and x['start'] - 1_500_000 <= at <= x['end']]
    if own: per[max(own)[1]].append((at, s))
two = {k: sorted(v) for k, v in per.items() if len(v) > 1}; soft = {}
for k, v in two.items():
    for i in range(1, len(v)):
        best = max(s for _, s in v[:i])
        if v[i][1] < best and any(v[i - 1][0] < w < v[i][0] for w in L[k]['words']): soft[k] = v
named = lambda k: bool(re.search(r'\blamp\b', L[k]['w'], re.I))
print(f'sure sounds {len(sure)}, lines with one {len(per)}, with two and more {len(two)}; a softer one behind words {len(soft)}: the name written {sum(named(k) for k in soft)}, not written {sum(not named(k) for k in soft)}')
for k, v in soft.items(): print(k[1], 'written' if named(k) else 'not written', [round(s, 2) for _, s in v], 'apart, s', [round((v[i][0] - v[i - 1][0]) / 1e6, 1) for i in range(1, len(v))])
