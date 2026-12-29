"""Lines that were a call, got a "no" from the judge before their end, and what the end said. Numbers alone, no words. back_and_forth.py RECORD...
Asked by Quiet (#13122, 8173912408): "taken back at a pause and called after all at the end; more than one in the day, and 'to nobody' comes out again"."""
import sys, collections, datetime, json
from lines import messages
T = lambda a: datetime.datetime.fromtimestamp(a / 1000).strftime('%H:%M:%S')
for p in sys.argv[1:]:
    X = collections.defaultdict(list); keys = collections.Counter(); last = 0; first = None
    for at, t, b in messages(p, ('call/pause', 'call/verdict')):
        first = first or at; last = at; X[b['line']].append((at, t, b))
        if t == 'call/verdict': keys.update(list(b)); keys.update('called.' + k for k in b['called'])
    n = collections.Counter(); rows = []
    for l, E in X.items():
        end = next((e for e in E if e[1] == 'call/verdict' and e[2].get('settled')), None)
        if not end: continue
        i = next((i for i, e in enumerate(E) if e[1] == 'call/verdict' and not e[2].get('settled') and e[2]['called'].get('open')), None)
        if i is None: continue
        before = [e for e in E[i + 1:] if e[0] <= end[0] and e is not end]
        no = [e for e in before if e[1] == 'call/verdict' and not e[2]['called'].get('open') or e[1] == 'call/pause' and e[2].get('to_others')]
        k = (E[i][2]['called'].get('why'), 'a no between' if no else 'no no', 'end: call' if end[2]['called'].get('open') else 'end: none'); n[k] += 1
        if no and end[2]['called'].get('open'): rows.append((T(E[i][0]), l[-9:], 'back for %.1f s' % ((end[0] - no[0][0]) / 1000), [('pause' if e[1] == 'call/pause' else {a: b for a, b in e[2].items() if a not in ('line', 'words', 'heard', 'at_us', 'until_us')}) for e in no], end[2]['called'].get('why')))
    print(p.split('/')[-2], T(first), 'to', T(last), dict(keys)); [print('  ', *k, v) for k, v in sorted(n.items(), key=str)]; [print('    ', *map(str, r)) for r in rows]
    # what the "no" stood on, and whether its name was ever written
    import re; W = collections.defaultdict(str); S = collections.defaultdict(list)
    for at, t, b in messages(p, ('hearing/line',)): W[b['line']] += ' ' + (b.get('words') or '')
    k2 = collections.Counter()
    for l, E in X.items():
        end = next((e for e in E if e[1] == 'call/verdict' and e[2].get('settled')), None); i = next((i for i, e in enumerate(E) if e[1] == 'call/verdict' and not e[2].get('settled') and e[2]['called'].get('open')), None)
        if not end or i is None: continue
        mid = [e for e in E[i + 1:] if e[0] <= end[0] and e is not end]; v = any(e[1] == 'call/verdict' and not e[2]['called'].get('open') for e in mid); o = any(e[1] == 'call/pause' and e[2].get('to_others') for e in mid)
        if v or o: k2['call at the end' if end[2]['called'].get('open') else 'none at the end', 'name written' if re.search(r'\b(lamp|lamb)', W[l], re.I) else 'other words' if W[l].strip() else 'no word', 'told for others' if o else 'a no alone'] += 1
    print('  the ones with a no between:'); [print('    ', *k, v) for k, v in sorted(k2.items())]
