"""The first twenty calls of each person, by the lamp's own scores for its name. Numbers alone: no word, no name, no voice's id.
python3 people_calls.py [--first 20] RUN... : RUN is a folder with bus.jsonl[.gz], or one of `pai-bus record-all` (one file a topic).
A person is the voice the hearing tells apart (`hearing/line`'s sound.voice). A call is a line in which the name was heard from 0.5, or that begins with
a greeting and one word more (the sound may have missed it: that counts as 0). Said to somebody else in the room ("Hey, mom") it looks the same:
those are counted apart where the judge let the line go."""
import base64,collections,gzip,json,os,re,sys
G=("hey","hi","hello")
op=lambda p: gzip.open(p,"rt",errors="replace") if p.endswith(".gz") else open(p,errors="replace")
def rows(run):
    for n in ("bus.jsonl","bus.jsonl.gz"):
        if os.path.exists(os.path.join(run,n)): files=[(None,os.path.join(run,n))]; break
    else: files=[(t,p) for t,f in (("hearing/line","hearing_line"),("name/heard","name_heard"),("call/verdict","call_verdict")) for p in (os.path.join(run,f+x) for x in (".jsonl",".jsonl.gz")) if os.path.exists(p)]
    for t,p in files:
        for l in op(p):
            if t is None and not any(x in l[:120] for x in ("hearing/line","name/heard","call/verdict")): continue
            try: m=json.loads(l)
            except ValueError: continue
            if "payload_b64" in m: yield t,json.loads(base64.b64decode(m["payload_b64"]))
            elif "b" in m: yield m["t"],m["b"]
def calls(run):
    N,L,O={},{},{}
    for t,b in rows(run):
        if t=="name/heard": N[b["hearing"]]=max(N.get(b["hearing"],0),b["score"])
        elif t=="hearing/line" and b.get("final") and b.get("start_us"):
            was=L.get(b["line"]); L[b["line"]]=dict(b,words=(b.get("words") or (was or {}).get("words") or ""),sound=b.get("sound") or (was or {}).get("sound") or {})
        elif t=="call/verdict" and b.get("settled"): O[b["line"]]=(b.get("called") or {}).get("open")
    for k,b in sorted(L.items(),key=lambda x:x[1]["start_us"]):
        s=b["start_us"]; e=s+1000*(b["sound"].get("for_ms") or 3000)+500000
        sc=max([v for h,v in N.items() if s-1500000<=h<=e] or [0]); w=re.findall(r"[a-z']+",b["words"].lower())
        if sc>=.5 or len(w)>1 and w[0] in G: yield b["sound"].get("voice"),s,sc,O.get(k)
def main(a):
    first=20
    if a[:1]==["--first"]: first=int(a[1]); a=a[2:]
    P=collections.defaultdict(list)
    for r in a:
        for v,s,sc,o in calls(r): P[v].append((s,sc,o))
    print("| person | calls | heard, from 0.5 | sure, from 0.9 | middle score | taken as the lamp's |\n|---|---:|---:|---:|---:|---:|")
    for i,(v,c) in enumerate(sorted(P.items(),key=lambda x:min(q[0] for q in x[1]))):
        c=sorted(c)[:first]; n=len(c); q=sorted(x[1] for x in c)
        if n<3: continue
        print(f"| {chr(65+i%26)}{'' if v is not None else ' (voice not told)'} | {n} | {sum(x>=.5 for x in q)} | {sum(x>=.9 for x in q)} | {q[n//2]:.2f} | {sum(bool(x[2]) for x in c)} |")
if __name__=="__main__": main(sys.argv[1:])
