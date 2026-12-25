"""The whole way of a piece of work on the virtual lamp, with the real programs: goal at pai-tasks -> page from pai-skills -> Hermes ->
the tool server -> pai-control's door -> pai-act -> the body. Stand-ins: the body's motors, the talk (this asks `pai-act` in its name) and, but for REAL=1, the model.
MODE=dance: whole; one more, stopped in the third move; one more after it. MODE=search: "look for things" by its page, asked of pai-tasks itself."""
import json, os, shutil, signal, subprocess, sys, tempfile, threading, time
signal.signal(signal.SIGALRM, lambda *_: sys.exit("too long")); signal.alarm(int(os.environ.get('MOST', '280')))
os.environ["DRY"], os.environ["PAI_SIM_SPEAKER"] = "" if os.environ.get("REAL") else "1", "silent"; HERE = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [HERE, HERE + "/three"]
SDK, BIN = os.environ["PAI_SDK"], os.environ["BIN"]; sys.path.insert(0, os.environ["SDK"])
import hermes_side as h, on_the_body as b
from robot import now_us
CFG = os.environ.get("CFG", HERE + "/way"); said, t0 = [], time.monotonic()
def model(messages, tools):
    u = max(i for i, m in enumerate(messages) if m["role"] == "user"); words = str(messages[u]["content"]); told = [str(m["content"]) for m in messages[u:] if m["role"] == "tool"]
    if told: said.append((round(time.monotonic() - t0, 2), told[-1].split("\n\n")[-1].replace("</untrusted_tool_result>", "").strip()[:200]))
    call = lambda tool, **a: {"content": None, "tool_calls": [{"index": 0, "id": f"c{len(messages)}", "type": "function", "function": {"name": "mcp__robot__" + tool, "arguments": json.dumps(a)}}]}
    if not told: said.append(("page came", "[Skill directory:" in words))
    if os.environ.get("MODE", "search") == "search":
        if told: return {"content": "I can't look around right now."}
        return call("look", at="desk")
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
    shutil.copytree(os.environ["REPO"] + "/skills/look-for-things", f"{folder}/skills/look-for-things"); shutil.copy(HERE + "/pages/look-for-things/SKILL.md", f"{folder}/skills/look-for-things/SKILL.md")
    open(f"{folder}/skills-state/camera", "w").write("look-for-things\n")
    sim, bus = b.lamp(folder, 8961); g = tasks = None
    try:
        print("the lamp stands; the door:", os.path.exists(door))
        g = H(lambda k, w: None, others=False, tools=("robot",), eager=True, server="x", folders=(folder,))
        open(f"{folder}/key", "w").write(g.key); os.chmod(f"{folder}/key", 0o600); open(f"{folder}/harness", "w").write("#!/bin/sh\necho '{\"signedIn\":false}'\n"); os.chmod(f"{folder}/harness", 0o700)
        json.dump({"version": 1, "targets": {"lamp": {"machine_id": "0123456789abcdef" * 2, "project": "~/harnesses/pai-tasks/lamp", "engine": "hermes"}}}, open(f"{folder}/targets.json", "w")); os.chmod(f"{folder}/targets.json", 0o600)
        boot = subprocess.run(["sysctl", "-n", "kern.bootsessionuuid"], capture_output=True, text=True).stdout.strip(); log = open(f"{folder}/pai-tasks.log", "wb")
        tasks = subprocess.Popen([f"{BIN}/pai-tasks", "serve", "--boot-id", boot, "--enable", "--watch", "--progress", "--reply-named", "--bus-root", bus_dir, "--dir", f"{folder}/store", "--socket", f"{folder}/tasks/r", "--voice-socket", f"{folder}/tasks/v", "--targets", f"{folder}/targets.json", "--harness", f"{folder}/harness"],
            env={"PATH": "/usr/bin:/bin", "HOME": folder, "PAI_TASKS_DESK_HERMES_URL": f"http://127.0.0.1:{g.port}", "PAI_TASKS_DESK_HERMES_KEY": f"{folder}/key"}, stdin=subprocess.DEVNULL, stdout=log, stderr=log)
        for pid, unit in ((tasks.pid, "pai-tasks.service"), (g.process.pid, "pai-hermes-gateway.service")): subprocess.run([f"{BIN}/q2_ask_skill", bus_dir, "part", str(pid), unit], check=True)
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
                import sqlite3; KEPT = {}
                def look():
                    try: KEPT.update({r[0]: r[1:] for r in sqlite3.connect(f"file:{g.home}/state.db?mode=ro", uri=True, timeout=.2).execute("select id, session_id, role, substr(coalesce(content,''),1,700), substr(coalesce(tool_calls,''),1,3000) from messages")})
                    except sqlite3.Error: pass
                PAGE = open(os.environ["SKILL"] + "/SKILL.md").read().strip(); NAME = os.path.basename(os.environ["SKILL"]); PAGE = PAGE.split("---", 2)[2].strip() if os.environ.get("NO_HEAD") else PAGE
                wrap = lambda words: f'[IMPORTANT: The user has invoked the "{NAME}" skill, indicating they want you to follow its instructions. The full skill content is loaded below.]\n\n{PAGE}\n\n[Skill directory: /var/lib/pai-skills/skills/{NAME}]\n\nThe user has provided the following instruction alongside the skill invocation: {words}'
                for k in range(int(os.environ.get("LIGHT", "0"))):
                    line = f"line-l{k}"; subprocess.run([*bus.command, "pub", "call/verdict", "latest", json.dumps({"line": line, "called": {"open": True, "why": "name"}, "waited_ms": 0, "at_us": now_us(), "kind": "start"}), "--type", "pai_msgs/CallVerdict"], check=True, capture_output=True); time.sleep(.3)
                    print("LIGHT", json.dumps(bus.call("act/ask", "pai_msgs/ActAsk", {"id": f"l{k}", "at_us": now_us(), "cause": line, "from": "talk", "asked_by": line, "action": {"kind": "light", "what": "on" if k == 0 else "brighter", "args": {}}})), flush=True); time.sleep(.8)
                for n, words in enumerate(os.environ["WORDS"].split("|"), 1):
                    stopped, words = words.startswith("STOP "), words.removeprefix("STOP "); o, y = f"line-{n}a", f"line-{n}b"
                    def called(line): subprocess.run([*bus.command, "pub", "call/verdict", "latest", json.dumps({"line": line, "called": {"open": True, "why": "name"}, "waited_ms": 0, "at_us": now_us(), "kind": "start"}), "--type", "pai_msgs/CallVerdict"], check=True, capture_output=True); time.sleep(.3)
                    called(o); offered = ask(f"w{n}", o, {}, work=wrap(words)); time.sleep(.3); called(y); since = time.monotonic(); got = ask(f"w{n}s", y, {"start": f"w{n}"}); s = None
                    moves = lambda: [now["what"] for k, (t, now) in enumerate(heads(since)) if now.get("what") and now["what"] != "look_at_face"]
                    while time.monotonic() - since < 60 and not ends(since, "run"):
                        if stopped and s is None and len(ends(since, "move.")) - sum(v["what"] == "move.look_at_face" for _, v in ends(since, "move.")) >= 1 and moves(): time.sleep(.6); s = time.monotonic(); bus.call("gate/ask_stop", "pai_msgs/GateAskStop", {"line": f"stop-{n}", "said_us": now_us()})
                        time.sleep(.03); look()
                    look(); time.sleep(1); look(); first = next((round(t - since, 2) for t, now in heads(since) if now.get("what") and now["what"] != "look_at_face"), None)
                    asked = [(round(t - since, 2), v.get("from"), (v.get("action") or {}).get("kind"), (v.get("action") or {}).get("what"), (v.get("action") or {}).get("args")) for t, k, v in events if k == "act/request" and t > since and v.get("from") not in ("attention", "gate", "talk")]
                    print("PLAY", json.dumps({"words": words, "answer": got, "offered": offered, "first": first, "stop": s and round(s - since, 2), "asked": asked, "ends": [(v["what"], v["outcome"], v.get("why"), round(t - since, 2)) for t, k, v in events if k == "robot/outcome" and t > since and v["what"] != "move.look_at_face"], "said": [v for t, k, v in events if k in ("brain/reply", "tasks/progress") and t > since][-2:], "still": s and round(body.still(s) - s, 2)}), flush=True)
                    for k in sorted(KEPT): print("MSG", n, json.dumps(KEPT[k]), flush=True)
                    KEPT.clear(); time.sleep(2)
            else:
                r = subprocess.run([f"{BIN}/q2_ask_skill", bus_dir, "look-for-things"], capture_output=True, text=True, timeout=60); print(r.stdout[-900:], r.stderr[-300:])
            print("first moved:", (body.first_moved(at) or float("nan")) - at)
        print("told:", *said, sep="\n  "); print("robot:", *[(round(t - t0, 2), n, {k: v.get(k) for k in ("from", "what", "outcome", "why", "task", "action")}) for t, n, v in events if n != "act/now"][:int(os.environ.get("SHOW", "20"))], sep="\n  ")
    finally:
        for p in ([tasks] if tasks else []): p.terminate()
        if g: g.close()
        if os.environ.get("LOGS"):
            for n in ("sim.log", "skills.log", "pai-tasks.log"):
                if os.path.exists(f"{folder}/{n}"): print("==", n, open(f"{folder}/{n}", errors="replace").read()[-2200:])
        os.killpg(sim.pid, signal.SIGTERM); sim.wait(20)
