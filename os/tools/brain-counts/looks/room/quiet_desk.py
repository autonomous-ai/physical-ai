#!/usr/bin/env python3
"""When do gathered pictures go along in a look? How many looks an hour each way asks for at one quiet desk, and how soon, with the lamp's own measure of what differs and no model. One picture a second; the camera stands still
and somebody is there all along.

    quiet_desk.py EN2005a.Closeup3.avi 1190 3470 quiet_desk.tsv 0.32,0.48,0.86,1     the last: where they sit, left, top, right, below, in shares of the picture

The film is free: AMI Meeting Corpus, CC BY 4.0. The sheet is Touch's (8275253848 on #13392)."""
import sys,csv,cv2,numpy as np
STEP=8
def cells(g): return cv2.resize(cv2.resize(g,(160,120),interpolation=cv2.INTER_AREA).astype(np.float32),(16,12),interpolation=cv2.INTER_AREA)
def read(path,a,b):
    f=cv2.VideoCapture(path); rate=f.get(5); f.set(0,a*1000); out=[]; n=0
    while len(out)<b-a:
        ok,p=f.read()
        if not ok: break
        if n>=len(out)*rate: out.append(cells(cv2.cvtColor(p,cv2.COLOR_BGR2GRAY)))
        n+=1
    return out
BOX=np.zeros((12,16),bool)
def beside(a,b): return bool((np.abs(a-b)>=STEP)[~BOX].any())
def differs(a,b): return bool((np.abs(a-b)>=STEP).any())
def run(P,way,most=30,every=10,rest=3):
    """[(second asked, [seconds of the pictures in it])]"""
    asked=[(0,[0])]; last=P[0]; waits=[]; moved=0; lastwait=-99
    for t in range(1,len(P)):
        if differs(P[t],P[t-1]): moved=t
        still=t-moved>=rest; due=t-asked[-1][0]>=every
        new=differs(P[t],last)
        if way=="today":
            if due and new: asked.append((t,[t])); last=P[t]
            continue
        if not waits and (not due or not new): continue
        if waits and t-waits[0]>=most or still and due and (way=="gathered, and once it's still" or way=="gathered, and once it's still and differs beside them" and beside(P[t],last)):
            if due:
                asked.append((t,waits+[t] if not waits or differs(P[t],P[waits[-1]]) else waits)); last=P[t]; waits=[]
            continue
        if t-lastwait>=every and (not waits or differs(P[t],P[waits[-1]])): waits.append(t); lastwait=t
    return asked
if __name__=="__main__":
    l,t,r,b=map(float,sys.argv[5].split(",")); BOX[int(t*12):int(np.ceil(b*12)),int(l*16):int(np.ceil(r*16))]=True
    P=read(sys.argv[1],int(sys.argv[2]),int(sys.argv[3])); n=len(P); mv=[differs(P[t],P[t-1]) for t in range(1,n)]
    print(n,"s; a cell moves from one second to the next in",round(100*np.mean(mv)),"of 100")
    st=0; runs=0; rests=0
    for m in mv:
        if m:
            st=0
        else:
            st+=1; rests+=st==3
    print("comes to rest for 3 s",rests,"times,",round(rests/n*3600),"an hour")
    sec=lambda s:int(s.split(":")[0])*60+int(s.split(":")[1])
    sheet=[(sec(r[0]),sec(r[1]),r[2]) for r in csv.reader(open(sys.argv[4]),delimiter="\t") if len(r)>=4]
    print("| | looks an hour | pictures an hour | moments of the sheet in a picture, of %d | … and asked within 20 s |\n|---|---:|---:|---:|---:|"%len(sheet))
    for way in ("today","gathered, 30 s at the most","gathered, and once it's still","gathered, and once it's still and differs beside them"):
        a=run(P,way); pics=[(q,t) for q,ts in a for t in ts]
        had=[min((q-s for q,t in pics if s-1<=t<=max(e,s+1)),default=None) for s,e,_ in sheet]
        print(f"| {way} | {len(a)/n*3600:.0f} | {len(pics)/n*3600:.0f} | {sum(h is not None for h in had)} | {sum(h is not None and h<=20 for h in had)} |")
