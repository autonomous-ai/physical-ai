"""held_open.py RUN[,HH:MM-HH:MM] …: how long does a line stand open after its last new word? Per record: lines, those over 30 s and 60 s long, and the seconds from the last change of its words (or its begin, where it has none) to its end: middle, nine in ten, longest, and lines held over 10 s and over 30 s that way.
Beside it, so that a louder room isn't taken for a build: words a minute in it, and the room's loudness, floor and nine in ten (`ears/level`). Counts and times, no word."""
import sys, os, statistics as st
from bare_greeting import find, T
from lines import messages
def q(x, p): x = sorted(x); return x[min(len(x) - 1, int(len(x) * p))] if x else 0
for r in sys.argv[1:]:
    p, _, w = r.partition(','); F, U = w.split('-') if w else ('00:00', '24:00'); L, V = {}, []; a = z = None
    try:
        for at, t, b in messages(find(os.path.expanduser(p.rstrip('/'))), ('hearing/line', 'ears/level')):
            if not F <= T(at)[:5] < U: continue
            a = a or at; z = at
            if t == 'ears/level':
                if b.get('level_db') is not None and not b.get('own_voice'): V.append((b['level_db'], b.get('floor_db') or 0))
                continue
            x = L.setdefault(b['line'], dict(at=at, new=at, w='', end=None, n=0)); q0 = (b.get('words') or '').strip()
            if x['end']: continue
            if b.get('final'): x['end'] = at; x['n'] = max(x['n'], len(q0.split())); continue
            if q0 and q0 != x['w'] and len(q0.split()) > x['n']: x['new'] = at; x['n'] = len(q0.split())
            x['w'] = q0
    except (Exception, SystemExit) as e: print(os.path.basename(p), 'not read', e); continue
    D = [x for x in L.values() if x['end']]; g = [(x['end'] - x['new']) / 1000 for x in D]; m = (z - a) / 60000
    print(f"{os.path.basename(p.rstrip('/')):24} {T(a)[:5]}-{T(z)[:5]} | lines {len(D):4}, over 30 s {sum(x['end'] - x['at'] > 3e4 for x in D):3}, over 60 s {sum(x['end'] - x['at'] > 6e4 for x in D):3} | no new word till the end: middle {q(g, .5):.1f}, 9 in 10 {q(g, .9):.1f}, longest {max(g or [0]):.0f} s; over 10 s {sum(x > 10 for x in g):3}, over 30 s {sum(x > 30 for x in g):3} | {sum(x['n'] for x in D) / m:.0f} words a min | room {q([v[0] for v in V], .5):.0f} / {q([v[0] for v in V], .9):.0f} dB, floor {q([v[1] for v in V], .5):.0f}")
