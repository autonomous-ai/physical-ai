"""answered_when.py [-v] RUN…: for each played call with a question, how long after its last word does the lamp's first answer to a line that has the call in it begin (`voice/line`, `answers`)? Within 5 s, 15 s, later, never. An answer may stand for several calls at once: then it's each one's. Whether it's the right one, the words must say. Times and counts, no word."""
import sys, os, gzip, json
from bare_greeting import find, LAMP, T
from lines import messages
if __name__ == '__main__':
    for r in [x for x in sys.argv[1:] if x[0] != '-']:
        d = os.path.expanduser(r.rstrip('/')); p = next(d + n for n in ('/cases.jsonl', '/cases.jsonl.gz') if os.path.exists(d + n)); L, A = {}, {}
        S = [(s['from'], s['to'], c['id']) for c in map(json.loads, filter(str.strip, gzip.open(p, 'rt') if p.endswith('.gz') else open(p))) for s in c.get('said') or [] if s.get('from') and LAMP.search(s['words']) and len(s['words'].split()) > 3]
        for at, t, b in messages(find(d), ('hearing/line', 'voice/line')):
            if t == 'hearing/line':
                x = L.setdefault(b['line'], [at, at, False]); 
                if not x[2]: x[1] = at; x[2] = bool(b.get('final'))
            elif b.get('answers'): A.setdefault(b['answers'], at)
        g = []
        for n, (a, z, i) in enumerate(S):
            nx = S[n + 1][0] if n + 1 < len(S) else z + 60000  # a call among others may be cut out late, but before the next
            on = [l for l, x in L.items() if x[0] <= min(z + 12000, nx) and x[1] >= a + 300]; h = [A[l] for l in on if l in A and A[l] > a]
            g.append((i, T(a), round((min(h) - z) / 1000, 1) if h else None))
        t = [x[2] for x in g if x[2] is not None]
        print(f"{os.path.basename(d):22} calls {len(g):2} | answer begun within 5 s {sum(x <= 5 for x in t):2} · 5 to 15 s {sum(5 < x <= 15 for x in t):2} · later {sum(x > 15 for x in t):2} · never {len(g) - len(t):2}")
        if '-v' in sys.argv: print('   ', ' '.join(f"{x[0][-2:]}:{x[2]}" for x in g))
