"""what_they_ask.py RECORD OUT.json: every line the lamp took as its own (last settled `call/verdict`, open), with what it said to it and what was asked of its parts until the next such line. People's words: OUT stays on this Mac, mode 600."""
import sys, os, json, datetime
from lines import messages
T = lambda a: datetime.datetime.fromtimestamp(a / 1000).strftime('%d %H:%M:%S')
TOP = ('hearing/line', 'call/verdict', 'voice/line', 'act/request', 'act/ask/done', 'robot/outcome', 'skills/run/done', 'search/ask/done', 'schedule/call/done', 'memory/remember/done', 'memory/recall/done', 'tasks/status', 'light/command', 'speaker/volume', 'gate/muted', 'stop/settled')
L, V, E = {}, {}, []
for at, t, b in messages(sys.argv[1], TOP):
    if t == 'hearing/line':
        x = L.setdefault(b['line'], dict(at=at, z=None, w=''))
        if (b.get('words') or '').strip(): x['w'] = b['words'].strip()
        if b.get('final') and not x['z']: x['z'] = at
    elif t == 'call/verdict':
        if b.get('settled'): V[b['line']] = b.get('called') or {}
    else: E.append((at, t, b))
R = sorted((x['z'] or x['at'], l) for l, x in L.items() if V.get(l, {}).get('open')); O = []
for n, (at, l) in enumerate(R):
    nx = R[n + 1][0] if n + 1 < len(R) else at + 60000; x = L[l]; mine = [e for e in E if x['at'] <= e[0] < min(nx, at + 60000)]
    a = [e for e in E if e[1] == 'voice/line' and e[2].get('answers') == l]
    O.append(dict(line=l, t=T(x['at']), why=V[l].get('why'), words=x['w'], after=round((a[0][0] - at) / 1000, 1) if a else None, said=' '.join((e[2].get('text') or '') for e in a)[:400], did=[(e[1], round((e[0] - at) / 1000, 1), {k: v for k, v in e[2].items() if k in ('act', 'name', 'what', 'ok', 'state', 'status', 'reason', 'why', 'kind', 'tool', 'skill', 'did', 'outcome', 'by', 'level', 'volume', 'muted')}) for e in mine if e[1] != 'voice/line'][:14]))
json.dump(O, open(sys.argv[2], 'w'), ensure_ascii=False, indent=0); os.chmod(sys.argv[2], 0o600); print(sys.argv[1][-30:], len(L), 'lines,', len(O), 'taken')
