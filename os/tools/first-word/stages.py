#!/usr/bin/env python3
"""From the last word a person said to the first sound of the lamp's answer, stage by stage.

    stages.py RECORDING_DIR[,...] LIST.jsonl[,...] [ROWS.json]

RECORDING_DIR holds what `pai-bus record` wrote, one TOPIC.jsonl each: hearing_turn, hearing_line,
call_verdict, mind_decision, voice_state. A LIST is the player's own: one row for each case, `id` and
`said` with `from` and `to` in Unix ms. It prints times and counts, never a word that was said."""
import json,base64,os,sys,bisect,collections
OFF=420  # how far the lamp's clock is ahead of the player's, ms; measure it for yours
def rows(R,t):
    p=os.path.join(R,t+".jsonl")
    if os.path.exists(p):
        for l in open(p):
            try: r=json.loads(l)
            except ValueError: continue
            if r.get("payload_b64"): yield r["header"]["at_unix_ms"],json.loads(base64.b64decode(r["payload_b64"]))
def q(x,p): x=sorted(x); return x[min(len(x)-1,int(p*len(x)))] if x else None
E={};F={};V={};D={};A={};N0={};Y=[];S=[];K={};span=[]
for R in sys.argv[1].split(","):
    ts=[]
    for t,m in rows(R,"hearing_turn"):
        ts.append(t)
        if m["state"]=="ended": E.setdefault(m["line"],t)
        elif m["state"]=="speaking": K.setdefault(m["line"],t)
    for t,m in rows(R,"hearing_line"):
        if m.get("final"): F.setdefault(m["line"],t)
    for t,m in rows(R,"call_verdict"):
        if m.get("settled"): V.setdefault(m["line"],(t,(m.get("called") or {}).get("open"),(m.get("called") or {}).get("why")))
    for t,m in rows(R,"mind_decision"):
        if m.get("cause")=="line" and m.get("said"): D.setdefault(m["cause_id"],t); N0.setdefault(m["cause_id"],m["id"])
    for t,m in rows(R,"robot_outcome"):
        if m.get("who")=="voice" and m.get("what")=="say" and (m["outcome"]=="did" or (m.get("heard") or 0)>0): A.setdefault(m["cause"],[]).append(t-(m.get("took_ms") or 0))
    was=None
    for t,m in rows(R,"voice_state"):
        if m["state"]=="speaking" and was!="speaking": S.append(t)
        was=m["state"]
    span.append((min(ts),max(ts)))
S.sort(); lost=[]; out=[]; skip=collections.Counter()
for L in sys.argv[2].split(","):
    for l in open(L):
        c=json.loads(l)
        for i,s in enumerate(c["said"]):
            e=s["to"]+OFF; a=s["from"]+OFF; z=c["said"][i+1]["from"]+OFF if i+1<len(c["said"]) else e+25000
            if not any(x<=a and e<=y for x,y in span): skip["not recorded"]+=1; continue
            own=[k for k,t in E.items() if a+300<=t<=min(z,e+9000) and V.get(k,(0,0))[1]]
            if not own: skip["no line taken for the lamp"]+=1; continue
            k=max(own,key=lambda k:E[k]); t=E[k]; d=D.get(k); i0=bisect.bisect_left(S,max(e-200,t-200)); sp=S[i0] if i0<len(S) and S[i0]<z+3000 else None
            if t<e-300: skip["line ended before the last word"]+=1; continue
            if not d: skip["no word of an answer"]+=1; continue
            if N0[k] not in A: skip["answer ready, never heard"]+=1; lost.append(c["id"]); continue
            if not sp: skip["no sound found"]+=1; continue
            out.append((os.path.basename(os.path.dirname(L)),c["id"],t-e,max(F.get(k,t),V[k][0])-t,d-max(F.get(k,t),V[k][0]),sp-d,sp-e,V[k][2]))
N=["last word -> line over","line over -> words and yes","-> the talk has its answer","-> first sound","ALL"]
for n,i in zip(N,range(2,7)):
    x=[o[i] for o in out]; print(f"{n:30} middle {q(x,.5):5} 25: {q(x,.25):5} 75: {q(x,.75):5} 90: {q(x,.9):5}")
print(len(out),"calls; within 4 s",sum(o[6]<=4000 for o in out),"| left out",dict(skip))
print("answer ready, never heard:",lost)
print("slowest:",[(o[1],o[2:7],o[7]) for o in sorted(out,key=lambda o:-o[6])[:10]])
if len(sys.argv)>3: json.dump(out,open(sys.argv[3],"w"))
