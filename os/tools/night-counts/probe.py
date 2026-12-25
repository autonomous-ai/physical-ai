# every 3 s: does the router answer, does the internet, does the relay take a connection? Prints each miss, and one line a minute.
import socket,subprocess,sys,time,threading
gw,host,end=sys.argv[1],sys.argv[2],float(sys.argv[3]); mac=sys.platform=="darwin"
def ping(ip):
    r=subprocess.run(["ping","-c","1"]+(["-t","2"] if mac else ["-W","2"])+[ip],capture_output=True,text=True)
    i=r.stdout.find("time="); return float(r.stdout[i+5:].split()[0]) if r.returncode==0 and i>0 else None
def tcp(h):
    t=time.time()
    try: socket.create_connection((h,443),2.5).close(); return (time.time()-t)*1e3
    except OSError: return None
W={"router":lambda:ping(gw),"internet":lambda:ping("1.1.1.1"),"relay":lambda:tcp(host)}
got={k:[] for k in W}; m=int(time.time()//60)
while time.time()<end:
    t=time.time(); out={}
    T=[threading.Thread(target=lambda k=k:out.__setitem__(k,W[k]())) for k in W]; [x.start() for x in T]; [x.join() for x in T]
    for k,v in out.items(): got[k].append(v)
    bad=[k+("" if v is None else " %d ms"%v) for k,v in out.items() if v is None or v>800]
    if bad: print(time.strftime("%H:%M:%S",time.localtime(t)),"MISS",", ".join(bad),flush=True)
    if int(time.time()//60)!=m:
        m=int(time.time()//60); print(time.strftime("%H:%M"),"; ".join("%s %d of %d, middle %.0f, most %.0f"%(k,len([x for x in v if x is not None]),len(v),sorted([x for x in v if x is not None] or [0])[len([x for x in v if x is not None])//2],max([x for x in v if x is not None] or [0])) for k,v in got.items()),flush=True); got={k:[] for k in W}
    time.sleep(max(0,3-(time.time()-t)))
