"""tv_rows.py FOLDER JOURNAL: each waking of a sleeping lamp beside a television (invented film): the words of the line that woke it in each reading, the name's sound; and the times it was put to sleep."""
import sys, os, re, gzip, json, glob, base64, datetime
d = os.path.expanduser(sys.argv[1]).rstrip('/') + '/lamp/'; f = lambda a: datetime.datetime.fromtimestamp(a / 1e3).strftime('%H:%M:%S.%f')[:-4]
def rd(n):
    for p in sorted(glob.glob(d + n + '.jsonl*')):
        for l in (gzip.open(p, 'rt') if p.endswith('.gz') else open(p)):
            x = json.loads(l)
            if x.get('header') and 'payload_b64' in x:
                try: yield x['header']['at_unix_ms'], json.loads(base64.b64decode(x['payload_b64']))
                except ValueError: pass
G = []; p = None
for at, b in rd('gate_senses'):
    k = (b.get('open'), b.get('why'))
    if k != p: G.append((at,) + k); p = k
L = {}
for at, b in rd('hearing_line'):
    if b.get('words'):
        x = L.setdefault(b['line'], []); y = ((b.get('sound') or {}).get('heard_by'), b.get('again'), b['words'])
        if not x or x[-1][1:] != y: x.append((at,) + y)
V = [(at, b) for at, b in rd('call_verdict')]; N = [(at, b.get('score') or 0) for at, b in rd('name_heard')]
print('openings with a why:', sum(1 for g in G if g[1] and g[2]), '| from', f(G[0][0]), 'to', f(G[-1][0]))
for i, (at, o, w) in enumerate(G):
    if o and not w and i: 
        v = [(a, b) for a, b in V if at - 6000 <= a <= at + 1500 and (b.get('called') or {}).get('open')]
        print('AWAKE', f(at), 'until', f(G[i + 1][0]) if i + 1 < len(G) else 'end', '| before:', G[i - 1][1:], '| name', round(max([s for a, s in N if at - 6000 <= a <= at] + [0]), 2))
        for ln in dict.fromkeys(b['line'] for _, b in v): print('      ', ln[-8:], [(f(a), who, ag, ws) for a, who, ag, ws in L.get(ln, [])][:7])
if os.environ.get('ALL'):
    pr = None
    for ln, x in sorted(L.items(), key=lambda z: z[1][0][0]):
        s = max([v for a, v in N if x[0][0] - 3000 <= a <= x[-1][0]] + [0])
        print('  ', f(x[0][0]), ln[-3:], round(s, 2), x[-1][1], '|', x[-1][3][:110], '| first:', x[0][3][:50])
