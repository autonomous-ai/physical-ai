# parted.py REC... : a call by name parts one open line into several (contract: "theirs"). Did the lamp's old answer go on while the called part was still open? Counts and times.
import sys,os,json,base64,gzip,time
def rd(R,n):
    p=f"{R}/{n}.jsonl"; o=open if os.path.exists(p) else gzip.open; p=p if o is open else p+".gz"
    if not os.path.exists(p): return
    for l in o(p,"rt"):
        if "payload_b64" in l:
            m=json.loads(l); yield m["header"]["at_us"],m["header"]["at_unix_ms"],json.loads(base64.b64decode(m["payload_b64"]))
N=G=0
for R in sys.argv[1:]:
    parts=[(a,u) for a,u,j in rd(R,"call_pause") if j.get("theirs")]
    if not parts: print(os.path.basename(R),"none parted"); continue
    P=sorted((j["start_us"],j["end_us"],j["of"]) for a,u,j in rd(R,"speaker_played") if j["to"]>j["from"])
    V=[(a,j) for a,u,j in rd(R,"call_verdict") if j.get("settled")]
    for a,u in parts:
        N+=1; v=[x for x in V if a<=x[0]<=a+15e6 and (x[1].get("called") or {}).get("open")]
        end=v[0][0] if v else None
        before={o for s,e,o in P if a-30e6<=e<=a}
        on=[(s,e) for s,e,o in P if o in before and a<=s<=(end or a)] if end else []
        s=sum(e-s for s,e in on)/1e6; G+=s>0.1
        print(os.path.basename(R),time.strftime("%T",time.localtime(u/1000)),"called part settled after",round((end-a)/1e6,1) if end else "none taken","s; the old answer sounded",round(s,1),"s of it")
print("parted",N,"old answer went on",G)
