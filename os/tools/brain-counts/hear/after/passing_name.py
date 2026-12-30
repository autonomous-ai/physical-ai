"""passing_name.py [--played] [-v] RECORD[,HH:MM-HH:MM] …: a call by its name whose LAST reading has no "lamp", though a reading in between had one. How often does the call stand on a word that the reader itself took back, and is it right?
Per record: lines settled as called by name with "lamp" in some reading; of these, with it in the last reading of either reader, or only in passing; who wrote it. --played holds each against the played calls. Counts and times, no word."""
import sys, os, collections
from bare_greeting import find, said, LAMP, T
from lines import messages
if __name__ == '__main__':
    A = sys.argv[1:]; pl = '--played' in A; tot = collections.Counter()
    for a in [x for x in A if x[0] != '-']:
        p, _, w = a.partition(','); p = os.path.expanduser(p.rstrip('/')); F, U = w.split('-') if w else ('00:00', '24:00'); L, V = {}, {}; S = said(p) if pl else []
        try:
            for at, t, b in messages(find(p), ('hearing/line', 'call/verdict')):
                if not F <= T(at)[:5] < U: continue
                if t == 'hearing/line':
                    x = L.setdefault(b['line'], dict(at=at, end=at, by={}, had=set())); x['end'] = at; q = (b.get('words') or '').strip()
                    who = 'outside' if (b.get('sound') or {}).get('heard_by') == 'nova' else 'own'
                    if q:
                        x['by'][who] = q
                        if LAMP.search(q): x['had'].add(who)
                elif b.get('settled'): V[b['line']] = b
        except (Exception, SystemExit): continue
        n = collections.Counter()
        for l, x in L.items():
            c = (V.get(l) or {}).get('called') or {}
            if not (c.get('open') and c.get('why') == 'name' and x['had']): continue
            last = any(LAMP.search(q) for q in x['by'].values()); k = 'stands at the end' if last else 'only in passing, by ' + '+'.join(sorted(x['had']))
            hit = any(a0 - 500 <= x['end'] and x['at'] <= z + 1500 for a0, z in S); n[k + ((', played' if hit else ', NOT played') if pl else '')] += 1
            if '-v' in A and not last: print('  ', T(x['at']), k, (V[l] or {}).get('score'), hit if pl else '')
        tot += n
        if '-v' in A or not pl: print(os.path.basename(p), dict(n))
    print('TOGETHER', dict(tot))
