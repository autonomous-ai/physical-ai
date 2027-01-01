#!/usr/bin/env python3
"""A released SDK against a lamp, as a stranger's program uses it. One JSON line a case:
{"case","ok","expected","got","s"}. ROBOT, BIN and DIR are set by run.sh; the lamp is virtual. Nothing here mends or tries again."""
import json, os, signal, subprocess, sys, tempfile, threading, time
import pai

if not os.environ.get("ROBOT", "").startswith("127.0.0.1:"):
    sys.exit("ROBOT must be the virtual lamp on this machine, 127.0.0.1:PORT: these checks move a lamp, set its volume and a timer")

OUT = []
def case(name, expected):
    def wrap(fn):
        t = time.monotonic()
        try:
            ok, got = fn()
        except Exception as e:
            ok, got = False, f"{type(e).__name__}: {e}"
        row = {"case": name, "ok": bool(ok), "expected": expected, "got": got, "s": round(time.monotonic() - t, 2)}
        OUT.append(row); print(json.dumps(row, default=str)[:1500], flush=True)
        return fn
    return wrap

lamp = pai.connect(timeout=20)
joints, drawn = [], []
def take(m):
    v = m.get("position") or m.get("positions") or m.get("joints") or m
    joints.append((time.monotonic(), v))
pai.subscribe("body/joint_states", take)
pai.subscribe("light/drawn", lambda m: drawn.append((time.monotonic(), m)))
time.sleep(1.5)

def nums(v):
    if isinstance(v, dict): return [x for x in v.values() if isinstance(x, (int, float)) and not isinstance(x, bool)]
    return [x for x in v if isinstance(x, (int, float))]
def span(since):
    rows = [nums(v) for t, v in list(joints) if t >= since]
    rows = [r for r in rows if r]
    if not rows: return []
    return [round(max(c) - min(c), 4) for c in zip(*rows)]
def moved(since): return max(span(since), default=0)
def light_of(m): return m.get("light", m) if isinstance(m, dict) else m

@case("connect", "topics and services are listed")
def _():
    t, s = [x["topic"] for x in pai.topics()], pai.services()
    return len(t) >= 10 and "voice/say" in s, {"topics": len(t), "services": s, "features": sorted(pai.features() or [])}

@case("joints", "body/joint_states arrives")
def _(): return len(joints) > 3, {"messages in 1.5 s": len(joints), "sample": joints[-1][1] if joints else None}

for g in pai.GESTURES:
    @case(f"gesture {g}", "played, and the joints move")
    def _(g=g):
        t = time.monotonic(); r = pai.gesture(g, timeout=30)
        return moved(t) > 0.01, {"answer": r, "largest joint travel": moved(t), "each": span(t)}
    time.sleep(1.5)

LOOK = [[0,0,0,0,0],[3,0,15,0,0],[0,0,0,0,0],[3,0,-15,0,0],[0,0,0,0,0]]
@case("move by frames", "played; the base turns about 30 degrees side to side")
def _():
    t = time.monotonic(); r = pai.move(LOOK, name="check-look")
    return moved(t) > 0.01, {"answer": r, "each joint's travel": span(t)}
time.sleep(1)
@case("the same move again by its name", "played again")
def _():
    t = time.monotonic(); r = pai.move(LOOK, name="check-look")
    return moved(t) > 0.01, {"answer": r, "each": span(t)}
@case("a move past the reach", "refused with a reason, not silence")
def _():
    try: r = pai.move([[0,0,0,0,0],[0,0,170,0,0],[0,0,0,0,0]], step_ms=1000)
    except pai.LampError as e: return True, f"{type(e).__name__}: {e}"
    except ValueError as e: return True, f"ValueError: {e}"
    return False, {"answer": r}
@case("two moves at once", "the second is played or refused with a reason; neither hangs")
def _():
    got = {}
    def one(n):
        try: got[n] = pai.move(LOOK, name=f"check-{n}", timeout=20)
        except Exception as e: got[n] = f"{type(e).__name__}: {e}"
    a = [threading.Thread(target=one, args=(n,)) for n in ("a", "b")]
    for x in a: x.start(); time.sleep(0.6)
    for x in a: x.join(25)
    return len(got) == 2 and not any("Timeout" in str(v) for v in got.values()), got
time.sleep(1)

@case("light claim", "shown is True, light/drawn turns blue, and goes back after release")
def _():
    before = drawn[-1][1] if drawn else None
    with pai.light("blue", 3) as glow:
        time.sleep(1); during = drawn[-1][1] if drawn else None
    time.sleep(2); after = drawn[-1][1] if drawn else None
    return glow.shown is True and "blue" in json.dumps(during), {"shown": glow.shown, "before": before, "during": during, "after": after}
@case("light in every colour", "each is shown")
def _():
    got = {}
    for c in pai.COLOURS:
        with pai.light(c, 2) as g: got[c] = g.shown
    return all(v is True for v in got.values()), got
@case("light setting", "light/command changes light/state")
def _():
    was = pai.latest("light/state", timeout=2)
    pai.publish("light/command", {"on": True, "colour": "green", "level": 4}); time.sleep(1.5)
    now = pai.latest("light/state", timeout=2)
    if isinstance(was, dict): pai.publish("light/command", {k: was[k] for k in ("on", "colour", "level") if k in was})
    return isinstance(now, dict) and now.get("colour") == "green" and now.get("level") == 4, {"was": was, "now": now}

@case("pixels drawn by the program", "a light/request with 32 pixels is taken: light/reached names it")
def _():
    st = pai.latest("expression/state", timeout=3)["stamp"]; got = []
    src = "skill:check-pixels"
    subs = [pai.subscribe(t, lambda m, t=t: got.append((t, m))) for t in ("light/reached", "light/outranked")]
    time.sleep(.3)
    pai.publish("light/request", {"claim": {"source": src, "priority": "skill", "clock_id": st["clock_id"], "until_us": st["at_us"] + 4_000_000}, "light": {"on": True, "colour": "red", "level": 3}, "pixels": [[255, 0, 0] if i % 2 else [0, 0, 255] for i in range(32)]})
    time.sleep(2.5); [s.close() for s in subs]
    mine = [g for g in got if src in json.dumps(g[1])]
    return any(t == "light/reached" for t, _ in mine), {"ring said": mine[:3], "drawn": drawn[-1][1] if drawn else None}

def action(name, args=None): return pai.call("actions/call", {"name": name, "args": args or {}}, timeout=15)
@case("actions listed", "volume, light and timer functions are there")
def _():
    t = [x["name"] for x in pai.call("actions/tools", {})["tools"]]
    want = {"light_colour", "set_timer", "set_reminder"}
    return want <= set(t), {"missing": sorted(want - set(t)), "all": t}
@case("volume up and down", "each answers ok and speaker/volume follows")
def _():
    a = pai.latest("speaker/volume", timeout=2); u = action("volume_down"); time.sleep(1)
    b = pai.latest("speaker/volume", timeout=2); d = action("volume_up"); time.sleep(1); c = pai.latest("speaker/volume", timeout=2)
    return u.get("ok") and d.get("ok") and a != b, {"before": a, "down": u, "then": b, "up": d, "last": c}
@case("light colour by action", "answers ok; light/state is orange")
def _():
    r = action("light_colour", {"colour": "orange"}); time.sleep(1); s = pai.latest("light/state", timeout=2)
    return r.get("ok") and (s or {}).get("colour") == "orange", {"answer": r, "state": s}

@case("schedule status", "ok with a store and a revision")
def _():
    r = pai.call("schedule/call", {"op": "status"}); return r.get("ok") is True and "store_id" in r, r
@case("timer by action, seen in the schedule, comes due", "set, listed, and schedule/due names it within 12 s")
def _():
    due = []; sub = pai.subscribe("schedule/due", lambda m: due.append(m))
    r = action("set_timer", {"text": "check", "seconds": 6}) ; l = pai.call("schedule/call", {"op": "list"})
    end = time.monotonic() + 12
    while time.monotonic() < end and not any(d.get("pending") or d.get("items") or d.get("due") for d in due[1:]): time.sleep(.25)
    sub.close(); return r.get("ok") and any(d.get("pending") for d in due), {"set": r, "list": l, "due": [d for d in due if d.get("pending")][:2] or due[-1:]}
@case("timer by schedule/call set, then cancel", "set answers an id; cancel answers cancelled")
def _():
    st = pai.call("schedule/call", {"op": "status"}); g = {"store_id": st["store_id"], "revision": st["revision"], "request_id": f"check-{int(time.time())}"}
    s = pai.call("schedule/call", {"op": "set", "guard": g, "text": "check", "when": {"kind": "after", "seconds": 600}})
    if not s.get("ok"): return False, {"set": s}
    i = s.get("id") or (s.get("item") or {}).get("id"); st = pai.call("schedule/call", {"op": "status"})
    c = pai.call("schedule/call", {"op": "cancel", "id": i, "guard": {"store_id": st["store_id"], "revision": st["revision"], "request_id": f"check-c{int(time.time())}"}})
    return c.get("ok") is True, {"set": s, "cancel": c}

@case("say", "outcome spoken")
def _():
    r = pai.say("Hello from a program"); return r.get("outcome") == "spoken", r
def sim(*a): subprocess.run([os.environ["BIN"] + "/pai-sim", *a, os.environ["DIR"]], capture_output=True)
for who, wait in (("1", 4), ("0", 9)):
    sim("people", who); time.sleep(wait)
    for x in (0.6, -0.6):
        @case(f"body/gaze to x={x}, {'someone' if who == '1' else 'nobody'} in view", "sent, and the base turns to it (6 s of asks; body/mood asks for the listening mood, which on Brain v3 the voice's own state outranks within a step)")
        def _(x=x):
            t = time.monotonic(); r = []; quiet = span(t - 2); moods = []
            while time.monotonic() - t < 6:
                moods.append(pai.call("body/mood", {"mood": "listening", "level": 2}, timeout=2))
                r.append(pai.call("body/gaze", {"face": {"x": x, "y": 0.0, "size": 0.3, "turned": 0}}, timeout=2)); time.sleep(.2)
            got = span(t); pai.call("body/gaze", {"face": None}, timeout=2)
            return all(a.get("sent") for a in r) and got[0] > 0.05, {"asked": len(r), "answer": r[-1], "mood answer": moods[-1], "base turned (rad)": got[0] if got else None, "each": got, "2 s before": quiet}
sim("people", "1"); time.sleep(3)

CHILD = '''import pai,time,sys
pai.connect(timeout=10)
g=pai.light("purple",3); print("shown",g.shown,flush=True)
pai.move([[0,0,0,0,0]]+[[3,0,12,0,0],[3,0,-12,0,0]]*4+[[0,0,0,0,0]],step_ms=1000,name="check-long",wait=False)
time.sleep(60)'''
for how, sig in (("Ctrl-C", signal.SIGINT), ("killed", signal.SIGKILL)):
    @case(f"a program ends ({how})", "its light goes back within 12 s")
    def _(sig=sig):
        p = subprocess.Popen([sys.executable, "-u", "-c", CHILD], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        first = p.stdout.readline(); time.sleep(2); during = drawn[-1][1] if drawn else None
        t = time.monotonic(); p.send_signal(sig); rest = p.communicate(timeout=10)[0]
        while time.monotonic() - t < 15 and "purple" in json.dumps(drawn[-1][1] if drawn else None): time.sleep(.1)
        gone = round(time.monotonic() - t, 1)
        t2 = time.monotonic(); time.sleep(3)
        return "purple" in json.dumps(during) and gone < 12, {"child": first.strip(), "exit": p.returncode, "said": rest[-300:], "during": during, "light back after s": gone, "joints still travelling after": span(t2)}

@case("deploy, logs, stop, remove", "each works; its output is in the logs (the virtual lamp deploys nothing: false there says nothing of a real one)")
def _():
    with tempfile.TemporaryDirectory() as d:
        open(os.path.join(d, "main.py"), "w").write("import pai,time\npai.connect()\nprint('hello deployed',pai.deployed(),flush=True)\npai.light('green',2)\ntime.sleep(60)\n")
        a = pai.deploy(d, "check-app"); time.sleep(5); lines = [l.get("line") for l in pai.logs("check-app")]
        ls = pai.apps(); s = pai.stop_app("check-app"); r = pai.remove_app("check-app")
    return any("hello deployed" in (l or "") for l in lines), {"deploy": a, "lines": lines, "ls": ls, "stop": s, "remove": r}

bad = [r["case"] for r in OUT if not r["ok"]]
print(json.dumps({"summary": f"{len(OUT) - len(bad)}/{len(OUT)} as expected", "not": bad}), flush=True)
pai.close()
