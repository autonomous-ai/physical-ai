"""ear_shut.py RUN…: calls that begin "Hey/Hi/Hello Lamp" and that today's ear for the name heard under 0.6, so that a sleeping lamp's ears would have stayed shut and nobody had read a word. By voice; played near and in quiet or not is the list's own matter. Counts only."""
import os, sys, json, gzip, re, collections
from lines import messages
from bare_greeting import find
if __name__ == '__main__':
    V, R, seen = collections.defaultdict(list), {}, 0
    for r in sys.argv[1:]:
        d = os.path.expanduser(r.rstrip('/')); p = d + '/cases.jsonl'
        try:
            C = [json.loads(x) for x in (open(p) if os.path.exists(p) else gzip.open(p + '.gz', 'rt')) if x.strip()]; H = [(at - (b.get('ago_ms') or 0), b.get('score') or 0) for at, t, b in messages(find(d), ('name/heard',))]
        except (Exception, SystemExit): continue
        if not H: continue
        n = [0, 0]
        for c in C:
            for s in c.get('said') or []:
                if s.get('from') and re.match(r'\W*(hey|hi|hello)\W+lamp', s['words'], re.I):
                    e = max([v for at, v in H if s['from'] - 300 <= at <= s['to'] + 500], default=0); V[s.get('voice')].append(e); n[0] += 1; n[1] += e < .6
        if n[0]: R[os.path.basename(d)] = n
    for r, n in R.items(): print(f"  {r:34} calls {n[0]:3}, ear shut {n[1]:3}")
    for v, e in sorted(V.items(), key=lambda x: -len(x[1])): print(f"{v!s:10} calls {len(e):3} | under 0.6 {sum(x < .6 for x in e):3} | 0.6 to 0.9 {sum(.6 <= x < .9 for x in e):3} | sure {sum(x >= .9 for x in e):3}")
    e = sum(V.values(), []); print('together', len(e), 'under 0.6', sum(x < .6 for x in e))
