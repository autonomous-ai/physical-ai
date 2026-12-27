import json,base64,csv,os
D=os.path.expanduser("~/lamp-sessions/sound-1227-21/"); OFF=450  # the lamp's clock is ahead of the Mac's
def rows(p):
    for l in open(p):
        try: m=json.loads(l); yield m["header"],json.loads(base64.b64decode(m["payload_b64"]))
        except Exception: pass
res={}
for name,rec in (("n80loud","l1/pipe21-n80loud"),("n35loud2","l2/pipe21-n35loud2"),("n80soft","l1/pipe21-n80soft"),("n35soft","l1/pipe21-n35soft")):
    P=D+rec+"/"; d=None; own=[]
    for h,b in rows(P+"speaker_played.jsonl"):
        d=h["at_unix_ms"]-h["at_us"]/1000
        if (b.get("level") or 0)>0.02 and b.get("end_us"): own.append((b["start_us"]/1000+d,b["end_us"]/1000+d))
    own.sort(); so=[]
    for a,z in own:
        if so and a<=so[-1][1]+300: so[-1][1]=max(z,so[-1][1])
        else: so.append([a,z])
    H={}
    for h,b in rows(P+"name_heard.jsonl"):
        k=b.get("hearing"); t=(k/1000+d) if k else h["at_unix_ms"]; H.setdefault(k,[t,0]); H[k][1]=max(H[k][1],b.get("score") or 0)
    V=[b.get("volume") for h,b in rows(P+"speaker_volume.jsonl")]
    calls=list(csv.DictReader(open(D+f"play-{name}.csv"))); got=[]; used=set()
    for c in calls:
        a,z=int(c["from_ms"])+OFF,int(c["to_ms"])+OFF; over=sum(max(0,min(z,q)-max(a,p)) for p,q in so)/(z-a)
        best=0
        for k,(t,s) in H.items():
            if a-200<=t<=z+2500: best=max(best,s); used.add(k)
        got.append((over>=0.3,best,round(over,2)))
    a0=min(int(c["from_ms"]) for c in calls)+OFF; z0=max(int(c["to_ms"]) for c in calls)+OFF+2500
    mins=sum(q-p for p,q in so)/60000
    false=[round(s,2) for k,(t,s) in H.items() if k not in used and s>=.5 and any(p<=t<=q+300 for p,q in so)]
    n=sum(o for o,_,_ in got); res[name]=got
    print(name,"volume",sorted(set(V)),"| over its voice",n,"of",len(got),"| heard",sum(o and s>=.5 for o,s,_ in got),"| .8",sum(o and s>=.8 for o,s,_ in got),"| sure",sum(o and s>=.85 for o,s,_ in got),"| false",false,"in",round(mins,1),"min of voice")
    print("   ",[round(s,2) for o,s,_ in got],[x for _,_,x in got if x<.9])
for a,b in(("n80loud","n35loud2"),("n80soft","n35soft")):
    x=[(p[1]>=.5,q[1]>=.5) for p,q in zip(res[a],res[b]) if p[0] and q[0]]; print(a,b,"pairs",len(x),"only at 80",sum(p and not q for p,q in x),"only at 35",sum(q and not p for p,q in x))
