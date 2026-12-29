"""ear_and_reader.py LABEL=RUN[,RUN…] … : of every played call by name: was the name's sound sure (0.9), near (0.6 to 0.9) or less, was "Lamp" written in any reading of a line over it, and was the call taken (strict_calls' way). Counts by kind, and by voice."""
import sys, os, re, gzip, json, collections
from lines import messages
s = open('strict_calls.py').read(); exec(s[s.index('N = re'):s.index('TT = (')].replace("os.path.dirname(os.path.abspath(__file__))", "'.'"))
TT = ('hearing/line', 'call/verdict', 'name/heard'); LAMP = re.compile(r'\blamp\b', re.I); tot = collections.Counter(); V = collections.defaultdict(list)
for a in sys.argv[1:]:
    lab, rs = a.split('='); n = collections.Counter()
    for r in rs.split(','):
        d = os.path.expanduser('~/lamp-camera/' + r); C = [json.loads(l) for l in gzip.open(d + '/cases.jsonl.gz', 'rt')]; L = {}; H = []
        for at, t, b in read(d):
            if t == 'name/heard': H.append((at, b.get('score') or 0)); continue
            i = b.get('line')
            if not i: continue
            x = L.setdefault(i, dict(t=at, w=[], v=None)); x['last'] = at
            if t == 'hearing/line' and b.get('words'): x['w'].append(b['words'])
            elif t == 'call/verdict':
                x['s'] = max(x.get('s', 0), b.get('score') or 0)
                if b.get('settled'): x['v'] = b
        for c in C:
            q = c['said'][0]
            if not N.search(q['words']) or c['id'].endswith('begin-04') and r.endswith('its-story20'): continue
            want = W(N.sub('', q['words'])); near = [x for x in L.values() if x['t'] <= q['to'] + 2500 and x['last'] >= q['from']]
            sc = max([v for at, v in H if q['from'] - 300 <= at <= q['to'] + 1500] + [x.get('s', 0) for x in near if x['t'] >= q['from'] - 1500] + [0])
            wr = any(LAMP.search(w) for x in near for w in x['w'] if x['t'] >= q['from'] - 1500 or want & W(w))
            op = [x for x in near if x['v'] and (x['v'].get('called') or {}).get('open')]
            tk = any(x['v']['called'].get('why') == 'name' or want and max([len(want & W(w)) / len(want) for w in x['w']] + [0]) >= .5 for x in op)
            vo = str(q.get('voice') or c.get('voice')); V[(lab if lab in ('quiet','asleep') else 'other', vo)].append((sc >= .9, wr, tk)); k = ('sure' if sc >= .9 else 'near' if sc >= .6 else 'none', 'written' if wr else 'not written'); n[k] += 1; n[k + ('taken',)] += tk; tot[k] += 1; tot[k + ('taken',)] += tk
    N0 = sum(v for k, v in n.items() if len(k) == 2)
    print(f'{lab:14} calls {N0} | ear sure', sum(v for k, v in n.items() if len(k) == 2 and k[0] == 'sure'), '| written', sum(v for k, v in n.items() if len(k) == 2 and k[1] == 'written'), '|', '  '.join(f'{x}/{y} {n[x, y, "taken"]} of {n[x, y]}' for x in ('sure', 'near', 'none') for y in ('written', 'not written') if n[x, y]))
print('all', {k: (tot[k + ('taken',)], v) for k, v in tot.items() if len(k) == 2})

for k, v in sorted(V.items()): print(f'{k[0]:8} {k[1]:10} calls {len(v):3} | ear sure {sum(x[0] for x in v):3} | written {sum(x[1] for x in v):3} | taken {sum(x[2] for x in v):3}')
