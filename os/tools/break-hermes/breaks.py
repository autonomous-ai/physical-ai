"""The lamp's plugin and the real pai.agent_tools, against a door that does what each case wants. One case a process."""
import importlib.util, json, os, signal, subprocess, sys, tempfile, threading, time, types
ROOT, CASE = sys.argv[1], sys.argv[2]
sys.path[:0] = [ROOT + "/sdk/python/src", ROOT + "/sdk/python/vendor"]
from websockets.sync.server import unix_serve
SOCK = tempfile.mkdtemp(prefix="hb", dir="/tmp") + "/s"
asked, release, wild = [], threading.Event(), {"big": 0, "drop": False}
lines = []
def one(ws):
    lines.append(ws)
    def tell(f):
        if f["op"] == "hello": ws.send(json.dumps({"re": f["id"], "ok": True})); return
        asked.append((f["task"], f["name"]))
        if f["name"] == "ask_person": release.wait(60)
        a = {"ok": True, "result": {"task": f["task"]}}
        if f["name"] == "see": a["pictures"] = ["QUJD" * max(1, wild["big"] // 4)]
        try: ws.send(json.dumps({"re": f["id"], "ok": True, "answer": a}))
        except Exception: pass
    try:
        for line in ws: threading.Thread(target=tell, args=(json.loads(line),), daemon=True).start()
    except Exception: pass
server = unix_serve(one, SOCK); threading.Thread(target=server.serve_forever, daemon=True).start()
halted = set(); interrupt = types.ModuleType("tools.interrupt"); interrupt.is_interrupted = lambda: threading.get_ident() in halted
sys.modules["tools"], sys.modules["tools.interrupt"] = types.ModuleType("tools"), interrupt
spec = importlib.util.spec_from_file_location("lamp_task", ROOT + "/os/crates/tasks/src/hermes_plugin.py"); plugin = importlib.util.module_from_spec(spec); spec.loader.exec_module(plugin)
begun, real = [], subprocess.Popen
def popen(command, **rest):
    rest["env"] = {**rest["env"], "PYTHONPATH": os.pathsep.join(sys.path[:2]), "PAI_CONTROL_SOCKET": SOCK}
    begun.append(real([sys.executable, *command[1:]], **rest)); return begun[-1]
plugin.subprocess = types.SimpleNamespace(Popen=popen, PIPE=subprocess.PIPE)
plugin.SDK = ROOT + "/sdk/python/src"; tools = {}; robots = []
make = plugin.Robot
class Seen(make):
    def __init__(self): super().__init__(); robots.append(self)
plugin.Robot = Seen
plugin.register(types.SimpleNamespace(register_tool=lambda name, handler, **_: tools.__setitem__(name[12:], handler)))
class Job(threading.Thread):
    def __init__(self, job, name, args=None): super().__init__(daemon=True); self.job, self.tool, self.args, self.said, self.took = job, name, args or {}, None, None; self.start()
    def run(self):
        self.me = threading.get_ident(); t = time.monotonic()
        try: self.said = tools[self.tool](self.args, session_id=f"work-{self.job}-1")
        except BaseException as e: self.said = f"{type(e).__name__}: {e}"
        self.took = time.monotonic() - t
    def end(self, within): self.join(within); return f"{self.tool} of job {self.job}: " + ("STILL WAITING after %.0f s" % within if self.is_alive() else f"{self.took:.1f} s {str(self.said)[:150]}")
def out(*a): print(CASE, "|", *a, flush=True)
def wait(what, s=8):
    t = time.time()
    while not what() and time.time() - t < s: time.sleep(.02)
if CASE == "two":
    a = Job(3, "ask_person", {"question": "Which Tom?"}); wait(lambda: asked); out(Job(4, "account", {}).end(5)); out(Job(5, "see").end(5)); release.set(); out(a.end(5))
if CASE == "stop":
    a = Job(3, "ask_person", {"question": "?"}); b = Job(4, "ask_person", {"question": "?"}); wait(lambda: len(asked) == 2); halted.add(a.me); out(a.end(3)); out(Job(5, "light", {}).end(5)); release.set(); out(b.end(5)); time.sleep(.3); out("left waiting", len(robots[0]._waiting))
if CASE == "killed":
    q = [Job(n, "ask_person", {"question": "?"}) for n in (3, 4, 5)]; wait(lambda: len(asked) == 3); os.kill(begun[-1].pid, signal.SIGKILL); [out(j.end(5)) for j in q]
    many = [Job(n, "light", {}) for n in range(10, 30)]; [j.join(10) for j in many]; out("20 at once after it:", sum("result" in str(j.said) for j in many), "answered, programs begun", len(begun))
if CASE == "killed-writing":
    a = Job(3, "account", {"service": "gmail", "what": "send"}); out(a.end(5))
    import types as t; f = tools["move"]; b = Job(4, "ask_person", {"question": "send it?"}); wait(lambda: len(asked) == 2); os.kill(begun[-1].pid, signal.SIGKILL); out("what the model reads:", b.end(5))
if CASE == "frozen":
    out(Job(3, "light", {}).end(5)); os.kill(begun[-1].pid, signal.SIGSTOP); a = Job(3, "ask_person", {"question": "x" * 200_000}); time.sleep(.5); b = Job(4, "stop"); time.sleep(.5); halted.update({a.me, b.me}); out("the lamp stops both:", a.end(4)); out(b.end(4)); os.kill(begun[-1].pid, signal.SIGCONT)
if CASE == "frozen-small":
    out(Job(3, "light", {}).end(5)); os.kill(begun[-1].pid, signal.SIGSTOP); a = Job(3, "light"); time.sleep(.5); halted.add(a.me); keep = Job(9, "light"); out("the lamp stops it:", a.end(4)); halted.clear(); out("nobody stops it:", Job(4, "light").end(6)); out("nor another", Job(5, "stop").end(3)); os.kill(begun[-1].pid, signal.SIGCONT)
if CASE == "noise":
    a = Job(3, "ask_person", {"question": "?"}); wait(lambda: asked); r = robots[0]; p = r._process
    # A line that is no message, as a library's own print to the file would be.
    class Noisy:
        stdout = iter([b"warning: something\n"])
        def wait(self): return 0
    t = threading.Thread(target=r._read, args=(Noisy(), r._waiting), daemon=True)
    threading.excepthook = lambda e: out("the reading thread ends:", e.exc_type.__name__); t.start(); t.join(2); out("while the program is alive:", p.poll() is None)
if CASE == "picture":
    for big in (900_000, 1_500_000, 6_000_000): wild["big"] = big; s = Job(6, "see"); s.join(15); out(big, "bytes:", ("a picture of %d" % len(s.said["content"][1]["image_url"]["url"])) if isinstance(s.said, dict) else s.end(0.1))
    out("and after it", Job(7, "light", {}).end(5))
if CASE == "door":
    a = Job(3, "ask_person", {"question": "?"}); wait(lambda: asked); server.shutdown(); [c.socket.shutdown(2) for c in lines]
    out("pai-control goes:", a.end(4)); os.path.exists(SOCK) and os.unlink(SOCK); out(Job(4, "light", {}).end(5)); s2 = unix_serve(one, SOCK); threading.Thread(target=s2.serve_forever, daemon=True).start(); out("it is back:", Job(4, "light", {}).end(5))
if CASE == "odd":
    for sid in ("work-3-1", "work-3", "work-3-1-sub", "", None, "work-٣-1"):
        try: out(repr(sid), str(tools["light"]({"_task": 9}, session_id=sid))[:110])
        except BaseException as e: out(repr(sid), type(e).__name__, e)
    out("args None:", end := None)
    try: out(str(tools["light"](None, session_id="work-3-1"))[:110])
    except BaseException as e: out("args None", type(e).__name__, e)
if CASE == "hundred":
    q = [Job(n, "ask_person", {"question": "?"}) for n in range(100, 160)]; wait(lambda: len(asked) == 60); t = time.monotonic(); out("sixty questions open;", Job(4, "light", {}).end(5)); cpu = time.process_time(); time.sleep(3); out("the CPU of waiting with sixty: %.1f %%" % ((time.process_time() - cpu) / 3 * 100)); release.set(); [j.join(10) for j in q]; out("all answered", all("result" in str(j.said) for j in q))
for p in begun: p.kill()
os._exit(0)
