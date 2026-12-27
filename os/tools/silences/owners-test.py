"""Each silence made here has a known owner; owners.py has to name it."""
import base64,json,os,subprocess,sys,tempfile
HERE=os.path.dirname(os.path.abspath(__file__))
CASE=os.path.join(tempfile.mkdtemp(),"case.jsonl")
S=10**6
def lamp(name,ev):
    """The same as the lamp's own recorder writes it, packed, in a run's folder."""
    import gzip
    os.makedirs(name,exist_ok=True)
    with gzip.open(os.path.join(name,"bus.jsonl.gz"),"wt") as o:
        for at,t,p in sorted(ev,key=lambda e:e[0]): o.write(json.dumps({"t":t,"at":at/1000,"by":"x","b":p})+"\n")
def rec(name,ev):
    with open(name,"w") as o:
        for at,t,p in sorted(ev,key=lambda e:e[0]): o.write(json.dumps({"recv_us":at,"header":{"topic":t,"at_us":at},"payload_b64":base64.b64encode(json.dumps(p).encode()).decode()})+"\n")
def play(of,start,n,frm): return [(start+i*20000+20000,"speaker/played",{"of":of,"from":frm+i*480,"to":frm+i*480+480,"start_us":start+i*20000,"end_us":start+i*20000+20000}) for i in range(n)]
def goal(at): return (at,"speak/say/goal/done",{"elapsed_us":900,"unit":"pai-act.service"})
def ask(at,el): return (at,"act/ask/done",{"elapsed_us":el,"unit":"pai-mind.service"})
def say(at,f): return (at,"voice/saying",{"of":"a","at":0,"from":f,"words":"One two. "})
base=play("a",S,100,0)+play("a",6*S,100,48000)+[say(S-50000,0),goal(S-900000),ask(S-900000,1000)]
now=lambda at,s:(at,"voice/now",{"answers":"l","silent":s} if s else {"answers":"l"})
base+=[now(500000,False)]
T=lambda at,w:(at,"hearing/turn",{"line":"m","state":"ended","words":w})
whole=lambda at:(at,"voice/saying",{"of":"a","at":0,"from":0,"to":96000,"words":"One two. "})
cases={
 "model":[goal(5*S+500000),ask(5*S+500100,1000),say(6*S-100000,48000)],
 "pai-act":[goal(5*S+500000),ask(5*S+500100,2*S),say(6*S-100000,48000)],
 "tool":[goal(5*S+500000),ask(5*S+500100,1000),say(6*S-100000,48000),(5*S,"eyes/look/done",{"elapsed_us":2*S,"unit":"pai-mind.service"})],
 "maker":[goal(2*S),ask(2*S,1000),say(6*S-100000,48000)],
 "pai-speak":[goal(2*S),ask(2*S,1000),say(2*S,48000)],
 "somebody":[goal(2*S),ask(2*S,1000),say(2*S,48000),now(3*S,True),now(5*S+900000,False),T(5*S+800000,False)],
 # In the middle of a sentence, of a remark: `voice/now` says nothing of it. All its sound had come, or it hadn't.
 "lets somebody talk":[goal(2*S),whole(2*S),T(3*S,True)],
 "pai-speak or":[goal(2*S),whole(2*S)],
 "the voice's maker: words there":[goal(2*S),whole(6*S-100000)],
 "another":[goal(2*S),say(2*S,48000)]+[(at,t,{**p,"of":"b"}) for at,t,p in play("b",4*S,50,0)],
}
bad=0
for want,more in cases.items():
    for write,at in ((rec,CASE),(lamp,CASE+"-run")):
        write(at,base+more); out=subprocess.run([sys.executable,"-I",os.path.join(HERE,"owners.py"),at],capture_output=True,text=True)
        rows=[l for l in out.stdout.splitlines() if l.startswith("    3.0 s")]
        ok=len(rows)==2 and all(want in l for l in rows) and ("BROKEN OFF" if whole(0)[2] in [p for _,_,p in more] else "a whole sentence") in rows[1] and "One" not in out.stdout; bad+=not ok
        print("ok " if ok else "BAD",want,write.__name__,"|",rows[1].strip() if len(rows)==2 else (out.stdout+out.stderr)[-300:])
lamp(CASE+"-short",[e for e in base if e[1]!="voice/now"]); out=subprocess.run([sys.executable,"-I",os.path.join(HERE,"owners.py"),CASE+"-short"],capture_output=True,text=True)
ok="left out, it has no voice/now" in out.stdout; bad+=not ok; print("ok " if ok else "BAD","a topic is missing")
lamp(CASE+"-held",[e for e in base+cases["pai-act"] if e[1]!="act/ask/done"]); out=subprocess.run([sys.executable,"-I",os.path.join(HERE,"owners.py"),CASE+"-held"],capture_output=True,text=True)
ok="the model or pai-act" in out.stdout; bad+=not ok; print("ok " if ok else "BAD","nobody says who held it")
sys.exit(bad)
