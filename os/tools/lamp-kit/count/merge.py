import sys,os,gzip,json
d,out=sys.argv[1:3]; rows=[]; n={}
for t in ("speaker_played","voice_saying","voice_now","voice_state","hearing_turn","act_progress","speak_say_goal_done","act_ask_done","search_ask_done"):
    p=os.path.join(d,t+".jsonl"); q=p if os.path.exists(p) else p+".gz"
    if not os.path.exists(q): n[t]="missing"; continue
    k=0
    for l in (gzip.open(q,"rt") if q.endswith("gz") else open(q)):
        try: m=json.loads(l)
        except ValueError: continue
        if "payload_b64" not in m or "header" not in m: continue
        if "recv_us" not in m: m["recv_us"]=m["header"]["at_us"]; n["no recv_us"]=n.get("no recv_us",0)+1
        rows.append((m["recv_us"],json.dumps(m))); k+=1
    n[t]=k
rows.sort(key=lambda r:r[0])
with open(out,"w") as o: o.writelines(r[1]+"\n" for r in rows)
print(n)
