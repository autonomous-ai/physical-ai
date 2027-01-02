"""A lean private copy for working: without what the models were asked, and of the world only its `happened` and `people`."""
import gzip, json, sys
F=sys.argv[1].rstrip("/")+"/"
out=gzip.open(sys.argv[2],"wt",compresslevel=1)
for n,line in enumerate(gzip.open(F+"log.jsonl.gz","rt")):
    r=json.loads(line); by,w=r["by"],r["what"]; W=r.get("words") or {}
    if by=="stream" and w in("asked","facts") or w=="light": continue
    if by=="talker" and w=="asked":
        m=W.get("messages") or []; W={"last":m[-1] if m else None,"n":len(m)}
    if by=="talker" and w=="facts":
        x=W.get("world") or {}; W={"world":{k:x.get(k) for k in("happened","people","here","hearing","owner") if k in x}}
    r["words"]=W; r["n"]=n; out.write(json.dumps(r,ensure_ascii=False)+"\n")
out.close()
