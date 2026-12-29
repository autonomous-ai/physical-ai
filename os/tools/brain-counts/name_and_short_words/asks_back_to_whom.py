"""Answers that end by asking back: to which lines? asks_back_to_whom.py RECORD VERDICTS... [--from HH:MM --to HH:MM]. Numbers only.
A line's group: the name written by a reader / called by the sound of the name alone / by its words alone (then a reader's verdict)."""
import sys, re, datetime, collections
from lines import messages
A = sys.argv; F = A[A.index('--from') + 1] if '--from' in A else '00:00'; U = A[A.index('--to') + 1] if '--to' in A else '24:00'
T = lambda a: datetime.datetime.fromtimestamp(a / 1000).strftime('%H:%M')
R = {}
for p in A[2:]:
    if p.endswith('.txt'):
        for l in open(p):
            m = re.match(r'(\S+-line-\d+) \S+ (.*)', l)
            if m: R[m[1]] = m[2].split(' (')[0]
W, V, S = collections.defaultdict(list), {}, {}
for at, t, b in messages(A[1], ('hearing/line', 'call/verdict', 'voice/line')):
    if t == 'hearing/line': W[b['line']].append(b.get('words') or '')
    elif t == 'call/verdict':
        if b.get('settled') or b['line'] not in V: V[b['line']] = b['called'].get('why') if b['called'].get('open') else 'let go'
    elif b.get('answers') and (b.get('text') or '').strip() and F <= T(at) < U: S.setdefault(b['answers'], []).append(b['text'].strip())
C = collections.defaultdict(lambda: [0, 0])
for l, x in S.items():
    named = any(re.search(r'\blamp\b', w, re.I) for w in W.get(l, [])); y = V.get(l)
    g = 'its name written' if named else 'by the sound of the name alone' if y == 'name' else 'by its words: ' + R.get(l, 'not read') if y == 'for_me' else f'other: {y}'
    C[g][0] += 1; C[g][1] += x[-1].endswith('?')
for g, (n, q) in sorted(C.items()): print(f'{g:45} answered {n:3}  ends by asking {q:3}')
print('all', sum(c[0] for c in C.values()), sum(c[1] for c in C.values()))
