"""tongues_each.py FOLDER: each played case of twotongues-short: words said, how its lines were read (last), who read, verdict, and what the lamp said behind it. Whether it did what was asked is read by hand: "taken" isn't enough."""
import sys, os, gzip, json
from lines import messages
d = sys.argv[1].rstrip('/'); o = lambda n: gzip.open(d + '/' + n + '.gz', 'rt') if os.path.exists(d + '/' + n + '.gz') else open(d + '/' + n)
C = [json.loads(l) for l in o('cases.jsonl')]; M = list(messages(d + ('/bus.jsonl.gz' if os.path.exists(d + '/bus.jsonl.gz') else '/bus.jsonl'), ('hearing/line', 'call/verdict', 'voice/line', 'stop/heard')))
for n, c in enumerate(C):
    q = c['said'][0]; till = C[n + 1]['said'][0]['from'] if n + 1 < len(C) else q['to'] + 30000; L = {}; S = []
    for at, t, b in M:
        if not q['from'] - 300 <= at < till: continue
        if t == 'voice/line': S.append((round((at - q['to']) / 1000, 1), b.get('text')))
        elif t == 'stop/heard': S.append((round((at - q['to']) / 1000, 1), 'STOP'))
        elif b.get('line'):
            x = L.setdefault(b['line'][-3:], dict(t=at, w=[]))
            if t == 'hearing/line' and b.get('words'): x['w'].append(((b.get('sound') or {}).get('heard_by'), b.get('lang') or b.get('language'), b['words']))
            elif t == 'call/verdict' and b.get('settled'): x['c'] = ((b.get('called') or {}).get('open'), (b.get('called') or {}).get('why'), b.get('said_to'))
    print('##', c['id'], '|', [s['words'] for s in c['said']], '\n     ', [(i, x['w'][-1:] , x.get('c')) for i, x in L.items() if x['t'] <= C[n]['said'][-1]['to'] + 3000], '\n      SAID', S[:4])
