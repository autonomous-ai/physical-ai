"""the_lamp.py RECORD…: among people, lines with "lamp" written that need a judge by the lamp's own rule (`address::needs_judge`: a mention, no call): how many were taken, by what, and how sure the ear was. Numbers alone; SHOW=1 prints the words, this Mac alone."""
import sys, os, re, collections, datetime
from lines import messages
from their_lines import its
G = {'hey', 'hi', 'hello'}; S = {'um', 'uh', 'oh', 'ah', 'okay', 'ok'}
def mention(w):
    greet, opening, said = False, True, False; q = list(re.finditer(r'[^\W_]+', w))
    for i, m in enumerate(q):
        x = m.group().lower()
        if x == 'lamp':
            tail = w[m.end():].lstrip()
            if greet or opening and (not tail or tail[0] in ',.!?，。！？'): return False
            said = True
        greet = x in G; opening = opening and x in S
    return said
for p in sys.argv[1:]:
    L = {}; V = {}; N = []
    for at, t, b in messages(os.path.expanduser(p), ('hearing/line', 'call/verdict', 'name/heard')):
        if t == 'hearing/line': x = L.setdefault(b['line'], dict(at=at, end=at, w='', s=b['start_us'], n=0)); x['w'] = (b.get('words') or '').strip() or x['w']; x['end'] = at if b.get('words') else x['end']
        elif t == 'name/heard': N.append((b['hearing'], at, b['score']))
        elif b.get('settled'): V[b['line']] = b
    M = [l for l, x in L.items() if mention(x['w']) and (V.get(l, {}).get('called') or {}).get('why') != 'typed']; C = collections.Counter()
    for l in M:
        x = L[l]; n = max((s for h, at, s in N if x['s'] - 1_500_000 <= h and x['at'] - 3000 <= at <= x['end'] + 500), default=0); c = V.get(l, {}).get('called') or {}
        C['ear sure (0.9)' if n >= .9 else 'half sure (0.6)' if n >= .6 else 'heard nothing', 'taken ' + str(c.get('why')) if c.get('open') else 'let go'] += 1
        if os.environ.get('SHOW') == '1': print(datetime.datetime.fromtimestamp(x['at'] / 1e3).strftime('%H:%M:%S'), round(n, 2), c, x['w'][:100])
    print(len(M), 'mentions'); [print(n, *k) for k, n in sorted(C.items())]
