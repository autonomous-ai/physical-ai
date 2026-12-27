# For each line of 1.5 s or more, not over the lamp's voice: when did an answer about its voice come, against when the line was told?
import json,base64,sys,collections
D=[];L={};own=[]
for l in open(sys.argv[1]):
    m=json.loads(l)
    if "header" not in m: continue
    h=m["header"]; t=h["topic"]; b=json.loads(base64.b64decode(m["payload_b64"]))
    if t=="speaker/played" and b.get("to",0)>b.get("from",0): own.append((b["start_us"],b["end_us"]))
    elif t=="voices/whose/done": D.append([h["at_us"],b["reply_bytes"]>88,b["status"],b["elapsed_us"]/1000,None])
    elif t=="hearing/line" and b.get("final") and b.get("again") in(None,"coming"): L.setdefault(b["line"],(h["at_us"],b))
print("answers:",collections.Counter((s,"a number" if v else "none") for _,v,s,_,_ in D))
rows=sorted((b["start_us"],at,k,b) for k,(at,b) in L.items())
for d in D:  # the newest line begun at least 1.4 s before the answer
    c=[r for r in rows if r[0]+1_400_000<=d[0]<=r[1]+4_000_000]
    if c: d[4]=max(c)[2]
n=collections.Counter(); late=[]; lens=collections.defaultdict(list)
for a,at,k,b in rows:
    s=b.get("sound") or {}; ms=s.get("for_ms",0); z=a+ms*1000
    if ms<1500 or any(p<z and q>a for p,q in own): continue
    mine=[d for d in D if d[4]==k]; has="voice" in s
    if has: c="has a number"
    elif not mine: c="never asked, or nobody answered"
    elif any(d[1] and d[0]<=at for d in mine): c="a number came before the line was told"
    elif any(d[1] for d in mine): c="a number came after the line was told"; late.append(min(round((d[0]-at)/1000) for d in mine if d[1]))
    else: c="answered: can't be told"
    n[c]+=1; lens[c].append(ms)
for c,x in n.most_common(): v=sorted(lens[c]); print(f"{c}: {x}; length ms least {v[0]}, middle {v[len(v)//2]}, most {v[-1]}; under 1800: {sum(q<1800 for q in v)}")
print("late by ms:",sorted(late)); print("answers tied to no line:",sum(d[4] is None for d in D))
# the first answer of each line, by how long after its beginning it came: was enough speech in what was judged?
for c0 in("has a number","can't be told"):
    v=[]
    for a,at,k,b in rows:
        s=b.get("sound") or {}; ms=s.get("for_ms",0); z=a+ms*1000
        if ms<1500 or any(p<z and q>a for p,q in own): continue
        mine=sorted(d for d in D if d[4]==k)
        if mine and ("voice" in s)==(c0=="has a number"): v.append((ms,len(mine),round((mine[0][0]-a)/1000-mine[0][3]),s.get("level") or s.get("loud"),len((b.get("words") or "").split()),s.get("person_sure") or b.get("person_sure")))
    print(c0,"| (length ms, answers, asked after ms, level, words, sure)"); print("  ",v[:30])
print("what a line's sound carries:",sorted({q for *_,b in rows for q in (b.get("sound") or {})}))
