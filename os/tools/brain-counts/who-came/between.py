"""Ana is there 60 s, away; somebody else (or herself: a face lost and found) is there 20 s; Ana again. Whose is the middle one told as? Real prints from films, poor ones too; the eyes' and the world's own code."""
import json, subprocess, sys
import numpy as np
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from collections import Counter
u=lambda v:np.asarray(v,float)/np.linalg.norm(v)
P=[]
for f,L in json.load(open(sys.argv[2])):
    near=[[x for x in l if x[1][3]-x[1][1]>=.1] for l in L]; one=[l[0] for l in near if len(l)==1]
    if len(one)<24 or any(len(l)>1 for l in near): continue
    E=np.array([u(x[2]) for x in one]); s=E@u(E.sum(0))
    if np.median(s)<.6 or (s<.2).mean()>.1: continue      # one person all along, a poor look here and there
    P.append(E)
D=np.array([[u(a.sum(0))@u(b.sum(0)) for b in P] for a in P]); print("people",len(P))
at=lambda x:[x,60,50,60,.9]+[x+10,80,x+40,80,x+25,95,x+13,108,x+37,108]
def day(a,b,stay,rng,mode):
    looks=[]; t=1_000_000
    def there(E,x,secs):
        nonlocal t
        # as it was filmed, forth and back
        n=len(E); k=int(rng.integers(n)); d=1
        for _ in range(secs*4):
            looks.append({"t":t,"faces":[at(x)],"prints":[E[k].round(4).tolist()]}); t+=250_000
            if not 0<=k+d<n: d=-d
            k+=d
    def none(secs):
        nonlocal t
        for _ in range(secs*4): looks.append({"t":t,"faces":[],"prints":[]}); t+=250_000
    A,B=P[a],P[b]; h=len(A)//2
    there(A[:h],60,60); none(10); m0=len(looks); there(B if a!=b else A[h:],200,stay); m1=len(looks); none(10); there(A,60,20)
    o=subprocess.run([sys.argv[1],"each",*mode],input="\n".join(map(json.dumps,looks)),capture_output=True,text=True,check=True)
    outs=[json.loads(l) for l in o.stdout.splitlines()]
    first=outs[200]["people"][0][0]; mid=outs[m1-1]["people"][0][0]; back=outs[-1]["people"][0][0]
    return mid==first, back==first
rng=np.random.default_rng(7); N=len(P)
stranger=[(a,b) for a in range(N) for b in range(N) if a!=b and D[a,b]<.5]; rng.shuffle(stranger)
jobs=[(s,"stranger",a,b) for s in(5,20) for a,b in stranger[:200]]+[(s,"herself",a,a) for s in(5,20) for a in range(N) for _ in range(4)]
for name,mode in(("unlike untold",[]),("unlike told",["told"])):
    with ThreadPoolExecutor(6) as ex: R=list(ex.map(lambda j:day(j[2],j[3],j[0],np.random.default_rng(j[2]*1000+j[3]+j[0]),mode),jobs))
    C=Counter(); 
    for j,(m,b) in zip(jobs,R): C[(j[0],j[1],"all")]+=1; C[(j[0],j[1],"mid as Ana")]+=m; C[(j[0],j[1],"Ana back as Ana")]+=b
    for s in(5,20):
        for w in("stranger","herself"): print(name,f"| {w:8} there {s:2} s | told as Ana {C[(s,w,'mid as Ana')]} of {C[(s,w,'all')]} | after it Ana is Ana {C[(s,w,'Ana back as Ana')]}")
