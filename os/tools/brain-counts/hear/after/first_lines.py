"""first_lines.py [-w FILE] RECORD[,HH:MM-HH:MM]…: every line taken by its words alone (last settled verdict open, `why: for_me`): how many words, was a talk open as its first words came (`world/state.conversation_open`), was anybody in view, seconds since the lamp's last word, and had that asked something. Beside it all lines of up to four words with no talk open, taken or not. -w writes the words to FILE for a reader on this Mac, in random order, without what the lamp made of them. Counts otherwise."""
import sys, os, json, random, bisect
from bare_greeting import find, T
from lines import messages
A = sys.argv[1:]; W = None
if A[0] == '-w': W = A[1]; A = A[2:]
sheet = []
for r in A:
    p, _, w = r.partition(','); F, U = w.split('-') if w else ('00:00', '24:00'); L, V, R, S = {}, {}, [], []
    for at, t, b in messages(find(os.path.expanduser(p.rstrip('/'))), ('hearing/line', 'call/verdict', 'world/state', 'voice/line')):
        if not F <= T(at)[:5] < U: continue
        if t == 'hearing/line':
            x = L.setdefault(b['line'], dict(at=at, first=None, w='')); q = (b.get('words') or '').strip()
            if q: x['first'] = x['first'] or at; x['w'] = q
        elif t == 'call/verdict':
            if b.get('settled'): V[b['line']] = b
        elif t == 'voice/line':
            if b.get('text'): S.append((at, b['text'].strip().endswith('?')))
        else: R.append((at, bool(b.get('conversation_open')), b.get('people')))
    ra = [x[0] for x in R]; sa = [x[0] for x in S]; n = dict(taken=0, first=0, short_first=0, short_later=0); alls = nots = 0
    for i, x in L.items():
        if not x['first'] or i not in V: continue
        k = bisect.bisect_right(ra, x['first']) - 1; op = R[k][1] if k >= 0 else None; k = bisect.bisect_right(sa, x['first']) - 1; ago = (x['first'] - S[k][0]) / 1000 if k >= 0 else None
        c = V[i]['called']; took = c.get('open') and c.get('why') == 'for_me'; short = len(x['w'].split()) <= 4
        if short and not op: alls += 1
        if not took: continue
        n['taken'] += 1; n['first'] += not op; n['short_first'] += short and not op; n['short_later'] += short and bool(op)
        sheet.append(dict(rec=os.path.basename(p), line=i[-4:], at=T(x['at']), n=len(x['w'].split()), open=op, ago=None if ago is None else round(ago), asked=S[k][1] if k >= 0 else None, w=x['w']))
    print(os.path.basename(p)[:28], w, n, '| lines of up to four words with no talk open:', alls)
if W:
    os.umask(0o077); random.Random(5).shuffle(sheet); json.dump(sheet, open(W, 'w'))
