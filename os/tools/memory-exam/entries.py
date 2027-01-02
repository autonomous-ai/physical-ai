"""Every entry of the lamp's list of what happened, once, as last told, with its wall time. entries.py EXAMFOLDER OUT; prints counts and field names alone."""
import collections, gzip, json, sys
F=sys.argv[1].rstrip("/")+"/"; parts=json.load(gzip.open(F+"parts.json.gz","rt")); cache={}
def open_(v):
    if isinstance(v,dict) and set(v)=={"part"}:
        k=v["part"]
        if k not in cache:
            t=parts.get(k)
            try: cache[k]=json.loads(t) if isinstance(t,str) else t
            except ValueError: cache[k]=None
        return cache[k]
    return v
E={}; n=0; C=collections.Counter(); S=collections.defaultdict(collections.Counter)
def paths(v,p=""):
    if isinstance(v,dict):
        for k,x in v.items(): yield from paths(x,p+"."+k)
    elif isinstance(v,list): 
        yield p+"[]"
        for x in v[:2]: yield from paths(x,p+"[]")
    else: yield p+":"+type(v).__name__[0]
for line in gzip.open(F+"log.jsonl.gz","rt"):
    r=json.loads(line)
    if r["what"]!="facts": continue
    off=r["at_ms"]-r["at_us"]/1000
    W=open_((r.get("words") or {}).get("world")) or {}
    hp=open_(W.get("happened")) or {}
    for e in (open_(hp.get("entries")) or []) if isinstance(hp,dict) else []:
        e=open_(e)
        if not isinstance(e,dict) or "kind" not in e: continue
        at=e.get("since_us") or e["at_us"]; key=(e["kind"],round((off+at/1000)/1000),e.get("ref"),e.get("n"))
        C["told"]+=1
        E[key]={"at":round(off+at/1000),"end":round(off+e["at_us"]/1000),"row":r["id"],"e":e}
K=collections.Counter(k[0] for k in E)
with open(sys.argv[2],"w") as out:
    for x in sorted(E.values(),key=lambda x:x["at"]):
        out.write(json.dumps(x,ensure_ascii=False)+"\n")
        for p in set(paths(x["e"])): S[x["e"]["kind"]][p]+=1
print(C,len(E),K.most_common())
for k in S: print("##",k,K[k],dict(S[k].most_common(26)))
