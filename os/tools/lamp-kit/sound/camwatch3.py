# camwatch.py FLAG KILLCMD... : a picture of the room from this Mac's camera every few seconds, each held against the one before and the first.
# Anything that changed outside the lamp's own place = somebody: writes FLAG, runs KILLCMD. No picture for 20 s: the same. Pictures are overwritten; none is kept.
import subprocess,sys,time,os
flag,kill=sys.argv[1],sys.argv[2:]; S=os.path.expanduser("~/lamp-tools/lamp-senses"); P=__import__("os").path.expanduser("~/lamp-kit/x/cam/now3.jpg"); W,H=96,54; first=prev=None; past=[]; doubt=False; n=0; last=time.time(); top=0
LAMP=lambda x,y: 28<=x<=68 and y>=17     # the lamp, its stool, and room for its head to turn
def shot():
    try: os.remove(P)
    except FileNotFoundError: pass
    subprocess.run([S,"see",P],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,timeout=15)
    if not os.path.exists(P): return None
    r=subprocess.run(["/usr/local/bin/ffmpeg","-v","error","-i",P,"-vf",f"scale={W}:{H}:flags=area,format=gray","-f","rawvideo","-"],capture_output=True).stdout
    return r if len(r)==W*H else None
def diff(a,b):
    px=[(x,y) for y in range(H) for x in range(W) if not LAMP(x,y)]; m=sorted(a[y*W+x]-b[y*W+x] for x,y in px)[len(px)//2]   # the whole picture's exposure may drift
    return sum(abs(a[y*W+x]-b[y*W+x]-m)>22 for x,y in px)/len(px)*100
def stop(why):
    open(flag,"w").write(why); print(time.strftime("%T"),"ROOM STOP:",why,"after",n,"pictures",flush=True)
    if kill: print("stop sent, rc",subprocess.run(kill,stdin=subprocess.DEVNULL).returncode,flush=True)
    sys.exit(3)
while True:
    if os.path.exists(flag+".done"): print(time.strftime("%T"),f"nothing moved in {n} pictures; most changed {top:.1f} of 100",flush=True); break
    try: r=shot()
    except subprocess.TimeoutExpired: r=None
    if r:
        n+=1; last=time.time()
        past.append(r); first=past[max(0,len(past)-26)]   # about a minute ago, not the first: the day breaks slowly, somebody who comes in doesn't
        d=max(diff(r,first),diff(r,prev) if prev else 0); top=max(top,d); prev=r
        if n==2: open(flag+".seen","w").write("1")
        # A light that flickers changes one picture, somebody there changes the next too. A single one is kept for a person's look before any sound is used.
        if d>0.4:
            if doubt: stop(f"{d:.1f} of 100 of the room changed, twice running")
            doubt=True; past.pop(); os.replace(P,flag+f".doubt-{n}.jpg"); print(time.strftime("%T"),f"one picture with {d:.1f} of 100 changed, kept",flush=True); prev=None; continue
        doubt=False
    elif time.time()-last>20: print(time.strftime("%T"),"no picture for 20 s: that time is to be checked in the film",flush=True); last=time.time()
    time.sleep(1)
try: os.remove(P)
except FileNotFoundError: pass
