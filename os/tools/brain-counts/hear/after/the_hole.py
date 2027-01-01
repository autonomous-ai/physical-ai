#!/usr/bin/env python3
"""The holes in a day's answers to people, taken apart: from the other voice's beginning to silence, to the word of who it is for, to the first sound again. Numbers and marks alone.
    the_hole.py DAY_FOLDER OURS.json [-v]"""
import bisect, collections, json, os, statistics as st, sys, glob
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from who_was_it_for import rows
F=sys.argv[1]; OURS=json.load(open(sys.argv[2])); v="-v" in sys.argv
def R(t):
    f=glob.glob(f"{F}/{t}.jsonl")+glob.glob(f"{F}/{t}.jsonl.gz")
    return rows(f[0]) if f else []
bits={}
for h,b in R("speaker_played"):
    if (b.get("level") or 0)>.001 and b.get("of"):
        t=h["at_us"]/1e6; q=bits.setdefault(b["of"],[])
        if q and t-q[-1][1]<.7: q[-1][1]=t
        else: q.append([t,t])
holes=[]
for h,b in R("voice_line"):
    q=bits.get(b.get("ask"))
    if b.get("source")=="reply" and b.get("answers") and q and len(q)>1 and not b.get("cut") and OURS.get(b.get("answers"),"nobody")=="nobody":
        holes+=[(p[1],r[0],b["answers"],b["ask"]) for p,r in zip(q,q[1:])]
E=[]
for t in ("hearing_turn","call_verdict","voice_state","hearing_line","stop_heard","stop_settled","call_open","call_pause","name_heard","voice_now"):
    for h,b in R(t): E.append((h["at_us"]/1e6,t,b))
E.sort(key=lambda x:x[0]); EE=[x[0] for x in E]; out=[]
for x,y,own,ask in sorted(holes):
    W=E[bisect.bisect(EE,x-1.5):bisect.bisect(EE,y+.4)]; ev=[]; last={}
    for t,n,b in W:
        k={"hearing_turn":lambda:b.get("state"),"call_verdict":lambda:"open" if (b.get("called") or {}).get("open") else f"no{'*' if b.get('settled') else ''}:{(b.get('called') or b).get('why') or b.get('to') or ''}"[:26],"voice_state":lambda:b.get("state"),"hearing_line":lambda:f"{len((b.get('words') or '').split())}w{'!' if b.get('final') else ''}"}.get(n,lambda:"")()
        key=(n,str(b.get("line"))[-5:] ); 
        if last.get(key)==k and n!="call_pause": continue
        last[key]=k; ev.append(f"{t-x:+.2f} {n.split('_')[1] if n!='voice_state' else 'VOICE'} {str(b.get('line') or '')[-5:]} {k}")
    if v: print(f"## hole {y-x:.1f} s, own {own[-5:]}"); print("   "+" | ".join(ev))
# the parts: the turn behind the hole is the newest line, not the caller's, that spoke when the voice fell silent
P=collections.defaultdict(list)
for x,y,own,ask in sorted(holes):
    W=E[bisect.bisect(EE,x-1.0):bisect.bisect(EE,y+.05)]
    tu=[(t,b["state"],b["line"]) for t,n,b in W if n=="hearing_turn" and b.get("line") and b["line"]!=own]
    st0=[t for t,s,l in tu if s in("speaking","resumed") and t<=x+.15]
    res=[t for t,n,b in W if n=="voice_state" and b.get("state")=="speaking" and t>x+.3]
    if not st0 or not res: P["not laid out"].append(y-x); continue
    b0,r=st0[-1],res[-1]; pa=[t for t,s,l in tu if s=="pausing" and t<=r and t>b0]
    words=any(n=="hearing_line" and (b.get("words") or "").strip() for t,n,b in W if t>b0 and b.get("line")!=own)
    k="words" if words else "no word"
    talk=0; on=b0
    for t,s,l in tu:
        if t<=b0 or t>r: continue
        if s in("pausing","ended") and on is not None: talk+=t-max(on,x); on=None
        elif s in("speaking","resumed") and on is None: on=t
    P[k].append((y-x,x-b0,max(0,talk),(r-pa[-1]) if pa else None,y-r,max(0,(pa[-1] if pa else r)-x)))
for k,g in P.items():
    if k=="not laid out": print(k,len(g)); continue
    m=lambda i:st.median([z[i] for z in g if z[i] is not None]); print(f"{k}: {len(g)} holes | the whole {m(0):.2f} s | heard a voice, then silent {m(1):.2f} | till their last pause is told {m(5):.2f} (of it talked {m(2):.2f}) | from that pause to the word to go on {m(3):.2f} | to the first sound {m(4):.2f}")
    tot=sum(z[0] for z in g); print(f"     of all its silence: till their pause {100*sum(z[5] for z in g)/tot:.0f} %, the word {100*sum((z[3] or 0) for z in g)/tot:.0f} %, the sound {100*sum(z[4] for z in g)/tot:.0f} %")
g=P.get("words",[]); cap=[min(z[5],1.0)+z[3]+z[4] if z[3] is not None else z[0] for z in g]
if g: print(f"with words: {len(g)} holes, all silence {sum(z[0] for z in g):.0f} s; were it known for whom 1.0 s behind the silence's beginning: {sum(min(c,z[0]) for c,z in zip(cap,g)):.0f} s, still 0.7 s and more: {sum(min(c,z[0])>=.7 for c,z in zip(cap,g))}; longer than 2 s: {sum(z[0]>2 for z in g)} -> {sum(min(c,z[0])>2 for c,z in zip(cap,g))}")
