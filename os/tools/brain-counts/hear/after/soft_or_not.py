"""soft_or_not.py RUN[:FROM-TO]…: played clips that no line has, were they too soft? For each clip its level at the lamp (`ears/level`, the loud half of it), the room just before it, and whether some line has half of its own words. FROM-TO: numbers of cases. Counts and dB, no word."""
import sys, os, re, json, gzip, statistics as st, bisect
from lines import messages
from bare_greeting import find
STOP = set("the a an is are to of in on it what how who which do does did with me you i and for hey lamp".split())
own = lambda w: {x for x in re.findall(r"[a-z0-9']+", w.lower())} - STOP
def clips(d, lo=1, hi=99):
    p = next(d + n for n in ('/cases.jsonl', '/cases.jsonl.gz') if os.path.exists(d + n)); L, E, O = {}, [], []
    for at, t, b in messages(find(d), ('hearing/line', 'ears/level')):
        if t == 'ears/level': E.append(at); O.append((b['level_db'], b.get('own_voice'), b['floor_db']))
        else: x = L.setdefault(b['line'], [at, at, set()]); x[1] = at; x[2] |= own(b.get('words') or '')
    for c in map(json.loads, filter(str.strip, (gzip.open if p.endswith('.gz') else open)(p, 'rt'))):
        if not lo <= int(re.findall(r'\d+', c['id'])[-1]) <= hi: continue
        S = [s for s in c.get('said') or [] if s.get('from')]
        for i, s in enumerate(S):
            w = own(s['words']); q = O[bisect.bisect(E, s['from'] + 200):bisect.bisect(E, s['to'])]; r = O[bisect.bisect(E, s['from'] - 6000):bisect.bisect(E, s['from'] - 200)]
            if not w or len(q) < 5: continue
            v = sorted(x[0] for x in q)
            yield dict(case=c['id'], voice=s.get('voice'), db=st.mean(v[len(v) // 2:]), floor=st.median([x[2] for x in q if x[2] is not None] or [float('nan')]), lampspoke=any(x[1] for x in q), heard=any(l[0] < s['to'] + 6000 and l[1] > s['from'] and 2 * len(w & l[2]) >= len(w) for l in L.values()), call='lamp' in s['words'].lower())
if __name__ == '__main__':
    for r in sys.argv[1:]:
        r, _, part = r.partition(':'); lo, hi = map(int, part.split('-')) if part else (1, 99); d = os.path.expanduser(r.rstrip('/')); C = list(clips(d, lo, hi)); H = [c for c in C if c['heard']]; N = [c for c in C if not c['heard']]
        m = lambda X, k='db': f"{st.median(x[k] for x in X):6.1f}" if X else '   -  '
        print(f"{os.path.basename(d):18} {part:6} clips {len(C):3} | not heard {len(N):3} ({100 * len(N) / len(C):2.0f} in 100), under the lamp's own voice {sum(c['lampspoke'] for c in N):2} of these, {sum(c['lampspoke'] for c in H):2} of the heard | dB at the lamp: all {m(C)}, heard {m(H)}, not heard {m(N)} | room's floor {m(C, 'floor')}")
        for v in sorted({c['voice'] for c in C}, key=str): X = [c for c in C if c['voice'] == v]; print(f"     {v:10} {len(X):3} clips, {m(X)} dB, not heard {sum(not c['heard'] for c in X)}")
