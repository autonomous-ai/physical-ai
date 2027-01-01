#!/usr/bin/env python3
"""The same ways as `quiet_desk.py` over the short films in which things are put down: how soon is a question asked that has the thing in it? No model.

    things_when.py FILMS SHEETS

Behind a film's end its last picture stands for 40 s more, so what lies there goes on lying, and is still: kinder than a desk at which somebody goes on moving."""
import sys,csv,pathlib,json,numpy as np,cv2
import quiet_desk as q
from concurrent.futures import ProcessPoolExecutor
F,SH=map(pathlib.Path,sys.argv[1:3]); BX=json.load(open(pathlib.Path(__file__).parent/"boxes.json"))
def one(name):
    f=cv2.VideoCapture(str(F/f"{name}.mp4")); L=int(f.get(7)/f.get(5)); P=q.read(str(F/f"{name}.mp4"),0,L); P+= [P[-1]]*40
    B=BX[name]; per=len(B)/max(L,1)
    out=[]
    for way in WAYS:
        # the box moves with them: the last second's
        def beside(a,b,_=None): return bool((np.abs(a-b)>=q.STEP)[~cur[0]].any())
        cur=[np.zeros((12,16),bool)]; q.beside=beside
        # one pass with the box of each second
        asked=runb(P,way,B,per,cur)
        out.append([min((a-float(r["from"]) for a,ts in asked for t in ts if float(r["from"])-1<=t<=float(r["until"] or 999)),default=None) for r in csv.DictReader(open(next(p for p in (SH/f"{name}.csv",SH/f"moves-{name}.csv") if p.exists()))) if r["kind"] in("new","gone","moved","changed")])
    return out
def boxat(B,per,t):
    m=np.zeros((12,16),bool)
    for x,y,w,h,s in B[min(len(B)-1,int(t*per))]:
        if s>=.4: m[int(max(0,y)*12):int(np.ceil(min(1,y+h)*12)),int(max(0,x)*16):int(np.ceil(min(1,x+w)*16))]=True
    return m
def runb(P,way,B,per,cur):
    asked=[(0,[0])]; last=P[0]; waits=[]; moved=0; lw=-99
    for t in range(1,len(P)):
        cur[0]=boxat(B,per,t)
        if q.differs(P[t],P[t-1]): moved=t
        still=t-moved>=3; due=t-asked[-1][0]>=10; new=q.differs(P[t],last)
        if way=="today":
            if due and new: asked.append((t,[t])); last=P[t]
            continue
        if not waits and (not due or not new): continue
        if waits and t-waits[0]>=30 or still and due and (way=="still" or way=="beside" and q.beside(P[t],last)):
            if due: asked.append((t,waits+[t])); last=P[t]; waits=[]
            continue
        if t-lw>=10 and (not waits or q.differs(P[t],P[waits[-1]])): waits.append(t); lw=t
    return asked
WAYS=("today","30 s","still","beside")
if __name__=="__main__":
    names=sorted(p.stem for p in F.glob("thing-*.mp4"))
    with ProcessPoolExecutor(6) as e: got=list(e.map(one,names))
    for i,w in enumerate(WAYS):
        v=[x for g in got for x in g[i]]; print(w,len(v),"things; in a picture",sum(x is not None for x in v),"; asked within 20 s",sum(x is not None and x<=20 for x in v),"; within 40",sum(x is not None and x<=40 for x in v))
