# lines that stood over 4 s since their last pause although called, with more words at the end than at that pause: reading by reading, counts only
import json,base64,gzip,os,glob,time,sys
def rows(d,t):
    for e in("",".gz"):
        p=d+"/"+t+".jsonl"+e
        if os.path.exists(p):
            for l in (gzip.open if e else open)(p,"rt",errors="replace"):
                try: m=json.loads(l); yield m["header"]["at_us"],m["header"]["at_unix_ms"],json.loads(base64.b64decode(m["payload_b64"]))
                except Exception: pass
nw=lambda b:len((b.get("words") or "").split()); c=lambda ms:time.strftime("%H:%M:%S",time.localtime(ms/1000))
keys=set(); tot=0
for d in sys.argv[1:]:
    L={}; called={}; P={}; T={}
    for at,ms,b in rows(d,"hearing_line"): L.setdefault(b["line"],[]).append((at,ms,b)); keys|=set(b)
    for at,ms,b in rows(d,"call_verdict"):
        if b.get("line") and (b.get("called") or {}).get("open"): called.setdefault(b["line"],at)
    for at,ms,b in rows(d,"call_pause"): P.setdefault(b.get("line"),[]).append((at,b))
    for at,ms,b in rows(d,"hearing_turn"): T.setdefault(b.get("line"),[]).append((at,b))
    for k,v in L.items():
        if k not in called: continue
        fin=[x for x in v if x[2].get("final")]
        if not fin or k not in T: continue
        end=next((at for at,b in T[k] if b.get("state")=="ended"),fin[0][0])
        pa=[b["since_us"] for at,b in T[k] if b.get("state")=="pausing" and b.get("since_us")]
        if not pa: continue
        since=pa[-1]; stood=(end-since)/1e6; tot+=1
        if stood<=4: continue
        first=next((x for x in v if x[0]>=since and nw(x[2])),None); before=[x for x in v if x[0]<=since+900_000 and nw(x[2])]
        w0=nw(before[-1][2]) if before else 0; w1=nw(fin[0][2])
        no=[(at-since)/1e6 for at,b in P.get(k,[]) if at>=since and b.get("finished")=="no"]; yes=[(at-since)/1e6 for at,b in P.get(k,[]) if at>=since and b.get("finished")=="yes"]
        print(f"\n{d.split('/')[-1]} {c(fin[0][1])} stood {stood:.1f} s, words 0.9 s after the pause began {w0}, at the end {w1}; 'no' {len(no)}, 'yes' at {[round(y,1) for y in yes]}")
        last=None
        for at,ms,b in v:
            if at<since-200_000: continue
            x=(nw(b),b.get("final"),(b.get("sound") or {}).get("heard_by"),b.get("again"),b.get("whole"),b.get("until_us") and round((b["until_us"]-since)/1e6,1))
            if x!=last: print(f"   {(at-since)/1e6:6.2f} s: {x[0]} words final {x[1]} by {x[2]} again {x[3]} whole {x[4]} until {x[5]}"); last=x
print("\ncalled lines",tot,"| fields:",sorted(keys))
