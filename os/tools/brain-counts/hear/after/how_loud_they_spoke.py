#!/usr/bin/env python3
"""Did those who spoke to the lamp reach it louder than those who didn't? Two days of real people, lines the lamp took as its own, one reader's marks.

    how_loud_they_spoke.py MARKS.json LINE_29 LEVEL_29 LINE_30 LEVEL_30 [OUT.json]      each a topic's file, hearing/line and ears/level; MARKS {line: [kind, mark]}, S and O asked nothing

The level is `ears/level`, the louder half of it within the line, without the lamp's own voice. "0.71" is: of 100 pairs, one for it and one not, in 71 the one for it was the louder; 0.50 would be a coin. OUT: {line: [level, floor]}, no word. Prints numbers alone."""
import sys
import json,gzip,base64,os,bisect,statistics as st
A5=sys.argv[1:]; M=json.load(open(A5[0])); OUT={}
def rows(p):
    for l in (gzip.open if p.endswith('.gz') else open)(p,'rt'):
        try: r=json.loads(l); b=json.loads(base64.b64decode(r['payload_b64']))
        except Exception: continue
        yield r['header'],b
for day,lp,vp in (('29',A5[1],A5[2]),('30',A5[3],A5[4])):
    L={}; U={}
    for h,b in rows(lp):
        if b.get('until_us'): U[b['line']]=b['until_us']
        if b.get('final') and b['line'] in M: L[b['line']]=(h['at_unix_ms'],h['at_us'],b)
    E=sorted((h['at_unix_ms'],b['level_db'],b.get('own_voice'),b.get('floor_db')) for h,b in rows(vp) if b.get('level_db') is not None); T=[e[0] for e in E]
    R={}; W={}
    for l,(u,a,b) in L.items():
        if not b.get('words'): continue
        b['until_us']=U.get(l,a)
        s,e=[u-(a-b[k])/1000 for k in ('start_us','until_us')]
        v=[x for x in E[bisect.bisect(T,s):bisect.bisect(T,e)] if not x[2]]
        if len(v)<4: continue
        d=sorted(x[1] for x in v); W[l]=len(b['words'].split()); R[l]=(st.mean(d[len(d)//2:]),st.median([x[3] for x in v if x[3] is not None] or [float('nan')]))
    for name,f in (('said to it',lambda k:k[0] not in 'SO' and k[1]!='w'),('asked nothing',lambda k:k[0] in 'SO')):
        d=[r for l,r in R.items() if f(M[l])]
        if len(d)>3: q=st.quantiles([x[0] for x in d],n=4); print(day,name,len(d),'level: quarter',round(q[0],1),'median',round(q[1],1),'three quarters',round(q[2],1),'| floor',round(st.median(x[1] for x in d),1))

    A=[(R[l][0],W[l],M[l][0]) for l in R if M[l][0] not in 'SO' and M[l][1]!='w']; B=[(R[l][0],W[l],M[l][0]) for l in R if M[l][0] in 'SO']
    auc=lambda a,b: round(sum((x>y)+.5*(x==y) for x in a for y in b)/max(1,len(a)*len(b)),2)
    print(day,'louder one is the one for it, of 100 pairs',auc([x[0] for x in A],[x[0] for x in B]),'| 4 words and more only',len([1 for x in A if x[1]>3]),len([1 for x in B if x[1]>3]),auc([x[0] for x in A if x[1]>3],[x[0] for x in B if x[1]>3]),'| up to 3',len([1 for x in A if x[1]<4]),len([1 for x in B if x[1]<4]),auc([x[0] for x in A if x[1]<4],[x[0] for x in B if x[1]<4]),'| scraps',auc([x[0] for x in A],[x[0] for x in B if x[2]=='S']),'others talk',auc([x[0] for x in A],[x[0] for x in B if x[2]=='O']))
    print('   for it below -46:',sum(x[0]<-46 for x in A),'of',len(A),'| not for it below -46:',sum(x[0]<-46 for x in B),'of',len(B))
    OUT.update({l:[round(x,1) for x in r] for l,r in R.items()})
if len(A5)>5: json.dump(OUT,open(A5[5],'w'))
