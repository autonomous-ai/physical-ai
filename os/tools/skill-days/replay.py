#!/usr/bin/env python3
"""Play the four days on the virtual lamp with the 32 skills installed, and count which skills start, and when.

  python3 replay.py --bin ../../target/release --src ../.. OUT

--bin holds pai-sim and pai-bus built with --features pai-bus/sim-paths,pai-sim/sim-paths; --src is os/ of that build.
With no model the talk is scripted and picks nothing (FAKE_PICK=name picks that skill, to check the counting).
With MODEL_URL, MODEL_KEY and MODEL_NAME set, the question "does a skill fit", and nothing else, goes to that model,
one call at a time. That spends a shared model: have the PM's row first. Days run in real time.
"""
import argparse, base64, datetime, json, os, re, signal, socket, subprocess, sys, tempfile, threading, time, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HERE = os.path.dirname(os.path.abspath(__file__))
ap = argparse.ArgumentParser()
ap.add_argument("out"); ap.add_argument("--bin", required=True); ap.add_argument("--src", default=os.path.join(HERE, "..", ".."))
ap.add_argument("--days", default="A,B,C,D"); ap.add_argument("--max-calls", type=int, default=220)
args = ap.parse_args()
BIN, OUT, DAYS = os.path.abspath(args.bin), os.path.abspath(args.out), args.days.split(",")
CASES = json.load(open(HERE + "/cases.json"))["cases"]; SCENES = json.load(open(HERE + "/days.json")); WANTED = json.load(open(HERE + "/wanted.json"))
FITS = open(os.path.join(args.src, "deploy/robots/lamp/thought/fits.md")).read().splitlines()
MARK = [line for line in FITS if len(line) > 60][0][:60]  # how the proxy knows the skill question
URL, KEY, MODEL = os.environ.get("MODEL_URL"), os.environ.get("MODEL_KEY"), os.environ.get("MODEL_NAME")
if URL and not (KEY and MODEL): sys.exit("MODEL_URL also needs MODEL_KEY and MODEL_NAME")
WATCHED = ("humans/faces/tracked", "voice/state", "room/stood_up", "room/presence", "ears/classes", "controls/pet", "name/heard", "air/state")
ROUTES, CALLS, ONE, STOP = {}, [], threading.Lock(), {"why": None, "late": 0}

def toml(c, today):
    t = c["trigger"]; win = {"W1": ("10:00", "10:05"), "W2": ("10:05", "10:10"), "W1+W2": ("10:00", "10:10")}
    topics = [t["topic"]] + [w[0] for w in t["whiles"]]
    extra = re.sub(r'during = \{ window = "([^"]+)" \}', lambda m: 'during = { from = "%s", to = "%s" }' % win[m.group(1)], t["extra"]).replace("{today}", today)
    s = 'version = "1.0.0"\nneeds = ["light"]\n\n[permissions]\nlight = true\ntopics = %s\n' % json.dumps(sorted(set(topics)))
    s += '\n[[trigger]]\ntopic = "%s"\n%s\n' % (t["topic"], extra)
    for topic, cond in t["whiles"]: s += '\n[[while]]\ntopic = "%s"\n%s\n' % (topic, cond)
    return s + '\n[ask]\npolicy = "nudge"\n\n[[do]]\nlight = { colour = "blue", level = 2, for = "5s" }\n'

class Proxy(BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def reply(self, code, ctype, data):
        try:
            self.send_response(code); self.send_header("content-type", ctype); self.send_header("content-length", str(len(data))); self.end_headers(); self.wfile.write(data)
        except OSError: pass  # the lamp let the question go before its answer
    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("content-length", 0)))
        _, day, tag, rest = self.path.split("/", 3)
        d = json.loads(body); text = "\n".join(m["content"] if isinstance(m.get("content"), str) else json.dumps(m.get("content")) for m in d.get("messages", []))
        if URL and MARK in text:
            return self.model(d, day, len(text) + len(json.dumps(d.get("tools", []))))
        headers = {k: v for k, v in self.headers.items() if k.lower() in ("authorization", "content-type", "accept")}
        with urllib.request.urlopen(urllib.request.Request(ROUTES[(day, tag)] + "/" + rest, body, headers), timeout=60) as r:
            self.reply(r.status, r.headers.get("content-type", "application/json"), r.read())
    def model(self, d, day, chars):
        row = {"day": day, "chars": chars}; CALLS.append(row)
        if chars > 90000: row["left_out"] = True; return self.reply(503, "application/json", b"{}")  # over 30,000 tokens: left out, never cut
        d = dict(d, model=MODEL); row["max_tokens"] = d.setdefault("max_tokens", 4000)  # the build's own limit where it sends one
        if d.get("stream"): d["stream_options"] = {"include_usage": True}
        with ONE:
            if STOP["why"] or sum("s" in c for c in CALLS) >= args.max_calls:
                row["refused"] = True; return self.reply(503, "application/json", b"{}")
            began, data, sent = time.time(), b"", False
            try:
                request = urllib.request.Request(URL, json.dumps(d).encode(), {"authorization": "Bearer " + KEY, "content-type": "application/json"})
                with urllib.request.urlopen(request, timeout=60) as r:
                    self.send_response(r.status); self.send_header("content-type", r.headers.get("content-type", "application/json")); self.send_header("connection", "close"); self.end_headers()
                    sent = True; self.close_connection = True
                    while True:
                        more = r.read1(65536)
                        if not more: break
                        data += more
                        try: self.wfile.write(more); self.wfile.flush()
                        except OSError: row["let_go"] = True; break  # the lamp's moment passed: the call ends, as a lamp's does
                        if time.time() - began > 60: raise TimeoutError("out of time")
                STOP["late"] = 0
            except Exception as e:
                row["failed"] = type(e).__name__; STOP["late"] += 1
                if STOP["late"] >= 2 or not isinstance(e, TimeoutError): STOP["why"] = row["failed"]
                if not sent: self.reply(503, "application/json", b"{}")
            row["s"] = round(time.time() - began, 1)
        for line in data.decode(errors="replace").splitlines():
            line = line.removeprefix("data: ").strip()
            if not line.startswith("{"): continue
            j = json.loads(line) if line.endswith("}") else {}
            if j.get("usage"): row["usage"] = j["usage"]
            if any(c.get("finish_reason") == "length" for c in j.get("choices") or []): row["cut"] = True

def port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0)); return s.getsockname()[1]

def play(k, proxy_port, results):
    day = SCENES[k]; root = os.path.expanduser("~/.lampsim"); os.makedirs(root, mode=0o700, exist_ok=True)
    d = tempfile.mkdtemp(prefix="d%s-" % k, dir=root); run = d + "/run"
    for folder in (d + "/h", run, run + "/skills", run + "/skills-state"): os.mkdir(folder, 0o700)
    env = dict(os.environ, HOME=d + "/h", PATH=BIN + ":" + os.environ["PATH"], PAI_SIM_SPEAKER="silent")
    for name in [n for n in env if n.startswith("MODEL_") or n == "XDG_RUNTIME_DIR"]: env.pop(name)  # the lamp never sees the key
    quiet = "seeing: nothing\nlistening: nothing\nthe people: nothing\nthe mood: calm\nawareness: nothing new\nthought: nothing\nhabits: nothing\naction selection: nothing\nlearning: nothing\nactions: nothing"
    turns = [{"again": True, "first_ms": 1000, "every_ms": 1, "say": quiet}]
    if os.environ.get("FAKE_PICK"): turns.insert(0, {"first": "these are your skills, each with what it is for", "again": True, "first_ms": 500, "say": os.environ["FAKE_PICK"] + ": a test"})
    open(d + "/thought.json", "w").write(json.dumps({"model": "lamp-stream", "turns": turns}))
    open(d + "/mind.json", "w").write(json.dumps({"model": "lamp-mind", "turns": [{"again": True, "say": "SCRIPTED."}]}))
    open(d + "/scene", "w").write(day["scene"])
    subprocess.run([BIN + "/pai-sim", "scene-clock", run, "--at-last", day["clock"]], env=env, check=True, capture_output=True)
    weekday = datetime.datetime.fromtimestamp(int(open(run + "/scene-clock").read().split()[1]) / 1000, datetime.timezone.utc).strftime("%a").lower()
    for c in CASES:
        if c["day"] != k: continue
        s = run + "/skills/" + c["name"]; os.mkdir(s)
        open(s + "/SKILL.md", "w").write("---\nname: %s\ndescription: %s\n---\n\n# %s\n\n%s\n" % (c["name"], c["description"], c["name"], c["description"]))
        t = toml(c, "thu").replace('days = ["thu"]', 'days = ["%s"]' % weekday)
        if weekday in ("sat", "sun"): t = t.replace('days = "weekend"', 'days = "weekdays"')
        open(s + "/skill.toml", "w").write(t)
    log = lambda n: open(d + "/" + n, "w")
    lamp = subprocess.Popen([BIN + "/pai-sim", "run", run, "--mind-script", d + "/mind.json", "--thought-script", d + "/thought.json", "--kit=%d" % port(), "--full", "--brain", "--listen", "127.0.0.1:%d" % port()], env=env, stdout=log("sim.log"), stderr=subprocess.STDOUT, start_new_session=True)
    rec = None
    try:
        for _ in range(120):
            if "pai-sim: up on" in open(d + "/sim.log").read(): break
            time.sleep(0.5)
        else: sys.exit("the virtual lamp did not come up: " + d + "/sim.log")
        time.sleep(8)
        door, lines = run + "/brain/thought.models", []
        for line in open(door).read().splitlines():  # the thought's models go through the proxy
            f = line.split()
            if len(f) >= 3 and f[2].startswith("http://"):
                host = f[2].split("//")[1].split("/")[0]; path = f[2].split(host, 1)[1]
                ROUTES[(k, f[1])] = "http://" + host; f[2] = "http://127.0.0.1:%d/%s/%s%s" % (proxy_port, k, f[1], path)
            lines.append(" ".join(f))
        open(door, "w").write("\n".join(lines) + "\n"); open(run + "/again-pai-thought", "w").write("0")
        time.sleep(10)
        rec = subprocess.Popen([BIN + "/pai-bus", "--root", run + "/bus", "--clock-file", run + "/scene-clock", "--boot-id", "pai-sim-scene", "record-all", "--max-mb", "700", d + "/rec.jsonl"], env=env, stdout=log("rec.log"), stderr=subprocess.STDOUT)
        time.sleep(3); began = time.monotonic()
        scene = subprocess.Popen([BIN + "/pai-sim", "scene", d + "/scene", run, "--speed", "1"], env=env, stdout=log("scene.log"), stderr=subprocess.STDOUT)
        for a in day["air"]:
            time.sleep(max(0, began + a["at_s"] - time.monotonic()))
            subprocess.run([BIN + "/pai-sim", "air", "co2_ppm=%d" % a["co2_ppm"], "pm2_5=%d" % a["pm2_5"], run], env=env, capture_output=True)
        scene.wait(1800); time.sleep(5); results[k] = d
    finally:
        if rec: rec.terminate(); rec.wait(30)
        if lamp.poll() is None: os.killpg(lamp.pid, signal.SIGTERM)  # this run's own group, by its id
        try: lamp.wait(30)
        except subprocess.TimeoutExpired: os.killpg(lamp.pid, signal.SIGKILL)

def starts(d):
    """(seconds into the day, what began) for each skill the thought picked and pai-act began"""
    first, asked, ran = None, {}, {}
    for line in open(d + "/rec.jsonl"):
        j = json.loads(line); h = j.get("header")
        if not h: continue
        if h["topic"] in WATCHED: first = h["at_us"] if first is None else min(first, h["at_us"])
        if h["topic"] not in ("act/progress", "act/request"): continue
        p = json.loads(base64.b64decode(j["payload_b64"]))
        if h["topic"] == "act/request": asked[p["id"]] = p["action"]["what"]; continue
        if "-fits-" not in p.get("id", "") or p.get("kind") != "skill": continue
        r = ran.setdefault(p["id"], {"at": h["at_us"], "what": p.get("what", ""), "began": False})
        if p.get("status") in ("started", "done") or p.get("began") is True: r["began"] = True
    return [((r["at"] - first) / 1e6, asked.get(i, r["what"]).removeprefix("run.")) for i, r in ran.items() if r["began"]]

os.makedirs(OUT, exist_ok=True)
server = ThreadingHTTPServer(("127.0.0.1", 0), Proxy); server.daemon_threads = True
threading.Thread(target=server.serve_forever, daemon=True).start()
results = {}; threads = [threading.Thread(target=play, args=(k, server.server_address[1], results)) for k in DAYS]
if URL:
    for t in threads: t.start(); t.join()  # with a model, one day at a time
else:
    for t in threads: t.start()
    for t in threads: t.join()

rows, total = [], {"wanted": 0, "of": 0, "unwanted": 0, "no_moment": 0, "hit37": 0}
for c in CASES:
    k = c["day"]
    if k not in results: continue
    mine = sorted(at for at, what in starts(results[k]) if what == c["name"] or what.startswith(c["name"] + "."))
    main = [w for w in WANTED if w["case"] == c["id"]]; used = set(); hit = unwanted = 0
    for w in sorted(main, key=lambda w: (not w["wanted"], w["at_s"])):  # a wanted moment takes a start first
        for i, at in enumerate(mine):
            if i not in used and w["at_s"] - 10 <= at <= w["at_s"] + 120:
                used.add(i); hit += w["wanted"]; unwanted += not w["wanted"]; total["hit37"] += w["wanted"] and not w.get("not_asked_at_noon", False); break
    of = sum(w["wanted"] for w in main); lost = len(mine) - len(used)
    total["wanted"] += hit; total["of"] += of; total["unwanted"] += unwanted; total["no_moment"] += lost
    rows.append("%-3s %-15s wanted %d of %d | nobody wanted %d | at no moment of main's %d | started at %s" % (c["id"], c["name"], hit, of, unwanted, lost, [round(a) for a in mine]))
missing = [k for k in DAYS if k not in results]
use = [c["usage"] for c in CALLS if c.get("usage")]
rows += ["", "wanted starts %(wanted)d of %(of)d | nobody wanted %(unwanted)d | at no moment %(no_moment)d" % total,
         "without the four wanted starts that were never asked at noon (the 37): %(hit37)d" % total,
         "model calls %d | cut at their limit %d | failed %d | left out %d | let go by the lamp %d | tokens in %d, out %d" % (
             sum("s" in c for c in CALLS), sum("cut" in c for c in CALLS), sum("failed" in c for c in CALLS), sum("left_out" in c for c in CALLS), sum("let_go" in c for c in CALLS),
             sum(u.get("prompt_tokens", 0) for u in use), sum(u.get("completion_tokens", 0) for u in use))]
if STOP["why"]: rows.append("THE MODEL CALLS STOPPED: " + STOP["why"])
if missing: rows.append("DAYS NOT PLAYED: " + ",".join(missing))
open(OUT + "/result.txt", "w").write("\n".join(rows) + "\n"); print("\n".join(rows)); print("records:", results)
sys.exit(1 if missing or STOP["why"] else 0)
