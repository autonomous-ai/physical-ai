#!/usr/bin/env python3
"""A new lamp's first hand, one new lamp a play: ten pats, five hands that steady it, five that move it: first_hand.py FOLDER N BIN RECORDING"""
import base64, json, os, random, signal, socket, subprocess, sys, time
H = ["head-1", "head-2", "head-3", "head-4"]
SCRIPT = {"model": "lamp-mind", "turns": [{"again": True, "first_ms": 200, "say": "Okay."}]}
THOUGHT = {"model": "lamp-stream", "turns": [{"again": True, "first_ms": 300, "every_ms": 5, "say": "seeing: a desk\nlistening: nothing\nthe people: nobody\nthe mood: calm\nawareness: quiet\nthought: nothing\nhabits: nothing\naction selection: none\nlearning: nothing\nactions: none"}]}
folder, n, binaries = sys.argv[1], int(sys.argv[2]), sys.argv[3]
R = random.Random(n)
keep = sys.argv[4]
env = dict(os.environ, PAI_SIM_SPEAKER="silent", PATH=binaries + ":" + os.environ["PATH"]); env.pop("XDG_RUNTIME_DIR", None)
os.makedirs(folder, mode=0o700)
def script(name, what):
    at = f"{folder}.{name}.json"; json.dump(what, open(at, "w")); return at
with socket.socket() as s: s.bind(("127.0.0.1", 0)); port = s.getsockname()[1]
log = open(keep + ".log", "w")
lamp = subprocess.Popen([binaries + "/pai-sim", "run", folder, "--brain", "--pads", "--new", "--mind-script", script("mind", SCRIPT), "--thought-script", script("thought", THOUGHT), "--listen", f"127.0.0.1:{port}"], env=env, stdout=log, stderr=log)
def pads(*names):
    open(folder + "/pads.new", "w").write(" ".join(names) or "none"); os.rename(folder + "/pads.new", folder + "/pads")
def lay(s, *names): pads(*names); time.sleep(s); pads()
def slide(turns, lo, hi, order):
    for i in range(turns): pads(order[i % len(order)]); time.sleep(R.uniform(lo, hi))
    pads()
def taps(k):
    for _ in range(k): lay(R.uniform(.15, .3), *R.choice([H[:2], H[1:3], ["head-2"]])); time.sleep(R.uniform(.2, .4))
def push(): subprocess.Popen([binaries + "/pai-sim", "push", folder], env=env, stdout=log, stderr=log)
def moved(before, stays, *names):
    if before >= 0: pads(*names); time.sleep(before); push()
    else: push(); time.sleep(-before); pads(*names)
    time.sleep(stays); pads()
UP = H + H[2:0:-1]
CASES = [("pat", "stroked slowly", lambda: slide(12, .2, .3, UP)), ("pat", "stroked", lambda: slide(12, .12, .2, UP)), ("pat", "stroked quickly", lambda: slide(14, .08, .12, UP)),
 ("pat", "rubbed in one place", lambda: slide(10, .12, .2, ["head-2", "head-3"])), ("pat", "stroked for a moment", lambda: slide(6, .12, .18, UP)),
 ("pat", "pat pat", lambda: taps(2)), ("pat", "pat pat pat", lambda: taps(3)), ("pat", "four pats", lambda: taps(4)), ("pat", "one tap", lambda: taps(1)), ("pat", "one tap with the whole hand", lambda: lay(.4, *H)),
 ("steady", "a still hand, 1.5 s", lambda: lay(1.5, *H[1:3])), ("steady", "a still hand, 2.5 s", lambda: lay(2.5, *H[:3])), ("steady", "a still hand, 6 s", lambda: lay(6, *H)), ("steady", "a short grip, 0.7 s", lambda: lay(.7, *H[:2])), ("steady", "by the base, a thumb on the button", lambda: lay(1, "primary")),
 ("move", "hand on, then turned", lambda: moved(.3, 2.5, *H[:2])), ("move", "turned as it is taken", lambda: moved(0, 2.5, *H)), ("move", "turned, then the hand on", lambda: moved(-.3, 2, *H[1:3])), ("move", "a short turn, 0.8 s", lambda: moved(.2, .6, *H[:2])), ("move", "held for a second, then turned", lambda: moved(1.2, 2, *H[:3]))]
kind, name, does = CASES[n]
rec = None
try:
    end = time.monotonic() + 80
    while not (os.path.exists(folder + "/bus/controls/touch_state/latest") and os.path.exists(folder + "/bus/setup/meeting/latest") and os.path.exists(folder + "/bus/world/state/latest")):
        if lamp.poll() is not None or time.monotonic() > end: sys.exit(f"RESULT {n} not started")
        time.sleep(.2)
    rec = subprocess.Popen([binaries + "/pai-bus", "record-all", keep + ".jsonl", "--root", folder + "/bus"], env=env, stdout=log, stderr=log)
    time.sleep(7); at = time.time() * 1000; does(); time.sleep(3)
finally:
    for p in (rec, lamp):
        if p and p.poll() is None:
            p.send_signal(signal.SIGINT)
            try: p.wait(10)
            except subprocess.TimeoutExpired: p.kill()
kinds, felt, told, met, events, faults, moved_ = [], [], [], None, [], set(), []
for line in open(keep + ".jsonl"):
    try: e = json.loads(line); h = e["header"]; b = json.loads(base64.b64decode(e["payload_b64"]))
    except Exception: continue
    t = h["at_unix_ms"] - at
    if t < -50: continue
    if h["topic"] == "controls/touch": kinds.append(("" if b["source"] == "head" else b["source"] + " ") + b["gesture"])
    if h["topic"] == "controls/touch_state": faults |= {s["fault"] for s in b["sources"] if s.get("fault")}
    if h["topic"] == "body/hand" and b.get("pushed"): felt.append(round(t))
    if h["topic"] == "robot/outcome" and b.get("what") == "move.yield": moved_.append(round(t))
    if h["topic"] == "world/state" and b.get("touch"):
        x = (b["touch"].get("source"), b["touch"]["kind"], bool(b["touch"].get("patted")))
        if not told or told[-1] != x: told.append(x)
    if h["topic"] == "world/events": events.append(b["kind"])
met = json.load(open(folder + "/setup/meeting.json")) if os.path.exists(folder + "/setup/meeting.json") else {}
def lines(name):
    at = folder + f"/brain/{name}.asked.jsonl"
    text = open(at).read().replace("\\n", "\n") if os.path.exists(at) else ""
    found = [l.strip() for l in text.split("\n") if ("last touched you" in l or "you were touched" in l or "hand on your head" in l or "patting your head" in l or "pats your head" in l or "pushing your body" in l) and len(l) < 900]
    return list(dict.fromkeys(__import__("re").sub(r"\d+(\.\d+)? (s|min)\b", "N s", l)[:260] for l in found))[:8]
print("RESULT", json.dumps(dict(any_touch=bool(told), thinking=lines("thought"), n=n, kind=kind, name=name, petted=met.get("petted_ms") is not None, gestures=kinds, told=told, pushed=felt[:1], gave_way=moved_[:1], events=[k for k in events if k in ("touch", "hand_on", "hand_off")], faults=sorted(faults))))
