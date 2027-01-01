#!/usr/bin/env python3
"""A cup put down right before somebody lies inside their box, and waits up to 30 s (core-loop-m2 on #13392). If a cell in there counts too, once it has lain still for three seconds and had been the same for so long before it changed: what does that
cost in looks? The desk before somebody looks the same for long, they don't. Their box as the program has it: down to the picture's edge. No model.

    before_them_long.py FILMS SHEETS EN2005a.Closeup3.avi

*It can't show what it brings:* in these films something beside them changes with each thing in their box, so each is asked of within seconds without it."""
import sys,csv,pathlib,collections
import cv2,numpy as np,quiet_desk as q,before_them as b
from concurrent.futures import ProcessPoolExecutor
def down(m):
    o=np.zeros_like(m); c=np.flatnonzero(m.any(0))
    if len(c): o[np.flatnonzero(m.any(1))[0]:,c[0]:c[-1]+1]=True
    return o
def asked(C,B,N,each=5):
    out,last,w,new,was=[(0,[0])],C[0],[],-99,B[0]; lain=np.zeros((12,16),int); had=np.zeros((12,16),int)
    for t in range(1,len(C)):
        mv=np.abs(C[t]-C[t-1])>=q.STEP; had=np.where(mv,np.maximum(had*(lain<3),lain),had); lain=np.where(mv,0,lain+1); due=t-out[-1][0]>=10; d=np.abs(C[t]-last)>=q.STEP
        if not w and (not d.any() or t-out[-1][0]<each): continue
        theirs=B[t]|was; reason=(d&~theirs&(lain>=3)).any() or N and (d&theirs&(lain>=3)&(had>=N)).any()
        if w and t-w[0]>=30 or due and reason:
            if due: out.append((t,w+[t])); last,w,was=C[t],[],B[t]
            continue
        if t-new>=each and (not w or q.differs(C[t],C[w[-1]])): w.append(t); new=t
    return out
def film(a):
    path,sheet=a; f=cv2.VideoCapture(str(path)); L=int(f.get(7)/f.get(5)); C=q.read(str(path),0,L); L=len(C); B=[down(b.box(path.stem,t/L)) for t in range(L)]; M=np.ones((12,16),bool)
    bk=[*range(L-2,max(0,L-11),-1)]; idx=[*range(L),*((bk+bk[::-1])*9)[:40]]; res={}
    for N in NS:
        A=asked([C[i] for i in idx],[B[i] for i in idx],N); r=[]
        for row in csv.DictReader(open(sheet)):
            if row["kind"] not in("new","gone","moved","changed"): continue
            s,e=float(row["from"]),float(row["until"] or float(row["from"])+1.5); d=np.abs(C[max(0,int(s)-1)]-C[min(L-1,int(e)+1)])
            if d.max()<q.STEP: continue
            spot=d>=max(q.STEP,.6*d.max()); ins=B[min(L-1,int(e))][spot].mean()>=.5
            r.append((ins,min((t-s for t,P in A for p in P if p>=s and (not row["until"] or p<=float(row["until"])) ),default=None)))
        once=[*range(L),*range(L-2,0,-1)]; on=(once*(300//len(once)+1))[:300]
        res[N]=(r,len(asked([C[i] for i in on],[B[i] for i in on],N)))
    return path.stem,res
NS=(0,10,20,30,60,120,300)
if __name__=="__main__":
    F,S=map(pathlib.Path,sys.argv[1:3]); J=[(p,next(x for x in(S/f"{p.stem}.csv",S/f"moves-{p.stem}.csv") if x.exists())) for p in sorted(F.glob("*.mp4"))]
    with ProcessPoolExecutor(8) as e: G=list(e.map(film,J))
    Q=q.read(sys.argv[3],1190,3470); body=np.zeros((12,16),bool); body[int(.48*12):,int(.32*16):int(np.ceil(.86*16))]=True
    print("| inside their box, had been the same for | things inside: asked of within 20 s, middle | beside | quiet desk | desks | things |\n|---|---|---|---|---|---|")
    for N in NS:
        g=lambda ins:[x for n,r in G if n.startswith("thing") for i,x in r[N][0] if i==ins and x is not None]; I,O=g(True),g(False)
        lk=lambda k:np.mean([r[N][1] for n,r in G if n.startswith(k)])*12
        print(f"| {N or 'never'} | {sum(x<=20 for x in I)} of {len(I)}, {np.median(I):.0f} s | {sum(x<=20 for x in O)} of {len(O)}, {np.median(O):.0f} s | {len(asked(Q,[body]*len(Q),N))/len(Q)*3600:.0f} | {lk('desk'):.0f} | {lk('thing'):.0f} |")
