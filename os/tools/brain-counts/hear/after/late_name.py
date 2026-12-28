"""Lines settled as called by the name whose words have it in the end: was there, after the sound was sure (0.9), a reading with words and nothing in them that may stand for the name (8820e95fe2)? For how long? late_name.py FILES.txt"""
import sys,re,collections
from concurrent.futures import ProcessPoolExecutor
from lines import messages
NAMES={'lamp','lamb','lam'}; GREET={'hey','hi','hello'}; SOUNDS={'um','uh','oh','ah','er','hm','hmm','mm','so','well','okay','ok'}
def unwritten(t):
    w=re.findall(r"[a-z0-9']+",t.lower())
    if not w or NAMES&set(w): return False
    r=list(w)
    while r and r[0] in SOUNDS: r.pop(0)
    return not (r and r[0] in GREET and (len(r)<2 or r[1].startswith('la')))
def of(path):
    N=[]; L={}
    for at,t,b in messages(path,('hearing/line','call/verdict','name/heard')):
        if t=='name/heard':
            if (b.get('score') or 0)>=.9: N.append((at,b.get('hearing') or 0))
        elif t=='hearing/line':
            x=L.setdefault(b['line'],dict(s=b.get('start_us') or 0,r=[],v=None,open=[]))
            if b.get('words'): x['r'].append((at,b['words'],bool(b.get('final')))); x['bef']=x.get('bef') or bool(b.get('words_before_name'))
        elif b.get('line') in L:
            x=L[b['line']]; x['open'].append((at,b['called'].get('open')))
            if b.get('settled'): x['v']=b['called'].get('why')
    out=[]
    for x in L.values():
        if x['v']!='name' or not x['r'] or not any(NAMES&set(re.findall(r'[a-z]+',w.lower())) for _,w,_ in x['r']): continue
        n=[a for a,h in N if x['s']-1.5e6<=h and a<=x['r'][-1][0]+500 and h<=x['s']+30e6]
        if not n: continue
        sure=n[0]; r=x['r']; bad=0
        for i,(a,w,f) in enumerate(r[:-1]):
            if unwritten(w): bad+=max(0,r[i+1][0]-max(a,sure))
        at_sure=[w for a,w,f in r if a<=sure]; hit=bool(at_sure) and unwritten(at_sure[-1]); wait=next((a-sure for a,w,f in r if a>sure and not unwritten(w)),None) if hit else None; took=[o for a,o in x['open'] if a>=sure]; out.append((bad,x['r'][0][1],x.get('bef',False),False in took,hit,wait))
    return out
if __name__=='__main__':
    with ProcessPoolExecutor(5) as e: R=[x for v in e.map(of,open(sys.argv[1]).read().split()) for x in v]
    B=sorted(b for b,*_ in R if b>0); print(len(R),'called by a sure sound, the name in the words in the end;',len(B),'had other words first while the sound was already sure; for ms: middle',B[len(B)//2] if B else 0,', 9 in 10',B[int(.9*len(B))] if B else 0,', over 1 s',sum(b>1000 for b in B))
    print('of these with words before the name, as the lamp knew:',sum(x[2] for x in R if x[0]>0),'| call said and taken back today already, all:',sum(x[3] for x in R),', of these:',sum(x[3] for x in R if x[0]>0))
    C=sorted(b for b,_,f,*_ in R if b>0 and not f); print('nothing before the name:',len(C),'of',sum(not x[2] for x in R),'middle',C[len(C)//2] if C else 0,'over 1 s',sum(c>1000 for c in C))
    H=[x for x in R if x[4] and not x[2]]; W=sorted(x[5] for x in H if x[5] is not None)
    print('other words stood there already as the sound became sure, nothing before the name:',len(H),'of',len(R),'| the call comes later by: middle',W[len(W)//2] if W else 0,'9 in 10',W[int(.9*len(W))] if W else 0,'| never before the end',len(H)-len(W))
