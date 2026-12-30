"""whom_it_answered.py [-v] RUN…: a list played while real people talk beside the lamp. Whom did each of its answers go to?
 played   a line in which one of our clips lay (a clip began before the line's end and ended after its begin)
 played, after the call's own answer   the same, but the clip in it was no call and no question to the lamp (`to_it`): the others of the list
 people   no clip of ours lay in it: somebody in the room, or a noise. Nobody had called it by our doing.
For `people`: was a talk open then, was the sound of the name in it, was "lamp" read. Times and counts; no word."""
import sys, os, gzip, json, collections, bisect
from bare_greeting import find, LAMP, T
from lines import messages
if __name__ == '__main__':
    for r in [a for a in sys.argv[1:] if a[0] != '-']:
        d = os.path.expanduser(r.rstrip('/')); p = next(d + n for n in ('/cases.jsonl', '/cases.jsonl.gz') if os.path.exists(d + n))
        C = [json.loads(x) for x in (gzip.open(p, 'rt') if p.endswith('.gz') else open(p)) if x.strip()]
        S = [(s['from'], s['to'], bool(LAMP.search(s['words']))) for c in C for s in c.get('said') or [] if s.get('from')]
        a0, z0 = min(s[0] for s in S), max(s[1] for s in S) + 20000; L, V, A, W = {}, {}, [], []
        for at, t, b in messages(find(d), ('hearing/line', 'call/verdict', 'voice/line', 'world/state')):
            if t == 'hearing/line':
                x = L.setdefault(b['line'], dict(at=at, end=None, lamp=False, su=b.get('start_us'), seen=at)); x['lamp'] |= bool(LAMP.search(b.get('words') or '')); x['seen'] = at
                if b.get('final') and not x['end']: x['end'] = at
            elif t == 'call/verdict':
                if b.get('settled'): V[b['line']] = b
            elif t == 'voice/line':
                if b.get('answers') and a0 <= at <= z0: A.append((at, b['answers']))
            else: W.append((at, b.get('conversation_open')))
        wt = [w[0] for w in W]; n = collections.Counter(); seen = set()
        # A line cut out of another is told late: its real begin comes from the lamp's own clock.
        off = sorted(x['at'] - x['su'] / 1000 for x in L.values() if x['su']); off = off[len(off) // 10] if off else 0
        for at, l in A:
            if l in seen or l not in L: continue
            seen.add(l); x = L[l]; b0 = min(x['at'], x['su'] / 1000 + off) if x['su'] else x['at']; e0 = x['end'] or x['seen']; v = V.get(l) or {}; c = v.get('called') or {}
            if c.get('why') == 'typed': n['typed'] += 1; continue
            q = [s for s in S if s[0] < e0 and s[1] > b0 - 600]; k = 'the call or its question' if any(s[2] for s in q) else 'others of the list, or a second question' if q else 'PEOPLE'
            n[k] += 1
            if k == 'PEOPLE':
                i = bisect.bisect(wt, b0) - 1; o = W[i][1] if i >= 0 else None; n['people, talk ' + ('open' if o else 'closed')] += 1
                if '-v' in sys.argv: print('  ', T(b0), l[-8:], 'talk open' if o else 'no talk open', 'by', c.get('why'), 'sound', v.get('score') and round(v['score'], 2), '"lamp" read' if x['lamp'] else '')
        print(os.path.basename(d), f'{(z0 - a0) / 60000:.0f} min', dict(n))
