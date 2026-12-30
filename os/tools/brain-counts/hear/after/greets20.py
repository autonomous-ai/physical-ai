"""greets20.py [-v] RUN…: `greets20.json` read from a real lamp's record. Ten calls that open with another greeting than hey, ten sentences that only talk about a lamp.
A case is taken if a line in which our clip lay ended up as the lamp's (last settled `call/verdict`, open). Beside it: by its name or because the judge was asked, the surest sound of the name, whether "lamp" was read, and seconds from the clip's end to that verdict.
A case with another clip or a talk still open at its begin is void and shown. Bars from before the first play: greetings 9 of 10 taken, talk about lamps at most 1 of 10; under 8 usable of either: no verdict. Prints no word but the list's own."""
import sys, os, gzip, json, collections
from bare_greeting import find, LAMP, T
from lines import messages
def read(d):
    p = next(d + n for n in ('/cases.jsonl', '/cases.jsonl.gz') if os.path.exists(d + n)); C = [c for c in map(json.loads, filter(str.strip, gzip.open(p, 'rt') if p.endswith('.gz') else open(p))) if any(s.get('from') for s in c.get('said') or [])]
    L, V, H, W = {}, {}, [], []
    for at, t, b in messages(find(d), ('hearing/line', 'call/verdict', 'name/heard', 'world/state')):
        if t == 'hearing/line':
            x = L.setdefault(b['line'], dict(at=at, end=None, lamp=False, last=at)); x['last'] = at; x['lamp'] |= bool(LAMP.search(b.get('words') or '')); x['end'] = x['end'] or (at if b.get('final') else None)
        elif t == 'call/verdict':
            if b.get('settled'): V[b['line']] = (at, b.get('called') or {})
        elif t == 'name/heard': H.append((at - (b.get('ago_ms') or 0), b.get('score') or 0))
        else: W.append((at, bool(b.get('conversation_open'))))
    for c in C:
        s = next((s for s in c['said'] if s.get('from') and LAMP.search(s['words'])), next(s for s in c['said'] if s.get('from'))); a, z = s['from'], s['to']
        near = [l for l, x in L.items() if x['at'] < z + 1500 and (x['end'] or x['last']) > a + 200]
        op = [l for l in near if V.get(l, (0, {}))[1].get('open')]; w = [o for at, o in W if at <= a]
        yield c, bool(op), ('name' if any(V[l][1].get('why') == 'name' for l in op) else 'judge' if op else '-'), max([v for at, v in H if a - 300 <= at <= z + 500], default=0), any(L[l]['lamp'] for l in near), (min(V[l][0] for l in op) - z) / 1000 if op else None, bool(w and w[-1]), T(a)
if __name__ == '__main__':
    for r in [x for x in sys.argv[1:] if x[0] != '-']:
        d = os.path.expanduser(r.rstrip('/')); n = collections.defaultdict(collections.Counter)
        for c, taken, why, sound, lamp, s, talk, h in read(d):
            k = 'talk about a lamp' if c['id'].startswith('about') else 'other greetings' if c['id'].startswith('greets') else 'any'
            n[k]['void, a talk was open' if talk else 'taken by ' + why if taken else 'let go'] += 1
            if '-v' in sys.argv: print(f"  {h} {c['id']:12} {'VOID ' if talk else ''}{'taken by ' + why if taken else 'let go':16} sound {sound:.2f} {'read' if lamp else 'not read':8} {'' if s is None else f'{s:.1f} s'}")
        print(os.path.basename(d))
        for k, m in n.items():
            use = sum(v for x, v in m.items() if x[:4] != 'void'); got = use - m['let go']; bar = '' if k == 'any' else 'NO VERDICT, under 8 usable' if use < 8 else ('HELD' if (got >= .9 * use if k[:5] == 'other' else got <= .1 * use + 1e-9) else 'MISSED')
            print(f'  {k:18} usable {use:2}, taken {got:2} | {dict(m)} {bar}')
