"""A run stopped halfway through a long robot call: when does the run end, what does the body still do, and when can the next run act? Always the made-up model.
  halt.py twelve   a dance is one call        halt.py sdk   each move is a call of its own"""
import os,sys,time,threading,signal
signal.signal(signal.SIGALRM, lambda *_: sys.exit("too long")); signal.alarm(90)
os.environ["DRY"]="1"; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import hermes_side as h, three, five
h.pretend=three.made_up
T0=[0]; acts=[]
def hands(kind,what):
    acts.append((round(time.monotonic()-T0[0],2),what)); time.sleep(.6 if kind=="move" else 0); return "a thing"
g=h.Hermes(hands,others=False,tools=("robot",),eager=True,server=(five.HERE+"/twelve.py") if sys.argv[1]=="twelve" else None)
try:
    g.events(g.run("Say hello in one word.",g.session("w")))
    T0[0]=time.monotonic(); acts.clear(); now=lambda: round(time.monotonic()-T0[0],2)
    run=g.run(three.ASKS["six moves"][0],g.session("one"))
    t=threading.Thread(target=lambda: print("first run ended",g.events(run).get("event"),now())); t.start()
    time.sleep(1); print("stop asked",now()); g.stop(run); print("stop answered",now())
    t.join(20); b=now(); g.events(g.run(three.ASKS["one act"][0],g.session("two"))); print("next run",b,"to",now())
    time.sleep(max(0,4.2-now())); print(acts)
finally: g.close()
