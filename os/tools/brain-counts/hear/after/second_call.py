"""second_call.py RUN…: a call of ours that falls into a line which somebody had already called the lamp with. The line is the lamp's by then; does the second call open anything?
Per played call: a line begun over 3 s before it, called by its name before our clip began, not over yet. What became of ours: taken as a line of its own, or swallowed. Times and counts, no word."""
import sys, os, gzip, json, collections
from bare_greeting import find, LAMP, T
from lines import messages
tot = collections.Counter()
for r in sys.argv[1:]:
    d = os.path.expanduser(r.rstrip('/'))
    try:
        p = next(d + n for n in ('/cases.jsonl', '/cases.jsonl.gz') if os.path.exists(d + n)); L, V, F = {}, {}, {}
        S = [(s['from'], s['to'], c['id']) for c in map(json.loads, filter(str.strip, gzip.open(p, 'rt') if p.endswith('.gz') else open(p))) for s in c.get('said') or [] if s.get('from') and LAMP.search(s['words'])]
        for at, t, b in messages(find(d), ('hearing/line', 'call/verdict')):
            if t == 'hearing/line':
                x = L.setdefault(b['line'], dict(at=at, end=None)); x['end'] = x['end'] or (at if b.get('final') else None)
            else:
                c = b.get('called') or {}
                if c.get('open') and c.get('why') == 'name': V.setdefault(b['line'], at)
                if b.get('settled'): F[b['line']] = c
    except (Exception, SystemExit): continue
    for a, z, i in S:
        tot['calls'] += 1
        o = [l for l, x in L.items() if x['at'] < a - 3000 and l in V and V[l] < a and (x['end'] or 9e15) > z]
        if not o: continue
        new = [l for l, x in L.items() if a - 300 <= x['at'] <= z + 12000 and l in V and l not in o]
        k = 'cut out as its own' if new else 'swallowed'; tot[k] += 1
        print(' ', os.path.basename(d), i, T(a), k, 'line', o[-1][-4:], 'called', round((a - V[o[-1]]) / 1000), 's before; it ended', round(((L[o[-1]]['end'] or z) - z) / 1000), 's after our call')
print('TOGETHER', dict(tot))
