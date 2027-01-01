#!/usr/bin/env python3
"""Somebody comes whom no sense of the lamp notices (no box of them is given): how soon has the room's memory something, and how soon does anything move at all, by the lamp's own measure of `another.rs`? No model.

    comes.py FILMS SHEETS"""
import sys,pathlib,csv; from concurrent.futures import ProcessPoolExecutor
import cv2,numpy as np,on_films
from room_memory import Room
def light(p): return cv2.resize(cv2.resize(p.astype(np.float32),(160,120),interpolation=cv2.INTER_AREA),(16,12),interpolation=cv2.INTER_AREA)
def one(job):
    path,sheet=job; cv2.setNumThreads(1); pics=on_films.seen(path,0)[0]; A=on_films.A_SECOND; lamp=Room(*pics[0].shape); spots=[]
    for k,p in enumerate(pics):
        r=lamp.see(p,k/A,[])
        if r and k: spots.append(k/A)
    L=[light(p) for p in pics]; moves=[k/A for k in range(A,len(L)) if (np.abs(L[k]-L[k-A])>=8).sum()>=1]
    much=[k/A for k in range(A,len(L)) if (np.abs(L[k]-L[k-A])>=8).sum()>=6]
    out=[]
    for row in csv.DictReader(open(sheet)):
        if row["kind"]=="came" and float(row["from"])>=3:
            t=float(row["from"]); f=lambda xs: min((x-t for x in xs if x>=t-.5),default=None)
            out.append((path.stem,t,f(spots),f(moves),f(much),len(pics)/A-t))
    return out
if __name__=="__main__":
    F,Sh=map(pathlib.Path,sys.argv[1:3]); find=lambda n: next(p for p in (Sh/f"{n}.csv",Sh/f"moves-{n}.csv") if p.exists())
    with ProcessPoolExecutor(6) as ex: rows=[r for g in ex.map(one,[(p,find(p.stem)) for p in sorted(F.glob("*.mp4"))]) for r in g]
    print(len(rows),"who come, three seconds in or later")
    for name,i in (("a spot of the memory",2),("anything moves, a cell",3),("3 of 100 cells move",4)):
        v=[r[i] for r in rows]; print(f"{name}: within 5 s {sum(x is not None and x<=5 for x in v)}, 12 s {sum(x is not None and x<=12 for x in v)}, ever {sum(x is not None for x in v)}; middle {np.median([x for x in v if x is not None]):.1f} s")
    print("no spot within 12 s:",[(r[0],r[1],r[2],round(r[5])) for r in rows if r[2] is None or r[2]>12])
