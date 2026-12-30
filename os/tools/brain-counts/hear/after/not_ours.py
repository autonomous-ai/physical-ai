"""not_ours.py THRESHOLD CASES_DIRS… -- FILES…: hearings of the name at THRESHOLD or surer that no clip of ours explains (none began up to 4 s before). Time, score, seconds since the one before."""
import sys, os, gzip, json, glob
from lines import messages
from bare_greeting import T
i = sys.argv.index('--'); th = float(sys.argv[1]); S = []
for d in sys.argv[2:i]:
    for n in ('/cases.jsonl', '/cases.jsonl.gz'):
        if os.path.exists(d + n): S += [(s['from'], s['to']) for c in map(json.loads, filter(str.strip, gzip.open(d + n, 'rt') if n.endswith('gz') else open(d + n))) for s in c.get('said') or [] if s.get('from')]
H = {}
for f in sys.argv[i + 1:]:
    try:
        for at, t, b in messages(f, ('name/heard',)):
            if b.get('score') is None: continue
            h = (b.get('hearing') or at); a = at - (b.get('ago_ms') or 0)
            if h not in H or b['score'] > H[h][1]: H[h] = (min(a, H[h][0]) if h in H else a, b['score'])
    except (Exception, SystemExit) as e: print(os.path.basename(f), e)
last = None
for a, s in sorted(H.values()):
    if s < th: continue
    ours = any(x - 500 <= a <= z + 1500 for x, z in S)
    if ours: continue
    print(T(a), f'{s:.2f}', '' if last is None else f'{(a - last) / 1000:.0f} s'); last = a
