"""Row 1 among people: each line in which a reader wrote the lamp's name, was it taken for a call, and how long after its end did the lamp answer? called_and_answered.py RECORD [-v: with the words, for this Mac alone]
Taken: by the last *settled* `call/verdict`. Asleep by the `why` of `gate/senses` (ears that only listen say `open` too). An answer is `voice/line` with `answers` = the line, or, for a line joined to a later one, the next answer within 12 s."""
import sys, re, datetime
from lines import messages
T = lambda a: datetime.datetime.fromtimestamp(a / 1000).strftime('%H:%M:%S')
L, V, A, G = {}, {}, [], []
for at, t, b in messages(sys.argv[1], ('hearing/line', 'call/verdict', 'voice/line', 'gate/senses')):
    if t == 'hearing/line':
        x = L.setdefault(b['line'], dict(at=at, r=[], end=at, snd={})); w = (b.get('words') or '').strip(); x['snd'].update(b.get('sound') or {})
        if w and w not in x['r']: x['r'].append(w)
        if b.get('final') and not x.get('over'): x['over'] = at
    elif t == 'call/verdict': V.setdefault(b['line'], []).append((at, b['called'].get('open'), b['called'].get('why'), b.get('settled'), b.get('kind')))
    elif t == 'voice/line' and b.get('answers'): A.append((at, b['answers'], bool((b.get('text') or '').strip())))
    elif t == 'gate/senses': G.append((at, b.get('open'), b.get('name'), b.get('why')))
name = re.compile(r'\b(hey|hi|hello|ok|okay|hay|yo)[ ,.!]+(lamp|lam|lamb)\b|^\W*lamp\b|\blamp\W*$', re.I); anyname = re.compile(r'\blamp\b', re.I)
rows = []
for l, x in sorted(L.items(), key=lambda kv: kv[1]['at']):
    if not any(anyname.search(w) or name.search(w) for w in x['r']): continue
    v = V.get(l, []); last = next((a for a in reversed(v) if a[3]), None); took = last if last and last[1] else None; early = not took and any(a[1] for a in v); ans = next((a for a in A if a[1] == l), None); near = next((a for a in A if x.get('over', x['at']) <= a[0] <= x.get('over', x['at']) + 12000), None)
    asleep = next((g[3] in ('put_to_sleep', 'like_its_name') for g in reversed(G) if g[0] <= x['at']), None)
    rows.append((l, x, took, ans, near, asleep))
    print(l[-9:], T(x['at']), 'asleep' if asleep else 'awake', '| like a call' if any(name.search(w) for w in x['r']) else '| mentioned', '|', ('taken ' + str(took[2])) if took else 'open at first, then not' if early else 'not taken' if last else 'never settled', '|', f"answered {(ans[0] - x.get('over', x['at'])) / 1000:.1f} s" if ans else (f"another answered {(near[0] - x.get('over', x['at'])) / 1000:.1f} s" if near else 'no answer'), '|', x['snd'].get('over_room_db'), 'dB', '|', V.get(l, [(0,) * 5])[-1][4])
    if '-v' in sys.argv: print('      ', ' // '.join(w[:150] for w in x['r'][-3:]))
