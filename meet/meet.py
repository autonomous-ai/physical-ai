#!/usr/bin/env python3
"""The published kit and its examples, unchanged, against one simulated lamp.
usage: meet.py NAME BIN EXAMPLES PYEXAMPLES JSDIR OUT RUNFLAGS..."""
import json, os, shutil, signal, subprocess, sys, threading, time
name, BIN, EX, PYEX, JS, OUT, *FLAGS = sys.argv[1:]
BIN, EX, PYEX, JS, OUT = map(os.path.abspath, (BIN, EX, PYEX, JS, OUT)); os.makedirs(OUT, exist_ok=True)
PORT, DOOR = 8765, 7731
ROOT = os.path.expanduser("~/.m"); os.makedirs(ROOT, mode=0o700, exist_ok=True)
DIR = os.path.join(ROOT, name); shutil.rmtree(DIR, ignore_errors=True)
env = dict(os.environ); env.pop("XDG_RUNTIME_DIR", None); env["PATH"] = BIN + os.pathsep + env["PATH"]
env.update(ROBOT=f"127.0.0.1:{PORT}", PAI_SIM_SPEAKER="silent", PYTHONUNBUFFERED="1", NO_COLOR="1")
simlog = open(f"{OUT}/sim.log", "wb")
sim = subprocess.Popen([f"{BIN}/pai-sim", "run", DIR, "--bin-dir", BIN, f"--kit={PORT}", "--listen", f"127.0.0.1:{DOOR}", *FLAGS],
                       stdout=simlog, stderr=simlog, env=env, start_new_session=True)
import pai
def up():
    for _ in range(120):
        if sim.poll() is not None: return False
        try:
            with pai.connect(env["ROBOT"]): return True
        except Exception: time.sleep(0.5)
    return False
def say(*a):
    line = " ".join(map(str, a)); print(line, flush=True); open(f"{OUT}/story.txt", "a").write(line + "\n")
if not up():
    say("LAMP NOT UP", sim.poll()); simlog.flush(); print(open(f"{OUT}/sim.log", errors="replace").read()[-6000:]); sys.exit(2)
time.sleep(12)
def do(*a, wait=15):
    """A hand on the simulated lamp: pai-sim's own commands."""
    try:
        r = subprocess.run([f"{BIN}/pai-sim", *map(str, a), DIR], env=env, capture_output=True, text=True, timeout=wait)
        if r.returncode: say("   hand", a, "->", r.returncode, (r.stderr or r.stdout).strip()[-200:])
    except subprocess.TimeoutExpired: say("   hand", a, "timed out")
# Everything the lamp offers, heard for the whole session.
heard, sample, first, lock = {}, {}, {}, threading.Lock(); t0 = time.monotonic()
from pai import client
rec = client.connect("127.0.0.1", PORT)
offered = {t["topic"] if "topic" in t else t.get("name"): t for t in rec.topics()}
services = rec.services()
json.dump({"topics": sorted(offered), "services": sorted(services), "info": rec.server_info}, open(f"{OUT}/offered.json", "w"), indent=1, default=str)
acts = []
def on(topic):
    def got(m):
        with lock:
            heard[topic] = heard.get(topic, 0) + 1; sample[topic] = m; first.setdefault(topic, round(time.monotonic() - t0, 1))
            if topic in ("act/progress", "body/gaze_command", "voice/line", "body/gesture", "light/command", "light/state", "voice/say", "body/joint_states", "body/drops", "light/drawn", "body/state", "body/dropped") and len(acts) < 20000:
                acts.append((round(time.monotonic() - t0, 2), topic, m))
    return got
catalog = json.load(open(os.path.join(os.path.dirname(pai.__file__), "catalog.json")))
refused = {}
for t in sorted(set(offered) | set(catalog["topics"])):
    try: rec.subscribe(t, on(t), timeout=0.3 if t not in offered else 2)
    except Exception as e: refused[t] = f"{type(e).__name__}: {str(e)[:160]}"
results = []
def run(label, args, hands=(), seconds=40, cwd=None, stop=signal.SIGINT, extra=None, stdin=None):
    """hands: (at second, command...) while it runs; stopped with Ctrl-C after `seconds`."""
    begun = time.monotonic(); at = begun - t0
    log = open(f"{OUT}/{label}.txt", "wb")
    with lock: before = dict(heard); n0 = len(acts)
    p = subprocess.Popen(args, cwd=cwd or EX, env={**env, **(extra or {})}, stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, start_new_session=True)
    todo = sorted(hands, key=lambda h: h[0]); stopped = False
    while p.poll() is None and time.monotonic() - begun < seconds:
        while todo and time.monotonic() - begun >= todo[0][0]:
            h = todo.pop(0)[1:]
            if h[0] == "pub": subprocess.Popen(["pai", "topic", "pub", h[1], h[2]], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            elif h[0] == "cmd": subprocess.Popen(h[1:], env=env, stdout=log, stderr=log)
            else: threading.Thread(target=do, args=h, daemon=True).start()
        time.sleep(0.05)
    if p.poll() is None:
        stopped = True; p.send_signal(stop)
        try: p.wait(15)
        except subprocess.TimeoutExpired: os.killpg(p.pid, signal.SIGKILL); p.wait(); stopped = "killed"
    took = round(time.monotonic() - begun, 1); log.close()
    text = open(f"{OUT}/{label}.txt", errors="replace").read()
    with lock:
        moved = {t: heard.get(t, 0) - before.get(t, 0) for t in ("body/gesture", "light/command", "light/state", "voice/say", "body/joint_states")}
        mine = [a for a in acts[n0:] if a[1] in ("body/gesture", "light/command", "body/gaze_command", "voice/line")][:20]
    results.append(dict(label=label, code=p.returncode, stopped=stopped, seconds=took, out=text[-3000:], heard=moved, acts=mine))
    say(f"== {label}: exit {p.returncode}{' (Ctrl-C)' if stopped else ''} after {took} s"); say("   | " + "\n   | ".join(text.strip().splitlines()[-14:] or ["(said nothing)"]))
    time.sleep(3)
py = sys.executable
CLAP = (("clap",),)
PART = os.environ.get("PART", "a"); HERE = os.path.dirname(os.path.abspath(__file__)); GUIDE = os.path.dirname(EX) + "/guide"
SUD = ("pub", "ears/sudden", '{"short": true, "peak_db": -20, "floor_db": -60}')
subprocess.run(["pai", "robot", "add", "sim-lamp", env["ROBOT"]], env=env, capture_output=True)
do("people", 1); time.sleep(4)
if PART == "a":
    run("js-hello-wire", ["node", "hello.mjs"], seconds=45)
    run("new-gesture", [py, "new_gesture.py"], seconds=45)
    run("clap-dance", [py, "clap_dance.py"], [(4, "clap")], seconds=25)
    run("clap-light", [py, "clap-light/main.py"], [(4, "clap"), (4.6, "clap"), (12, "clap"), (12.6, "clap")], seconds=18)
    run("clap-light-sudden", [py, "clap-light/main.py"], [(4, *SUD), (4.7, *SUD)], seconds=12)
    run("knock-thought", [py, "knock_thought.py"], [(4, *SUD)], seconds=25)
    run("sound-light", [py, "sound_light.py"], [(k, "sound", "door") for k in (3, 5, 7, 9)], seconds=16)
    run("little-dance", [py, "little-dance/main.py"], [(k, "sound", "music") for k in range(2, 50, 1)], seconds=45)
    do("people", 0); time.sleep(3)
    run("turn-to-face", [py, "turn_to_face.py"], [(1, "cmd", py, HERE + "/face.py")], seconds=22)
    do("people", 1); time.sleep(3)
    run("sitting-nudge", [py, "sitting_nudge.py", "--minutes", "0.1"], seconds=40)
    run("see-you-now", [py, "see-you/main.py", "--now"], seconds=30)
    run("see-you-leaves", [py, "see-you/main.py"], [(3, "sat", 50), (12, "people", 0)], seconds=55)
    for k in (1, 2, 3): run(f"hello-nod-{k}", [py, "hello-nod/main.py"], [(1, "people", 0), (72, "people", 1)], seconds=88)
    run("plan-evening", [py, "plan-evening/main.py"], seconds=90)
    run("focus-buddy", [py, "focus-buddy/main.py"], [(5, "pub", "focus/start", '{"minutes": 0.2}')], seconds=30)
    for f in ("think_fast", "think_slow", "joint_states"): run("py-" + f.replace("_", "-"), [py, f"{PYEX}/{f}.py"], seconds=60 if f != "joint_states" else 6)
    rj = f"{OUT}/minute.json"
    run("record", [py, "record_replay.py", "record", rj], seconds=80)
    run("replay", [py, "record_replay.py", "replay", rj], seconds=80)
elif PART == "c":
    for k in range(1, 9): run(f"hello-nod-{k}", [py, "hello-nod/main.py"], [(1, "people", 0), (70 + k * 0.37, "people", 1)], seconds=82)
elif PART == "e":
    for k in range(1, 7): run(f"hello-nod-2min-{k}", [py, "hello-nod/main.py"], [(1, "people", 0), (121 + k * 0.37, "people", 1)], seconds=134)
elif PART == "d":
    run("gaze-with-somebody-else", [py, HERE + "/gaze.py"], seconds=30, cwd=OUT)
    do("people", 0); time.sleep(4)
    run("gaze-nobody", [py, HERE + "/gaze.py"], seconds=30, cwd=OUT)
    run("turn-to-face", [py, "turn_to_face.py"], [(1, "cmd", py, HERE + "/face.py")], seconds=22)
    do("people", 1); time.sleep(4)
    import re
    code = lambda n: re.search(r"```python\n(.*?)```", open(f"{GUIDE}/tutorials/{n}.md").read(), re.S).group(1)
    open(f"{OUT}/reflex.py", "w").write(code("05-reflex")); open(f"{OUT}/senses.py", "w").write(code("10-senses")); import textwrap; open(f"{OUT}/moment.py", "w").write(textwrap.dedent(code("your-first-moment")))
    run("tut-05-reflex", [py, f"{OUT}/reflex.py"], [(3, "people", 0), (30, "people", 1)], seconds=45, cwd=OUT)
    run("tut-10-senses", [py, f"{OUT}/senses.py"], [(14, "touch", "tap"), (17, "touch", "pet"), (21, *SUD), (26, "people", 0), (62, "people", 1), (68, "air", "co2_ppm=500", "pm2_5=5"), (80, "air", "co2_ppm=1800", "pm2_5=5")], seconds=105, cwd=OUT)
    run("tut-your-first-moment", [py, f"{OUT}/moment.py"], [(4, "hear", "Hey Lamp, start a focus round")], seconds=20, cwd=OUT)
    for w in ("voice/heard", "voice/said"): run("cli-sub-" + w.replace("/", "_"), ["pai", "topic", "sub", w, "--timeout", "25", "--json"], [(3, "hear", "Hey Lamp, how are you today?")], seconds=20, cwd=OUT)
    run("program-deploy", ["pai", "program", "deploy", f"{EX}/hello-nod/main.py", "--name", "hello-nod"], seconds=30)
    time.sleep(3); run("program-ls", ["pai", "program", "ls"], seconds=15)
    d = GUIDE + "/tutorials/skills/back-at-desk"
    run("skill-back-at-desk-deploy", ["pai", "skill", "deploy", d], seconds=40); run("program-rm", ["pai", "program", "rm", "hello-nod"], seconds=20)
    run("skill-back-at-desk-plays", [py, "-c", "import time; time.sleep(420)"], [(2, "people", 0), (395, "people", 1)], seconds=430)
else:
    import re, glob
    run("calls", [py, HERE + "/calls.py"], seconds=200, cwd=OUT)
    run("js-npm", ["node", os.path.join(JS, "try.mjs")], seconds=60, cwd=JS)
    run("mcp", [py, HERE + "/mcp_try.py"], seconds=60, cwd=OUT)
    for f in sorted(glob.glob(GUIDE + "/tutorials/*.md")) + [os.path.dirname(EX) + "/AGENTS.md", os.path.dirname(EX) + "/python/README.md", GUIDE + "/models.md"]:
        for k, b in enumerate(b for b in re.findall(r"```(?:python|py)\n(.*?)```", open(f).read(), re.S) if "import pai" in b and ".testing" not in b):
            name_ = re.sub(r"\W+", "-", os.path.basename(f)[:-3].lower()) + (f"-{k}" if k else "")
            q = f"{OUT}/tut-{name_}.py"; open(q, "w").write(b)
            run("tut-" + name_, [py, q], [(4, "people", 0), (10, "people", 1), (12, *SUD), (14, "touch", "pet")], seconds=22, cwd=OUT)
    do("people", 1); time.sleep(3)
    for k, c in enumerate([
        ["robot", "ls"], ["robot", "info", "sim-lamp"], ["robot", "doctor", "sim-lamp"], ["topic", "ls"], ["service", "ls"], ["topic", "info", "light/state"], ["topic", "sub", "room/presence", "--once", "--timeout", "5", "--json"],
        ["topic", "sub", "light/state", "--once", "--timeout", "5", "--json"], ["topic", "sub", "ears/level", "--once", "--timeout", "5"], ["topic", "sub", "air/state", "--once", "--timeout", "10"], ["topic", "hz", "body/joint_states", "--seconds", "3"], ["topic", "hz", "camera/jpeg", "--seconds", "3"], ["topic", "hz", "mic1/audio", "--seconds", "3"],
        ["topic", "pub", "demo/hello", '{"n":1}', "--latest"], ["say", "Hello, world"], ["move", "[[0,0,0,0,0],[0,0,15,0,0],[0,0,0,0,0]]", "--step-ms", "1000", "--name", "team-turn"],
        ["service", "call", "body/mood", '{"gesture":"nod"}', "--timeout", "20"], ["service", "call", "voice/say", '{"text":"Hello from my terminal","exact":true}', "--json"],
        ["service", "call", "actions/call", '{"name":"light_colour","args":{"colour":"blue"}}', "--json"], ["service", "call", "actions/call", '{"name":"light_off","args":{}}', "--json"], ["service", "call", "actions/call", '{"name":"light_colour","args":{"colour":"warm"}}', "--json"],
        ["service", "call", "skills/tools"], ["think", "Give me one short desk-break tip."], ["think", "--slow", "Check tomorrow's weather."], ["program", "ls"], ["mcp", "--try", "voice_say", '{"text": "Hello"}', "--allow-actions"], ["topic", "sub", "tasks/step", "--once", "--timeout", "5"], ["topic", "sub", "voice/turn", "--once", "--timeout", "5"]]):
        run(f"cli-{k:02}-" + "-".join(x for x in c[:3] if re.fullmatch(r"[\w/-]+", x)).replace("/", "_"), ["pai", *c], seconds=40, cwd=OUT)
    for d in sorted(os.path.dirname(x) for x in glob.glob(GUIDE + "/tutorials/skills/*/skill.toml")):
        n_ = os.path.basename(d); tool = n_.replace("-", "_")
        run(f"skill-{n_}-check", ["pai", "skill", "check", d], seconds=20)
        run(f"skill-{n_}-deploy", ["pai", "skill", "deploy", d], seconds=40)
        time.sleep(4)
        run(f"skill-{n_}-tools", ["pai", "service", "call", "skills/tools"], seconds=15)
        run(f"skill-{n_}-call", ["pai", "service", "call", "skills/call", json.dumps({"name": tool})], seconds=25); time.sleep(6)
        run(f"skill-{n_}-rm", ["pai", "skill", "rm", n_], seconds=20)
for h in (("hand",), ("touch", "pet"), ("touch", "tap"), ("sound", "laughter"), ("air", "co2=1500"), ("push",)): do(*h); time.sleep(2)
time.sleep(5)
with lock:
    json.dump(dict(name=name, heard=heard, first=first, refused=refused, sample={k: v for k, v in sample.items()}), open(f"{OUT}/heard.json", "w"), indent=1, default=str)
    json.dump(results, open(f"{OUT}/results.json", "w"), indent=1, default=str)
    json.dump(acts, open(f"{OUT}/acts.json", "w"), default=str)
say("offered", len(offered), "services", len(services), "topics with at least one message", len(heard))
os.killpg(sim.pid, signal.SIGINT)
try: sim.wait(20)
except subprocess.TimeoutExpired: os.killpg(sim.pid, signal.SIGKILL)
os._exit(0)
