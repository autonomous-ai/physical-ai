"""The real Hermes gateway with two jobs and more, by its own HTTP door, as pai-tasks uses it. HOW=server|plugin."""
import json, os, signal, subprocess, time, urllib.request
HOW, URL, KEY = os.environ["HOW"], "http://127.0.0.1:8642", os.environ["API_SERVER_KEY"]
def http(method, path, body=None):
    r = urllib.request.Request(URL + path, json.dumps(body).encode() if body is not None else None, {"Authorization": "Bearer " + KEY, "Content-Type": "application/json"}, method=method)
    with urllib.request.urlopen(r, timeout=10) as a: return json.loads(a.read() or b"{}")
def out(*a): print("PLAY", HOW, "|", *a, flush=True)
def lines(f):
    try: return [json.loads(l) for l in open(f)]
    except FileNotFoundError: return []
def door(job): return any(l["job"] == job for l in lines("/tmp/door.jsonl"))
def until(what, s):
    t = time.monotonic()
    while time.monotonic() - t < s:
        if what(): return time.monotonic() - t
        time.sleep(.05)
def run(job, what): return job, http("POST", "/v1/runs", {"input": f"JOB {job} {what}", "session_id": f"work-{job}-1"})["run_id"]
def state(r): return http("GET", f"/v1/runs/{r[1]}")
def ended(r, s=8):
    t = until(lambda: state(r).get("status") in ("completed", "failed", "cancelled"), s); now = state(r)
    return f"job {r[0]}: " + (f"{t:.1f} s {now.get('status')} {str(now.get('output') or now.get('error') or '')[:330]}" if t is not None else f"STILL {now.get('status')} after {s} s")
def stop(r): http("POST", f"/v1/runs/{r[1]}/stop", {})
def program():
    p = subprocess.run(["pgrep", "-f", "pai.agent_tools"], capture_output=True, text=True).stdout.split(); return [int(x) for x in p if open(f"/proc/{x}/comm").read().startswith("python")]
def part(name): print(f"PLAY {HOW} == {name}", flush=True)
assert until(lambda: not subprocess.run(["curl", "-sf", URL + "/health"], capture_output=True).returncode, 90) is not None, "no gateway"
part("1. one job waits for a person, two more")
a = run(3, "ASK"); until(lambda: door(3), 20); b, c = run(4, "LIGHT"), run(5, "SEE"); out(ended(b)); out(ended(c))
part("2. the waiting job is stopped")
stop(a); out(ended(a)); out(ended(run(6, "LIGHT")))
part("3. the tool program is killed while two wait")
q = [run(7, "ASK"), run(8, "ASK")]; until(lambda: door(7) and door(8), 8); out("both asked at the door:", door(7), door(8)); old = program()
for p in old: os.kill(p, signal.SIGKILL)
for r in q: out(ended(r, 15))
out(ended(run(9, "LIGHT"), 20)); out("tool programs", len(old), "->", len(program()))
part("4. the tool program hangs, alive")
for p in program(): os.kill(p, signal.SIGSTOP)
d = run(10, "LIGHT"); time.sleep(2); out(ended(d, 5)); stop(d); out("stopped:", ended(d))
e = run(11, "BIG"); time.sleep(2); f = run(12, "LIGHT"); time.sleep(1); stop(e); stop(f); out("one with a long text, stopped:", ended(e)); out("and one beside it, stopped:", ended(f))
for p in program(): os.kill(p, signal.SIGCONT)
open("/tmp/answer", "w").close(); out("it goes on:", ended(run(13, "LIGHT"), 15))
