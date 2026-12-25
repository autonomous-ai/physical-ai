# 'Hey Lamp.' after a spoken stop, during a program's dance: 3 runs on a virtual lamp. Start it with run.sh.
import sys, os, time, json, threading, subprocess, shlex
import pai
addr = sys.argv[1]
RUN, BIN = os.environ["RUNDIR"], os.environ["BIN"]
T0 = time.monotonic()
def now(): return round(time.monotonic() - T0, 2)
lamp = pai.connect(addr)
ev, sk = [], []
lamp.subscribe("body/gesture", lambda m: ev.append((now(), m.get("name"), m.get("state"), m.get("why"), m.get("source"))))
try: lamp.subscribe("skills/events", lambda m: sk.append((now(), m.get("skill"), m.get("stage"), m.get("why"))))
except Exception as e: print("skills/events:", e)
time.sleep(1)
def hear(text): subprocess.run([BIN + "/pai-sim", "hear", text, RUN], capture_output=True, timeout=20)
def person(what, kind="body"):
    bus = RUN + "/bus"; made = int(time.clock_gettime(time.CLOCK_MONOTONIC) * 1e6)
    body = {"id": f"p-{made}", "at_us": made, "cause": f"{made}-line", "asked_by": f"{made}-line", "from": "talk", "action": {"kind": kind, "what": what, "args": {}}}
    w = " ".join(map(shlex.quote, (BIN + "/pai-sim", "units", "started", bus)))
    c = " ".join(map(shlex.quote, (BIN + "/pai-bus", "--root", bus, "call", "act/ask", "pai_msgs/ActAsk", json.dumps(body), "--private", "on")))
    d = subprocess.run(["sh", "-c", f"{w} $$ pai-mind && exec {c}"], capture_output=True, text=True, timeout=20)
    return (d.stdout or d.stderr).strip()[-80:]
def seen(since): return [(round(t - since, 2),) + tuple(x for x in r if x is not None) for t, *r in ev if t >= since]
def idle(s=8):
    last = None
    while True:
        time.sleep(s)
        if len(ev) == last: return
        last = len(ev)
def play(label, f, during=None, after=1.0):
    idle(); since = now(); out = {}
    def go():
        try: out["r"] = f()
        except Exception as e: out["r"] = f"{type(e).__name__}: {e}"
        out["t"] = round(now() - since, 2)
    th = threading.Thread(target=go); th.start()
    if during:
        time.sleep(after)
        try: out["d"] = during()
        except Exception as e: out["d"] = f"{type(e).__name__}: {e}"
    th.join(60)
    print(f"{label}: {str(out.get('r'))[:120]} after {out.get('t')}s" + (f" | during: {str(out['d'])[:140]}" if during else ""))
    print("     events", seen(since)[:8])

GAP = float(os.environ.get("GAP", "25"))
rec = RUN + "/rec.jsonl"
recorder = subprocess.Popen([BIN + "/pai-bus", "--root", RUN + "/bus", "record-all", "--max-mb", "200", rec], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(2)
marks = []
def mono(): return int(time.clock_gettime(time.CLOCK_MONOTONIC) * 1e6)
def waitdone(since):
    while now() - since < 30 and not any(t >= since and b == "done" for t, a, b, c in sk): time.sleep(.3)
calls, results = [], []
for i in (1, 2, 3):
    time.sleep(GAP); idle(3)
    if os.environ.get("PRIOR"):  # the same person has called once before the stop
        hear("Hey Lamp."); time.sleep(8); idle(3)
    since = now()
    lamp.call("skills/call", {"name": "dance", "args": {"style": "jazz"}}, timeout=20); time.sleep(3); stop_at = mono(); hear("Hey Lamp, stop."); waitdone(since)
    soon = float(os.environ.get("CALL_AFTER", "0"))  # seconds from the stop to the call; 0: some 17 s
    if not soon: time.sleep(8); idle(3)
    since = now()
    lamp.call("skills/call", {"name": "dance", "args": {"style": "upbeat"}}, timeout=20)
    time.sleep(max(0, soon - (mono() - stop_at) / 1e6) if soon else 3)
    one = mono(); hear("Hey Lamp."); time.sleep(4)
    ended1 = [c for t, a, b, c in sk if t >= since and b == "done"]
    two = mono(); hear("Hey Lamp."); called = now(); waitdone(since)
    print(f"RUN {i}: after 1st call done={ended1} | after 2nd: {[(round(t - called, 2), c) for t, a, b, c in sk if t >= since and b == 'done']}")
    calls.append((i, stop_at, one, two))
    results.append(bool(ended1))
time.sleep(2); recorder.terminate(); recorder.wait(5)
sys.path.insert(0, os.environ["TOOLS"]); import check
msgs = list(check.read(rec))
print("topics seen:", {t: sum(1 for m in msgs if m.topic == t) for t in ("call/verdict", "gate/hold", "name/heard", "voice/line", "voice/heard", "gate/stop", "attention/called")})
for i, stop_at, one, two in calls:
    for label, at in (("STOP", stop_at), ("CALL1", one), ("CALL2", two)):
        for m in msgs:
            d = (m.recv_us - at) // 1000
            if not -50 < d < 3500 or not isinstance(m.payload, dict): continue
            p = m.payload
            if m.topic == "call/verdict": print(i, label, d, "call/verdict", {k: p.get(k) for k in ("called", "settled", "unsure", "kind", "line")})
            elif m.topic in ("gate/hold", "gate/stop"): print(i, label, d, m.topic, json.dumps(p)[:200])
            elif m.topic == "act/turns" and p.get("from") == "attention" and p.get("kind") == "body": print(i, label, d, "act/turns attention", p.get("turn"), p.get("why"))
off = mono() - int(now() * 1e6)
def first(after, f, within=12):
    for m in msgs:
        if after <= m.recv_us <= after + within * 1e6 and isinstance(m.payload, dict) and f(m.topic, m.payload): return m.recv_us
def s(at, ref): return "none" if at is None else f"{(at - ref) / 1e6:+.3f}"
for i, stop_at, one, two in calls:
    lift = first(stop_at + 100000, lambda t, p: t == "gate/hold" and not p.get("scopes"), 60)
    waits = first(one, lambda t, p: t == "act/turns" and p.get("from") == "attention" and p.get("kind") == "body" and p.get("turn") != "given")
    went = first(one, lambda t, p: t == "act/turns" and p.get("from") == "attention" and p.get("kind") == "body" and p.get("turn") == "given")
    ends = [(int(t * 1e6) + off, c) for t, a, b, c in sk if b == "done" and int(t * 1e6) + off > one]
    end = ends[0] if ends else (None, None)
    print(f"TIMES {i} (s): stop 0 | 1st call {s(one, stop_at)} | hold lifted {s(lift, stop_at)} = call{s(lift, one)} | 2nd call {s(two, stop_at)} | look not given at once {s(waits, one)} after call | look given {s(went, one)} after 1st call | dance ended {s(end[0], one)} after 1st call: {end[1]}")
for i, stop_at, one, two in calls:
    for n, at, until in (("1st", one, two), ("2nd", two, two + 9000000)):
        looks = [(round((m.recv_us - at) / 1e6, 3), m.payload.get("turn"), m.payload.get("why")) for m in msgs if at <= m.recv_us < until and m.topic == "act/turns" and m.payload.get("from") == "attention" and m.payload.get("kind") == "body"]
        cut = [round((int(t * 1e6) + off - at) / 1e6, 3) for t, a, b, c in sk if b == "done" and at <= int(t * 1e6) + off < until]
        print(f"CALL {i} {n}: looks (s after this call, turn, why) {looks[:5]} | dance ended {cut or 'not after this call'}")
lost = sum(1 for r in results if not r)
print(f"VERDICT: the first 'Hey Lamp.' after a spoken stop ended the dance in {len(results) - lost} of {len(results)} runs")
lamp.close()
