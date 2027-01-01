#!/usr/bin/env python3
"""sign_late.py RUN LINE: when the name's ear spoke of a line (arrival), beside the verdicts on it, ms from the first verdict. Numbers only."""
import sys,json,gzip,os
p,n=sys.argv[1]+'/bus.jsonl',sys.argv[2]; V=[];N=[];T=[]
for l in (gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p)):
    h=l[:120]
    if not any(t in h for t in('"call/verdict"','"name/heard"','"hearing/line"','"call/pause"')): continue
    x=json.loads(l);b=x['b']
    if 'name/heard' in h: N.append((x['at'],b.get('score'),b.get('ago_ms')))
    elif str(b.get('line','')).endswith('-line-'+n):
        if 'call/verdict' in h: V.append((x['at'],(b.get('called')or{}).get('open'),b.get('score'),b.get('settled')))
        elif 'hearing/line' in h: T.append((x['at'],b.get('final'),b.get('again')))
z=V[0][0]; a=T[0][0]
fin=[t for t in T if t[1]]
print(os.path.basename(sys.argv[1]),n,'line begins',a-z,'| final words',[(t-z,g) for t,_,g in fin][:4],'| verdicts',[(t-z,'Y' if o else 'N',round(s,2) if s else None,'settled' if q else '') for t,o,s,q in V][:6],'| sign',[(t-z,round(s,2),g) for t,s,g in N if a-1500<=t<=V[-1][0]+2500])
