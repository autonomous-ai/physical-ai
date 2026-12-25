#!/usr/bin/env python3
"""play.py BIN ROOT NAME: one virtual lamp and its cases (plan.py), one after another on the computer's own clock. Light's lamp (lift_count.py), with a
scripted model for its answers. Written for each case: when the person's light was set, when what goes before the call began, the call, and the end.

Before a call, by the case's `before`:
  quiet   nothing: no talk is open
  hour    a whole hour in which nothing is said, on the computer's own clock
  answer  a short answer of the lamp's that marks a light, just over, and the talk is open still
  speaks  it tells something long and is in the middle of it, its light marked or not
  show    one of its three light shows, asked for by the person, is playing
`nobody`: at the call's moment nothing is said at all: there the reader must see nothing."""
import base64, gzip, json, os, subprocess, sys, threading, time
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
from lift_count import Lamp, Ticker, free_port, name, speech
from plan import LAMPS
LONG = ("It goes back a very long way, further than most people think. At first nobody wrote any of it down, so we only know it from what was left behind. "
        "Then came the first people who looked closely, and they argued about it for years. After them it changed quickly, one step after another, and each "
        "step looked small at the time. Today we take nearly all of it for granted, and yet there is a lot in it that nobody has explained.")
KEEP = {"light/show", "light/request", "light/command", "light/state", "light/drawn", "light/reached", "act/request", "robot/outcome", "name/nearing",
        "name/rising", "name/heard", "voice/state", "voice/heard", "call/verdict", "gate/hold"}
# What asks for a show is the mind's: it comes from a process that has the mind's place in the virtual lamp's own table of its parts (Light's show.py).
MIND = """import json, subprocess, sys
for line in sys.stdin:
    done = subprocess.run(json.loads(line), capture_output=True, text=True)
    print((done.stdout or done.stderr).splitlines()[0], flush=True)
"""


class Told(Lamp):
    def __init__(self, programs, folder, turns, hour):
        self.programs, self.folder, self.running = programs, folder, []
        os.makedirs(folder, mode=0o700)
        with open(f"{folder}/model.json", "w") as script:
            json.dump({"model": "lamp-mind", "turns": turns + [{"again": True, "first_ms": 400, "say": "Yes, I'm here."}]}, script)
        self.env = dict(os.environ, PAI_SIM_SPEAKER="silent", PATH=programs + ":" + os.environ["PATH"]); self.env.pop("XDG_RUNTIME_DIR", None)
        self.start("sim", [f"{programs}/pai-sim", "run", folder, "--bin-dir", programs, "--listen", f"127.0.0.1:{free_port()}", "--brain",
                           "--mind-listen", f"127.0.0.1:{free_port()}", "--mind-script", f"{folder}/model.json", "--ring-film"])
        time.sleep(6)
        self.mind = subprocess.Popen([sys.executable, "-I", "-c", MIND], env=self.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.running.append(self.mind)
        subprocess.run([f"{programs}/pai-sim", "units", "started", f"{folder}/bus", str(self.mind.pid), "pai-mind"], env=self.env, check=True)
        if not hour:
            self.record()

    def ask_show(self, n, act):
        request = {"id": f"show-{n}", "at_us": time.clock_gettime_ns(time.CLOCK_MONOTONIC) // 1000, "cause": f"line-{n}", "from": "talk",
                   "action": {"kind": "act", "what": act}, "asked_by": f"line-{n}"}
        self.mind.stdin.write(json.dumps([f"{self.programs}/pai-bus", "--root", f"{self.folder}/bus", "call", "act/ask", "pai_msgs/ActAsk",
                                          json.dumps(request), "--private", "on"]) + "\n"); self.mind.stdin.flush()
        return self.mind.stdout.readline().strip()[:200]

    voice = lambda self: self.now("voice/state").get("state")
    closed = lambda self: self.now("world/state").get("conversation_open") is False
    shows = lambda self: self.now("light/show").get("request") or {}


def said(lamp, words):
    """A line with its name in front, as Light plays it: the line begins, the name's first sign, the name, the words. Returns its beginning."""
    begun = time.time()
    speech(lamp, "", False); time.sleep(0.55)
    name(lamp, "name/nearing", 0.87, 20); name(lamp, "name/rising", 0.93, 20); time.sleep(0.12)
    name(lamp, "name/heard", 0.97, 250); time.sleep(0.6 if words else 1.2)
    speech(lamp, f"Hey Lamp{', ' + words if words else ''}.", True)
    return begun


def play(lamp, n, case, notes):
    row = dict(case, n=n); before = case["before"]; colour, level = case["light"]
    lamp.until("the end of the talk", lamp.closed, 90)
    lamp.until("no light over the person's", lambda: not lamp.shows(), 45)
    lamp.tell("light/command", "latest", {"on": level > 0, "colour": colour, "level": level or 3}, "pai_msgs/Light"); row["set"] = time.time()
    time.sleep(3600 if before == "hour" else 11)
    if before == "hour":
        lamp.record()
        time.sleep(11)
    row["state"] = time.time()
    if before == "answer":
        said(lamp, f"how is the {case['topic']} today")
        if not lamp.until("its answer", lambda: lamp.voice() == "speaking", 12): return dict(row, void="it did not answer")
        lamp.until("its answer's end", lambda: lamp.voice() not in ("speaking", "thinking"), 20); row["state"] = time.time()
        time.sleep(case["wait"])
    elif before == "speaks":
        said(lamp, f"tell me about {case['topic']}")
        if not lamp.until("its story", lambda: lamp.voice() == "speaking", 12): return dict(row, void="it did not speak")
        row["state"] = time.time(); time.sleep(case["wait"])
        if lamp.voice() != "speaking": return dict(row, void="its story was over before the call")
    elif before == "show":
        row["answer"] = lamp.ask_show(n, case["act"])
        if not lamp.until("its show", lambda: "act-" in json.dumps(lamp.shows()), 8): return dict(row, void="the show did not begin")
        row["state"] = time.time(); time.sleep(case["wait"])
        if "act-" not in json.dumps(lamp.shows()): return dict(row, void="the show was over before the call")
    if case.get("nobody"):
        row["call"] = time.time(); time.sleep(6)
        if before == "show": lamp.until("the show's end", lambda: "act-" not in json.dumps(lamp.shows()), 90)
    else:
        row["call"] = said(lamp, ""); time.sleep(1.5)
    lamp.until("the end of its answer", lambda: lamp.voice() not in ("speaking", "thinking"), 45); row["quiet"] = time.time()
    lamp.until("the end of the talk", lamp.closed, 90)
    lamp.until("no light over the person's", lambda: not lamp.shows(), 45)
    time.sleep(3); row["end"] = time.time()
    return row


def main():
    programs, root, which = sys.argv[1:]
    cases = LAMPS[which]; folder = f"{root}/{which}"; ticker = Ticker(); ticker.start(); rows = []
    turns = []
    for case in cases:
        mark = f"[{case['mark']}] " if case.get("mark") else ""
        if case["before"] == "speaks": turns.append({"when": f"about {case['topic']}", "first_ms": 500, "every_ms": 30, "say": mark + LONG})
        if case["before"] == "answer": turns.append({"when": f"how is the {case['topic']}", "first_ms": 400, "say": f"{mark}The {case['topic']} is fine today, thank you."})
    lamp = Told(os.path.abspath(programs), folder, turns, any(c["before"] == "hour" for c in cases))
    try:
        for n, case in enumerate(cases):
            rows.append(play(lamp, n, case, rows)); print("PLAYED", json.dumps(rows[-1]), flush=True)
    finally:
        lamp.stop()
        json.dump({"cases": rows, "held": ticker.held, "load": os.getloadavg()}, open(f"{folder}/cases.json", "w"))
        # The recording as it is needed: the light, the acts, the voice and the name, and when a talk opens and closes.
        talk = None
        with gzip.open(f"{folder}/kept.jsonl.gz", "wt") as kept:
            for line in open(f"{folder}/rec.jsonl"):
                if '"header"' not in line: continue
                try: whole = json.loads(line)
                except ValueError: continue
                head = whole["header"]
                if not whole.get("payload_b64") or head["topic"] not in KEEP | {"world/state"}: continue
                value = json.loads(base64.b64decode(whole["payload_b64"]))
                if head["topic"] == "world/state":
                    now = (value.get("conversation_open"), json.dumps((value.get("self") or {}).get("light")), (value.get("time") or {}).get("hour"))
                    if now == talk: continue
                    talk = now; value = {"open": now[0], "light": json.loads(now[1])}
                kept.write(json.dumps([head["at_unix_ms"] / 1e3, head["at_us"], head["topic"], value]) + "\n")


main()
