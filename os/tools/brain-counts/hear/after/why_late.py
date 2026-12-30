import sys, os, gzip, json, collections
from bare_greeting import find, LAMP
from lines import messages
from how_soon_there import one
n = collections.Counter()
for r in sys.argv[1:]:
    d = os.path.expanduser(r.rstrip('/'))
    try:
        p = next(d + k for k in ('/cases.jsonl', '/cases.jsonl.gz') if os.path.exists(d + k)); H = [(at - (b.get('ago_ms') or 0), b['score']) for at, t, b in messages(find(d), ('name/heard',)) if b.get('score') is not None]
        S = {(c['id'], s['from']): s for c in map(json.loads, filter(str.strip, gzip.open(p, 'rt') if p.endswith('.gz') else open(p))) for s in c.get('said') or [] if s.get('from') and LAMP.search(s['words']) and s['words'].lower().startswith('hey')}
        o = one(d); assert len(o) == len(S)
    except (Exception, SystemExit): continue
    for x, s in zip(o, S.values()):
        if x[1] in ('asleep', 'line called before'): continue
        m = max([v for at, v in H if s['from'] - 300 <= at <= s['from'] + 2500], default=0)
        k = x[1] if x[1] != 'late' else 'late, up to 1 s' if x[3][0] <= 1000 else 'late, over 1 s'
        n[('sure 0.9' if m >= .9 else 'near 0.8' if m >= .8 else 'weak' if m >= .5 else 'nothing', k)] += 1
for a in ('sure 0.9', 'near 0.8', 'weak', 'nothing'): print(a, {k: n[(a, k)] for k in ('at once', 'late, up to 1 s', 'late, over 1 s', 'never')})
