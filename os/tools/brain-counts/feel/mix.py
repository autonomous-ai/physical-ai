"""mix.py: the 24 replies whose feeling moves, whole (A) and giving way (C), and the five excited ones as now (D), dealt to two sets so that one set never has a reply's A and C both."""
import json, os, random, re, subprocess, sys
import fetch
S = sys.argv[1]; runs = {'A': 51919141158, 'C': 51926050224, 'D': 51929074266}; T = {v: {p['id']: p for p in fetch.small(r)} for v, r in runs.items()}
F = {i: re.match(r'\[feel (\w+)\]', p['reply'])[1] for i, p in T['A'].items()}; ids = sorted(i for i in F if F[i] not in ('calm', 'warm') and any(e[2] == 'act' for e in T['A'][i]['did']))
for f in ('shy', 'amused'):
    for i in ids:
        if F[i] == f: print(i, [[e[3] for e in T[v][i]['did'] if e[2] == 'act'][:2] for v in 'AD'])
order = sorted(ids, key=lambda i: (F[i], i)); sets = ([], [])
for n, i in enumerate(order): sets[n % 2].append(('A', i)); sets[1 - n % 2].append(('C', i))
for n, i in enumerate([i for i in order if F[i] == 'excited']): sets[n % 2].append(('D', i))
json.dump([[[v, i, F[i]] for v, i in s] for s in sets], open(S + '/mom/mix.json', 'w'))
for k, s in enumerate(sets, 1): json.dump([dict(T[v][i], id=f'{v}|{i}') for v, i in s], open(f'{S}/mom/m{k}.plays.json', 'w'))
print(len(ids), [len(s) for s in sets])
