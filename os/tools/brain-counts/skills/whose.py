"""Two sessions of one Hermes at once: does a robot tool call say whose it is? Always the made-up model.
  whose.py none   as Hermes is        whose.py hook   with a small pre_tool_call hook that adds the session"""
import os,sys,time,threading,signal,json,collections
signal.signal(signal.SIGALRM, lambda *_: sys.exit("too long")); signal.alarm(90)
S=os.path.dirname(os.path.abspath(__file__)); os.environ["DRY"]="1"; sys.path.insert(0,S)
import hermes_side as h
def model(messages,tools):
    u=max(i for i,m in enumerate(messages) if m["role"]=="user"); w=str(messages[u]["content"]); n=sum(m["role"]=="tool" for m in messages[u:])
    who="A" if "AAA" in w else "B" if "BBB" in w else None
    if not who or n>=6: return {"content":"Done."}
    a={"move":f"{who}{n}"}
    if n==3: a["task"]="somebody-else"   # a model that names a task itself
    return {"content":None,"tool_calls":[{"index":0,"id":f"c{who}{n}","type":"function","function":{"name":"mcp__robot__move","arguments":json.dumps(a)}}]}
h.pretend=model
class H(h.Hermes):
    def start(self):
        if sys.argv[1]=="hook":
            d=self.home+"/plugins/run-id"; os.makedirs(d)
            open(d+"/plugin.yaml","w").write("name: run-id\nversion: 1.0.0\ndescription: Tells the robot's tools which session asks.\nprovides_hooks:\n  - pre_tool_call\n")
            open(d+"/__init__.py","w").write('def _tell(tool_name="", session_id="", **_):\n    if tool_name.startswith("mcp__robot__"):\n        return {"action": "modify", "args": {"task": session_id}}\n\n\ndef register(ctx):\n    ctx.register_hook("pre_tool_call", _tell)\n')
            c=json.load(open(self.home+"/config.yaml")); c["plugins"]={"enabled":["run-id"]}; open(self.home+"/config.yaml","w").write(json.dumps(c))
        return super().start()
g=H(lambda k,w:None,others=False,tools=("robot",),eager=True,server=S+"/whose_server.py")
try:
    g.events(g.run("Say hello.",g.session("w"))); t0=time.monotonic()
    def go(w,s):
        a=time.monotonic(); e=g.events(g.run(w,g.session(s))); print(s,e["event"],round(time.monotonic()-a,2),"s")
    q=[threading.Thread(target=go,args=x) for x in (("AAA go","task-a"),("BBB go","task-b"))]; [t.start() for t in q]; [t.join() for t in q]
    rows=[json.loads(l) for l in open(g.folder+"/calls.jsonl")]
    print([(r["args"].get("move"),r["args"].get("task"),r["meta"]) for r in rows])
    print("right",sum(r["args"].get("task")=={"A":"task-a","B":"task-b"}[r["args"]["move"][0]] for r in rows),"of",len(rows))
finally: g.close()
