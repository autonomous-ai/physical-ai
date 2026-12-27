"""lostlate.py REC : lines begun between an answer's last sound and its late 'done' (>100 ms), and in the 2 s after: their verdicts. No words."""
import json,sys,base64
def rows(R,n):
    try: f=open(f"{R}/{n}.jsonl")
    except FileNotFoundError: return
    for l in f:
        r=json.loads(l)
        if "payload_b64" in r:
            try: yield r["header"]["at_us"],json.loads(base64.b64decode(r["payload_b64"]))
            except ValueError: pass
R=sys.argv[1]; P={};L={};V={};late=[]
for t,m in rows(R,"speaker_played"):
    if m["of"].startswith("d-") and m["to"]>m["from"]: P[m["of"]]=max(P.get(m["of"],0),m["end_us"])
for t,m in rows(R,"act_progress"):
    if m.get("kind")=="speech" and m["id"] in P and m["status"]=="done" and t-P[m["id"]]>100_000: late.append((P[m["id"]],t,m["id"]))
for t,m in rows(R,"hearing_line"): L.setdefault(m.get("id") or m.get("line"),(t,sorted(m)))
for t,m in rows(R,"call_verdict"):
    if m.get("settled"): V[m.get("line")]=(m.get("said_to") or m.get("to") or m.get("called"),)
print("late",len(late),"lines",len(L), "fields",next(iter(L.values()))[1] if L else None)
for e,d,k in late:
    print(k[-12:],"open ms",round((d-e)/1e3),"lines begun in it",[(round((t-e)/1e3),V.get(i)) for i,(t,_) in L.items() if e<=t<=d],"in the 4 s after",[(round((t-e)/1e3),V.get(i)) for i,(t,_) in L.items() if d<t<d+4e6])
