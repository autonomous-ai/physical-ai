"""Could "have they finished?" wait for "is it for me?", where no name was heard and no talk is open? finished_behind.py RECORD...
Each pause is counted once, at its first question (`call/pause` `asked`). Name: a sound from 0.5 since 1.5 s before the line, or the line stood as a call by its name. Talk: `conversation_open` of the world.
What it would cost: the question goes out `answer` later than today, so a line that is for the lamp ends later by at most one answer of "finished". Counts and times alone, no word."""
import sys, collections, datetime, bisect
from lines import messages
def mid(x, q=.5): x = sorted(x); return x[min(len(x) - 1, int(len(x) * q))] if x else None
sec = lambda x: '-' if x is None else f'{x / 1e6:.2f}'
for p in sys.argv[1:]:
    start = {}; names = []; P = {}; V = collections.defaultdict(list); talk = (None, None); first = last = None; seen_world = 0; byname = {}; pauses = 0
    for at, t, b in messages(p, ('hearing/line', 'name/heard', 'call/pause', 'call/verdict', 'world/state')):
        first = first or at; last = at
        if t == 'hearing/line': start.setdefault(b['line'], b.get('start_us') or 0)
        elif t == 'name/heard' and (b.get('score') or 0) >= .5: names.append(b['hearing'])
        elif t == 'world/state': talk = b.get('conversation_open'); seen_world += 1
        elif t == 'call/verdict':
            V[b['line']].append((b['at_us'], b['called'].get('open'), b['called'].get('why'), bool(b.get('settled')), bool(b.get('seems_for_it'))))
            if b['called'].get('open') and b['called'].get('why') == 'name': byname.setdefault(b['line'], b['at_us'])
        elif t == 'call/pause' and not b.get('leaves'):
            k = (b['line'], b['until_us'])
            if b['finished'] == 'asked': P.setdefault(k, dict(at=b['at_us'], talk=bool(talk) if seen_world else None, ans=None, why=None))
            elif b['finished'] in ('yes', 'no') and k in P and P[k]['ans'] is None: P[k].update(ans=b['at_us'], why=b['finished'])
    T = lambda a: datetime.datetime.fromtimestamp(a / 1000).strftime('%H:%M'); print(f'{p.split("/")[-2]} {T(first)} to {T(last)}, pauses asked about: {len(P)}, the world told {seen_world} times')
    C = collections.defaultdict(list)
    for (l, u), x in P.items():
        named = any(start.get(l, u) - 1.5e6 <= h <= x['at'] for h in names[-1:] ) or any(start.get(l, u) - 1.5e6 <= h <= x['at'] for h in names) or byname.get(l, 9e18) <= x['at']
        end = next((v for v in V[l] if v[3]), None); C['its name' if named else 'a talk open' if x['talk'] else 'neither', 'for the lamp' if end and end[1] else 'not'].append((l, u, x))
    for k, r in sorted(C.items()): print(f'  {k[0]:12} {k[1]:13} pauses {len(r):5}, in {len({l for l, _, _ in r}):5} lines | the answer took, middle {sec(mid([x["ans"] - x["at"] for _, _, x in r if x["ans"]]))} s, one in ten over {sec(mid([x["ans"] - x["at"] for _, _, x in r if x["ans"]], .9))}')
    L = collections.defaultdict(list)
    for l, u, x in C['neither', 'for the lamp']: L[l].append((u, x))
    rows = []
    for l, r in L.items():
        r.sort(key=lambda y: y[0]); u, x = r[-1]; op = next((v[0] for v in V[l] if v[1]), None); fin = x['ans'] and x['ans'] - x['at']; who = op and op - x['at']; rows.append((l, len(r), fin, who, (fin or 0) if who is None else max(0, who + (fin or 0) - max(who, fin or 0))))
    print('  lines for the lamp with neither:', len(rows), '| from the last question to the call, middle', sec(mid([w for *_, w, _ in rows if w and w > 0])), '| at most later by, middle', sec(mid([e for *_, e in rows])), 'worst', sec(max([e for *_, e in rows], default=None)))
    [print('    ', l[-9:], f'{n} pauses, "finished" took {sec(f)}, "for me" was there after {sec(w)}, later by at most {sec(e)}') for l, n, f, w, e in rows]
    # the hidden price: a line for the lamp held open by a "no" at an earlier pause, where the judge then had it for somebody else or nobody
    held = {l for l, r in L.items() if any(x['why'] == 'no' for _, x in sorted(r, key=lambda y: y[0]))}; others = set()
    for at, t, b in messages(p, ('call/pause',)):
        if b['line'] in held and b.get('to_others'): others.add(b['line'])
    print('  of these held open by a "no" at a pause:', len(held), '| and told as said to others at a pause:', len(others & held), sorted(x[-9:] for x in held))
