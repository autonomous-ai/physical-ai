import json,collections
from steps import lines
ids=collections.defaultdict(dict)
for l in open('tv/ids.tsv'):
    r,i,k,b,h=l.rstrip('\n').split('\t'); ids[r][i]=(k,b,h)
import sys
want=sys.argv[1]
for r in ids:
    F={};A={}
    for l in lines(r):
        try:
            if '"hearing/line"' in l:
                b=json.loads(l)['b']
                if b.get('final') and b.get('words'): F[b['line']]=b['words']
            elif '"voice/line"' in l:
                b=json.loads(l)['b']
                if b.get('answers'): A.setdefault(b['answers'],[]).append((b.get('words') or b.get('text') or '')+(' CUT' if b.get('cut') else ''))
        except ValueError: pass
    for i,(k,b,h) in ids[r].items():
        if (k=='none')==(want=='none') and k!='not placed': print(f"{r[3:]} {i} [{k} {b}/{h}] Q {F.get(i,'?')[:170]}\n    A {' / '.join(A.get(i,['-']))[:230]}")
