"""A second witness for the name that needs no words: did somebody begin to speak with it, or was speech going on before it? first.py LISTFILE FROM
Real = our Mac played "Hey Lamp" just then, the lamp silent. False = no list had played it and no line there has "lamp" in its words. Speech before it = by the ear's own lines (start_us)."""
import sys,os,json,gzip,glob,re,bisect,datetime,collections
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); from nobody import rows,HOME,played
from concurrent.futures import ProcessPoolExecutor
def one(a):
    s,P=a; A=[p[0] for p in P]; H={}; L={}; V=[]; t0=t1=None
    for h,b in rows(s+'/name_heard.jsonl'):
        k=b.get('hearing') or h['at_us']; u=k/1000+h['at_unix_ms']-h['at_us']/1000; H[k]=(u,max(b['score'],H.get(k,(0,0))[1]))
    for h,b in rows(s+'/hearing_line.jsonl'):
        if b.get('start_us'): o=h['at_unix_ms']-h['at_us']/1000; d=L.setdefault(b['line'],[b['start_us']/1000+o,0,'']); d[1]=max(d[1],b['start_us']/1000+o+((b.get('sound') or {}).get('for_ms') or 0)); d[2]=b.get('words') or d[2]
    for h,b in rows(s+'/voice_state.jsonl'): V.append((h['at_unix_ms'],b.get('state'))); t0=t0 or h['at_unix_ms']; t1=h['at_unix_ms']
    Q=sorted(L.values()); vt=[x[0] for x in V]; out=[]; lamp=0
    for (a1,s1),(b1,_) in zip(V,V[1:]): lamp+=(b1-a1) if s1=='speaking' else 0
    for u,y in H.values():
        if y<.5: continue
        st=[x[1] for x in V[max(0,bisect.bisect_right(vt,u-1200)-1):bisect.bisect_right(vt,u+300)]]
        if 'speaking' in st: continue
        i=bisect.bisect_right(A,u+800); ours=any(p[0]-800<=u<=p[1]+1500 for p in P[max(0,i-3):i]); near=[q for q in Q if q[0]-1500<=u<=max(q[1],q[0]+1500)+800]
        if not ours and any(re.search(r'lam|lab\b|lynn|lan\b|calen|helen',q[2],re.I) for q in near): continue
        before=[u-q[0] for q in Q if q[0]<u-600 and max(q[1],q[0])>u-700]; out.append((ours,y,bool(before)))
    return out,((t1 or 0)-(t0 or 0)-lamp)/3.6e6
if __name__=='__main__':
    P=played(); S=[(l.strip(),P) for l in open(sys.argv[1]) if l.strip()]
    with ProcessPoolExecutor(6) as e: R=list(e.map(one,S))
    h=sum(r[1] for r in R); O=[o for r in R for o in r[0]]; print(len(S),'recordings,',round(h,1),'hours with the lamp silent')
    for n,k in(('our call',True),('nobody called',False)):
        for lo,hi in((.9,1.01),(.8,.9),(.7,.8),(.6,.7),(.5,.6)):
            q=[o for o in O if o[0]==k and lo<=o[1]<hi]; f=sum(not o[2] for o in q); print(f'{n:14} {lo}-{min(hi,1.0)}: {len(q):5} | speech begins with it {f:5}  goes on before it {len(q)-f:5}'+('' if k else f' | an hour: {f/h:.2f} and {(len(q)-f)/h:.2f}'))
