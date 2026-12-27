import json,base64,gzip,os,time
R=os.path.expanduser("~/lamp-sessions/7v1-a3a77b0dc8/"); T=lambda s:time.mktime(time.strptime("2026-12-27 "+s,"%Y-%m-%d %H:%M:%S"))*1000
W=[("loud-1643","16:53:20",8.5),("loud-1643","16:56:29",17.6),("loud-1730","17:38:34",34.3),("loud-1730","17:40:16",11.4),("loud-1730","17:49:18",8.3),("loud-1730","18:08:17",13.7)]
def rows(r,t):
    for e in("",".gz"):
        p=R+r+"/"+t+".jsonl"+e
        if os.path.exists(p):
            for l in (gzip.open if e else open)(p,"rt"):
                try: m=json.loads(l); yield m["header"]["at_unix_ms"],json.loads(base64.b64decode(m["payload_b64"]))
                except Exception: pass
C={}
print("| silent | s | a line open, s | paused in it, s | lines | not finished | finished | words at the end | sure of a person |")
for r,s,d in W:
    a,z=T(s),T(s)+d*1000
    for t in("hearing_turn","hearing_line","call_pause","call_verdict"):
        if (r,t) not in C: C[r,t]=sorted(rows(r,t),key=lambda x:x[0])
    st=None; prev=a; op=pa=0
    for u,b in C[r,"hearing_turn"]:
        if u>z: break
        if u>=a:
            if st in("speaking","pausing","resumed"): op+=u-prev
            if st=="pausing": pa+=u-prev
            prev=u
        st=b.get("state")
    if st in("speaking","pausing","resumed"): op+=z-prev; pa+=(z-prev)*(st=="pausing")
    L={b["line"] for u,b in C[r,"hearing_line"] if a-300<=u<=z}; no=sum(b.get("finished")=="no" for u,b in C[r,"call_pause"] if a<=u<=z); yes=sum(b.get("finished")=="yes" for u,b in C[r,"call_pause"] if a<=u<=z)
    fin=[]; sure=[]; called=[]
    for l in sorted(L):
        f=[b for u,b in C[r,"hearing_line"] if b["line"]==l and b.get("final")]; fin.append(len((f[0].get("words") or "").split()) if f else None)
        sure.append(max([b.get("person_sure") or 0 for u,b in C[r,"hearing_line"] if b["line"]==l]+[0])); called.append(any(b.get("called",{}).get("open") for u,b in C[r,"call_verdict"] if b.get("line")==l))
    print(s,d,round(op/1000,1),round(pa/1000,1),len(L),no,yes,fin,sure,called)
