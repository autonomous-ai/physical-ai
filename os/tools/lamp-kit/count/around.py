import sys,json,base64,gzip,os,time
d,a,b=sys.argv[1],sys.argv[2],sys.argv[3]
T=lambda s:time.mktime(time.strptime("2026-12-27 "+s,"%Y-%m-%d %H:%M:%S"))*1000
a,b=T(a),T(b); R=[]; lastp=None
for t in("speaker_played","hearing_turn","hearing_line","call_verdict","call_pause","voice_state","voice_now","voice_saying","speak_say_result","stop_heard","mind_decision"):
    p=f"{d}/{t}.jsonl"; o=open if os.path.exists(p) else gzip.open; p=p if o is open else p+".gz"
    if not os.path.exists(p): continue
    prev=None
    for l in o(p,"rt"):
        m=json.loads(l)
        if "payload_b64" not in m: continue
        at=m["header"]["at_unix_ms"]
        if not a<=at<=b: continue
        j=json.loads(base64.b64decode(m["payload_b64"]))
        if t=="speaker_played":
            s="sound" if j["to"]>j["from"] else "none"
            if s!=prev: R.append((at,t,s)); prev=s
            continue
        for k in("words","text","said","heard_words","why_words"):
            if isinstance(j.get(k),str): j[k]=f"<{len(j[k].split())} words>"
        s=json.dumps({k:v for k,v in j.items() if k not in("at_us","sound","start_us","who","coming","pieces")})[:230]
        if s!=prev: R.append((at,t,s)); prev=s
for at,t,s in sorted(R): print(time.strftime("%H:%M:%S",time.localtime(at/1000))+".%03d"%(at%1000),t,s)
