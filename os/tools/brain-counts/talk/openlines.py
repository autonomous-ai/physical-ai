#!/usr/bin/env python3
"""openlines.py RUN… — how long each line I spoke stood open after its last word, until pai-hear said that it had ended.
A line whose words were heard but whose end never came is "open to the next one". Prints numbers and case ids, no words."""
import json, sys, os
def rows(run, what):
    for l in open(os.path.join(run, what), errors='replace'):
        try: yield json.loads(l)
        except Exception: pass
al = []; per = []
for run in sys.argv[1:]:
    if run.startswith('-'): continue
    C = list(rows(run, 'cases.jsonl')); L = []
    for l in open(run + '/bus.jsonl', errors='replace'):
        if '"hearing/line"' in l[:80]:
            try: L.append(json.loads(l))
            except Exception: pass
    S = sorted([(s['from'], s['to'], c['id']) for c in C for s in (c.get('said') or []) if isinstance(s, dict) and s.get('to')])
    waits, stuck, none = [], [], []
    for k, (a, e, i) in enumerate(S):
        nxt = S[k + 1][0] if k + 1 < len(S) else e + 30000
        inside = [x for x in L if a - 200 <= x['at'] <= e + 1500 and (x['b'].get('words') or '').strip()]
        if not inside: none.append(i); continue
        its = inside[-1]['b'].get('line')
        end = [x for x in L if x['b'].get('line') == its and x['b'].get('final') and x['at'] >= e - 400]
        if not end or end[0]['at'] > nxt + 1500: stuck.append(i); continue
        waits.append(((end[0]['at'] - e) / 1000, i))
    n = len(waits) + len(stuck)
    late = [i for w, i in waits if w > 4]
    ws = sorted(w for w, _ in waits); mid = ws[len(ws) // 2] if ws else 0
    per.append((run, n, mid, len(late), len(stuck), len(none))); al += [w for w, _ in waits] + [99] * len(stuck)
    print('%-14s lines %3d · middle %4.1f s · later than 4 s %2d · open to the next one %2d · no words %2d   %s' % (run, n, mid, len(late), len(stuck), len(none), ' '.join((late + ['|'] + stuck)[:14]) if '-v' in sys.argv else ''))
if len(per) > 1 and al:
    al.sort(); print('together       lines %3d · middle %4.1f s · later than 4 s or never %d (%.0f in 100)' % (len(al), al[len(al) // 2], sum(w > 4 for w in al), 100 * sum(w > 4 for w in al) / len(al)))
