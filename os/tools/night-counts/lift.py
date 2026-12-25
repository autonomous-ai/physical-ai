"""When does the ring go to listening, from the person's first sound? python3 lift.py RECORDING_FOLDER EVENTS.jsonl OFFSET FROM_UNIX
RECORDING_FOLDER: a `pai-bus record` folder with hearing_line and call_verdict. EVENTS: the voice's own events of that session.
OFFSET: seconds to add to at_us/1e6 for wall time (any bus message's at_unix_ms/1000 - at_us/1e6). Prints times and ids, no words."""
import base64,json,sys,time
folder,events,o,frm=sys.argv[1],sys.argv[2],float(sys.argv[3]),float(sys.argv[4]); F=lambda s:time.strftime("%H:%M:%S",time.localtime(s))
def rows(name):
    for l in open(f"{folder}/{name}.jsonl"):
        r=json.loads(l)
        if r.get("payload_b64") and r["header"]["at_unix_ms"]/1000>=frm: yield json.loads(base64.b64decode(r["payload_b64"]))
def lines(path):
    for l in open(path):
        try: yield json.loads(l)
        except ValueError: pass
R=[(e["at_us"]/1e6+o,e["phase"]) for e in lines(events) if e.get("kind")=="ring_requested"]; why={}; L={}
for v in rows("call_verdict"):
    if (w:=(v.get("called") or {}).get("why")): why[v.get("line")]=w
for h in rows("hearing_line"): L.setdefault(h["line"],h)
print("first_sound  line  called_by  ring_before  its_age_s  listening_after_s  any_ring_after_s")
for i,h in L.items():
    st=h["start_us"]/1e6+o; before=[x for x in R if x[0]<st-.05]; li=[t for t,p in R if p=="listening" and t>=st-.05]
    print(F(st),i[-8:],why.get(i,"-"),before[-1][1] if before else "-","%.1f"%(st-before[-1][0]) if before else "-","%.2f"%max(0,li[0]-st) if li else "none","%.2f"%(any_-st) if (any_:=next((t for t,_ in R if t>=st),None)) else "none")
