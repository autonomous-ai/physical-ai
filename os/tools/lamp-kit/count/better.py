"""better.py RUN... : lines read twice (hearing/line again=coming, then better/none/not_read) held against the words that were played (cases.jsonl). Word errors alone."""
import sys,re,runpy,collections
sys.argv=[sys.argv[0]]+sys.argv[1:]
X=__import__("os").path.expanduser("~/lamp-kit/x/")
import importlib.util
def load(n):
    s=importlib.util.spec_from_file_location(n,X+n+".py"); m=importlib.util.module_from_spec(s); a=sys.argv; sys.argv=["x"]
    try: s.loader.exec_module(m)
    except SystemExit: pass
    sys.argv=a; return m
L=load("loudness")
import json,os
T=collections.Counter(); W=[0,0,0]; late=[]
for run in sys.argv[1:]:
    f=next((p for p in(run+"/bus.jsonl",run+"/bus.jsonl.gz") if os.path.exists(p)),None)
    if not f or not (os.path.exists(run+"/cases.jsonl") or os.path.exists(run+"/cases.jsonl.gz")): continue
    lines={}
    import gzip
    for t in (gzip.open(f,"rt") if f.endswith("gz") else open(f)):
        if '"hearing/line"' not in t[:90]: continue
        e=json.loads(t); b=e["b"]
        if not b.get("final"): continue
        o=lines.setdefault(b["line"],{})
        if b.get("again")=="coming": o["a"]=(e["at"],b.get("words"))
        elif b.get("again") in("better","none","not_read") and "a" in o: o.setdefault("b",(e["at"],b.get("words"),b["again"]))
    said=[s for c in map(json.loads,L.opened(run+"/cases.jsonl")) for s in c.get("said") or []]
    for o in lines.values():
        if "b" not in o: continue
        n=[s for s in said if s["from"]-500<=o["a"][0] and o["a"][0]<=s["to"]+4000]
        if not n: T["no played line near"]+=1; continue
        s=min(n,key=lambda s:abs(o["a"][0]-s["to"])); w=L.words(s["words"]); st=lambda x:[y for y in L.words(x) ]
        def err(x):
            x=st(x); cut=lambda v:v[v.index("lamp")+1:] if "lamp" in v[:3] else v
            return L.wrong(cut(w),cut(x))
        a,b=err(o["a"][1]),err(o["b"][1]); W[0]+=len(w); W[1]+=a; W[2]+=b
        T["second better" if b<a else "second worse" if b>a else "the same, both right" if a==0 else "the same, both wrong"]+=1; late.append(o["b"][0]-o["a"][0])
print(dict(T),"words",W[0],"wrong in the first",W[1],"in the second",W[2])
