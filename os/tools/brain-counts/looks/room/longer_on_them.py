"""What a longer rest costs and spares where a spot lies on somebody: things found, and spots a minute, as BESIDE goes from 2.5 to 20 s. No model.

    longer_on_them.py FILMS SHEETS"""
import sys,pathlib,functools; sys.path.insert(0,".")
from concurrent.futures import ProcessPoolExecutor
import numpy as np,on_films,room_memory
def job(a):
    b,p,sheet,s=a; on_films.Room=functools.partial(room_memory.Room,beside=b); return on_films.things((p,sheet,s))
def quiet(a):
    b,p=a; on_films.Room=functools.partial(room_memory.Room,beside=b); r=on_films
    import cv2; cv2.setNumThreads(1); pics,whole,_,y,x=r.seen(p,0); lamp=r.Room(r.HIGH,r.WIDE); n=0
    for k,q in enumerate(pics):
        t=lamp.see(q,k/r.A_SECOND,r.in_window(p.stem,k,y[k],x[k],*whole[0].shape)); n+=bool(t and k and t[0]=="new")
    return n,len(pics)/r.A_SECOND
if __name__=="__main__":
    F,Sh=map(pathlib.Path,sys.argv[1:3]); find=lambda n: next(p for p in (Sh/f"{n}.csv",Sh/f"moves-{n}.csv") if p.exists())
    T=sorted(F.glob("thing-*.mp4")); D=sorted(F.glob("desk-*.mp4"))
    with ProcessPoolExecutor(8) as ex:
        print("| rest on them, s | things, still (of 69) | turning (of 202) | spots a minute, still | desks with no thing, spots a minute | late in the middle |\n|---|---|---|---|---|---|")
        for b in (2.5,5,10,20):
            r=[]
            for seeds in ((0,),(1,2,3)):
                g=list(ex.map(job,[(b,p,find(p.stem),s) for p in T for s in seeds])); h=[z for q in g for z in q[0]]; hit=[z for z in h if z not in (None,"them")]
                r.append((len(hit),h.count("them"),sum(q[1] for q in g)/(sum(q[3] for q in g)/60),np.median(hit)))
            d=list(ex.map(quiet,[(b,p) for p in D]))
            print(f"| {b} | {r[0][0]} (+{r[0][1]}) | {r[1][0]} (+{r[1][1]}) | {r[0][2]:.1f} | {sum(n for n,_ in d)/(sum(s for _,s in d)/60):.1f} | {r[0][3]:.1f} |",flush=True)
