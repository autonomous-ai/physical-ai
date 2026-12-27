"""Which step makes a slow answer slow? Steps of steps2.py for each answer, and for the slow ones what went on in the longest step.
usage (from the folder of the runs): python3 -B slowwhy.py RUN… [-v]   (-v prints words: local only)"""
import json,sys,os,collections,statistics as st
sys.path.insert(0,__import__('os').path.dirname(__import__('os').path.abspath(__file__))); import steps2
runs=[a for a in sys.argv[1:] if not a.startswith('-')]; V='-v' in sys.argv
N=['ends','judge','model','voice']; TOT=collections.Counter(); W=collections.Counter()
for run in runs:
    A=[a for a in steps2.answers(run) if a['given']]
    ev=[]
    for l in open(run+'/bus.jsonl'):
        h=l[:140]
        if any(f'"{t}"' in h for t in ('act/turns','voice/line','act/request','act/progress','search/ask/done','camera/glimpse/done','voice/state','memory/recall/done')):
            ev.append(json.loads(l))
    for a in A:
        s=dict(ends=(a['closed']-a['last'])/1e6,judge=(a['judged']-a['closed'])/1e6,model=(a['given']-a['judged'])/1e6,voice=(a['sound']-a['given'])/1e6); al=sum(s.values())
        TOT['answers']+=1
        if al<=4: TOT['within 4 s']+=1; continue
        k=max(s,key=s.get); TOT['slow']+=1; W[k]+=1
        if V: print(f"{run:14} {a['line'][-4:]} {a['ask'][-6:]} all {al:5.1f} | "+' '.join(f'{n} {s[n]:.1f}' for n in N),'|',(a.get('words') if isinstance(a.get('words'),str) else '')[:70])
print(dict(TOT),'longest step of the slow ones:',dict(W))
