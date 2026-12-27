"""ends.py REC... : how the talk's answers end (Reviewer 4, 8101891588, 8101910662). Counts and times alone, no words."""
import json,sys,base64,collections
q=lambda x,p:round(sorted(x)[min(len(x)-1,int(p*len(x)))]) if x else None
def rows(R,n):
    try: f=open(f"{R}/{n}.jsonl")
    except FileNotFoundError: return
    for l in f:
        r=json.loads(l)
        if "payload_b64" in r:
            try: yield r["header"]["at_us"],json.loads(base64.b64decode(r["payload_b64"]))
            except ValueError: pass
ns=lambda s:len("".join(s.split()))
for R in sys.argv[1:]:
    S=collections.defaultdict(dict); P=collections.defaultdict(list); E={}; O={}; L={}; empty=0
    for t,m in rows(R,"voice_saying"):
        if m["of"].startswith("d-"):
            S[m["of"]][m["at"]]=m["words"]
            if not m["words"].strip(): empty+=1
    for t,m in rows(R,"speaker_played"):
        if m["of"].startswith("d-") and m["to"]>m["from"]: P[m["of"]].append((m["start_us"],m["end_us"]))
    for t,m in rows(R,"act_progress"):
        if m.get("kind")=="speech" and m["id"].startswith("d-") and m["status"] in("done","stopped"): E[m["id"]]=(t,m)
    for t,m in rows(R,"mind_decision"):
        if m.get("over"): O[m["id"]]=(t,m["over"],bool(m.get("acts")))
    G=collections.defaultdict(lambda:collections.defaultdict(list)); cut=allheard=0; signs=collections.Counter()
    for k,(t,m) in E.items():
        w=S.get(k)
        if not w or k not in P: continue
        txt="".join(w[a] for a in sorted(w)); fr=sorted(P[k]); end=fr[-1][1]
        if m["status"]=="stopped":
            cut+=1
            import time as _t; print('CUT',_t.strftime('%H:%M:%S',_t.localtime(1798255778.617+t/1e6)),m.get('why'),m.get('by'))
            if m.get("heard",0)>=ns(txt): allheard+=1
            continue
        s=txt.rstrip()[-1:]; sign="with . ! ?" if s in ".!?" or txt.rstrip()[-2:-1] in ".!?" and s in "\"')" else "another end"
        g=[(b[0]-a[1])/1e3 for a,b in zip(fr,fr[1:]) if b[0]-a[1]>150_000]
        d=G[sign]; d["n"].append(1); d["told done after last sound"].append((t-end)/1e3)
        if g: d["a silence inside"].append(max(g))
        a=k.rsplit("-s",1)[0]
        if a in O and O[a][1]=="whole": d["mind calls it over after last sound"].append((O[a][0]-end)/1e3)
    print("##","/".join(R.rstrip("/").split("/")[-2:]),"said whole",sum(len(d["n"]) for d in G.values()),"| told as cut",cut,"of these all their words heard",allheard,"| pieces with no word",empty)
    for s,d in G.items():
        print("  ",s,len(d["n"]),"|"," | ".join(f"{k}: n {len(v)} mid {q(v,.5)} p90 {q(v,.9)} max {q(v,.9999)}" for k,v in d.items() if k!="n"))
