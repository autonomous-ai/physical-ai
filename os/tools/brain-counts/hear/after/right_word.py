#!/usr/bin/env python3
"""right_word.py RUN…: running lines already carry `name_in_line`, laid by the lamp with the reader's own word times: the first word not over by the time the name sounded. In those whose words hold "lamp" once, is that the word? One row per line (its first such telling with the word read). Counts alone; -v: offset, score, both times."""
import sys,json,gzip,os,re,collections
v='-v' in sys.argv; al=collections.Counter(); first=collections.Counter(); gap=[]; last=[0,0]; rows=[]
for r in [a for a in sys.argv[1:] if a!='-v']:
    r=os.path.expanduser(r); p=r+'/bus.jsonl'; S={}; seen={}; H=[]
    try: f=gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p)
    except OSError: continue
    for l in f:
        h=l[:80]
        if '"name/heard"' in h:
            x=json.loads(l);b=x['b'];H.append((b.get('hearing') or 0,x.get('at'),b.get('ago_ms') or 0,b.get('score') or 0))
        elif '"hearing/line"' in h and 'name_in_line":{' in l.replace(' ',''):
            x=json.loads(l);b=x['b'];n=b['name_in_line'];w=(b.get('words')or'').split()
            k=[i for i,x in enumerate(w) if re.fullmatch(r'lamps?',re.sub(r'[^a-z]','',x.lower()))]
            if len(k)!=1 or b['line'] in seen: continue
            seen[b['line']]=1; d=n['word']-k[0]; 
            rows.append([os.path.basename(r),b['line'].split('-')[-1],d,len(w),k[0],b.get('start_us'),x['at']])
            al[d]+=1
            if k[0]==len(w)-1: last[0]+=1; last[1]+=d==0

    # How much earlier the first sign stood than the surest: in the lamp's own clock.
    import statistics as st
    off=[]
    try: f=gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p)
    except OSError: continue
    for l in f:
        if '"call/verdict"' in l[:80] or '"call/pause"' in l[:80]:
            x=json.loads(l)
            if x['b'].get('at_us'): off.append(x['at']-x['b']['at_us']/1e3)
    o=st.median(off) if off else None
    for q in rows:
        if q[0]!=os.path.basename(r) or o is None or len(q)>7: continue
        near=[(h,at,ago,s) for h,at,ago,s in H if h and q[5]-1.5e6<=h and at<=q[6]]
        if near:
            b=max(near,key=lambda y:y[3]); e=(b[1]-o)*1e3-b[2]*1e3; q+=[round(b[3],2),round((e-b[0])/1e3)]
t=sum(al.values()); print('lines',t,'| told word minus the name:',dict(sorted(al.items())),'| name the last word read then:',last)
if v:
    for x in rows: print(*x)

g=collections.defaultdict(list)
for q in rows:
    if len(q)>7: g[max(-1,min(2,q[2]))].append(q[8])
for d in sorted(g): x=sorted(g[d]); print(' told minus name',d,'| lines',len(x),'| surest later than the first sign by ms: middle',x[len(x)//2],'nine in ten',x[int(len(x)*.9)],'| over 100 ms',sum(y>100 for y in x),'| over 200 ms',sum(y>200 for y in x))
best=sum(q[2]==0 or (q[2]>0 and len(q)>7 and q[8]>0) for q in rows); never=sum(q[2]<0 or (q[2]>0 and len(q)>7 and q[8]<=0) for q in rows)
print(f'SUM lines {len(rows)} right {al[0]} one beside {al[1]+al[-1]} | the first sign, if each later one came right and none right went wrong: {best} | that no earlier time can mend: {never} | no sign found for {sum(len(q)<8 for q in rows)}')
