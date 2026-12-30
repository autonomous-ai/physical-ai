"""soft20.py [-v] RUN…: `soft20.json` read from a real lamp's record, soft against normal. A call is taken if a line with half of its own question's words was settled as called; in time: within 5 s of its last word; answered: a first answer to such a line begun within 15 s. Beside it the surest sound of the name and the dB at the lamp.
Bar from before the first play: soft 9 of 10 taken. Under 8 played, or soft and normal less than 7 dB apart at the lamp: no verdict. Whether the answer was right isn't told. No word but the list's own."""
import sys, os, re, gzip, json, statistics as st
from bare_greeting import find, LAMP, T
from lines import messages
from soft_or_not import own, clips
def read(d):
    p = next(d + n for n in ('/cases.jsonl', '/cases.jsonl.gz') if os.path.exists(d + n)); L, H, A = {}, [], {}
    C = [(c['id'], s) for c in map(json.loads, filter(str.strip, gzip.open(p, 'rt') if p.endswith('.gz') else open(p))) for s in (c.get('said') or [])[:1] if s.get('from')]
    for at, t, b in messages(find(d), ('hearing/line', 'call/verdict', 'name/heard', 'voice/line')):
        if t == 'name/heard': H.append((at - (b.get('ago_ms') or 0), b.get('score') or 0))
        elif t == 'voice/line': b.get('answers') and A.setdefault(b['answers'], at)
        else:
            x = L.setdefault(b['line'], dict(a=at, z=None, w=set(), s=None))
            if t == 'hearing/line': x['w'] |= own(b.get('words') or ''); x['z'] = x['z'] or (at if b.get('final') else None)
            elif b['called'].get('open') and b.get('settled'): x['s'] = x['s'] or at
    db = {c['case']: c['db'] for c in clips(d)}
    for i, s in C:
        a, z, q = s['from'], s['to'], own(s['words']); hit = {l: x for l, x in L.items() if (x['z'] or 9e15) >= a + 300 and x['a'] <= z + 12000 and 2 * len(q & x['w']) >= len(q)}
        on = [x['s'] for x in hit.values() if x['s']]; h = [A[l] for l in hit if A.get(l, 0) > a]
        yield i, T(a), bool(hit), (min(on) - z) / 1000 if on else None, (min(h) - z) / 1000 if h else None, max([v for at, v in H if a - 300 <= at <= z + 500], default=0), db.get(i)
if __name__ == '__main__':
    for r in [x for x in sys.argv[1:] if x[0] != '-']:
        d = os.path.expanduser(r.rstrip('/')); R = list(read(d)); print(os.path.basename(d)); M = {}
        if '-v' in sys.argv:
            for i, h, read_, s, w, n, v in R: print(f"  {h} {i:10} {'read' if read_ else 'NOT READ':8} {'taken %.1f s' % s if s is not None else 'NOT TAKEN':12} {'answered %.1f s' % w if w is not None else 'no answer':15} name {n:.2f}  {'-' if v is None else f'{v:.1f} dB'}")
        for k in sorted({x[0].rsplit('-', 1)[0] for x in R}):
            X = [x for x in R if x[0].rsplit('-', 1)[0] == k]; D = [x[6] for x in X if x[6] is not None]; M[k] = (len(X), sum(x[3] is not None for x in X), st.median(D) if D else None)
            print(f"  {k:10} played {len(X):2} | read {sum(x[2] for x in X):2} · taken {M[k][1]:2} · within 5 s {sum(x[3] is not None and x[3] <= 5 for x in X):2} · answered within 15 s {sum(x[4] is not None and x[4] <= 15 for x in X):2} | name at 0.6 {sum(x[5] >= .6 for x in X):2}, 0.9 {sum(x[5] >= .9 for x in X):2} | {'no level' if not D else f'{M[k][2]:.1f} dB at the lamp'}")
        if 'soft' in M and 'normal' in M:
            s, n = M['soft'], M['normal']; bad = s[0] < 8 or n[0] < 8 or None in (s[2], n[2]) or n[2] - s[2] < 7
            print('  VERDICT', 'none: too few played, or the two were too alike in loudness' if bad else 'HELD' if s[1] >= .9 * s[0] else 'MISSED')
