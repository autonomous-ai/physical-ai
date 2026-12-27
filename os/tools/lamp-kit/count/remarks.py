# remarks.py REC : how an unasked remark of the lamp fares: begun while somebody's line was open? what cut it, and did the rest come afterwards? Counts and times, no words.
import sys,os,json,base64,gzip,time,collections
R=sys.argv[1].rstrip("/")
def rd(n):
    p=f"{R}/{n}.jsonl"; o=open if os.path.exists(p) else gzip.open; p=p if o is open else p+".gz"
    if not os.path.exists(p): return
    for l in o(p,"rt"):
        if "payload_b64" not in l: continue
        m=json.loads(l); yield m["header"]["at_us"],m["header"]["at_unix_ms"],json.loads(base64.b64decode(m["payload_b64"]))
rem={}
for a,u,j in rd("mind_decision"):
    if j.get("cause") not in("line",None):
        for s in j.get("says") or [j["id"]+"-s1"]: rem.setdefault(s,j["cause"])
        rem.setdefault(j["id"]+"-s1",j["cause"])
P=collections.defaultdict(list)
for a,u,j in rd("speaker_played"):
    if j["to"]>j["from"]: P[j["of"]].append((j["start_us"],j["end_us"],u,j["from"]))
L={}
for a,u,j in rd("hearing_line"):
    l=L.setdefault(j["line"],[None,None,0]); 
    if l[0] is None: l[0]=j.get("start_us") or a
    if j.get("final"): l[1]=a
    if isinstance(j.get("words"),str): l[2]=len(j["words"].split())
T=collections.Counter(); rows=[]
for of,c in rem.items():
    v=sorted(P.get(of,[]))
    if not v: T["not sounded"]+=1; continue
    T["sounded"]+=1; T["cause "+c]+=1; b=v[0][0]
    o=[l for l in L.values() if l[0] and l[1] and l[0]<b<l[1] and l[2]>0]
    g=[(y[0]-x[1])/1e6 for x,y in zip(v,v[1:]) if y[0]-x[1]>300000]
    if o: T["begun while a line with words was open"]+=1
    if g: T["broken off and went on"]+=1
    if o or g: rows.append((time.strftime("%T",time.localtime(v[0][2]/1000)),c,"in somebody's line, since %.1f s"%((b-o[0][0])/1e6) if o else "-","silences "+str([round(x,1) for x in g])))
print(dict(T)); [print(*r) for r in rows]
