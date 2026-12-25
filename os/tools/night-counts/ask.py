# every 5 s one HTTPS question to the relay with no key (its answer's status doesn't matter): a new connection, and one kept open. Prints each miss, the sockets at a miss (no addresses), one line a minute.
import http.client,ssl,subprocess,sys,time
host,end=sys.argv[1],float(sys.argv[2]); lamp=sys.platform!="darwin"; ctx=ssl.create_default_context(); kept=None
got={"new":[],"kept":[]}; m=int(time.time()//60); shot=0; status=set()
def ask(c):
    t=time.time(); c.request("GET","/"); r=c.getresponse(); r.read(); status.add(r.status); return (time.time()-t)*1e3
def new(): return http.client.HTTPSConnection(host,timeout=6,context=ctx)
while time.time()<end:
    t=time.time()
    for k in("new","kept"):
        s=time.time()
        try:
            if k=="new": c=new(); v=ask(c); c.close()
            else:
                if kept is None: kept=new()
                v=ask(kept)
        except Exception as e:
            v=None; print(time.strftime("%H:%M:%S",time.localtime(s)),"MISS",k,type(e).__name__,"after %.1f s"%(time.time()-s),flush=True)
            if k=="kept": kept.close(); kept=None
        if v is not None and v>2500: print(time.strftime("%H:%M:%S",time.localtime(s)),"SLOW",k,"%.0f ms"%v,flush=True)
        if (v is None or v>2500) and lamp and time.time()-shot>10:
            shot=time.time(); o=subprocess.run("sudo -n ss -tnpio '( dport = :443 )'",shell=True,capture_output=True,text=True).stdout.split("\n")
            for a,b in zip(o[1::2],o[2::2]):
                f=a.split(); print("   ",f[0],"unsent",f[2],a.split('"')[1] if '"' in a else "-"," ".join(x for x in b.split() if x.split(":")[0] in("rto","rtt","unacked","retrans","lastsnd","lastrcv","lastack","backoff")),flush=True)
        got[k].append(v)
    if int(time.time()//60)!=m:
        m=int(time.time()//60); print(time.strftime("%H:%M"),"; ".join("%s %d of %d, middle %.0f, most %.0f"%(k,len(g),len(v),sorted(g or [0])[len(g)//2],max(g or [0])) for k,v in got.items() for g in [[x for x in v if x is not None]]),"status",sorted(status),flush=True); got={"new":[],"kept":[]}
    time.sleep(max(0,5-(time.time()-t)))
