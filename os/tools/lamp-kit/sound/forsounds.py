import sys,os,json,base64,gzip
R,o=sys.argv[1].rstrip("/"),sys.argv[2]; os.makedirs(o,exist_ok=True)
for t in("voice_saying","speak_say_goal_done","speaker_played","voice_state","speak_say_result"):
    p=f"{R}/{t}.jsonl"; f=open(p) if os.path.exists(p) else gzip.open(p+".gz","rt"); n=0
    def strip(j):
        if isinstance(j,dict):
            r={}
            for k,v in j.items():
                if k in("words","text","said") and isinstance(v,str): r["n_"+k]=len(v.split()); r["ends"]=v.strip()[-1:] if v.strip()[-1:] in ".,!?;:—" else ""
                elif k=="coming": continue
                else: r[k]=strip(v)
            return r
        if isinstance(j,list): return [strip(x) for x in j]
        return j
    with gzip.open(f"{o}/{t}.jsonl.gz","wt") as w:
        for l in f:
            m=json.loads(l)
            if "payload_b64" in m: w.write(json.dumps({"t":m["header"]["topic"],"at_us":m["header"]["at_us"],"unix_ms":m["header"]["at_unix_ms"],"b":strip(json.loads(base64.b64decode(m["payload_b64"])))})+"\n"); n+=1
    print(t,n)
