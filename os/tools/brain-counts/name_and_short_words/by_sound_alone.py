"""Lines answered by the sound of the name alone, laid out for a blind reading: what people said 40 s before to 20 s after, WITHOUT any word of the lamp. For this Mac alone. by_sound_alone.py RECORD FROM TO"""
import sys, re, datetime
from lines import messages
A = sys.argv; T = lambda a: datetime.datetime.fromtimestamp(a / 1000).strftime('%H:%M:%S')
L, V, S = {}, {}, set()
for at, t, b in messages(A[1], ('hearing/line', 'call/verdict', 'voice/line')):
    if t == 'hearing/line':
        x = L.setdefault(b['line'], dict(at=at, r=[])); w = (b.get('words') or '').strip()
        if w and w not in x['r']: x['r'].append(w)
    elif t == 'call/verdict':
        if b['called'].get('open'): V[b['line']] = b['called'].get('why')
    elif b.get('answers') and (b.get('text') or '').strip() and A[2] <= T(at)[:5] < A[3]: S.add(b['answers'])
P = [l for l in S if V.get(l) == 'name' and not any(re.search(r'\blamp\b', w, re.I) for w in L[l]['r'])]
for n, l in enumerate(sorted(P, key=lambda l: L[l]['at']), 1):
    a = L[l]['at']; print(f'--- {n} {l} {T(a)}')
    for k, x in sorted(L.items(), key=lambda kv: kv[1]['at']):
        if a - 40000 <= x['at'] <= a + 20000 and (x['r'] or k == l): print('  >>' if k == l else '    ', T(x['at']), ' // '.join(w[-170:] for w in x['r'][-2:]) or '(no word)')
