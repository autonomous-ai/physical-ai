"""how_soon_there.py [-v] RUN…: "I call it, and it's there": how soon? For each played call by name, from the moment our clip begins ("Hey") till the lamp first says that it was called (`call/verdict`, open).
 at once      while the caller still speaks, or before
 late         only after their last word: 0 to 1 s, 1 to 3 s, over 3 s
 never        within 15 s after it
Beside it: whether the first sign came by the name or because of what was asked, and whether it was taken back. A call into a line that was called already has no first sign of its own: counted apart. Asleep lists are left out (`gate/senses` says so). Counts and times, no word."""
import sys, os, gzip, json, collections, statistics
from bare_greeting import find, LAMP, T
from lines import messages
def one(d):
    p = next(d + n for n in ('/cases.jsonl', '/cases.jsonl.gz') if os.path.exists(d + n)); V, G, L = [], [], {}
    S = [(s['from'], s['to'], c['id']) for c in map(json.loads, filter(str.strip, gzip.open(p, 'rt') if p.endswith('.gz') else open(p))) for s in c.get('said') or [] if s.get('from') and LAMP.search(s['words']) and s['words'].lower().startswith('hey')]
    for at, t, b in messages(find(d), ('call/verdict', 'gate/senses', 'hearing/line')):
        if t == 'gate/senses': G.append((at, bool(b.get('open')) and not b.get('why')))
        elif t == 'hearing/line':
            x = L.setdefault(b['line'], [at, None]); x[1] = x[1] or (at if b.get('final') else None)
        else: V.append((at, b['line'], b.get('called') or {}))
    out = []
    for a, z, i in S:
        g = [o for at, o in G if at <= a]
        if g and not g[-1]: out.append((i, 'asleep', None, None)); continue
        was = {}
        for at, l, c in V:
            if at < a: was[l] = c.get('open')
        if any(o and L.get(l, [0, 1])[1] is None or o and (L[l][1] or 0) > z for l, o in was.items() if l in L): out.append((i, 'line called before', None, None)); continue
        f = next(((at, l, c) for at, l, c in V if a <= at <= z + 15000 and c.get('open')), None)
        if not f: out.append((i, 'never', None, None)); continue
        out.append((i, 'at once' if f[0] <= z else 'late', f[0] - a, (f[0] - z, f[2].get('why'))))
    return out
if __name__ == '__main__':
    tot = collections.defaultdict(list)
    for r in [x for x in sys.argv[1:] if x[0] != '-']:
        d = os.path.expanduser(r.rstrip('/'))
        try: o = one(d)
        except (Exception, SystemExit) as e: continue
        o = [x for x in o if x[1] != 'asleep']
        if not o: continue
        tot[os.path.basename(d)] = o; tot['TOGETHER'] += o
    for k, o in sorted(tot.items(), key=lambda x: x[0] == 'TOGETHER'):
        n = collections.Counter(x[1] for x in o); t = sorted(x[2] / 1000 for x in o if x[2] is not None); e = [x[3][0] / 1000 for x in o if x[1] == 'late']
        w = collections.Counter(x[3][1] for x in o if x[1] == 'late')
        print(f"{k:28} {len(o):4} | at once {n['at once']:3} | late {n['late']:3} (≤1 s {sum(x <= 1 for x in e)}, 1–3 {sum(1 < x <= 3 for x in e)}, over {sum(x > 3 for x in e)}; {dict(w)}) | never {n['never']:2} | in a called line {n['line called before']:2} | from \"Hey\" on: middle {statistics.median(t) if t else 0:.1f} s, nine in ten {t[int(len(t) * .9)] if t else 0:.1f}")
        if '-v' in sys.argv and k != 'TOGETHER':
            for x in o:
                if x[1] == 'never' or x[1] == 'late' and x[3][0] > 3000: print('     ', x)
