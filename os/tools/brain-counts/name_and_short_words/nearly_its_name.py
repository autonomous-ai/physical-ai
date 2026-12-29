"""Row 1 among people, the missed half: lines in which a reader wrote something close to a call ("Hey" and a word that begins like its name) and no reader wrote "lamp"; and lines in which the ear for its name was fairly sure (0.6 and over) without a call. nearly_its_name.py RECORD [FROM TO] -- prints words: for this Mac alone."""
import sys, re, datetime, collections
from lines import messages
A = sys.argv; F, U = (A[2], A[3]) if len(A) > 3 else ('00:00', '24:00')
T = lambda a: datetime.datetime.fromtimestamp(a / 1000).strftime('%H:%M:%S')
L, V, S, N = {}, {}, {}, []
for at, t, b in messages(A[1], ('hearing/line', 'call/verdict', 'voice/line', 'name/heard')):
    if t == 'hearing/line':
        x = L.setdefault(b['line'], dict(at=at, r=[], end=at, db=None)); x['end'] = at; w = (b.get('words') or '').strip(); x['db'] = (b.get('sound') or {}).get('over_room_db', x['db'])
        if w and w not in x['r']: x['r'].append(w)
    elif t == 'call/verdict':
        if b.get('settled'): V[b['line']] = b['called'].get('why') if b['called'].get('open') else None
    elif t == 'name/heard': N.append((at, b.get('score') or 0))
    elif b.get('answers'): S.setdefault(b['answers'], at)
near = re.compile(r"\b(hey|hi|hello|okay|ok|hay|a)[,.!]? (la[mnpbv]\w*|le[mn]\w*|lo[mn]\w*|lu[mn]\w*|li[mn]\w*|ram\w*|clamp\w*|glam\w*|plan\w*|land\w*)\b", re.I)
C = collections.Counter()
for l, x in sorted(L.items(), key=lambda q: q[1]['at']):
    if not F <= T(x['at'])[:5] < U: continue
    if any(re.search(r'\blamp\b', w, re.I) for w in x['r']): continue
    s = max([c for a, c in N if x['at'] - 1500 <= a <= x['end']] + [0]); m = [near.search(w) for w in x['r']]; m = next((q for q in m if q), None)
    if not m and not (s >= .6 and not V.get(l)): continue
    k = ('written nearly' if m else 'by the ear alone', 'taken ' + V[l] if V.get(l) else 'let go', 'answered' if l in S else 'no answer'); C[k] += 1
    print(l[-9:], T(x['at']), k, 'sound', round(s, 2), 'dB', x['db'], '|', m.group(0) if m else '', '|', ' // '.join(w[-110:] for w in x['r'][-2:]))
for k, n in sorted(C.items()): print(n, k)
