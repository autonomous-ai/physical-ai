import json,base64,gzip,os,sys,re,collections
exec(open(__import__("os").path.expanduser("~/lamp-kit/x/standing2.py")).read().split("nw=lambda")[0].split("import json",1)[1].join(["import json",""]))
W=lambda b:re.sub(r"[^\w ]","",(b.get("words") or "").lower()).split()
n=collections.Counter()
for d in sys.argv[1:]:
    L={};called=set();P={};T={}
    for at,ms,b in rows(d,"hearing_line"): L.setdefault(b["line"],[]).append((at,b))
    for at,ms,b in rows(d,"call_verdict"):
        if b.get("line") and (b.get("called") or {}).get("open"): called.add(b["line"])
    for at,ms,b in rows(d,"call_pause"): P.setdefault(b.get("line"),[]).append((at,b))
    for at,ms,b in rows(d,"hearing_turn"): T.setdefault(b.get("line"),[]).append((at,b))
    for k in called:
        v=L.get(k) or []; fin=[x for x in v if x[1].get("final")]
        pa=[b["since_us"] for at,b in T.get(k,[]) if b.get("state")=="pausing" and b.get("since_us")]
        if not fin or not pa: continue
        end=next((at for at,b in T[k] if b.get("state")=="ended"),fin[0][0]); since=pa[-1]; st=(end-since)/1e6; g="over 4 s" if st>4 else "2 to 4 s" if st>2 else "under 2 s"
        n[g]+=1; bt=[(at-since)/1e6 for at,b in v if b.get("again")=="better" and at>=since and not b.get("final")]
        n[g,"better in the pause"]+=bool(bt); n[g,"better at all"]+=any(b.get("again")=="better" for _,b in v)
        shown=[b for at,b in v if at<=since+900_000 and W(b)]
        if shown: a,z=W(shown[-1]),W(fin[0][1]); n[g,"same words" if a==z else "begins the same, then more" if z[:len(a)]==a else "other words"]+=1
        else: n[g,"no words at 0.9 s"]+=1
for g in("under 2 s","2 to 4 s","over 4 s"): print(g,n[g],{k[1]:x for k,x in n.items() if isinstance(k,tuple) and k[0]==g})
