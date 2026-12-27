# bodyextract.py : numbers of the arm out of the recording of 28 Dec: around a "hand", around two moves that went through, and the body's own journal up to each cut
import json,base64,gzip,os,time,re
H=os.path.expanduser("~/lamp-sessions/"); D=H+"7w5-acd6664d06/loud-0558/"; O="/private/tmp/claude-501/s/537856439649/scratchpad/gh24/x/bx/"
f=lambda t: time.strftime("%H:%M:%S",time.localtime(t/1000))+".%03d"%(t%1000)
def rd(t):
    p=next(D+t+".jsonl"+e for e in("",".gz") if os.path.exists(D+t+".jsonl"+e))
    for l in (gzip.open if p.endswith("gz") else open)(p,"rt",errors="replace"):
        try: m=json.loads(l); yield m["header"]["at_unix_ms"],json.loads(base64.b64decode(m["payload_b64"]).split(b"\n",1)[0])
        except Exception: pass
J=[(t,b) for t,b in rd("body_joint_states")]
A=[]; names={}
for t,b in rd("act_request"):
    a=b.get("action") or {}
    if a.get("kind")=="act": names[b["id"]]=(a.get("what"),t)
B=[]
for l in gzip.open(H+"body-1228/body-journal.txt.gz","rt"):
    m=re.match(r"(\d+\.\d+) \S+ pai-body\[\d+\]: (.*)",l)
    if m: B.append((int(float(m[1])*1000),m[2]))
ends=[(t,b["id"],b.get("status"),b.get("why"),b.get("what")) for t,b in rd("act_progress") if b["id"] in names and b.get("status") not in(None,"started","accepted","running","waiting","taken")]
def cut(name,a,z,why):
    with open(O+name,"w") as o:
        o.write(json.dumps({"why":why,"from":f(a),"to":f(z),"joints":J[0][1]["name"],"units":"position and commanded in radians from the zero of body/joint_states; effort: load / 1000; about 12 readings a second, as body/joint_states says them"})+"\n")
        n=0
        for t,b in J:
            if a<=t<=z: o.write(json.dumps({"at":f(t),"position":b["position"],"commanded":b["commanded"],"effort":b["effort"]})+"\n"); n+=1
        for t,x in B:
            if a<=t<=z: o.write(json.dumps({"at":f(t),"journal":x})+"\n")
    print(name,n,"readings")
h=next(t for t,x in B if "met resistance" in x); cut("hand-062340.jsonl",h-3500,h+1500,"met resistance and stopped pushing, load 252; nobody in the room")
on=J[0][0]; last={}
for e in ends:
    if e[2] in("done","stopped","failed"): last[e[1]]=e
for want in("scanning","curious"):
    mine=[(t,last[i]) for i,(w,t) in names.items() if w==want and t>=on and i in last]
    hit=lambda t,z: any(t<=q<=z and "cut a move" in x for q,x in B)
    whole=[(t,e) for t,e in mine if e[2]=="done" and not hit(t,e[0])]; shut=[(t,e) for t,e in mine if hit(t,e[0])]
    print(want,"asked since the start",sum(w==want and t>=on for w,t in names.values()),"with an end",len(mine),"done, no cut",len(whole),"with a cut",len(shut),"stopped",sum(e[2]=="stopped" for _,e in mine))
    for kind,L in(("whole",whole),("cut",shut)):
        L=[(t,e) for t,e in L if e[0]-t>1500]
        if L: t,e=L[len(L)//2]; cut("%s-%s-%s.jsonl"%(kind,want,f(t)[:8].replace(":","")),t,e[0]+300,want+(" that went through" if kind=="whole" else " that the tilt guard cut short"))
c=[t for t,x in B if "cut a move short" in x]; a=B[0][0]
with open(O+"journal-to-each-cut.txt","w") as o: [o.write(f(t)+" "+x+"\n") for t,x in B if t<=c[6]+1500]
print("cuts",len(c),"first seven until",f(c[6]))
W=sorted((t,w) for w,t in names.values() if t>=on); own=lambda t: next((w for q,w in reversed(W) if q<=t),None)
import collections; print("cuts by the act asked last before:",collections.Counter(own(t) for t in c).most_common()); print("acts asked",len(W),"from",f(J[0][0]),"to",f(J[-1][0]),"hands",sum("met resistance" in x for _,x in B))
