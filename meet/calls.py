"""Each call of the published library once, and each service it names with a harmless request."""
import json, os, time, pai
def go(label, f):
    t = time.monotonic()
    try: r = f(); print(f"ok     {label} {time.monotonic()-t:.1f}s {str(r)[:260]}")
    except Exception as e: print(f"REFUSE {label} {time.monotonic()-t:.1f}s {type(e).__name__}: {' '.join(str(e).split())[:260]}")
c = pai.connect()
for t in ("light/state", "voice/state", "room/presence", "room/activity", "expression/state", "world/state", "air/state", "body/joint_states", "robot/health", "humans/faces/tracked", "mood/state", "light/drawn"):
    go(f"latest {t}", lambda: pai.latest(t, timeout=2))
go("gesture nod, wait", lambda: pai.gesture("nod", wait=True, timeout=20))
for g in ("headshake", "greeting", "laugh", "shy", "stretching"): go(f"gesture {g}", lambda: pai.gesture(g, wait=True, timeout=20))
go("move", lambda: pai.move([[0,0,0,0,0],[6,0,10,0,0],[0,0,0,0,0]], step_ms=800, name="t", wait=True, timeout=20))
def light():
    g = pai.light("blue", 3, seconds=3); time.sleep(1); return dict(shown=g.shown, held=g.held)
go("light blue for 3 s", light); time.sleep(3)
go("say", lambda: pai.say("Hello from the kit.", timeout=30))
go("say exact", lambda: pai.call("voice/say", {"text": "Hello.", "exact": True}, timeout=30))
go("say voice Rachel", lambda: pai.call("voice/say", {"text": "Hello.", "voice": "Rachel"}, timeout=30))
go("think fast", lambda: pai.think_fast("A warm one-line hello", timeout=20))
go("gaze", lambda: pai.call("body/gaze", {"face": {"size": .2, "turned": 0.0, "x": 0.0, "y": -.2}}, timeout=5)); pai.call("body/gaze", {"face": None}, timeout=5) if "body/gaze" in c.services() else None
go("publish light/command", lambda: pai.publish("light/command", {"on": True, "colour": "green", "level": 2})); time.sleep(2)
go("light/state after it", lambda: pai.latest("light/state"))
for s, q in (("actions/tools", {}), ("actions/call", {"name": "light_colour", "args": {"colour": "blue"}}), ("actions/call", {"name": "volume", "args": {}}), ("apps/list", {}), ("apps/logs", {"name": "hello"}), ("eyes/who", {}), ("memory/call", {"op": "status"}), ("robot/socket", {"path": "/run/pai-schedule/call.sock", "line": {"op": "status"}}), ("schedule/call", {"op": "status"}), ("skills/list", {}), ("skills/tools", {}), ("skills/call", {"name": "dance", "args": {"style": "calm"}}), ("tasks/call", {"op": "targets"}), ("think/fast", {"prompt": "hi"}), ("think/slow", {"task": "Check tomorrow's weather"})):
    go(f"service {s} {json.dumps(q)[:60]}", lambda: pai.call(s, q, timeout=20))
c.close()
