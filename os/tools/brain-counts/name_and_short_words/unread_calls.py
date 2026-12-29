"""Lines over without a word that the lamp took for a call: which had no word, and which nobody could read (`words_unknown`)? Tonight's build (`5f15d34450`) lets the first go with a look, and the second still calls. unread_calls.py RECORD
Times, codes and numbers alone, no word."""
import sys, re, collections, datetime
from lines import messages
T = lambda a: datetime.datetime.fromtimestamp(a / 1000).strftime('%H:%M:%S')
L, V, N, talk, asleep = collections.OrderedDict(), {}, {}, [], []
for at, t, b in messages(sys.argv[1], ('hearing/line', 'call/verdict', 'name/heard', 'voice/line', 'world/state')):
    if t == 'hearing/line':
        x = L.setdefault(b['line'], dict(at=at, words=[], ends=[], start=b['start_us'], db=None)); w = (b.get('words') or '').strip(); s = b.get('sound') or {}
        x['db'] = s.get('over_room_db', x['db']); x['ms'] = s.get('for_ms')
        if w: x['words'].append(w)
        if b.get('final'): x['ends'].append((at, bool(w), bool(b.get('words_unknown')), b.get('again'), s.get('heard_by'), bool(s.get('named'))))
    elif t == 'call/verdict':
        if b.get('settled'): V[b['line']] = (at, b['called'].get('open'), b['called'].get('why'), b.get('score'))
    elif t == 'voice/line': talk.append((at, b.get('words') or ''))
C = collections.Counter(); print('over at  | by | the last end says | second reader | words before | "lamp" in them | sound | dB over room | the lamp spoke within 8 s, with a question')
for l, x in L.items():
    if not x['ends'] or x['ends'][-1][1]: continue
    v = V.get(l)
    if not v or not v[1]: C['no word at the end, not called', 'unread' if x['ends'][-1][2] else 'no word'] += 1; continue
    e = x['ends'][-1]; written = any(re.search(r'\blam[pb]?\b', w, re.I) for w in x['words']); said = [w for a, w in talk if v[0] - 500 <= a <= v[0] + 8000]
    k = 'unread' if e[2] else 'no word'; stays = v[2] == 'name' and (e[2] or written); C['called', v[2], k, 'name written' if written else 'not written', 'STILL A CALL' if stays else 'a look alone' if v[2] == 'name' else 'as it is'] += 1
    print(T(e[0]), '|', v[2], '|', k, '|', e[3], e[4], '|', len(x['words']), '|', written, '|', v[3], '|', x['db'], '|', bool(said), any('?' in w for w in said))
for k, n in sorted(C.items(), key=str): print(n, *k)
