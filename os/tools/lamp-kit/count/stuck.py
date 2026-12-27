"""stuck.py REC... : how long voice/state stays "speaking" after the last sound given to the speaker, over 3 s. Times alone."""
import json,sys,base64,gzip,os,time
B=1798255778616.9
def rows(R,n):
    p=R+"/"+n+".jsonl"; o=open
    if not os.path.exists(p): p+=".gz"; o=gzip.open
    if not os.path.exists(p): return
    for l in o(p,"rt"):
        r=json.loads(l)
        if "payload_b64" in r:
            h=r.get("header") or r
            yield h["at_us"]/1000, json.loads(base64.b64decode(r["payload_b64"]))
for R in sys.argv[1:]:
    R=R.rstrip("/"); S=[(t,b.get("state")) for t,b in rows(R,"voice_state")]
    if not S: continue
    P=sorted(b["end_us"]/1000 for t,b in rows(R,"speaker_played") if b.get("end_us") and b.get("to",0)>b.get("from",0))
    sp=[];cur=None
    for t,s in S:
        if s=="speaking" and cur is None: cur=t
        if s!="speaking" and cur is not None: sp.append((cur,t)); cur=None
    bad=[]
    for a,z in sp:
        x=[p for p in P if a-500<=p<=z+50]; last=max(x) if x else a
        if z-last>3000: bad.append((time.strftime("%H:%M:%S",time.localtime((B+last)/1000)),round((z-last)/1000,1)))
    print("/".join(R.split("/")[-2:]),"times speaking",len(sp),"| silent over 3 s at its end",len(bad),bad[:8])
