"""Every heard line by its id, out of all facts: its words, and whose it was by the lamp's own view. Private file; prints counts."""
import gzip, json, collections, sys
F=sys.argv[1].rstrip("/")+"/"
parts=json.load(gzip.open(F+"parts.json.gz","rt"))
print("parts",len(parts),type(parts).__name__)
get=(lambda k: parts.get(k)) if isinstance(parts,dict) else (lambda k,P={p["is"]:p["text"] for p in parts}: P.get(k))
def open_(v):
    if isinstance(v,dict) and set(v)=={"part"}:
        t=get(v["part"])
        if isinstance(t,dict): t=t.get("text",t)
        try: return json.loads(t) if isinstance(t,str) else t
        except ValueError: return t
    return v
H={}; C=collections.Counter(); K=collections.Counter(); who={}
for line in gzip.open(F+"log.jsonl.gz","rt"):
    r=json.loads(line)
    if r["what"]!="facts": continue
    W=open_((r.get("words") or {}).get("world")) or {}
    hp=open_(W.get("happened")) or {}
    if not isinstance(hp,dict): C["odd happened"]+=1; continue
    E=open_(hp.get("entries")) or []
    for e in E:
        e=open_(e)
        if not isinstance(e,dict): C["odd entry"]+=1; continue
        C["entry "+str(e.get("kind"))]+=1
        if e.get("kind")!="heard" or not e.get("ref"): continue
        h=e["heard"]; old=H.setdefault(e["ref"],{"at_us":e["at_us"]})
        if h.get("words"): old["words"]=h["words"]
        for k in("who","face","called"):
            if h.get(k) is not None: old[k]=h[k]
        for k in ("face","said_to","to_the_lamp"):
            if e.get(k) is not None: old["e_"+k]=e[k]
    P=open_(W.get("people")) or []
    for p in P if isinstance(P,list) else []:
        p=open_(p)
        if isinstance(p,dict): K[(type(p.get("known")).__name__, tuple(sorted(p["known"])) if isinstance(p.get("known"),dict) else "", type(p.get("ids")).__name__, tuple(sorted(p["ids"])) if isinstance(p.get("ids"),dict) else "")]+=1
json.dump(H,open(sys.argv[2],"w"),ensure_ascii=False)
print(len(H),"lines,",sum("words" in h for h in H.values()),"with words,",sum("who" in h for h in H.values()),"with who"); print(C.most_common(20)); print(K.most_common(8))
