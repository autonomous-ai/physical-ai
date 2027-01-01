#!/usr/bin/env python3
"""others_in_room.py RUN…: lines with words in a list's time that neither a sentence of ours nor the lamp's own voice explains; the loudness the lamp had. Counts alone, never a word: whoever spoke may be a person or another team's list."""
import sys,json,gzip,os,re,difflib,collections
op=lambda p: gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p); w=lambda t: re.findall(r"[a-z']+",t.lower())
for r in sys.argv[1:]:
    r=os.path.expanduser(r); L={};own=[];vol=collections.Counter();b={}
    C=[json.loads(l) for l in op(r+'/cases.jsonl')]; P=[x for c in C for x in (c.get('said') or []) if x.get('to')]; a,z=P[0]['from'],P[-1]['to']
    for l in op(r+'/bus.jsonl'):
        h=l[:70]
        if '"hearing/line"' in h:
            x=json.loads(l);b=x['b'];y=L.setdefault(b['line'],[x['at'],x['at'],'']);y[1]=x['at'];y[2]=b.get('words') or y[2]
        elif '"voice/line"' in h: x=json.loads(l);own.append((x['at'],x['b'].get('text') or ''))
        elif '"voice/now"' in h: x=json.loads(l);own.append((x['at'],x['b'].get('text') or ''))
        elif '"speaker/state"' in h:
            v=json.loads(l)['b'].get('volume'); vol[v]+=v is not None
    n=0;odd=[]
    for k,(s,e,t) in L.items():
        q=w(t)
        if not q or not a<=s<=z+5000: continue
        n+=1; near=[g for p in P if p['from']-1000<e and p['to']+2500>s for g in w(p['words'])]+[g for at,o in own if s-25000<at<e+25000 for g in w(o)]
        m=sum(g in near for g in q)
        if len(q)>=3 and m<len(q)*.4: odd.append((round((s-a)/6e4,1),len(q)))
    print(os.path.basename(r),'lines',n,'| unexplained, 3 words and more',len(odd),odd[:12],'| loudness',vol.most_common(2))
