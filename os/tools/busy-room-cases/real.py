#!/usr/bin/env python3
"""A busy room of seven minutes, played once by the virtual lamp with a REAL model: how often does it speak by itself, and does a remark run out of time?

    LAMP_SENSOR_RELAY_KEY=... python3 os/tools/busy-room-cases/real.py --bin DIR [--think 580] [--talk 265] [--whose 60] [--all 805]
    python3 os/tools/busy-room-cases/real.py --bin DIR --dry          made-up answers: no key, nothing is asked

DIR holds the virtual lamp's built programs (os/tools/brain-v3-acceptance/run-scene.py builds them). Model and address are the lamp's own
(deploy/robots/lamp/models, the line pai-thought); the talk's questions go to that model too. MODEL and URL: another.
The room (busy.scene): a face under a new number every 7 s, somebody on the phone, five questions to the lamp.

As many questions at once as the lamp asks. The limits are hard, --think, --talk and --whose each and --all together: what is over them is
refused, and the play counts only up to there. The first 401, 402, 403 or 429 ends it at once, and so do two calls in a row that fail
(the first may take 60 s, later ones 20). The key stays in this program: the lamp's programs are not given it, nothing prints it.
Exit 0: played to its end inside the limits, 1: it counts only up to the minute named, 2: the run itself did not work."""
import argparse, base64, collections, http.client, http.server, json, os, pathlib, select, sys, threading, time, urllib.parse
import run

HERE = pathlib.Path(__file__).resolve().parent
MODELS = HERE.parents[1] / "deploy/robots/lamp/models"
STOP = (401, 402, 403, 429)
LONGEST = {"d": 400, "q": 4000, "a": 4000}      # tokens, where the lamp itself sets no limit

def thinks(b): return b.get("reasoning_effort") not in (None, "none") or (b.get("thinking") or {}).get("type") == "enabled"

class Ask(run.Model):
    def do_POST(self):
        s = self.server; r = self.path.split("/")[1]; asked = self.rfile.read(int(self.headers.get("content-length") or 0))
        with s.lock:
            why = s.shut or ("limit" if s.used[r] >= s.most[r] or sum(s.used.values()) >= s.most["all"] else None)
            if why: s.refused.append((time.time() - s.began, why))
            else: s.used[r] += 1; s.open += 1; s.at_once = max(s.at_once, s.open)
        if why: self.send_response(503); self.end_headers(); return
        t = time.time(); how = "failed"
        try: how = self.made_up(r, asked) if s.dry else self.pass_on(r, asked)
        finally:
            with s.lock:
                s.open -= 1; s.calls.append((r, how, time.time() - t)); s.bad = s.bad + 1 if how == "failed" else 0 if how == "answered" else s.bad
                if s.bad >= 2: s.shut = s.shut or "two calls in a row failed"
    def made_up(self, r, asked):
        s = self.server; words, takes = {"q": s.thinks, "a": s.whom, "d": s.talks}[r](asked.decode("utf-8", "replace")); time.sleep(takes)
        out = "".join("data: " + json.dumps({"choices": [{"index": 0, "delta": {"content": w}, "finish_reason": f}]}) + "\n\n" for w, f in ((words, None), ("", "stop"))) + "data: [DONE]\n\n"
        try: self.send_response(200); self.send_header("content-type", "text/event-stream"); self.end_headers(); self.wfile.write(out.encode())
        except OSError: return "given up by the lamp"
        return "answered"
    def pass_on(self, r, asked):
        s = self.server; b = json.loads(asked); b["model"] = s.model
        if "max_tokens" not in b and "max_completion_tokens" not in b: b["max_tokens"] = LONGEST["q" if thinks(b) else r]
        if r == "d":
            if not thinks(b): b["reasoning_effort"] = "none"; b["chat_template_kwargs"] = {"enable_thinking": False}
            b.pop("thinking", None)      # the talk's own model is told so; this one goes by reasoning_effort
        c = s.line(); c.timeout = 20 if s.answered else 60; got = b""
        try:
            if c.sock: c.sock.settimeout(c.timeout)
            c.request("POST", s.at.path.rstrip("/") + "/chat/completions", json.dumps(b), {"content-type": "application/json", "authorization": "Bearer " + s.key, "accept": self.headers.get("accept", "*/*")})
            a = c.getresponse(); s.codes[a.status] += 1
            if a.status in STOP: s.shut = s.shut or f"the service said {a.status}"
            try:
                self.send_response(a.status); self.send_header("content-type", a.getheader("content-type", "application/json")); self.end_headers()
                while chunk := a.read1(65536): got += chunk; self.wfile.write(chunk); self.wfile.flush()
            except (BrokenPipeError, ConnectionResetError): c.close(); return "given up by the lamp"
            if a.status != 200: c.close(); return "failed"
            s.answered = True; s.idle.append((c, time.time())); s.names.update(run_names(got)); return "answered"
        except (OSError, http.client.HTTPException): c.close(); return "failed"

def run_names(got):
    rows = (l[5:].strip() for l in got.decode("utf-8", "replace").splitlines() if l.startswith("data:")); names = set()
    for row in rows:
        try: names.add(json.loads(row).get("model"))
        except (ValueError, AttributeError): pass
    return names - {None}

class Gate(run.Room):
    def __init__(self, args, key):
        super().__init__("others", 1.1, 0.85); self.RequestHandlerClass = Ask; self.key, self.dry = key, args.dry
        self.most = {"q": args.think, "d": args.talk, "a": args.whose, "all": args.all}; self.used, self.codes, self.names = collections.Counter(), collections.Counter(), collections.Counter()
        self.calls, self.refused, self.idle, self.shut, self.bad, self.open, self.at_once, self.answered = [], [], [], None, 0, 0, 0, False
        _, model, base = next(l.split()[:3] for l in MODELS.read_text().splitlines() if l.startswith("pai-thought ")); self.model = os.environ.get("MODEL", model); self.at = urllib.parse.urlsplit(os.environ.get("URL", base))
    def line(self):      # an open line is taken again, as the lamp does; a question is never sent twice
        while self.idle:
            c, since = self.idle.pop()
            if c.sock and time.time() - since < 20 and not select.select([c.sock], [], [], 0)[0]: return c
            c.close()
        return (http.client.HTTPSConnection if self.at.scheme == "https" else http.client.HTTPConnection)(self.at.netloc)

def judge(d, gate):
    asked, ended = {}, {}
    for raw in open(d + "/rec.jsonl"):
        row = json.loads(raw); topic = row.get("header", {}).get("topic")
        if topic not in ("act/request", "mind/decision") or "payload_b64" not in row: continue
        p = json.loads(base64.b64decode(row["payload_b64"]))
        if topic == "act/request" and p.get("action", {}).get("kind") == "talk": asked.setdefault(p["id"], p["at_us"])
        elif topic == "mind/decision": ended[p.get("cause_id")] = "said" if p.get("said") else "unsaid: " + (p.get("quiet") or "no reason given")
    print("MADE-UP ANSWERS" if gate.dry else f"model asked {gate.model}, named in the answers {dict(gate.names)}, codes {dict(gate.codes)}")
    print(f"remarks of its own asked for {len(asked)}:", ", ".join(f"{n} {w}" for w, n in collections.Counter(ended.get(i, "no decision") for i in asked).most_common()) or "none")
    for r, name in (("q", "the thinking"), ("d", "the talk"), ("a", "whose words")):
        took = sorted(t for route, how, t in gate.calls if route == r and how == "answered"); ways = dict(collections.Counter(how for route, how, _ in gate.calls if route == r))
        print(f"{name}: {gate.used[r]} calls, {ways}" + (f", seconds middle {took[len(took) // 2]:.2f}, one in ten over {took[int(len(took) * 0.9)]:.2f}, longest {took[-1]:.2f}" if took else ""))
    print(f"{sum(gate.used.values())} calls in all, at most {gate.at_once} open at once")
    if gate.refused: print(f"COUNTS ONLY UP TO minute {gate.refused[0][0] / 60:.2f} of the counter: {gate.refused[0][1]}; {len(gate.refused)} questions refused"); return 1
    print("COUNTS, to its end"); return 0

def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter); a.add_argument("--bin", required=True); a.add_argument("--dry", action="store_true"); a.add_argument("--root", default=os.path.expanduser("~/.p"))
    for name, most in (("think", 580), ("talk", 265), ("whose", 60), ("all", 805)): a.add_argument("--" + name, type=int, default=most)
    args = a.parse_args(); args.words, args.small = 1.1, 0.85; key = os.environ.pop("LAMP_SENSOR_RELAY_KEY", None)      # out of what the lamp's programs are given
    if not key and not args.dry: a.error("LAMP_SENSOR_RELAY_KEY is not set (or --dry)")
    gates = []; run.Room = lambda *_: gates.append(Gate(args, key)) or gates[-1]; run.scene = lambda _: (HERE / "busy.scene").read_text(); run.judge = lambda _, d, __: judge(d, gates[-1])
    try: return run.play("busy", args)
    except (OSError, RuntimeError, run.subprocess.CalledProcessError) as e: print(f"the run did not work: {e}"); return 2

if __name__ == "__main__": sys.exit(main())
