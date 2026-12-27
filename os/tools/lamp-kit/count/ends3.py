import json,base64,gzip,os,time
R=os.path.expanduser("~/lamp-sessions/7v2-71719bd5bc/loud-2006/")
T=lambda s:time.mktime(time.strptime("2026-12-27 "+s,"%Y-%m-%d %H:%M:%S"))*1000
def rows(t):
    for e in("",".gz"):
        if os.path.exists(R+t+".jsonl"+e):
            for l in (gzip.open if e else open)(R+t+".jsonl"+e,"rt"):
                m=json.loads(l)
                if "header" in m: yield m["header"]["at_unix_ms"],json.loads(base64.b64decode(m["payload_b64"]))
HIDE={"text","words","said","line_text","sentence","told","what","note","content"}
def lean(v,k=""):
    if isinstance(v,dict): return {a:lean(b,a) for a,b in v.items()}
    if isinstance(v,list): return [lean(x,k) for x in v[:3]]+(["…%d"%len(v)] if len(v)>3 else [])
    if isinstance(v,str) and (k in HIDE or " " in v): return "<%d words>"%len(v.split())
    return v
have=sorted(f.split(".")[0] for f in os.listdir(R)); print([h for h in have if h.startswith(("robot","voice","gate","act_pro","speak","mind"))])
for s in("20:11:44","20:18:13","20:23:17","20:28:24","20:28:49","20:33:56","20:35:03"):
    print("\n==",s); ev=[]
    for t in("robot_outcome","voice_line","gate_hold","voice_state","name_heard","mind_decision","speak_say_goal_done","speak_stop_done"):
        for u,b in rows(t):
            if T(s)-1500<=u<=T(s)+3500: ev.append((u,t,b))
    last=None
    for u,t,b in sorted(ev,key=lambda x:x[0]):
        x=json.dumps(lean(b))[:330]
        if t=="name_heard": x=f"score {b.get('score'):.2f} of {str(b.get('hearing'))[-6:]}"
        if (t,x)!=last: print(f"{(u-T(s))/1000:6.2f} {t} {x}"); last=(t,x)
