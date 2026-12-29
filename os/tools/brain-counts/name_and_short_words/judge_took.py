"""Every line the judge took by its words (settled, open, for_me), with what stood around it, to be read on this Mac alone. judge_took.py RECORD"""
import sys, collections, datetime
from lines import messages
T = lambda a: datetime.datetime.fromtimestamp(a / 1000).strftime('%H:%M:%S')
W = collections.OrderedDict(); V = {}; lamp = []
for at, t, b in messages(sys.argv[1], ('hearing/line', 'call/verdict', 'voice/line')):
    if t == 'hearing/line':
        x = W.setdefault(b['line'], dict(at=at, w=[])); w = (b.get('words') or '').strip()
        if w: x['w'].append((bool(b.get('again')), w))
    elif t == 'voice/line': lamp.append((at, (b.get('text') or b.get('words') or '')[:160]))
    elif b.get('settled') and b['line'] not in V: V[b['line']] = (at, b['called'].get('open'), b['called'].get('why'))
def words(x):
    a = [w for g, w in x['w'] if g]; return (' '.join(a) if a else ' '.join(w for g, w in x['w']))[:420]
A = [(x['at'], '     ' + words(x), l) for l, x in W.items() if x['w']] + [(a, 'LAMP ' + w, None) for a, w in lamp]; A.sort(key=lambda r: r[0])
n = 0
for i, (at, w, l) in enumerate(A):
    if l and V.get(l, (0, 0, 0))[1] and V[l][2] == 'for_me':
        n += 1; print(f'--- {n} {l} {T(at)}')
        for a, ww, ll in A[max(0, i - 5):i + 4]:
            if abs(a - at) < 60000: print('  >>' if ll == l else '    ', T(a), ww[:420])
