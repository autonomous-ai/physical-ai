"""play.py --seed N [--root DIR]: one play of the 24 that make the 120 calls of "You call it, and its light lifts at once" (run-scene.py
made-light-at-call hands over to it). One lamp of its own on the programs already built, the made scene's parts in order (made.py), the lights a
person sets on `light/command`, and the reader (read.py), whose lines go to check.log. rec.jsonl is what was heard, as one JSON."""
import json,os,signal,socket,subprocess,sys,tempfile,threading,time
def stop(*_): raise SystemExit("stopped by the alarm")
signal.signal(signal.SIGALRM,stop); signal.signal(signal.SIGTERM,stop)
HERE=os.path.dirname(os.path.abspath(__file__)); OS=os.path.dirname(os.path.dirname(HERE)); BIN=OS+"/target/release"
# Nothing in this build puts the lamp to sleep by time, so what was "asleep" is played as dim too: 3 and 4 are new ones.
PLAN=[("dim",3),("dim",1),("dim",4),("dim",2)]+[(k,n) for n in(1,2,3,4) for k in("view","unseen","set","talks","others")]
# One of the four long ones or none on each machine: three plays a machine, by the seed.
ORDER=[0,2,4,5,6,7, 1,8,9, 3,10,11, 12,13,14, 15,16,17, 18,19,20, 21,22,23]
def option(name,other): return sys.argv[sys.argv.index(name)+1] if name in sys.argv else other
K,S=PLAN[ORDER[int(option("--seed","1"))-1]]; S=str(S); ROOT=os.path.expanduser(option("--root","~/.lampsim")); os.makedirs(ROOT,mode=0o700,exist_ok=True)
with socket.socket() as free: free.bind(("127.0.0.1",0)); PORT=free.getsockname()[1]
F=tempfile.mkdtemp(prefix="lf",dir=ROOT); print(f"light-at-call: {K} {S}, folder {F}, load {os.getloadavg()[0]:.1f}",flush=True)
subprocess.run([sys.executable,"-B","-I",HERE+"/made.py",K,S,F],check=True)
T=["light/drawn","light/state","light/show","light/command","act/request","act/turns","call/verdict","name/heard","voice/state","hearing/turn","world/state","gate/hold"]
d=F; env={**os.environ,"PAI_SIM_SPEAKER":"silent"}; env.pop("XDG_RUNTIME_DIR",None); rows=[];taps=[]
subprocess.run([BIN+"/pai-sim","scene-clock",d,"--at-last","14:00"],env=env,capture_output=True)
args=[BIN+"/pai-sim","run",d,"--bin-dir",BIN,"--brain","--listen",f"127.0.0.1:{PORT}","--mind-script",F+"/model.json"]+(["--thought-script",F+"/thought.json"] if os.path.exists(F+"/thought.json") else [])
log=open(F+"/sim.log","w"); sim=subprocess.Popen(args,stdout=log,stderr=log,env=env,start_new_session=True); bus=[BIN+"/pai-bus","--root",d+"/bus","--clock-file",d+"/scene-clock","--boot-id","pai-sim-scene"]
def follow(topic):
    p=subprocess.Popen(bus+["tap",topic],stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True); taps.append(p)
    def read():
        for line in p.stdout:
            w=time.monotonic(); h,_,b=line.partition("} {")
            if not b: continue
            h,b=json.loads(h+"}"),json.loads("{"+b)
            if topic=="world/state": b={"asleep":json.dumps(b).find('"asleep":true')>=0 or json.dumps(b).find('"asleep": true')>=0,"open":b.get("state",{}).get("conversation_open"),"light":b.get("self",{}).get("light"),"keys":sorted(b)[:12]}
            rows.append((h["at_us"]/1e6,w,topic,b))
    threading.Thread(target=read,daemon=True).start()
now=lambda:int(open(d+"/scene-clock").read().split()[0])/1e6
starts=[]
try:
    t=time.monotonic()
    while not os.path.isdir(d+"/bus/act/turns"):
        if time.monotonic()-t>60 or sim.poll() is not None: sys.exit(f"the lamp didn't start: {sim.poll()}")
        time.sleep(.2)
    for x in T: follow(x)
    def ring():
        was=None
        while sim.poll() is None and not done:
            try: v=json.load(open(d+"/ring.json"))
            except (OSError,ValueError): v=None
            if v:
                k=(v["on"],v["colour"],v["level"],v.get("pattern")); px=sum(int(p[i:i+2],16) for p in v["pixels"] for i in(1,3,5))
                if k!=was: rows.append((now(),time.monotonic(),"ring",{"on":k[0],"colour":k[1],"level":k[2],"pattern":k[3],"sum":px})); was=k
            time.sleep(.02)
    done=[]; threading.Thread(target=ring,daemon=True).start()
    time.sleep(15); cues=json.load(open(F+"/cues.json"))
    for n,speed in enumerate(json.load(open(F+"/parts.json"))):
        t0=now(); starts.append((t0,time.monotonic())); p=subprocess.Popen([BIN+"/pai-sim","scene",f"{F}/p{n}.scene",d,"--speed",str(speed)],stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,text=True,env=env)
        while p.poll() is None:
            while cues and now()-t0>=cues[0]["at"]:
                c=cues.pop(0); r=subprocess.run(bus+["pub","light/command","latest",json.dumps(c["light"]),"--type","pai_msgs/Light"],capture_output=True,text=True,env=env)
                if r.returncode: print("CUE FAILED",r.stderr[-300:])
            time.sleep(.05)
        if p.returncode: print("scene exit",p.returncode,p.stderr.read()[-300:])
finally:
    done=[1]
    for p in taps: p.terminate()
    if sim.poll() is None:
        os.killpg(sim.pid,signal.SIGTERM)
        try: sim.wait(15)
        except subprocess.TimeoutExpired: os.killpg(sim.pid,signal.SIGKILL)
rows.sort(key=lambda r:r[1]); json.dump({"starts":starts,"rows":rows},open(F+"/rec.jsonl","w")); print("load %.0f rows %d"%(os.getloadavg()[0],len(rows)),{x:sum(r[2]==x for r in rows) for x in T+["ring"]})

done=subprocess.run([sys.executable,"-B","-I",HERE+"/read.py","-v","--check",F],capture_output=True,text=True)
open(F+"/check.log","w").write(done.stdout+done.stderr); print(done.stdout+done.stderr)
