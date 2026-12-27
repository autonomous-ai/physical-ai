from fair import rows
import json
from steps import lines
import sys
for run in sys.argv[1:]:
    W={}
    for l in lines(run):
        if '"voice/line"' in l:
            try:r=json.loads(l)
            except: continue
            b=r['b']
            if b.get('answers'): W.setdefault(b['answers'],[]).append((b.get('source'),(b.get('words') or b.get('text') or ''),b.get('cut')))
    print('##',run)
    for ours,o,s,a in rows(run):
        if ours and not o: print(f"{s:.1f} Q {a['words'][:90]}\n     A "+' / '.join(w[1][:200]+(' CUT' if w[2] else '') for w in W.get(a['line'],[])))
