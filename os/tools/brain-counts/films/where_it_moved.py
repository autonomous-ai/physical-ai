"""where_it_moved.py SHEETS: a trial that missed (#13331, 31 December): a look only where a cell differs outside the ones that moved while the model said "the same", or once nothing has moved for a second. The films of `called_the_same.py`, whole meetings beside them. Needs numpy, ffmpeg."""
import sys, random, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np, glob, os, pathlib
from concurrent.futures import ProcessPoolExecutor
import called_the_same as c
def looks(n,start,cells,changes,way,errs,seed=0):
    """way today; where: only cells outside where it moved while called the same, or any once nothing has moved for a second"""
    out=[];ans=0;began=-start;last=0.;moved=None;lot=random.Random(seed)
    for k in range(n):
        now=k/3
        if now-began<2: continue
        a=cells(k,ans)
        if not a.any(): continue
        if now-began<10:
            if c.share(a)<50: continue
        elif way!='today' and moved is not None and not (a&~moved).any():
            j=max(0,k-3)
            if any(cells(k,q).any() for q in range(j,k)): continue
        new=any(last<at<=now for at in changes) or lot.random()*100<errs
        out.append((now,new))
        if new: moved=None
        else: moved=a if moved is None else moved|a
        ans=k;began=last=now
    return out
def longone(f):
    fr=c.pictures(f).astype(np.int16)
    cells=lambda a,b:c.others(fr[a].astype(np.int32),fr[b].astype(np.int32))
    return [len(fr)/180]+[len(looks(len(fr),0,cells,[],w,e,1)) for w,e in (('today',0),('where',0),('where',45))]
def film(a):
    f,s=a; fr=list(c.pictures(f)); seen={}
    def cells(x,y):
        if (x,y) not in seen: seen[x,y]=c.others(fr[x],fr[y])
        return seen[x,y]
    end=len(fr)/3; its=c.moments(s); ch=sorted({x for i in its for x in i[:2] if 0<x<end}); r={}
    for w in('today','where'):
        R=[looks(len(fr),st,cells,ch,w,0) for st in range(10)]
        r[w]=(sum(map(len,R)),[next((t for t,_ in q if i[0]-1<=t<=min(i[1],end)),None) for i in its if c.group(i[2],i[3]) for q in R])
    return pathlib.Path(f).stem,r,[(i[2],i[0]) for i in its if c.group(i[2],i[3]) for _ in range(10)]
if __name__=='__main__':
    H=os.path.expanduser('~/lamp-voice-data/films/'); SH=sys.argv[1].rstrip('/')+'/'
    L=sorted((f for f in glob.glob(H+'moves/sources/*') if os.path.getsize(f)>30e6),key=os.path.getsize)[:9]
    F=[(f,SH+k+'/'+pathlib.Path(f).stem+'.csv') for k in('moves','look-up') for f in sorted(glob.glob(H+k+'/*.mp4')) if os.path.exists(SH+k+'/'+pathlib.Path(f).stem+'.csv')]
    with ProcessPoolExecutor(7) as p:
        A=p.map(longone,L); B=p.map(film,F); A=[r for r in A if r[0]>10]; B=list(B)
    m=sum(r[0] for r in A); print(len(A),'meetings',round(m),'min:',{w:round(sum(r[i+1] for r in A)/m,2) for i,w in enumerate(('today','where, never a change','where, 45 of 100'))})
    n=[sum(r[w][0] for _,r,_ in B) for w in('today','where')]; print('films, looks',n)
    P=[(f,k,a,b) for f,r,K in B for k,a,b in zip(K,r['today'][1],r['where'][1])]
    print('moments',len(P),'today',sum(a is not None for *_,a,_ in P),'where',sum(b is not None for *_,b in P),'lost',sum(a is not None and b is None for *_,a,b in P),'late 1 s, 5 s, 10 s',[sum(b-a>x for *_,a,b in P if None not in(a,b)) for x in(1,5,10)])
    from collections import Counter; print(Counter((f,k) for f,k,a,b in P if a is not None and b is None))
