"""their_lamp.py RUN TIMES: another lamp in the same room spoke aloud at TIMES (a file, one "HH:MM:SS [seconds]" a line; without seconds 6). Which played calls does that touch?
Per case: did it speak while our call was said, or within 8 s behind it, when ours should have answered; what our lamp heard in lines that begin while it spoke and hold no clip of ours, and whether one was answered. Counts and times, no word."""
import sys, os, gzip, json
from bare_greeting import find, LAMP, T
from lines import messages
d = os.path.expanduser(sys.argv[1].rstrip('/')); p = next(d + n for n in ('/cases.jsonl', '/cases.jsonl.gz') if os.path.exists(d + n))
C = [json.loads(x) for x in (gzip.open(p, 'rt') if p.endswith('.gz') else open(p)) if x.strip()]
S = [(s['from'], s['to'], bool(LAMP.search(s['words'])), c['id']) for c in C for s in c.get('said') or [] if s.get('from')]
a0, z0 = S[0][0], S[-1][1] + 20000
sec = lambda s: sum(int(x) * k for x, k in zip(s.split(':'), (3600, 60, 1)))
base = a0 - sec(T(a0)) * 1000 - a0 % 1000
O = [(base + sec(l.split()[0]) * 1000, float((l.split() + ['6'])[1]) * 1000) for l in open(sys.argv[2]) if l.strip()]
O = [(a, a + n) for a, n in O if a0 - 10000 < a < z0]; L, V, A = {}, {}, set()
for at, t, b in messages(find(d), ('hearing/line', 'call/verdict', 'voice/line')):
    if t == 'hearing/line':
        x = L.setdefault(b['line'], dict(at=at, end=at, n=0)); x['n'] = max(x['n'], len((b.get('words') or '').split())); x['end'] = x['end'] if x.get('f') else at; x['f'] = x.get('f') or b.get('final')
    elif t == 'call/verdict':
        if b.get('settled'): V[b['line']] = b.get('called') or {}
    elif b.get('answers'): A.add(b['answers'])
print(os.path.basename(d), 'it spoke', len(O), 'times in this list')
for a, z in O:
    on = [s[3] for s in S if s[2] and s[0] < z and s[1] > a]; behind = [s[3] for s in S if s[2] and 0 <= a - s[1] < 8000]
    mine = [(l, x) for l, x in L.items() if x['n'] and x['at'] < z + 1500 and x['end'] > a and not any(s[0] < x['end'] and s[1] > x['at'] - 600 for s in S)]
    print(' ', T(a), 'ON the call' if on else 'behind the call' if behind else 'between', ' '.join(on or behind), '| lines of ours with no clip in them:', [(T(x['at']), x['n'], V.get(l, {}).get('why') if V.get(l, {}).get('open') else 'not taken', 'ANSWERED' if l in A else '') for l, x in mine])
