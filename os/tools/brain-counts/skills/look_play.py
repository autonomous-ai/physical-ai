"""A skill started through `pai-act` by its name, whole, on the virtual lamp with the real programs, asked three times: whole; stopped in its
third move; whole again. Stand-ins: the body's motors, the talk (this asks `pai-act` in its name) and, but for REAL=1, the model, which goes on
asking for the rest of its moves after a refusal, as the real one does (8057922140). ROW: `run` is how the work itself ended, seconds from the start."""
import json, os, shutil, signal, subprocess, sys, tempfile, threading, time
signal.signal(signal.SIGALRM, lambda *_: sys.exit("too long")); signal.alarm(420)
os.environ["DRY"], os.environ["PAI_SIM_SPEAKER"] = "" if os.environ.get("REAL") else "1", "silent"; HERE = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [HERE, HERE + "/three"]
SDK, BIN = os.environ["PAI_SDK"], os.environ["BIN"]; sys.path.insert(0, os.environ["SDK"])
import hermes_side as h, on_the_body as b
from robot import now_us
SKILL = os.environ.get("SKILL", HERE + "/way/look-for-things").rstrip("/"); NAME = os.path.basename(SKILL); WORDS = os.environ.get("WORDS", "Where are my keys?"); CFG = os.environ.get("CFG", HERE + "/way"); said, t0 = [], time.monotonic()
def model(messages, tools):
    u = max(i for i, m in enumerate(messages) if m["role"] == "user"); words = str(messages[u]["content"]); told = [str(m["content"]) for m in messages[u:] if m["role"] == "tool"]
    if told: said.append((round(time.monotonic() - t0, 2), told[-1].split("\n\n")[-1].replace("</untrusted_tool_result>", "").strip()[:200]))
    call = lambda tool, **a: {"content": None, "tool_calls": [{"index": 0, "id": f"c{len(messages)}", "type": "function", "function": {"name": "mcp__robot__" + tool, "arguments": json.dumps(a)}}]}
    if not told: said.append(("page came", "[Skill directory:" in words))
    if os.environ.get("LOOKS"):  # one look after another, whatever it sees
        places = os.environ["LOOKS"].split(","); return call("look", at=places[len(told)]) if len(told) < len(places) else {"content": "I can't see them from here."}
    if os.environ.get("MODE", "search") == "search":
        if len(told) == 1 and not os.environ.get("PLAY"): return call("move", moves=[{"name": m} for m in b.DANCE])
        if told and "wasn't done: stop" in told[-1] and len(told) < 8: time.sleep(1.5); return call("move", moves=[{"name": "nod"}])
        if told: return {"content": "I can't look around right now."}
        return call("move", moves=[{"name": m} for m in b.DANCE]) if os.environ.get("PLAY") else call("look", at="desk")
    if len(told) == 1 and "wasn't done" in told[0]: return call("move", moves=[{"name": "nod"}])
    if told: return {"content": "Done."}
    return call("move", moves=[{"name": m} for m in b.DANCE])
h.pretend = model
class H(h.Hermes):
    def start(self):
        c = json.load(open(CFG + "/c.json")); mine = json.load(open(self.home + "/config.yaml"))
        c["model"], c["providers"] = mine["model"], mine["providers"]; c["skills"]["external_dirs"] = []
        r = c["mcp_servers"]["robot"]; r["command"] = os.path.join(os.path.dirname(self.program), "python"); r["env"] = {**r["env"], "PYTHONPATH": SDK, "PAI_CONTROL_SOCKET": door}
        json.dump(c, open(self.home + "/config.yaml", "w")); shutil.copytree(CFG + "/plugins", self.home + "/plugins"); return super().start()
os.makedirs(os.path.expanduser("~/.lampsim"), exist_ok=True)
with tempfile.TemporaryDirectory(prefix="ow", ignore_cleanup_errors=True, dir=os.path.expanduser("~/.lampsim")) as folder:
    door, bus_dir = f"{folder}/run/c.sock", f"{folder}/bus"
    os.environ.update(PAI_CONTROL_RUN_SOCKET_USER="same-user", Q2_RUN_SOCKET=door, Q2_BUS_ROOT=bus_dir)
    for d in ("skills", "skills-state", "store", "tasks"): os.mkdir(f"{folder}/{d}", 0o700)
    shutil.copytree(SKILL, f"{folder}/skills/{NAME}")
    open(f"{folder}/skills-state/camera", "w").write(NAME + "\n")
    sim, bus = b.lamp(folder, 8961); g = tasks = eyes = None
    try:
        print("the lamp stands; the door:", os.path.exists(door))
        g = H(lambda k, w: None, others=False, tools=("robot",), eager=True, server="x", folders=(folder,))
        open(f"{folder}/key", "w").write(g.key); os.chmod(f"{folder}/key", 0o600); open(f"{folder}/harness", "w").write("#!/bin/sh\necho '{\"signedIn\":false}'\n"); os.chmod(f"{folder}/harness", 0o700)
        json.dump({"version": 1, "targets": {"lamp": {"machine_id": "0123456789abcdef" * 2, "project": "~/harnesses/pai-tasks/lamp", "engine": "hermes"}}}, open(f"{folder}/targets.json", "w")); os.chmod(f"{folder}/targets.json", 0o600)
        boot = subprocess.run(["sysctl", "-n", "kern.bootsessionuuid"], capture_output=True, text=True).stdout.strip(); log = open(f"{folder}/pai-tasks.log", "wb")
        tasks = subprocess.Popen([f"{BIN}/pai-tasks", "serve", "--boot-id", boot, "--enable", "--watch", "--progress", "--reply-named", "--bus-root", bus_dir, "--dir", f"{folder}/store", "--socket", f"{folder}/tasks/r", "--voice-socket", f"{folder}/tasks/v", "--targets", f"{folder}/targets.json", "--harness", f"{folder}/harness"],
            env={"PATH": "/usr/bin:/bin", "HOME": folder, "PAI_TASKS_DESK_HERMES_URL": f"http://127.0.0.1:{g.port}", "PAI_TASKS_DESK_HERMES_KEY_FILE": f"{folder}/key"}, stdin=subprocess.DEVNULL, stdout=log, stderr=log)
        for pid, unit in ((tasks.pid, "pai-tasks.service"), (g.process.pid, "pai-hermes-gateway.service")): subprocess.run([f"{BIN}/q2_ask_skill", bus_dir, "part", str(pid), unit], check=True)
        if os.environ.get("EYES"): eyes = subprocess.Popen([f"{BIN}/q2_eyes", bus_dir, os.environ["EYES"]], stdout=open(f"{folder}/eyes.log", "wb"), stderr=subprocess.STDOUT)
        body, events = b.Body(bus), []; taps = [bus.follow(t, lambda v, t=t: events.append((time.monotonic(), t, v))) for t in ("robot/outcome", "act/request", "act/now", "brain/reply", "tasks/progress")]
        time.sleep(7); t0 = time.monotonic()
        for _ in range(1):
            if os.environ.get("STOP"): threading.Timer(5, lambda: (events.append((time.monotonic(), "STOP", {})), bus.call("gate/ask_stop", "pai_msgs/GateAskStop", {"line": "stop-1", "said_us": now_us()}))).start()
            at = time.monotonic()
            if os.environ.get("MODE") == "dance":
                ask = lambda id, line, args, **k: bus.call("act/ask", "pai_msgs/ActAsk", {"id": id, "at_us": now_us(), "cause": line, "from": "talk", "action": {"kind": "task", "what": "work", "args": args}, **k})
                ends = lambda since, what: [(t, v) for t, n, v in events if n == "robot/outcome" and t > since and str(v.get("what")).startswith(what)]
                heads = lambda since: [(t, (v.get("head") or {}).get("now") or {}) for t, n, v in events if n == "act/now" and t > since]
                row = {}
                def begin(n):
                    o, y = f"line-{n}a", f"line-{n}b"
                    def called(line): subprocess.run([*bus.command, "pub", "call/verdict", "latest", json.dumps({"line": line, "called": {"open": True, "why": "name"}, "waited_ms": 0, "at_us": now_us(), "kind": "start"}), "--type", "pai_msgs/CallVerdict"], check=True, capture_output=True); time.sleep(.3)
                    called(o); row[f"{n} offered"] = ask(f"w{n}", o, {}, work=f"Do a little dance: {', '.join(b.DANCE)}."); time.sleep(.3); called(y)
                    since = time.monotonic(); got = ask(f"w{n}s", y, {"start": f"w{n}"}); return since, got
                def over(since, what, most):
                    while time.monotonic() - since < most and not ends(since, what): time.sleep(.05)
                    return [(v["what"], v["outcome"], v.get("why"), round(t - since, 2)) for t, v in ends(since, "move.") + ends(since, "run") if v["what"] != "move.look_at_face"]
                bob = lambda since: next((round(t - since, 2) for t, now in heads(since) if now.get("what") == "bob"), None)
                since, got = begin(1); row["1 whole"] = over(since, "run", 90); row["1 begun"] = bob(since); row["1 asked"] = got
                time.sleep(2); since, got = begin(2)
                while not any(now.get("what") == "look_left" for _, now in heads(since)) and time.monotonic() - since < 60: time.sleep(.02)
                time.sleep(.7); s = time.monotonic(); row["stop said"] = bus.call("gate/ask_stop", "pai_msgs/GateAskStop", {"line": "stop-1", "said_us": now_us()}); row["stop asked took"] = round(time.monotonic() - s, 2)
                time.sleep(6); row["2 stopped"] = [(v["what"], v["outcome"], v.get("why"), round(t - s, 2)) for t, v in ends(s, "move.") + ends(s, "run")]; row["2 still after"] = round(body.still(s) - s, 2)
                row["2 head acts begun after the stop"] = [now["what"] for t, now in heads(s + .1) if now.get("what")]
                since, got = begin(3); row["3 asked"] = got; row["3 whole"] = over(since, "run", 90); row["3 begun"] = bob(since)
                print("ROW", json.dumps(row))
            else:
                rows = []; import sqlite3; KEPT = {}
                def look():
                    try: KEPT.update({r[0]: r[1:] for r in sqlite3.connect(f"file:{g.home}/state.db?mode=ro", uri=True, timeout=.2).execute("select id, session_id, role, substr(coalesce(content,''),1,1500), substr(coalesce(tool_calls,''),1,2000) from messages")})
                    except sqlite3.Error: pass
                for n in range(1, 1 + int(os.environ.get("ASKS", "3"))):
                    line = f"line-k{n}"
                    subprocess.run([*bus.command, "pub", "call/verdict", "latest", json.dumps({"line": line, "called": {"open": True, "why": "name"}, "waited_ms": 0, "at_us": now_us(), "kind": "start"}), "--type", "pai_msgs/CallVerdict"], check=True, capture_output=True); time.sleep(float(os.environ.get("LINE_WAIT", "1.5")))
                    since = time.monotonic()
                    got = bus.call("act/ask", "pai_msgs/ActAsk", {"id": f"k{n}", "at_us": now_us(), "cause": line, "from": "talk", "action": {"kind": "task", "what": "work", "args": {"skill": NAME}}, "work": WORDS})
                    took = round(time.monotonic() - since, 3)
                    heads = lambda: [(t, (v.get("head") or {}).get("now") or {}) for t, m, v in events if m == "act/now" and t > since]
                    ends = lambda: [(v["what"], v["outcome"], v.get("why"), round(t - since, 2)) for t, m, v in events if m == "robot/outcome" and t > since and v["what"] != "move.look_at_face"]
                    stop = None
                    while got.get("turn") != "refused" and time.monotonic() - since < 60 and not any(e[0].startswith("run") for e in ends()):
                        if n == 2 and stop is None and any(now.get("what") == "look_left" for _, now in heads()): time.sleep(.5); stop = round(time.monotonic() - since, 2); bus.call("gate/ask_stop", "pai_msgs/GateAskStop", {"line": "stop-1", "said_us": now_us()})
                        if stop and time.monotonic() - since > stop + 40: break
                        time.sleep(.05); look()
                    look(); time.sleep(1); look()
                    first = next((round(t - since, 2) for t, now in heads() if now.get("what") == "bob"), None)
                    rows.append({"n": n, "answer": got, "answered_s": took, "bob_s": first, "stop_s": stop, "ends": ends()}); time.sleep(2)
                for r in rows: print("ROW", json.dumps(r))
            for k in sorted(KEPT): print("MSG", json.dumps(KEPT[k]), flush=True)
            for t, m, v in events:
                if m in ("brain/reply", "tasks/progress") and t > at: print("SAID", round(t - at, 2), m, json.dumps(v)[:900], flush=True)
            print("first moved:", (body.first_moved(at) or float("nan")) - at)
        print("told:", *said, sep="\n  "); print("robot:", *[(round(t - t0, 2), n, {k: v.get(k) for k in ("from", "what", "outcome", "why", "task", "action")}) for t, n, v in events if n != "act/now"][:int(os.environ.get("SHOW", "20"))], sep="\n  ")
    finally:
        for p in (tasks, eyes):
            if p: p.terminate()
        if g: g.close()
        if os.environ.get("LOGS"):
            for n in ("eyes.log", "sim.log", "skills.log", "pai-tasks.log"):
                if os.path.exists(f"{folder}/{n}"): print("==", n, open(f"{folder}/{n}", errors="replace").read()[-9000:])
        os.killpg(sim.pid, signal.SIGTERM); sim.wait(20)
