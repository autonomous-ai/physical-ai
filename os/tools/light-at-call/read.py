"""liftread.py [-v] FOLDER..: one line a case. Fixed before the plays:
A call is RIGHT when the ring's drawn light (light/drawn) is brighter than just before within 0.5 s of name/heard's arrival (the name's end), and is
back at the light that was there, with no pattern, before the next thing happens. Brightness is the colour's own luminance (Light::TINTS) times its level, 0 when off.
A line between others is RIGHT when the ring never leaves the light that was there, nor shows a pattern, from its beginning to 4 s after its end.
Over a bright white (level 4 or 5) a change of colour counts as brighter (the PM, 8073801249).
`sign` = the drawn light changed at all within 0.5 s. Times are the wall clock's, all by the same recorder."""
import json,sys,os
TINT={"yellow":(1,.8,0),"red":(1,0,0),"green":(0,1,.12),"blue":(0,.22,1),"cyan":(0,.9,1),"purple":(.62,0,1),"orange":(1,.34,0),"pink":(1,.22,.42),"white":(1,.88,.72),"warm":(1,.55,0)}
def lum(l): return 0 if not l["on"] else sum(a*b for a,b in zip(TINT[l["colour"]],(.2126,.7152,.0722)))*l["level"]/5
sh=lambda l:"off" if not l["on"] else f"{l['colour']} {l['level']}"
key=lambda l:(l["on"],l["colour"],l["level"]) if l["on"] else (False,)
out=[]
for f in [a for a in sys.argv[1:] if a not in("-v","--check")]:
    try: D=json.load(open(f+"/rec.jsonl"))
    except OSError: print(f,"NO PLAY"); continue
    C=json.load(open(f+"/cases.json")); R=D["rows"]; K=C["kind"]
    dr=[(r[1],r[3]) for r in R if r[2]=="light/drawn"]; own=[(r[1],r[3]) for r in R if r[2]=="light/state"]; names=[r for r in R if r[2]=="name/heard"]
    pat=[(r[1],r[3]["pattern"]) for r in R if r[2]=="ring"]; vs=[(r[1],r[3].get("state")) for r in R if r[2]=="voice/state"]; ws=[(r[1],r[3]) for r in R if r[2]=="world/state"]
    last=lambda s,t,x=None:next((v for w,v in reversed(s) if w<=t),x)
    for n,c in enumerate(C["cases"]):
        t0,w0=D["starts"][c["part"]]; due=t0+c["at"]; nxt=min([D["starts"][x["part"]][0]+x["at"] for x in C["cases"][n+1:]][:1] or [due+30])
        if K=="others":
            b=next((r for r in R if r[2]=="hearing/turn" and abs(r[0]-due)<1.2),None)
            if not b: out.append((K,None,f"{f} {n+1} NOT HEARD")); continue
            z=b[1]; e=z+c["long"]+4; o=last(own,z); was=last(dr,z)
            bad=[(w-z,sh(v)) for w,v in dr if z<=w<=e and key(v)!=key(o)]; p=[(w-z,v) for w,v in pat if z<=w<=e and v]; right=not bad and not p and key(was)==key(o)
            why=f"drawn {bad[0][1]} at +{bad[0][0]:.1f} s" if bad else f"pattern {p[0][1]} at +{p[0][0]:.1f} s" if p else ""
            v=[r[3] for r in R if r[2]=="call/verdict" and z-.2<=r[1]<=e]; a=[r[3].get("cause") for r in R if r[2]=="act/request" and r[3].get("from")=="expression" and z<=r[1]<=e]
            out.append((K,right,f"{f} {n+1} {'after an answer' if c['after_answer'] else 'quiet'} | own {sh(o)} | {'RIGHT' if right else 'MISS '+why} | verdict {[(x.get('called') or {}) for x in v][-1:]} asks {a[:4]}")); continue
        nm=min(names,key=lambda r:abs(r[0]-due),default=None)
        if not nm or abs(nm[0]-due)>1.5: out.append((K,None,f"{f} {n+1} NO NAME HEARD at {c['at']}")); continue
        z=nm[1]; o=last(own,z); was=last(dr,z-.01); ch=next(((w-z,v) for w,v in dr if w>z-.01 and key(v)!=key(was)),None); up=next(((w-z,v) for w,v in dr if w>z-.01 and lum(v)>lum(was)+1e-6),None)
        stop=z+27
        dn=next((w-z for w,v in dr if ch and w>z+ch[0]+.05 and key(v)==key(o)),None); lastd=last(dr,stop); lp=last(pat,stop); back=key(lastd)==key(o) and not lp
        sign=ch and ch[0]<=.5; bright=was["on"] and was["colour"]=="white" and was["level"]>=4; on=(up and up[0]<=.5) or (bright and sign); right=bool(on and back); st=last(vs,z,"-"); sl=last(ws,z,{}).get("asleep")
        first=next((r for r in R if r[2]=="act/request" and r[3].get("cause")=="called" and z-.05<=r[1]<=z+3),None)
        behind=(max(r[1] for r in R if z<=r[1]<=z+6)-z)-(max(r[0] for r in R if z<=r[1]<=z+6)-nm[0])
        out.append((K,right,f"{f} {n+1} own {sh(o)}, before {sh(was)} | {'RIGHT' if right else 'MISS'}{'' if on else ' not brighter in 0.5 s'}{'' if back else ' not back: '+sh(lastd)+' '+str(lp)} | sign {f'{sh(ch[1])} +{ch[0]:.2f}' if sign else '-' if not ch else f'late {sh(ch[1])} +{ch[0]:.2f}'} | brighter {f'{sh(up[1])} +{up[0]:.2f}' if up else '-'} | asked {f'+{first[1]-z:.2f}' if first else '-'} | first back {f'{dn:.1f}' if dn else '-'} | voice {st} asleep {sl}{f' | clock behind {behind:.1f} s' if behind>1 else ''}"))
if "--check" in sys.argv:
    # As count-plays.py reads it: a line for each case, and the verdict last. What was no test at all is said, not counted.
    names={"view":"somebody in view calls","unseen":"nobody in view","dim":"it stands dim or its light is off","asleep":"it is asleep","set":"a light somebody set","talks":"while it talks","others":"two people talk, nobody calls"}
    for k,r,s in out: print({True:"CASE ok ",False:"CASE bad ",None:"NOT A TEST "}[r]+names[k]+" | "+s.split("/")[-1].replace(" | ",", ").replace(": "," "))
    print(("PASS" if all(o[1] for o in out) else "FAIL")+" light-at-call"); sys.exit()
for k,r,s in out:
    if "-v" in sys.argv or not r: print(s)
for k in dict.fromkeys(o[0] for o in out):
    x=[o for o in out if o[0]==k]; print(f"== {k}: right {sum(o[1] is True for o in x)} of {len(x)}, not a test {sum(o[1] is None for o in x)}")
