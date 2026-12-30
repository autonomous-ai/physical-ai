"""thrown_away.py [-v] RUN…: called by name, judged finished, an answer begun, and then thrown away because somebody spoke on. By `pai-mind`'s journal and the bus, for each played question.
 done     the first "finished: Yes" for a line with our call in it, seconds after our last word
 thrown   how many answers begun for that line were thrown away with `said_on`, from there on
 answer   when the first answer to that line was told (`voice/line`), seconds after our last word; it's told as it ends, so read it as "at the latest"
Lost time: judged finished within 4 s, and no answer within 30 s. Times and counts, no word."""
import sys, os, gzip, json, re, datetime
from bare_greeting import find, LAMP, T
from lines import messages
for r in [x for x in sys.argv[1:] if x[0] != '-']:
    d = os.path.expanduser(r.rstrip('/')); p = next(d + n for n in ('/cases.jsonl', '/cases.jsonl.gz') if os.path.exists(d + n)); L, A = {}, {}
    S = [(s['from'], s['to'], c['id']) for c in map(json.loads, filter(str.strip, gzip.open(p, 'rt') if p.endswith('.gz') else open(p))) for s in c.get('said') or [] if s.get('from') and LAMP.search(s['words']) and len(s['words'].split()) > 3]
    for at, t, b in messages(find(d), ('hearing/line', 'voice/line')):
        if t == 'hearing/line':
            x = L.setdefault(b['line'], [at, at, False])
            if not x[2]: x[1] = at; x[2] = bool(b.get('final'))
        elif b.get('answers'): A.setdefault(b['answers'], at)
    day = datetime.datetime.fromtimestamp(S[0][0] / 1000).strftime('%Y '); Y, X = {}, {}
    for l in gzip.open(d + '/journal.txt.gz', 'rt', errors='replace'):
        m = re.match(r'(\w+ +\d+ [\d:]+\.\d+)', l); i = re.search(r'line (\S+-line-\d+)', l)
        if not m or not i: continue
        at = datetime.datetime.strptime(day + m[1], '%Y %b %d %H:%M:%S.%f').timestamp() * 1000
        if 'finished: Yes' in l: Y.setdefault(i[1], []).append(at)
        elif 'thrown away: said_on' in l: X.setdefault(i[1], []).append(at)
    g = []
    for n, (a, z, c) in enumerate(S):
        nx = S[n + 1][0] if n + 1 < len(S) else z + 60000
        on = [l for l, x in L.items() if x[0] <= min(z + 12000, nx) and x[1] >= a + 300]
        y = min([v for l in on for v in Y.get(l, []) if a < v], default=None); th = sum(z - 1000 < v and (y or 9e15) <= v and v < nx for l in on for v in X.get(l, [])); h = min([A[l] for l in on if l in A and A[l] > z], default=None)
        g.append((c, T(a), None if y is None else (y - z) / 1000, th, None if h is None else (h - z) / 1000))
    bad = [x for x in g if x[2] is not None and x[2] <= 4 and (x[4] is None or x[4] > 30)]
    print(f"{os.path.basename(d):22} questions {len(g):2} | judged finished within 4 s {sum(x[2] is not None and x[2] <= 4 for x in g):2} | answered within 30 s {sum(x[4] is not None and x[4] <= 30 for x in g):2} | finished in time and yet not answered in 30 s {len(bad):2}, of these an answer thrown away {sum(x[3] > 0 for x in bad):2}")
    if '-v' in sys.argv:
        for x in g: print('    ', x[0][-7:], x[1], 'done', '-' if x[2] is None else f'{x[2]:.1f}', 'thrown', x[3], 'answer', '-' if x[4] is None else f'{x[4]:.0f}')
