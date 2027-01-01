"""Where the room's memory has something in films with people: on them, where they were in the last seconds, or away from them; and how much of that is a thing of the sheet. No model.

    where.py FILMS SHEETS"""
import sys,pathlib,csv,collections; sys.path.insert(0,".")
from concurrent.futures import ProcessPoolExecutor
import cv2,numpy as np,on_films
from room_memory import Room
H,W,A=on_films.HIGH,on_films.WIDE,on_films.A_SECOND
def one(job):
    path,sheet,seed=job; cv2.setNumThreads(1); pics,whole,turn,y,x=on_films.seen(path,seed); lamp=Room(H,W); rows=[]; was=[]
    B=on_films.BOXES[path.stem]; sheet=list(csv.DictReader(open(sheet))); hits=[]
    for k,p in enumerate(pics):
        bx=on_films.in_window(path.stem,k,y[k],x[k],*whole[0].shape); m=np.zeros((H,W),np.uint8)
        for l,t,w,h in bx: m[int(t*H):int((t+h)*H)+1,int(l*W):int((l+w)*W)+1]=1
        was.append(m); r=lamp.see(p,k/A,bx)
        if r and k and r[3] is not None:
            s=r[3]>0; t=k/A
            touch=cv2.dilate(m,np.ones((13,13),np.uint8))>0; lately=np.maximum.reduce(was[-10*A:])>0
            where="on them" if touch[s].mean()>.3 else "where they were, 10 s" if lately[s].mean()>.3 else "elsewhere"
            true=None
            for row in sheet:
                if row["kind"] in ("new","gone","moved","changed","lit"):
                    b=float(row["from"]); e=float(row["until"] or b+1.5)
                    if b-.5<=t<=e+8:
                        f=[cv2.GaussianBlur(whole[min(len(whole)-1,max(0,int(q*A)))],(7,7),0).astype(np.float32) for q in (b-1,e+.75)]
                        d=turn(np.abs(f[0]-f[1]),y[k],x[k])
                        if d[s].mean()>1.6*d.mean()+3: true="a thing"
                elif row["kind"] in ("came","left","does") and true is None:
                    b=float(row["from"]); e=float(row["until"] or b+1.5)
                    if b-.5<=t<=e+4: true="somebody then"
            rows.append((r[0],where,true or "nothing in the sheet",round(float(s.mean()),3)))
    return rows,len(pics)/A
if __name__=="__main__":
    F,Sh=map(pathlib.Path,sys.argv[1:3]); find=lambda n: next(p for p in (Sh/f"{n}.csv",Sh/f"moves-{n}.csv") if p.exists())
    ps=[p for p in sorted(F.glob("*.mp4")) if any(b[4]>=.5 and b[2]*b[3]>=.03 for f in on_films.BOXES[p.stem] for b in f)]
    with ProcessPoolExecutor(8) as ex:
        for word,seeds in (("still",(0,)),("turning",(1,))):
            got=list(ex.map(one,[(p,find(p.stem),s) for p in ps for s in seeds])); mins=sum(g[1] for g in got)/60; c=collections.Counter(r[:3] for g in got for r in g[0])
            print(f"\nhead {word}, {len(got)} films, {mins:.0f} min, a minute:"); K=("a thing","somebody then","nothing in the sheet")
            print(f"{'':30}"+"".join(f"{k:>22}" for k in K))
            for kind in ("new","back","bare"):
                for w in ("on them","where they were, 10 s","elsewhere"):
                    print(f"{kind+', '+w:30}"+"".join(f"{c[(kind,w,k)]/mins:22.1f}" for k in K))
