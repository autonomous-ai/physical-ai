#!/usr/bin/env python3
"""Lines of others behind a call, in our own played lists: what the judge had been told of their voice when it decided. No model; prints
numbers, never words.   python3 -I voices_in.py RUN..."""
import collections,gzip,json,re,sys
C=collections.Counter()
for run in sys.argv[1:]:
    cases=[json.loads(l) for l in gzip.open(run+"/cases.jsonl.gz","rt")]
    said=[dict(s,case=c["id"],i=i,first=next((j for j,x in enumerate(c["said"]) if re.search(r"\blamp\b",x["words"],re.I)),None),callv=next((x["voice"] for x in c["said"] if re.search(r"\blamp\b",x["words"],re.I)),None)) for c in cases for i,s in enumerate(c.get("said") or [])]
    ver,lines={},{}
    for l in gzip.open(run+"/bus.jsonl.gz","rt"):
        if '"call/verdict"' in l[:60] or '"hearing/line"' in l[:60]:
            m=json.loads(l);b=m["b"]
            if m["t"]=="call/verdict" and b.get("line"): ver.setdefault(b["line"],[]).append((m["at"],b))
            elif m["t"]=="hearing/line" and b.get("start_us"):
                h=(b.get("sound") or {}).get("voice"); o=lines.setdefault(b["line"],dict(start_us=b["start_us"],voices=[],final=None))
                if h: o["voices"].append((m["at"],h))
                if b.get("final") and o["final"] is None: o["final"]=m["at"]
    offs=sorted(at-b["at_us"]/1000 for v in ver.values() for at,b in v if b.get("at_us")); off=offs[len(offs)//2]
    got=[]
    for x,b in lines.items():
        v=ver.get(x,[]); e=[y[1]["ended_us"] for y in v if y[1].get("ended_us")]
        if not e: continue
        s,e=b["start_us"]/1000+off,e[-1]/1000+off
        ov=[(min(e,p["to"])-max(s,p["from"]),p) for p in said]; ov=[(o,p) for o,p in ov if o>400]
        if not ov: continue
        why=[y[1].get("called",{}).get("why") for y in v if y[1].get("called",{}).get("open")]
        sett=next((at for at,y in v if y.get("settled")),v[-1][0]); had=[h for at,h in b["voices"] if at<=sett]; late=[h for at,h in b["voices"] if at>sett]
        b=dict(sound=dict(voice=had[-1] if had else None),late=bool(late and not had),ms=e-s)
        got.append((s,max(ov,key=lambda o:o[0])[1],[p for _,p in ov],why[-1] if why else None,(b.get("sound") or {}).get("voice"),b["late"],b["ms"]))
    got.sort(key=lambda g:g[0])
    for n,(s,p,ps,why,voice,late,ms) in enumerate(got):
        if p["first"] is None or p["i"]<=p["first"] or any(q["i"]==q["first"] for q in ps): continue
        call=next((g for g in reversed(got[:n]) if g[1]["case"]==p["case"] and any(q["i"]==q["first"] for q in g[2])),None)
        cv=call and call[4]
        rel=("no voice yet, it came after the verdict" if late else "no voice, under 1.5 s" if ms<1500 else "no voice, longer") if not voice else "caller has no voice" if not cv else "told: the caller's voice" if voice==cv else "told: another voice"
        C[("TAKEN by the judge" if why=="for_me" else "let go" if not why else "other", rel, "really the caller" if p["voice"]==p["callv"] else "really another", "-")]+=1
for k,n in sorted(C.items()): print(n,k)
