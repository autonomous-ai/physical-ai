"""How loud real calls and questions stand over the room, by run and kind: what a fact "it was faint" would touch. Numbers alone. loud_over_room.py RUN..."""
import sys, os, json, collections, re
for d in ('../sure', '../sure_sound'): sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), d))
import sure_lines as q
R = collections.defaultdict(list)
for run in sys.argv[1:]:
    for l in q.opened(os.path.join(run, 'cases.jsonl')):
        c = json.loads(l)
        L = {}
        for e in c['events']:
            if e['t'] == 'hearing/line' and e.get('b') and (e['b'].get('sound') or {}).get('over_room_db') is not None: L.setdefault(e['b']['line'], []).append((e['at'], e['b']['sound']['over_room_db']))
        opened = {e['b']['line'] for e in c['events'] if e['t'] == 'call/verdict' and e.get('b') and e['b'].get('settled') and e['b']['called'].get('open')}
        for i, s in enumerate(c.get('said') or []):
            nxt = c['said'][i + 1]['from'] if i + 1 < len(c['said']) else 9e15
            m = [(x[-1][1], l in opened) for l, x in L.items() if s['from'] + 200 < x[0][0] < min(nxt, s['to'] + 1500)]
            k = os.path.basename(run)[:14] + ' ' + (str(c.get('kind')) if 'soft' in run else ('with its name' if re.search(r'\blamp\b', s['words'], re.I) else 'without its name'))
            R[k].append(max(m) if m else None)
for k, x in sorted(R.items()):
    d = sorted(a for a, o in filter(None, x)); n = len(d)
    if n: print(f'{k:52} said {len(x):3} | with a level {n:3} | lowest {d[0]:3} | 5 % {d[n // 20]:3} | middle {d[n // 2]:3} | 10 or less {sum(a <= 10 for a in d):3}, of these taken {sum(o for a, o in filter(None, x) if a <= 10):3}')
