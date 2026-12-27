"""The tool program is killed in the middle of writing a picture, while another job waits for a person."""
import importlib.util, json, os, signal, subprocess, sys, tempfile, threading, time, types
ROOT = sys.argv[1]; sys.path[:0] = [ROOT + "/sdk/python/src", ROOT + "/sdk/python/vendor"]
child = tempfile.mktemp(suffix=".py"); open(child, "w").write('''
import os, sys, threading
from pai import agent_tools
def door(task, name, args):
    if name == "ask_person": threading.Event().wait(60)
    if name == "see": return {"ok": True, "result": {}, "pictures": ["QUJD" * 200000]}
    return {"ok": True, "result": {"task": task}}
out = sys.stdout.buffer
class Dies:
    def write(self, b):
        if len(b) > 100000: out.write(b[:70000]); out.flush(); os._exit(9)
        return out.write(b)
    def flush(self): out.flush()
agent_tools.serve(agent_tools.AgentTools(lambda: door), sys.stdin.buffer, Dies(), at_once=None)
''')
sys.modules["tools"] = types.ModuleType("tools"); i = types.ModuleType("tools.interrupt"); i.is_interrupted = lambda: False; sys.modules["tools.interrupt"] = i
s = importlib.util.spec_from_file_location("p", ROOT + "/os/crates/tasks/src/hermes_plugin.py"); p = importlib.util.module_from_spec(s); s.loader.exec_module(p)
real = subprocess.Popen; p.subprocess = types.SimpleNamespace(PIPE=subprocess.PIPE, Popen=lambda c, **k: real([sys.executable, child], **{**k, "env": {**k["env"], "PYTHONPATH": os.pathsep.join(sys.path[:2])}}))
p.SDK = ROOT + "/sdk/python/src"; tools = {}; p.register(types.SimpleNamespace(register_tool=lambda name, handler, **_: tools.__setitem__(name[12:], handler)))
threading.excepthook = lambda e: print("  the reading thread ends by", e.exc_type.__name__)
def job(n, t):
    def go():
        try: r = tools[t]({"question": "?"} if t == "ask_person" else {}, session_id=f"work-{n}-1")
        except Exception as e: r = f"{type(e).__name__}: {e}"
        said[n] = str(r)[:200]
    x = threading.Thread(target=go, daemon=True); x.start(); return x
said = {}; a = job(3, "ask_person"); time.sleep(1); b = job(4, "see"); b.join(5); a.join(5); c = job(5, "light"); c.join(5)
for n, x, what in ((3, a, "waits for a person"), (4, b, "took the picture"), (5, c, "the next call")): print(f"  job {n}, {what}:", said.get(n, "STILL WAITING, and nothing will ever end it"))
sys.stdout.flush(); os._exit(0)
