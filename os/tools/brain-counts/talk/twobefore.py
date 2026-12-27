"""A second line said before the first answer has begun to sound: how long until something is heard, and are both answered?
From ~/lamp-camera: twobefore.py RUN... (packed runs through z.py). Uses hearing/line (final, called), voice/state speaking, mind/decision (id, also)."""
import json,sys,os
from collections import Counter
def rows(run):
    for l in open(os.path.join(run,'bus.jsonl'),errors='replace'):
        if any(k in l for k in ('"hearing/line"','"voice/state"','"mind/decision"','"call/verdict"')):
            try: yield json.loads(l)
            except Exception: pass
T=Counter(); waits=[]
for run in sys.argv[1:]:
    try: R=list(rows(run))
    except Exception as e: print(run,e); continue
    line={}; speak=[]; dec=[]; ver={}
    last=None
    for e in R:
        t,b,at=e['t'],e.get('b') or {},e['at']
        if t=='hearing/line' and b.get('final') and b.get('words'): line.setdefault(b['line'],[at,b['words']])[1]=b['words']
        elif t=='voice/state':
            s=b.get('state')
            if s=='speaking' and last!='speaking': speak.append(at)
            last=s
        elif t=='mind/decision' and b.get('cause_id'): dec.append((at,b.get('cause_id'),b.get('also') or [],b.get('quiet')))
        elif t=='call/verdict' and (b.get('called') or b.get('seems_for_it')): ver[b.get('line')]=at
    L=sorted((v[0],k,v[1]) for k,v in line.items() if k in ver)
    for (a1,k1,w1),(a2,k2,w2) in zip(L,L[1:]):
        if not 0<a2-a1<12000: continue
        if any(a1<s<a2 for s in speak): continue
        s=next((x for x in speak if x>a2),None)
        both=any(d[1]==k2 and k1 in d[2] for d in dec); own1=any(d[1]==k1 and not d[3] for d in dec); own2=any(d[1]==k2 and not d[3] for d in dec)
        T['together' if both else ('each its own' if own1 and own2 else 'only the second' if own2 else 'only the first' if own1 else 'none')]+=1
        if s: waits.append((s-a2)/1000)
        print(run,'gap %.1f s, first sound %.1f s after the second line |'%((a2-a1)/1000,(s-a2)/1000 if s else -1),'both in one' if both else (own1,own2),'|',w1[:46],'||',w2[:46])
waits.sort(); print(T, 'first sound after the second line: middle %.1f, nine in ten %.1f of %d'%(waits[len(waits)//2],waits[int(len(waits)*.9)],len(waits)) if waits else '')
