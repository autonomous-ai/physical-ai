#!/usr/bin/env python3
"""If pictures gather anyway, how often should one wait? Looks and pictures an hour over the quiet desk, and how many moments of its sheet lie in any picture, over ten starts two seconds apart. No model.

    more_pictures.py EN2005a.Closeup3.avi"""
import sys,csv,numpy as np
import quiet_desk as q
q.BOX[int(.48*12):12,int(.32*16):int(np.ceil(.86*16))]=True
P=q.read(sys.argv[1],1190,3470); sec=lambda s:int(s.split(":")[0])*60+int(s.split(":")[1])
rows=[r for r in csv.reader(open("quiet_desk.tsv"),delimiter="\t") if r[2]!="voice"]
def run(each,most=30,every=10,off=0):
    asked=[(off,[off])]; last=P[off]; waits=[]; lw=-99; moved=0
    for t in range(off+1,len(P)):
        if q.differs(P[t],P[t-1]): moved=t
        still=t-moved>=3; due=t-asked[-1][0]>=every; new=q.differs(P[t],last)
        if not waits and (not new or t-asked[-1][0]<each): continue
        if waits and t-waits[0]>=most or still and due and q.beside(P[t],last):
            if due: asked.append((t,waits+[t])); last=P[t]; waits=[]
            continue
        if t-lw>=each and (not waits or q.differs(P[t],P[waits[-1]])): waits.append(t); lw=t
    return asked
def today(off):
    asked=[(off,[off])]; last=P[off]
    for t in range(off+1,len(P)):
        if t-asked[-1][0]>=10 and q.differs(P[t],last): asked.append((t,[t])); last=P[t]
    return asked
def show(name,f):
    A=[f(o) for o in range(0,20,2)]; n=len(P)
    had=[[any(sec(r[0])<=t<=max(sec(r[1]),sec(r[0])+1) for a,ts in x for t in ts) for r in rows] for x in A]
    things=[i for i,r in enumerate(rows) if r[2]=="thing"]
    print(f"| {name} | {np.mean([len(a) for a in A])/n*3600:.0f} | {np.mean([sum(len(t) for _,t in a) for a in A])/n*3600:.0f} | {np.mean([max(len(t) for _,t in a) for a in A]):.0f} | {np.mean([sum(h) for h in had]):.1f} | {np.mean([sum(h[i] for i in things) for h in had]):.1f} | {np.mean([h[[r[0] for r in rows].index('33:14')] for h in had])*10:.0f} of 10 |")
print("ten starts, two seconds apart\n| | looks an hour | pictures an hour | most in one | of 46 moments in a picture | of 5 with a thing | the paper, 2 s |\n|---|---:|---:|---:|---:|---:|---:|")
show("today",today)
for e in (10,5,3,2): show(f"gathered, one each {e} s",lambda o,e=e: run(e,off=o))
