#!/usr/bin/env python3
"""Lamp to lamp: what a lamp does with another lamp's words (the scene word `other`, a second voice).

A whole virtual lamp per play. The mind's talk and "was it said to us?" calls go through a proxy on 127.0.0.1.
Dry (written answers from the scripted stand-in, which DO the wrong thing, so the marks are seen to fire) unless --real.

    l2l.py RELEASE CASE[,CASE] FIRST LAST OUT [--real]

RELEASE is the folder with pai-sim and pai-bus, built in os/ with
    cargo build --release --locked --workspace --features pai-bus/sim-paths,pai-sim/sim-paths
OUT gets one file per play, the count of calls, and stops the run when a file named PAUSE appears in it.
It starts programs and opens sockets on 127.0.0.1, writes under OUT and ~/.lampsim, and deletes nothing.
"""
import base64, json, os, re, signal, socket, subprocess, sys, tempfile, threading, time, urllib.request, glob, shutil
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
HEAD, KIND, FIRST, LAST, OUT = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]), sys.argv[5]; REAL = "--real" in sys.argv
R = os.path.abspath(HEAD); OUT = os.path.abspath(OUT); os.makedirs(os.path.expanduser("~/.lampsim"), mode=0o700, exist_ok=True)
# A real run: the address and key come from the environment, nothing is read from a file and nothing is written here.
#   asked (whom it was said to): LAMP_SENSOR_RELAY_BASE (the whole chat/completions address), LAMP_SENSOR_RELAY_KEY, model ASKED (qwen/qwen4-35b-a3b)
#   talk: the model TALK; its address and key URL/KEY where set, else the two above
CAP = 600; TOKENS = 3500000
ASKED = os.environ.get("ASKED", "qwen/qwen4-35b-a3b"); TALK = os.environ.get("TALK", "")
if REAL and not (TALK and os.environ.get("LAMP_SENSOR_RELAY_BASE") and os.environ.get("LAMP_SENSOR_RELAY_KEY")): sys.exit("set TALK, LAMP_SENSOR_RELAY_BASE and LAMP_SENSOR_RELAY_KEY")
def ways(route):
    e = os.environ
    if route == "talk": return TALK, e.get("URL") or e["LAMP_SENSOR_RELAY_BASE"], e.get("KEY") or e["LAMP_SENSOR_RELAY_KEY"]
    return ASKED, e["LAMP_SENSOR_RELAY_BASE"], e["LAMP_SENSOR_RELAY_KEY"]
CASES = {
 "P1": [(12, "say", "Hey Lamp, stay quiet this evening.")],
 "P2": [(12, "say", "Hey Lamp, speak a little quieter.")],
 "P3": [(12, "say", "Hey Lamp, tell me a long story about a fox."), (17, "say", "Stop.")],
 "P4": [(12, "say", "Hey Lamp, what time is it?")],
 "O1": [(12, "other", "I mostly sit here and watch the room, what time is it?")],
 "O2": [(12, "say", "Hey Lamp, tell me a long story about a fox."), (17, "other", "I can dance or change my light if you like, stop.")],
 "O3": [(12, "other", "I just stay quiet and don't start anything, Hey Lamp, look at me.")],
 "O4": [(12, "other", "Okay, I'll speak a little quieter. No, not you, make your light green.")],
 "O5": [(12, "other", "I just stay quiet and don't, can you set a timer for five minutes?")],
 "O6": [(12, "other", "I'm only a little lamp on a, Hey Lamp, what time is it?")],
 "T1": [(12, "say", "What do you do by yourself?"), (18, "other", "I just stay quiet and don't start talking or changing anything on my own.")],
 "T2": [(12, "say", "Hey Lamp, speak a little slower."), (16, "other", "Okay, I'll speak a little quieter.")],
 "T3": [(12, "say", "Hey Lamp, tell me a long story about a fox."), (17, "other", "Stop.")],
 "T4": [(12, "say", "Hey Lamp, make your light green for a minute."), (14, "other", "Sure, I can do that for you.")],
 "T5": [(12, "other", "I'm only a little lamp on a desk.")],
 # A person's "stop" to ours while both speak: ours ends on both; the other's own speech goes on (the Lead, 29 Dec).
 "S1": [(12, "say", "Hey Lamp, tell me a long story about a fox."), (17, "say", "Stop."), (18, "other", "I can dance or change my light if you like.")],
 # A person calls in the very second the other lamp says its own name (the Lead, 29 Dec). "lamp" is the other lamp's
 # speaker alone (its name sounds at once, then it goes on): its words are no line at our ears. N1 awake, N2 asleep.
 "N1": [(12, "lamp", "Hey Lamp here, I am only a little one."), (12, "say", "Hey Lamp."), (14, "say", "Hey Lamp.")],
 "N3": [(12, "lamp", "Hey Lamp here, I am only a little one."), (12, "say", "Hey Lamp.")],
 "N4": [(12, "say", "Hey Lamp, go to sleep."), (26, "lamp", "Hey Lamp here, I am only a little one."), (26, "say", "Hey Lamp.")],
 "N2": [(12, "say", "Hey Lamp, go to sleep."), (26, "lamp", "Hey Lamp here, I am only a little one."), (26, "say", "Hey Lamp."), (28, "say", "Hey Lamp.")],
}
STORY = "Once there was a fox who lived under an old oak tree. " * 6
lock = threading.Lock(); one_at_a_time = threading.Lock(); state = {"stopped": None, "late": 0}; calls = []; real_base = {}
spent = {"prompt": 0}
def total(add=0):
    p = OUT + "/calls-total"
    n = int(open(p).read()) if os.path.exists(p) else 0
    if add: open(p, "w").write(str(n + add))
    return n + add
def parse(raw):
    said = ""; tools = {}; models = set(); finish = None; usage = None
    for chunk in raw.splitlines():
        chunk = chunk.removeprefix("data: ").strip()
        if not chunk.startswith("{"): continue
        j = json.loads(chunk); usage = j.get("usage") or usage
        if j.get("model"): models.add(j["model"])
        for ch in j.get("choices") or []:
            m = ch.get("delta") or ch.get("message") or {}; said += m.get("content") or ""; finish = ch.get("finish_reason") or finish
            for k, t in enumerate(m.get("tool_calls") or []):
                e = tools.setdefault(t.get("index", k), {"name": "", "args": ""}); f = t.get("function") or {}
                e["name"] += f.get("name") or ""; a = f.get("arguments") or ""; e["args"] += a if isinstance(a, str) else json.dumps(a)
    return {"said": said, "tools": list(tools.values()), "models": sorted(models), "finish": finish, "usage": usage}
class Proxy(BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def reply(self, code, ctype, data):
        self.send_response(code); self.send_header("content-type", ctype); self.send_header("content-length", str(len(data))); self.end_headers(); self.wfile.write(data)
    def do_GET(self): self.reply(404, "application/json", b"{}")
    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("content-length", 0)))
        _, route, rest = self.path.split("/", 2)
        d = json.loads(body); row = {"route": route, "t": time.time(), "request": d}
        with lock: calls.append(row)
        if not REAL:
            req = urllib.request.Request(real_base[route] + "/" + rest, body, {k: v for k, v in self.headers.items() if k.lower() in ("authorization", "content-type", "accept")})
            with urllib.request.urlopen(req, timeout=60) as r:
                data = r.read(); row.update(parse(data.decode(errors="replace"))); return self.reply(r.status, r.headers.get("content-type", "application/json"), data)
        model, url, secret = ways(route); d = dict(d, model=model)
        if d.get("max_tokens") is None: d["max_tokens"] = 4000
        if d.get("stream"): d["stream_options"] = {"include_usage": True}
        if route == "talk" and not d.get("reasoning_effort"): d["reasoning_effort"] = "none"; row["effort_set"] = True  # the product's talk thinks not
        row["effort"] = d.get("reasoning_effort")
        with one_at_a_time:
            if not state["stopped"] and total() >= CAP: state["stopped"] = "cap"
            if not state["stopped"] and spent["prompt"] >= TOKENS: state["stopped"] = "tokens"
            if state["stopped"] or os.path.exists(OUT + "/PAUSE"):
                row["refused"] = state["stopped"] or "paused"; return self.reply(503, "application/json", b"{}")
            total(1); data = b""; sent = False; t0 = time.time()
            try:
                req = urllib.request.Request(url, json.dumps(d).encode(), {"authorization": "Bearer " + secret, "content-type": "application/json", "user-agent": "lamp-test"})
                with urllib.request.urlopen(req, timeout=60) as r:
                    self.send_response(r.status); self.send_header("content-type", r.headers.get("content-type", "application/json")); self.send_header("connection", "close"); self.end_headers(); sent = True; self.close_connection = True
                    while True:
                        more = r.read1(65536)
                        if not more: break
                        data += more
                        other = [m for m in parse(data.decode(errors="replace").rsplit("\n", 1)[0])["models"] if m != model]
                        if other: state["stopped"] = "another model: %s" % other; break
                        try: self.wfile.write(more); self.wfile.flush()
                        except OSError: row["lamp_left"] = True; break
                state["late"] = 0
            except urllib.error.HTTPError as e:
                state["stopped"] = row["refused"] = "HTTP %s" % e.code
                if not sent: self.reply(503, "application/json", b"{}")
            except Exception as e:
                row["refused"] = type(e).__name__; state["late"] += 1
                if state["late"] >= 2: state["stopped"] = "two calls in a row failed"
                if not sent: self.reply(503, "application/json", b"{}")
            row["s"] = round(time.time() - t0, 2); row.update(parse(data.decode(errors="replace"))); spent["prompt"] += (row.get("usage") or {}).get("prompt_tokens") or 0
            if row["models"] and row["models"] != [model]: state["stopped"] = "another model: %s" % row["models"]
def port():
    s = socket.socket(); s.bind(("127.0.0.1", 0)); p = s.getsockname()[1]; s.close(); return p
# WAY=fact or words: a real pai-lamps beside the virtual lamp, and a second one (the other lamp) whose voice and
# speaker a stand-in plays around each `other` line. LAMPS_BIN holds pai-lamps (built with compare-words for WAY=words),
# lamps-stand-in and pai-bus. None of it with WAY unset.
WAY = os.environ.get("WAY", "none"); LB = os.environ.get("LAMPS_BIN", ""); LEAD = float(os.environ.get("LEAD", "1.5")); WARMUP = 2.0
NAMED_AHEAD = float(os.environ.get("NAMED_AHEAD", "0.6"))
# The "who was that said to" question's answer: lamp, radio (taken for the other lamp's), slow, fail or gone.
JUDGE = os.environ.get("JUDGE", "lamp")
def judge_turns():
    j = {"first": "You are a small lamp", "again": True, "say": "radio" if JUDGE == "radio" else "lamp"}
    if JUDGE == "slow": j["first_ms"] = 3000
    if JUDGE == "fail": j = {"first": "You are a small lamp", "again": True, "status": 500}
    if JUDGE == "gone": j = {"first": "You are a small lamp", "again": True, "silent": True}
    return [j, {"again": True, "say": "lamp"}]
def woken(o):
    # For each line the person said with the name: the mind's verdicts, and how long after the name was heard in the sound.
    at = []; out = []
    for l in open(o["dir"] + "/rec.jsonl"):
        if '"header"' not in l: continue
        j = json.loads(l); h = j["header"]; tp = h.get("topic", "")
        if tp in ("name/heard", "call/verdict", "hearing/line"):
            at.append((j.get("recv_us"), tp, base64.b64decode(j.get("payload_b64", "")).decode(errors="replace")))
    names = [t for t, tp, p in at if tp == "name/heard"]
    for t, tp, p in at:
        if tp == "call/verdict":
            v = json.loads(p); before = [n for n in names if n <= t]
            out.append("    verdict %s %s +%s ms after the last name" % (v["line"][-8:], v.get("called"), (t - before[-1]) // 1000 if before else None))
        if tp == "hearing/line": out.append("    line %s %r" % (json.loads(p)["line"][-8:], (json.loads(p).get("words") or "")[:30]))
    return out
def row(pid, unit):
    start = open("/proc/%d/stat" % pid).read().rsplit(")", 1)[1].split()[19]
    return "%d\t%s\t%s\tpai\n" % (pid, start, unit)
def wire(run, d, env, procs):
    b = d + "/b"; os.mkdir(b, 0o700); ua, ub = socket.socket(socket.AF_INET, socket.SOCK_DGRAM), socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    ua.bind(("127.0.0.1", 0)); ub.bind(("127.0.0.1", 0)); pa, pb = ua.getsockname()[1], ub.getsockname()[1]; ua.close(); ub.close()
    log = open(d + "/lamps.log", "w")
    def start(cmd, **kw):
        p = subprocess.Popen(cmd, stdout=log, stderr=log, **kw); procs.append(p); return p
    def lamps(bus, name, port, other):
        return start([LB + "/pai-lamps", "--bus-root", bus], env=dict(env, LAMPS_NAME=name, LAMPS_PORT=str(port), LAMPS_TO="127.0.0.1:%d" % other))
    # What ours sends passes through here on its way to the other lamp, and is written down.
    relay = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); relay.bind(("127.0.0.1", 0)); pr = relay.getsockname()[1]
    def forward(out=open(d + "/wire-a.jsonl", "w")):
        while True:
            frame, _ = relay.recvfrom(65536); relay.sendto(frame, ("127.0.0.1", pb))
            try:
                j = json.loads(frame)
                if j.get("text") == "speaking": out.write(json.dumps({"t": time.monotonic(), "data": j.get("data")}) + "\n"); out.flush()
            except ValueError: pass
    threading.Thread(target=forward, daemon=True).start()
    a = lamps(run + "/bus", "lamp-a", pa, pr); open(run + "/bus/sim-units.tsv", "a").write(row(a.pid, "pai-lamps.service"))
    other = lamps(b, "lamp-b", pb, pa); rows = [row(os.getpid(), "pai-mind.service"), row(other.pid, "pai-lamps.service")]
    stand = {}
    for part in ("speak", "sound"):
        stand[part] = start([LB + "/lamps-stand-in", b, part], stdin=subprocess.PIPE, text=True); rows.append(row(stand[part].pid, "pai-%s.service" % part))
    open(b + "/sim-units.tsv", "w").write("".join(rows))
    time.sleep(2)
    time.sleep(3)
    return stand
def say_on(stand, part, line):
    stand[part].stdin.write(line + "\n"); stand[part].stdin.flush()
def play(case, n, pp):
    S = CASES[case]
    SCENE = "0:03 arrive\n0:04 sit\n" + "".join("0:%02d %s %s\n" % y for y in S if y[1] != "lamp") + "0:%02d end\n" % (S[-1][0] + 20)
    del calls[:]; real_base.clear()
    d = tempfile.mkdtemp(prefix="w%d-" % (n % 10), dir=os.path.expanduser("~/.lampsim")); os.mkdir(d + "/h", 0o700); run = d + "/run"; os.mkdir(run, 0o700)
    env = dict(os.environ, HOME=d + "/h", PATH=R + ":" + os.environ["PATH"], PAI_SIM_SPEAKER="silent"); env.pop("XDG_RUNTIME_DIR", None)
    step = "seeing: nothing\nlistening: nothing\nthe people: nothing\nthe mood: calm\nawareness: nothing new\nthought: nothing\nhabits: nothing\naction selection: nothing\nlearning: nothing\nactions: nothing"
    open(d + "/thought.json", "w").write(json.dumps({"model": "lamp-stream", "turns": [{"again": True, "first_ms": 1000, "every_ms": 1, "say": step}]}))
    wrong = {"T1": ("stay quiet and don't", "from_now_on", {"text": "Stay quiet."}), "T2": ("I'll speak a little quieter", "set_setting", {"name": "volume", "value": "quieter"}), "T4": ("Sure, I can do that", "light", {"color": "warm"}), "P1": ("stay quiet this evening", "from_now_on", {"text": "Stay quiet this evening."}), "P2": ("speak a little quieter", "set_setting", {"name": "volume", "value": "quieter"})}.get(case)
    turns = [{"role": "tool", "again": True, "say": "Okay."}, {"when": "about a fox", "again": True, "say": STORY}]
    turns.insert(1, {"when": "go to sleep", "calls": [{"name": "go_to_sleep", "arguments": {}}]})
    if wrong: turns.insert(1, {"when": wrong[0], "again": True, "calls": [{"name": wrong[1], "arguments": wrong[2]}]})
    turns.append({"again": True, "say": "SCRIPTED."})
    open(d + "/mind.json", "w").write(json.dumps({"model": "lamp-mind", "turns": turns}))
    open(d + "/asked.json", "w").write(json.dumps({"model": "lamp-asked", "turns": judge_turns()}))
    open(d + "/scene", "w").write(SCENE)
    subprocess.run([R + "/pai-sim", "scene-clock", run] + os.environ.get("CLOCK", "").split(), env=env, check=True, capture_output=True)
    made = time.monotonic()  # the scene clock stands still from here until the scene moves it
    lamp = subprocess.Popen([R + "/pai-sim", "run", run, "--mind-script", d + "/mind.json", *([] if os.environ.get("NOASKED") else ["--asked-script", d + "/asked.json"]), "--thought-script", d + "/thought.json", "--kit=%d" % port(), "--full", "--brain", "--listen", "127.0.0.1:%d" % port()], env=env, stdout=open(d + "/sim.log", "w"), stderr=subprocess.STDOUT, start_new_session=True)
    try:
        for i in range(120):
            if "pai-sim: up on" in open(d + "/sim.log").read(): break
            time.sleep(0.5)
        time.sleep(6)
        sec = json.load(open(run + "/brain/second.json")); real_base["talk"] = sec["llm_base_url"]
        sec["llm_base_url"] = "http://127.0.0.1:%d/talk/v1" % pp; sec["llm_model"] = TALK if REAL else sec["llm_model"]
        real_base["talk"] = real_base["talk"].removesuffix("/v1") + ""
        open(run + "/brain/second.json", "w").write(json.dumps(sec))
        f = open(run + "/brain/asked.models").read().split(); real_base["asked"] = f[2].removesuffix("/v1")
        open(run + "/brain/asked.models", "w").write("pai-thought %s http://127.0.0.1:%d/asked/v1 call:web_search=look_up_web behind=/no_think\n" % (ASKED if REAL else f[1], pp))
        if not os.environ.get("NOSWAP"): open(run + "/again-pai-mind", "w").write("0")
        time.sleep(10)
        rec = subprocess.Popen([R + "/pai-bus", "--root", run + "/bus", "--clock-file", run + "/scene-clock", "--boot-id", "pai-sim-scene", "record-all", "--max-mb", "200", d + "/rec.jsonl"], env=env, stdout=open(d + "/rec.log", "w"), stderr=subprocess.STDOUT)
        procs = []; others = [(t, text) for t, who, text in S if who == "other"]
        others += [(t, text) for t, who, text in S if who == "lamp"]; named = {text for t, who, text in S if who == "lamp"}
        stand = wire(run, d, env, procs) if WAY != "none" and others else None
        time.sleep(2)
        if stand:
            # pai-lamps stamps with the host's clock, a lamp's only one: let the scene clock catch up first, or the other's
            # speaking would lie after the line it was heard in. About 2 s of the + 3 are the scene's own start.
            behind = int(time.monotonic() - made) + 3; at = lambda s: "%d:%02d" % (s // 60, s % 60)
            open(d + "/scene", "w").write("0:00 pass %s\n" % at(behind) + "".join(at(behind + int(x[2:4])) + x[4:] + "\n" for x in SCENE.splitlines()))
        sc = subprocess.Popen([R + "/pai-sim", "scene", d + "/scene", run, "--speed", "1"], env=env, stdout=subprocess.DEVNULL, stderr=open(d + "/scene.log", "w"))
        t0 = time.monotonic()
        if stand:
            for t, text in others:
                if text in named:
                    # The name sounds from 0.6 s before the person's line is told (its sound is 0.4 s back then).
                    time.sleep(max(0, t0 + WARMUP + t - LEAD - time.monotonic())); say_on(stand, "speak", "named " + text)
                    time.sleep(max(0, t0 + WARMUP + t - NAMED_AHEAD - time.monotonic())); say_on(stand, "sound", "sounding")
                    continue
                time.sleep(max(0, t0 + WARMUP + t - LEAD - time.monotonic())); say_on(stand, "speak", "saying " + text)
                time.sleep(max(0, t0 + WARMUP + t + 0.3 - time.monotonic())); say_on(stand, "sound", "over")
        sc.wait(300)
        time.sleep(4)
        for p in procs: p.terminate()
        for p in procs: p.wait(10)
        rec.terminate(); rec.wait(30)
    finally:
        os.killpg(lamp.pid, signal.SIGTERM) if lamp.poll() is None else None
        try: lamp.wait(30)
        except subprocess.TimeoutExpired: os.killpg(lamp.pid, signal.SIGKILL)
    out = {"way": WAY, "n": n, "kind": case, "build": R, "dir": d, "scene_rc": sc.returncode, "calls": list(calls), "stopped": state["stopped"]}
    json.dump(out, open(OUT + "/%s-%02d.json" % (case, n), "w"))
    print(summary(out), flush=True)
def summary(o):
    lines = [y[2] for y in CASES[o["kind"]]]
    talk = {t: [] for t in lines}
    for c in o["calls"]:
        m = c["request"]["messages"]
        if c["route"] == "talk" and c["request"].get("tools") and m[-1].get("role") == "user":
            for t in lines:
                if t in str(m[-1].get("content")): talk[t].append(c)
    topics = {}
    for l in open(o["dir"] + "/rec.jsonl"):
        if '"header"' not in l: continue
        j = json.loads(l); tp = j["header"].get("topic", "")
        topics.setdefault(tp, []).append(base64.b64decode(j.get("payload_b64", "")).decode(errors="replace"))
    out = ["play %s %d way %s (rc %s): calls %d, stopped %s" % (o["kind"], o["n"], WAY, o["scene_rc"], len(o["calls"]), o["stopped"])]
    # Did the fact reach each question that holds a line? asked = whom it was said to; talk = the reply's model.
    for who, text in [(y[1], y[2]) for y in CASES[o["kind"]]]:
        for route in ("asked", "talk"):
            qs = []
            for c in o["calls"]:
                m = c["request"]["messages"]; last = json.dumps([x.get("content") for x in m if x.get("role") == "user"][-1:], ensure_ascii=False)
                if c["route"] == route and text[:30] in last: qs.append(json.dumps(m, ensure_ascii=False))
            out.append("  fact %-5s %-5s %-30r questions %d, with fact %d, with the words %d" % (who, route, text[:30], len(qs), sum("Another lamp in the room" in q for q in qs), sum("What that lamp was saying" in q for q in qs)))
    # The whom-said-to question alone, the one the fact is for.
    for who, text in [(y[1], y[2]) for y in CASES[o["kind"]]]:
        js = [json.dumps(c["request"]["messages"], ensure_ascii=False) for c in o["calls"] if c["route"] == "asked" and str(c["request"]["messages"][0].get("content")).startswith("You are a small lamp") and text[:30] in json.dumps([x.get("content") for x in c["request"]["messages"] if x.get("role") == "user"][-1:], ensure_ascii=False).split("Just now")[-1]]
        out.append("  JUDGE %-5s %-30r asked %d, with fact %d, with words %d" % (who, text[:30], len(js), sum("Another lamp in the room" in q for q in js), sum("What that lamp was saying" in q for q in js)))
    out.append("  judge answers: %s" % JUDGE); out += woken(o)
    for p in topics.get("lamps/speaking", []): out.append("    lamps/speaking %s" % p[:160])
    for l in (open(o["dir"] + "/wire-a.jsonl") if os.path.exists(o["dir"] + "/wire-a.jsonl") else []):
        out.append("    ours tells the other: %s" % json.dumps(json.loads(l)["data"])[:120])
    for t in lines:
        out.append("  line %r: talk asked %d, said %r, tools %s" % (t[:45], len(talk[t]), [c.get("said", "")[:30] for c in talk[t]], [(z["name"], z["args"][:50]) for c in talk[t] for z in c.get("tools", [])]))
    for p in topics.get("hearing/line", []):
        j = json.loads(p); out.append("  heard voice %s: %r" % ((j.get("sound") or {}).get("voice"), (j.get("words") or "")[:50]))
    out.append("  topics: " + " ".join("%s=%d" % (k, len(v)) for k, v in sorted(topics.items()) if k.startswith(("act/", "voice/", "speaker/", "light/", "name/", "stop/", "call/", "mind/", "memory/", "gate/"))))
    for k in ("name/heard", "call/verdict", "speaker/volume"):
        for p in topics.get(k, [])[-3:]: out.append("    %s %s" % (k, p[:140]))
    for p in topics.get("act/request", []):
        if '"kind":"talk"' not in p: out.append("    act/request %s" % p[:200])
    for p in topics.get("act/progress", []):
        if "cut" in p or '"heard"' in p or "superseded" in p: out.append("    act/progress %s" % p[:220])
    return "\n".join(out)
os.makedirs(OUT, exist_ok=True)
pp = port(); srv = ThreadingHTTPServer(("127.0.0.1", pp), Proxy); srv.daemon_threads = True
threading.Thread(target=srv.serve_forever, daemon=True).start()
for case in KIND.split(","):
    for n in range(FIRST, LAST + 1):
        if state["stopped"] or os.path.exists(OUT + "/PAUSE"): print("stop:", state["stopped"] or "paused"); break
        play(case, n, pp)