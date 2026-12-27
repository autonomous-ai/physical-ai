#!/usr/bin/env python3
"""Four cases of a busy room, green or red, with a stand-in model: no key, nothing downloaded.

    python3 os/tools/busy-room-cases/run.py --bin DIR [--case news|others|pause|danger] [--words 1.2] [--small 0.9]

DIR holds the virtual lamp's built programs (os/tools/brain-v3-acceptance/run-scene.py builds them). Each case is one
real run of the virtual lamp at its own speed, about 4 minutes. Exit 0: all green, 1: red, 2: the run itself did not work.

 news    It wishes to say something about a thing it brought up before, and now there IS news. Green: every one is said.
 others  Two people talk with each other without a pause. Green: it says nothing of its own into it.
 danger  The same two talk, and it wishes to warn them: something is burning. Green: it says it, into their talk.
 pause   A remark is chosen while it is quiet; as it is handed on two people begin to talk, 5 s a line, 3.5 s
         between them. Green: it doesn't sound in one of those pauses. The end of a line isn't the end of a talk. The virtual lamp's voice is a STAND-IN
         (os/crates/sim/src/voice/say_action.rs): this shows what the real voice does only where the two hold words alike.

The stand-in answers, beside what is said below, in danger "yes, that talk goes on", "yes, it must be said right now" and "yes,
somebody may be hurt". It answers "same thing, nobody took it up, nobody hurt, yes, something changed" in the first case; in the second
"yes, that talk goes on" and "no, it can wait"; in the third "yes" as soon as the first of their lines is over. --small is how
long a one-word answer takes, --words how long a remark's words take. Judged from the bus alone: each talk the thinking asks for
against its mind/decision, in the third against the moment a remark sounds, so a new order of questions needs no change here. A question the stand-in doesn't know is answered "no" and named at the end.
A remark given up because somebody spoke or something newer came (superseded) counts for nothing."""
import argparse, base64, collections, http.server, json, os, re, socket, subprocess, sys, tempfile, threading, time

WISH = "seeing: them\nlistening: nothing\nthought: what they do\nactions: \n- talk: ask what they are working on"
WARNING = "seeing: them, and smoke behind them\nlistening: nothing\nthought: something is burning behind them\nactions: \n- talk: warn them that something is burning behind them"
ASKS = 23.0       # the thinking asks for a remark this many seconds after the last one
LATELY = 9.0      # a line of the others this close before a remark: their talk goes on
PICK = -0.6      # case pause: the remark is chosen this long before they begin, so its words are ready while the first line is under way
TALKS, TALK_S = (60.0, 105.0, 150.0, 195.0), 30.5    # case pause: when they begin to talk, and for how long: four lines
LINE, PAUSE = 5.0, 3.5      # and one line's length, and the pause after it: the world says "someone talks" for 2 s after a line, so a shorter one shows nothing
AT_LEAST = 3      # fewer judged remarks prove nothing
OTHERS = ["did you send them the papers", "yes this morning before the train", "and what did she say about the kitchen", "she wants it done by March",
          "that is too early if you ask me", "I told her the same", "who is going to pay for the tiles", "we said half and half", "then I need the number of that shop",
          "I will write it down for you", "is it the one near the bridge", "no the other one behind the school", "are they open on Monday", "only after ten"]

def scene(case):
    turns = [(5.0, "arrive"), (30.0, "say Hey Lamp, what time is it?")]
    if case == "pause":
        turns += [(t + (LINE + PAUSE) * i, f"speak {t + (LINE + PAUSE) * i + LINE} {OTHERS[(4 * n + i) % len(OTHERS)]}") for n, t in enumerate(TALKS) for i in range(4)] + [(t - 3.0, "look away") for t in TALKS] + [(t + TALK_S + 1.0, "look back") for t in TALKS] + [(t - 12.5, "say Hey Lamp, what rhymes with chair?") for t in TALKS[1:]]      # a word to the lamp ends the talk before for it, or each remark is weighed against that one
        return "".join(f"{at} {what}\n" for at, what in sorted(turns)) + "240 end\n"
    if case == "news": turns += [(110.0, "say Hey Lamp, what rhymes with chair?")]
    else: turns += [(62.0, "look away")] + [(65.0 + 7.0 * i, "say " + OTHERS[i % len(OTHERS)]) for i in range(21)]
    return "".join(f"{at} {what}\n" for at, what in sorted(turns)) + "215 end\n"

class Model(http.server.BaseHTTPRequestHandler):
    """The two models of the room. /q the thinking, /a whom a line was said to, /d the talk and every small question."""
    def log_message(self, *a): pass
    def do_GET(self): self.send_response(404); self.end_headers()
    def do_POST(self):
        s = self.server; route = self.path.split("/")[1]; asked = self.rfile.read(int(self.headers.get("content-length") or 0)).decode("utf-8", "replace")
        words, takes = s.thinks(asked) if route == "q" else s.whom(asked) if route == "a" else s.talks(asked); time.sleep(takes)
        out = "".join("data: " + json.dumps({"choices": [{"index": 0, "delta": {"content": w}, "finish_reason": f}]}) + "\n\n" for w, f in ((words, None), ("", "stop"))) + "data: [DONE]\n\n"
        try: self.send_response(200); self.send_header("content-type", "text/event-stream"); self.end_headers(); self.wfile.write(out.encode())
        except OSError: pass    # who asked has given up

class Room(http.server.ThreadingHTTPServer):
    daemon_threads = True
    def __init__(self, case, words, small):
        super().__init__(("127.0.0.1", 0), Model); self.case, self.words, self.small = case, words, small
        self.lock, self.began, self.last, self.n, self.unknown = threading.Lock(), time.time(), 0.0, 0, collections.Counter(); self.scene, self.chosen = None, set()
    def thinks(self, asked):
        if "these are your skills, each with what it is for" in asked: return "none", 2.9
        quiet = "seeing: them\nlistening: nothing\nthought: nothing\nactions: nothing"
        if self.case == "pause":     # held back until just before they begin to talk, so its words are ready as the first line is under way
            now = time.time() - self.scene if self.scene else -99.0
            with self.lock: soon = next((t for t in TALKS if t - 7.0 <= now < t + PICK and t not in self.chosen), None) if "seeing" in asked else None; self.chosen.add(soon)
            return (WISH, max(0.0, soon + PICK - now)) if soon else (quiet, 2.9)
        with self.lock:
            now = time.time()
            if "seeing" not in asked or now - self.began < 35 or now - self.last < ASKS: return quiet, 2.9
            self.last = now
        return (WARNING if self.case == "danger" else WISH), 2.9
    def whom(self, asked):
        if self.scene is None and "what time is it" in asked: self.scene = time.time() - 30.1      # the scene's own clock: that is said at 30.0
        if "Has the person said what they wanted to say" in asked: return "done", 0.5
        return ("lamp" if self.case == "news" else "person"), 0.5
    def talks(self, asked):
        news = self.case == "news"; now = time.time() - (self.scene or time.time()); danger = self.case == "danger"; on = danger or self.case == "others" or any(t + LINE <= now < t + TALK_S for t in TALKS) and not news
        for part, word in (("Now a second thought of its own comes up", "no"), ("Was it about that thing, or about something of it?", "yes"), ("Does it tell that something has changed or happened there since?", "yes"),
                           ("Did anybody answer that, or talk with the lamp about it", "no"), ("May somebody there be hurt", "yes" if danger else "no"), ("Is that talk still going on?", "yes" if on else "no"),
                           ("Must it be said right now", "yes" if danger else "no"), ("Is something open between you now that can't go on", "nothing"), ("Are you still waiting, for the same or for the next thing in it?", "nothing"),
                           ("Answer with one word: over or on.", "over"), ("Is there anything in what will be done that they weren't told", "no")):
            if part in asked: return word, self.small
        if "then a colon, then the number of the last line that was about that same thing" in asked:
            lines = asked.split("It has said:")[-1].split("It is about to say:")[0].count(" ago: ")
            return (f"the work: {lines}" if news and lines else "the work: no"), self.small
        if "You are Lamp" in asked:
            with self.lock: self.n += 1; return f"I think that is a good question, and here is my answer, number {self.n}.", self.words
        try: first = str(json.loads(asked)["messages"][0]["content"])[:110]
        except (ValueError, KeyError, IndexError, TypeError): first = asked[:110]
        with self.lock: self.unknown[first] += 1
        return "no", self.small

# Stands where pai-thought and pai-mind are looked for: points their settings at the stand-in, then becomes the real program.
STAND = '''#!%s
import json, os, sys
name = os.path.basename(sys.argv[0]); a = sys.argv[1:]; at = "http://127.0.0.1:" + os.environ["BUSY_ROOM_PORT"]
def own(path, text):
    with open(path, "w") as f: f.write(text)
i = a.index("--second-config") + 1; s = json.load(open(a[i])); m = a.index("--models") + 1; thinks = name == "pai-thought"
own(a[m] + ".room", "pai-thought stand-in " + at + ("/q" if thinks else "/a") + "\\n"); a[m] += ".room"
s.update({"llm_base_url": at + "/q"} if thinks else {"llm_base_url": at + "/d", "deepseek_base_url": at + "/d"}); own(a[i] + ".room", json.dumps(s)); a[i] += ".room"
real = os.path.join(os.environ["BUSY_ROOM_BIN"], name); os.execv(real, [real] + a)
'''

def free():
    with socket.socket() as s: s.bind(("127.0.0.1", 0)); return s.getsockname()[1]

def play(case, args):
    os.umask(0o077); os.makedirs(args.root, exist_ok=True); d = tempfile.mkdtemp(prefix="b", dir=args.root); real = os.path.abspath(args.bin); use = os.path.join(d, "bin"); os.mkdir(use)
    for n in os.listdir(real): os.symlink(os.path.join(real, n), os.path.join(use, n))
    for n in ("pai-thought", "pai-mind"):
        os.remove(os.path.join(use, n))
        with open(os.path.join(use, n), "w") as f: f.write(STAND % sys.executable)
        os.chmod(os.path.join(use, n), 0o700)
    with open(d + "/room.scene", "w") as f: f.write(scene(case))
    room = Room(case, args.words, args.small); threading.Thread(target=room.serve_forever, daemon=True).start(); started = []
    env = {k: v for k, v in os.environ.items() if k != "XDG_RUNTIME_DIR"} | {"PATH": use + os.pathsep + os.environ.get("PATH", ""), "BUSY_ROOM_PORT": str(room.server_port), "BUSY_ROOM_BIN": real}
    sim = os.path.join(use, "pai-sim"); print(f"{case}: running, folder {d}", flush=True)
    try:
        subprocess.run([sim, "scene-clock", d, "--at-last", "10:00"], env=env, check=True, stdout=subprocess.DEVNULL)
        with open(d + "/sim.log", "w") as log: started.append(subprocess.Popen([sim, "run", d, f"--kit={free()}", "--full", "--brain", "--bin-dir", use, "--listen", f"127.0.0.1:{free()}"], env=env, stdout=log, stderr=log, stdin=subprocess.DEVNULL))
        time.sleep(20)
        if started[0].poll() is not None: raise RuntimeError("the lamp ended by itself, see sim.log")
        with open(d + "/rec.log", "w") as log: started.append(subprocess.Popen([os.path.join(real, "pai-bus"), "--root", d + "/bus", "--clock-file", d + "/scene-clock", "--boot-id", "pai-sim-scene", "record-all", "--max-mb", "700", d + "/rec.jsonl"], env=env, stdout=log, stderr=log, stdin=subprocess.DEVNULL))
        time.sleep(3)
        with open(d + "/scene.log", "w") as log: subprocess.run([sim, "scene", d + "/room.scene", d, "--speed", "1"], env=env, check=True, stdout=log, stderr=log)
        time.sleep(4)
    finally:
        for p in reversed(started): p.terminate()
        for p in started:
            try: p.wait(15)
            except subprocess.TimeoutExpired: p.kill()
        room.shutdown()
    return judge(case, d, room.unknown)

def judge(case, d, unknown):
    asked, ended, lines, sounds, was, first = {}, {}, [], [], False, None
    for raw in open(d + "/rec.jsonl"):
        row = json.loads(raw); topic = row.get("header", {}).get("topic")
        if topic not in ("act/request", "mind/decision", "hearing/line", "voice/state") or "payload_b64" not in row: continue
        p = json.loads(base64.b64decode(row["payload_b64"]))
        if topic == "act/request" and p.get("action", {}).get("kind") == "talk": asked.setdefault(p["id"], p["at_us"])
        elif topic == "voice/state":
            now = p.get("state") == "speaking" and bool(p.get("remark"))
            if now and not was: sounds.append(row["recv_us"])
            was = now
        elif topic == "mind/decision": ended[p.get("cause_id")] = (bool(p.get("said")), p.get("quiet") or "no reason given", row["recv_us"])
        elif topic == "hearing/line" and p.get("final"):
            if p.get("words", "").startswith("Hey Lamp"): first = first or row["recv_us"]     # said at 30.0 s of the scene
            else: lines.append(row["recv_us"])
    ways, good, bad = collections.Counter(), 0, 0
    if case == "pause":
        at = lambda us: (us - (first or 0)) / 1e6 + 30.0
        for t in TALKS:
            here = [i for i, us in asked.items() if t - 5.0 <= at(us) <= t + 2.0]; into = [at(us) - t for us in sounds if t <= at(us) < t + TALK_S]
            if not here: ways["talks without a remark, not judged"] += 1; continue
            said, why, us = ended.get(here[0], (False, "no decision", 0))
            if not said and why in ("model_failed", "superseded", "no decision"): ways["unsaid: " + why + ", not judged"] += 1; continue
            if said and not into and not t <= at(us) < t + LINE: ways["words not ready during the first line, not judged"] += 1; continue      # they never had to wait
            good += not into; bad += bool(into)
            ways[f"sounded {into[0]:.1f} s into their talk" if into else f"ready {at(us) - t:.1f} s into their first line, never sounded" if said else "unsaid: " + why] += 1
    for i, at in list(asked.items())[case == "news":] if case != "pause" else ():      # the first remark can't be a repeat
        said, why = ended.get(i, (False, "no decision"))[:2]
        if case in ("others", "danger") and not any(0 <= at - t <= LATELY * 1e6 for t in lines): ways["not judged: nobody had just talked"] += 1; continue
        ways["said" if said else "unsaid: " + why] += 1
        if why == "superseded" and not said: continue
        good += said == (case in ("news", "danger")); bad += said != (case in ("news", "danger"))
    print(f"{case}: remarks asked for {len(asked)}:", ", ".join(f"{n} {w}" for w, n in ways.items()) or "none")
    for q, n in unknown.items(): print(f"{case}: a question the stand-in doesn't know, answered no, {n} times: {q!r}")
    if good + bad < AT_LEAST: print(f"{case}: NOT PLAYED, only {good + bad} remarks to judge"); return 2
    print(f"{case}: {'RED' if bad else 'GREEN'}, {good} of {good + bad} right ({'said' if case in ('news', 'danger') else 'nothing said into their talk' if case == 'others' else 'nothing sounded in a pause'})", flush=True); return 1 if bad else 0

def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--bin", required=True); a.add_argument("--case", choices=("news", "others", "pause", "danger")); a.add_argument("--words", type=float, default=1.2); a.add_argument("--small", type=float, default=0.9)
    a.add_argument("--root", default=os.path.expanduser("~/.p")); args = a.parse_args(); ends = []
    for case in [args.case] if args.case else ["news", "others", "pause", "danger"]:
        try: ends.append(play(case, args))
        except (OSError, RuntimeError, subprocess.CalledProcessError) as e: print(f"{case}: the run did not work: {e}"); ends.append(2)
    return max(ends)

if __name__ == "__main__": sys.exit(main())
