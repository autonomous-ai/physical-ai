"""Lines to be read on this Mac alone, each with what stood around it and when the lamp spoke; not what the lamp made of them. lay_out.py RECORD IDFILE"""
import sys, collections, datetime
from lines import messages
T = lambda a: datetime.datetime.fromtimestamp(a / 1000).strftime('%H:%M:%S'); ids = open(sys.argv[2]).read().split()
W = collections.OrderedDict(); lamp = []
for at, t, b in messages(sys.argv[1], ('hearing/line', 'voice/line')):
    if t == 'voice/line': lamp.append((at, 'LAMP speaks', None)); continue
    x = W.setdefault(b['line'], dict(at=at, first=[], again=[], db=None)); w = (b.get('words') or '').strip(); s = b.get('sound') or {}; x['db'] = s.get('over_room_db', x['db'])
    if w: (x['again'] if b.get('again') else x['first']).append(w)
def words(x): r = x['again'] or x['first']; return max(r, key=len)[:260] if r else ''
A = sorted([(x['at'], words(x), l) for l, x in W.items() if words(x)] + lamp, key=lambda r: r[0]); at_ = {l: i for i, (_, _, l) in enumerate(A) if l}
for n, l in enumerate(ids, 1):
    if l not in at_: print(f'--- {n} {l} no words in the record'); continue
    i = at_[l]; print(f'--- {n} {l} {T(A[i][0])}')
    for a, w, ll in A[max(0, i - 3):i + 3]:
        if abs(a - A[i][0]) < 45000: print('  >>' if ll == l else '    ', T(a), w[:260 if ll == l else 130])
