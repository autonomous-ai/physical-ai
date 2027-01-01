#!/usr/bin/env python3
"""The eyes lose somebody who is still there, as they look down or aside: how many looks an hour does "the place that changed lies still beside them" ask then, and how many if where they were last seen goes on being theirs? At the quiet desk;
the gaps are drawn, not measured. No model.

    no_box.py EN2005a.Closeup3.avi"""
import random, sys  # noqa: E401

import numpy as np

import before_them as b
import quiet_desk as q

P=q.read(sys.argv[1],1190,3470); n=len(P); way="the same, by both boxes"
body=np.zeros((12,16),bool); body[int(.48*12):,int(.32*16):int(np.ceil(.86*16))]=True; none=np.zeros((12,16),bool)
f=lambda bx: [round(len(b.asked(P,bx,way,e))/n*3600) for e in (10,5)]
print("looks an hour at the quiet desk, a picture each 10 s, 5 s"); print("their box all the time",f([body]*n)); print("never a box",f([none]*n))
for run in (5,60):
  for share in (.25,.5,.75):
    r=random.Random(1); bx=[]; lost=False
    while len(bx)<n:
        k=max(1,round(r.expovariate(1/run))); lost=r.random()<share; bx+=[none if lost else body]*k
    bx=bx[:n]
    held=[]; last=none
    for x in bx:
        last=x if x.any() else last; held.append(last)
    print(f"no box for {sum(not x.any() for x in bx)/n:.0%} of the time, some {run} s at a time:",f(bx)," the last one held on to:",f(held))
