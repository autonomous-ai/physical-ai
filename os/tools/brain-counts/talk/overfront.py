"""A second line said over the lamp's voice: how long its voice went on after the person began, and how many of the first words were never heard.
python3 -B overfront.py RUN... [-v]   (from ~/lamp-camera; packed runs through z.py)"""
import json,sys,re,collections,difflib,os
v='-v' in sys.argv; N=lambda s:[re.sub(r"[^a-z0-9]","",w) for w in s.lower().replace('-',' ').split() if re.sub(r"[^a-z0-9]","",w)]
NAME={'hey','lamp','lam','lap','laugh','land','lab','mom','maam','man','glamp','clamp','lance','amp','lamb'}
rows=[]
for run in [a for a in sys.argv[1:] if not a.startswith('-')]:
    C=[]
    for l in open(os.path.join(run,'cases.jsonl'),errors='replace'):
        i=re.search(r'"id": "([^"]+)"',l); s=re.search(r'"said": (\[.*?\]), "',l)
        if i and s: C.append((i.group(1),json.loads(s.group(1))))
    L={}; P=[]
    for l in open(os.path.join(run,'bus.jsonl'),errors='replace'):
        h=l[:100]
        if '"hearing/line"' in h:
            d=json.loads(l); b=d['b']; x=L.setdefault(b['line'],{'o':d['at'],'id':b['line'],'w':''})
            if b.get('final') and b.get('words'): x.update(w=b['words'],z=d['at'])
        elif '"speaker/played"' in h:
            d=json.loads(l); b=d['b']
            if (b.get('to') or 0)>(b.get('from') or 0) and b.get('of'): P.append(d['at'])
        elif '"call/verdict"' in h:
            d=json.loads(l); b=d['b']
            if b.get('settled') and b.get('line') in L: L[b['line']]['v']=(b.get('called') or {}).get('open')
    P.sort()
    for i,sd in C:
        for n in range(1,len(sd)):
            b=sd[n]; f=b['from']+1100                      # `say` begins about a second late
            if not any(f-1200<=t<=f+300 for t in P): continue   # the lamp wasn't speaking
            last=f
            for t in P:
                if t<f-300: continue
                if t-last>450: break
                last=t
            ls=sorted([x for x in L.values() if f-600<=x['o']<=b['to']+1800 and x['w']],key=lambda x:x['o'])
            said=N(b['words']); heard=N(' '.join(x['w'] for x in ls))
            m=difflib.SequenceMatcher(None,said,heard,autojunk=False).get_matching_blocks()
            m=[k for k in m if k.size and (k.size>1 or len(said)<4)]
            front=m[0].a if m else len(said)
            named=said[:2]==['hey','lamp']; miss=front
            if named and front<=2: miss=0 if front==0 or (heard and heard[0] in ('hey','hay','okay','a')) else front
            rows.append((run,i,(last-f)/1000,miss,len(said),named,any(x.get('v') for x in ls),b['words'],' / '.join(x['w'] for x in ls)))
            if v and (miss or not ls): print(run,i,'voice on for %.1f s'%rows[-1][2],'| lost at the front',miss,'of',len(said),'| taken',rows[-1][6],'|',b['words'][:60],'|',rows[-1][8][:70])
B=[(-9,.5),(.5,1),(1,1.5),(1.5,2),(2,3),(3,99)]
print('voice went on for | lines | beginning lost | lost three words or more | taken')
for lo,hi in B:
    x=[r for r in rows if lo<=r[2]<hi]
    if x: print(f'{lo:>4}..{hi:<4} s | {len(x):3} | {sum(r[3]>0 for r in x):3} | {sum(r[3]>=3 for r in x):3} | {sum(bool(r[6]) for r in x):3}')
print('all',len(rows),'beginning lost',sum(r[3]>0 for r in rows),'three or more',sum(r[3]>=3 for r in rows),'taken',sum(bool(r[6]) for r in rows))
