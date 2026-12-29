"""begins_before.py RUN…: asleep, ears opened by a call: how many ms before the name's first sign does its first line begin, and how long is it; woken against lost. Numbers only."""
import sys, os, collections, statistics as S
from lines import messages
R = []
for r in sys.argv[1:]:
    M = sorted(messages(os.path.expanduser('~/lamp-camera/' + r + '/bus.jsonl.gz'), ('gate/senses', 'name/heard', 'hearing/line')), key=lambda m: m[0]); o = None; O = []; N = []
    for at, t, b in M:
        if t == 'name/heard': N.append((at, b['hearing'], b.get('score') or 0))
        elif t == 'gate/senses':
            w = b.get('why') if b.get('open') else None
            if w == 'like_its_name' and not o: o = dict(at=at, ln={})
            elif not w and o: o['awake'] = bool(b.get('open')); o['end'] = at; O.append(o); o = None
        elif b.get('line'):
            for q in [o] if o else [q for q in O[-1:] if at - q['end'] < 4000]:
                x = q['ln'].setdefault(b['line'], dict(s=b['start_us'], ms=0, w='')); x['ms'] = (b.get('sound') or {}).get('for_ms') or x['ms']; x['w'] = x['w'] or (b.get('words') or '')
    for o in O:
        h = [n for n in N if o['at'] - 1500 <= n[0] <= o['at'] + 300]
        if not h or not o['ln']: R.append((r, o['at'], o['awake'], None, None, None)); continue
        x = min(o['ln'].values(), key=lambda x: abs(x['s'] - h[-1][1])); R.append((r, o['at'], o['awake'], round((h[-1][1] - x['s']) / 1000), x['ms'], round(max(n[2] for n in h), 2)))
for k in (True, False):
    q = sorted(x[3] for x in R if x[2] == k and x[3] is not None); print('woken' if k else 'lost', len([x for x in R if x[2] == k]), 'openings; ms before the first sign:', q, 'middle', S.median(q) if q else None)
if os.environ.get('SHOW'): [print(*x) for x in R]
