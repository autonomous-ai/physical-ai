"""timers.py REC... : timers and reminders told: in the stock sentence, or in the lamp's own words; and why the wording was not there. Counts alone."""
import json,sys,base64,collections
def rows(R,n):
    try: f=open(f"{R}/{n}.jsonl")
    except FileNotFoundError: return
    for l in f:
        r=json.loads(l)
        if "payload_b64" in r: yield r["header"]["at_us"],json.loads(base64.b64decode(r["payload_b64"]))
for R in sys.argv[1:]:
    S=collections.defaultdict(dict); D={}; Q=collections.Counter(); saw=set(); why=collections.Counter()
    for t,m in rows(R,"voice_saying"): S[m["of"]][m["at"]]=m["words"]
    for t,m in rows(R,"mind_decision"):
        c=m.get("cause"); D[m["id"]]=c
        if m.get("quiet") and (m["id"],m["quiet"]) not in saw: saw.add((m["id"],m["quiet"])); Q[c,m["quiet"]]+=1
    stock=sum(1 for w in S.values() if "".join(w[a] for a in sorted(w)).startswith(("Your timer is done","Your reminder")))
    moments=len({k.rsplit("-s",1)[0] for k in S if D.get(k.rsplit("-s",1)[0])=="moment"})
    print("/".join(R.rstrip("/").split("/")[-2:]),"| stock sentences",stock,"| own words said (moments)",moments,"| moments late",Q["moment","late"],"voice",Q["moment","voice"],"| moments in all",sum(1 for c in D.values() if c=="moment"))
