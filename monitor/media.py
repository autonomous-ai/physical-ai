"""media.py: the robot's camera and microphone for the page, serve.py's side.

serve.py hands it every path starting /media/ (after its own loopback Host check):
  /media/frame.jpg       the eyes' newest frame, as the camera made it (204 while there is none: the camera is shut, or
                         no session is live). However old it is, it is served: state.json gives its time
  /media/frame.jpg?at=T  the kept frame nearest T, a time in ms on the robot's clock; X-Taken-At says when it was taken
  /media/state.json      the faces on the newest frame, the room's level for the last 15 s, the last name, stop, line and
                         touch events, the words heard and said, the air's newest reading, and the session's state

The robot is read by media_loop.py, in an SSH session of its own beside serve.py's, which runs only while a page
asks: it starts at the first ask and ends 20 s after the last. While another holds the lamp under lamp-lock.sh it
does not connect, as serve.py doesn't (unless --beside-the-lock). Everything is kept in this process's memory: the
frames and words of the last 10 minutes, so a moment opens with what it had, and the last 15 s of the level. A forget
clears the frames and the words. No frame, level or event is ever written to a file or a log.
"""
import base64
import collections
import json
import os
import re
import subprocess
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
LOOP_PY = os.path.join(HERE, "media_loop.py")
IDLE_S = 20             # the session outlives the last ask by this long
LEVEL_KEEP_S = 15
EVENTS_KEEP = 80
SPEECH = ("voice/heard", "voice/said")
LINE = "voice/line"     # each line the lamp says, whole, with the act or the heard line it answers
SHOWN_MOST = 96 << 20   # the pictures of the last 10 minutes, in memory
TEXT_MOST = 2000        # a line's words, joined from its pieces, are cut here
WORDS_KEEP_S = 600      # a line's words go after 10 minutes, as the page's other messages do (kept.py)
FORGOT = "memory/forgot"
STALL_S = 15            # no line for this long: the session is taken for dead (the loop says its state every 2 s)
# The loop comes on standard input after a line with its length; the input stays open for the line the loop waits for
# after each frame (media_loop.py's on_its_way).
REMOTE = ("exec sudo -n /usr/bin/python3 -u -c "
          "'import sys; i = sys.stdin.buffer; exec(compile(i.read(int(i.readline())), \"media_loop\", \"exec\"))'")


def now_ms():
    return int(time.time() * 1000)


class Media:
    def __init__(self, ssh=None, lamp=None, lock_state=None, beside_lock=False, log=None, replay=None, tell=None):
        self.ssh, self.lamp, self.lock_state, self.beside_lock = ssh, lamp, lock_state, beside_lock
        self.log = log or (lambda msg: None)
        self.replay = replay
        self.tell = tell or (lambda topic, at, body: None)     # a line the lamp said, for the moments (kept.py)
        self.shown = collections.deque()    # the last 10 minutes' pictures: (the lamp's time, bytes)
        self.shown_bytes = 0
        self.forgot_at = 0                  # the newest forget's time, on the lamp's clock
        self.gone = 0                       # how many times everything went: the page lets go of its copy then
        self.lock = threading.Lock()
        self.asked_at = 0.0
        self.thread = None
        self.proc = None
        self.stopping = False
        self.reset()
        self.conn = {"state": "idle", "error": None}

    def reset(self):
        self.frame = None           # (bytes, t_ms, w, h, seq)
        self.seq = 0
        self.faces = None           # {"t", "fresh", "f"}
        self.level = collections.deque()
        self.events = collections.deque(maxlen=EVENTS_KEEP)
        self.status = {}
        self.open_line = {}         # voice/heard or voice/said -> the entry whose line is still coming
        self.air = None             # air/state's newest reading: {"t", "fresh", the sensor's values}
        self.skew = None            # this computer's clock minus the lamp's, from the loop's status lines

    def let_go(self):
        """Every picture, face, word and event goes: a forget came, or none could be heard any more."""
        self.frame = self.faces = None
        self.events.clear()
        self.open_line.clear()
        self.shown.clear()
        self.shown_bytes = 0
        self.gone += 1

    # -- asks from the page ----------------------------------------------------------------------------------
    def asked(self):
        with self.lock:
            self.asked_at = time.time()
            if self.thread is None or not self.thread.is_alive():
                self.thread = threading.Thread(target=self.run, daemon=True)
                self.thread.start()

    def wanted(self):
        return not self.stopping and time.time() - self.asked_at < IDLE_S

    def state(self):
        now = now_ms()
        with self.lock:
            cutoff = now - LEVEL_KEEP_S * 1000
            while self.level and self.level[0][0] < cutoff:
                self.level.popleft()
            old = now - WORDS_KEEP_S * 1000
            if any(e["topic"] in SPEECH and e["t"] < old for e in self.events):
                kept = [e for e in self.events if not (e["topic"] in SPEECH and e["t"] < old)]
                self.events = collections.deque(kept, maxlen=EVENTS_KEEP)
                self.open_line = {t: e for t, e in self.open_line.items() if any(x is e for x in kept)}
            words = "shown" if self.replay or self.status.get("subs", {}).get(FORGOT) == "ok" else "not shown"
            fr = self.frame
            return {"now": now, "conn": dict(self.conn), "cam": self.status.get("cam"),
                    "subs": self.status.get("subs") or {},
                    "frame": None if fr is None else {"t": fr[1], "w": fr[2], "h": fr[3], "seq": fr[4]},
                    "faces": self.faces, "level": list(self.level), "events": [dict(e, f=dict(e["f"])) for e in self.events],
                    "air": self.air, "words": words, "gone": self.gone, "skew": 0 if self.replay else self.skew or 0}

    def keep(self, at, data):
        """The picture, for the moments that were shown it: 10 minutes of them, and never more than SHOWN_MOST."""
        self.shown.append((at, data))
        self.shown_bytes += len(data)
        while self.shown and (at - self.shown[0][0] > WORDS_KEEP_S * 1000 or self.shown_bytes > SHOWN_MOST):
            self.shown_bytes -= len(self.shown.popleft()[1])

    def frame_at(self, at):
        """The kept picture taken nearest a time on the lamp's clock, as (its time, bytes), or None."""
        with self.lock:
            return min(self.shown, key=lambda x: abs(x[0] - at), default=None)

    def frame_bytes(self):
        with self.lock:
            fr = self.frame
        return None if fr is None else fr[0]

    # -- lines from the lamp ---------------------------------------------------------------------------------
    def here(self, t):
        """A lamp time on this computer's clock (the lamp's and this one's may differ by seconds); in a replay, now."""
        if self.replay or not isinstance(t, int):
            return now_ms()
        return t + (self.skew or 0)

    def there(self, t):
        """The lamp's own time of a line; in a replay, now."""
        return now_ms() if self.replay or not isinstance(t, int) else t

    def line(self, raw):
        k = raw.get("k")
        with self.lock:
            if k == "st" and isinstance(raw.get("t"), int):
                # the lamp's now as it printed the line: the smallest gap seen is the closest to the clocks' own
                gap = now_ms() - raw["t"]
                self.skew = gap if self.skew is None or abs(gap - self.skew) > 2000 else min(self.skew, gap)
            if k in ("cam", "faces", "ev") and self.there(raw.get("t")) <= self.forgot_at:
                return                      # from before the newest forget, however late it came
            if k == "cam" and isinstance(raw.get("b"), str):
                try:
                    data = base64.b64decode(raw["b"], validate=True)
                except ValueError:
                    return
                if data[:2] != b"\xff\xd8":
                    return
                self.seq += 1
                self.frame = (data, self.here(raw.get("t")), raw.get("w"), raw.get("h"), self.seq)
                self.keep(self.there(raw.get("t")), data)
            elif k == "faces" and isinstance(raw.get("f"), list):
                self.faces = {"t": self.here(raw.get("t")), "fresh": raw.get("fresh") is not False,
                              "f": raw["f"][:16]}
            elif k == "lvl":
                self.level.append([self.here(raw.get("t")), raw.get("db"), raw.get("floor"),
                                   raw.get("own")])
            elif k == "forgot":
                # A forget (memory/forgot, never whose): everything heard, said or seen before it goes at once.
                self.let_go()
                self.forgot_at = max(self.forgot_at, self.there(raw.get("t")))
            elif k == "air" and isinstance(raw.get("f"), dict):
                self.air = dict(raw["f"], t=self.here(raw.get("t")), fresh=raw.get("fresh") is not False)
            elif k == "ev" and raw.get("topic") == LINE and isinstance(raw.get("f"), dict):
                if self.replay or self.status.get("subs", {}).get(FORGOT) == "ok":     # as every word: only while
                    self.tell(LINE, self.there(raw.get("t")), raw["f"])                                 # forgets are heard
            elif k == "ev" and isinstance(raw.get("f"), dict) and raw.get("topic") in SPEECH:
                self.speech(raw["topic"], self.here(raw.get("t")), raw["f"])
            elif k == "ev" and isinstance(raw.get("f"), dict):
                self.events.append({"topic": raw.get("topic"), "t": self.here(raw.get("t")),
                                    "f": raw["f"]})
            elif k == "st":
                self.status = {"cam": raw.get("cam"), "subs": raw.get("subs") if isinstance(raw.get("subs"), dict)
                               else {}}
                if raw.get("cam") is False:
                    self.frame = None           # the camera is shut: the last picture goes with it

    def speech(self, topic, t, f):
        """A piece of a line's words (voice/heard, voice/said): the pieces of one line are joined into one entry,
        timed by its first piece, until a piece says it finished (that one may be empty). Kept only while the
        lamp's loop hears forgets (memory/forgot), or in a replay: words a forget could not reach are not kept."""
        if not self.replay and self.status.get("subs", {}).get(FORGOT) != "ok":
            return
        text = f.get("text") if isinstance(f.get("text"), str) else ""
        cur = self.open_line.get(topic)
        if cur is not None and (not any(e is cur for e in self.events) or (f.get("request") is not None
                                                           and cur["f"].get("request") not in (None, f["request"]))):
            cur = None
        if cur is None:
            if not text and f.get("finished"):
                return
            cur = {"topic": topic, "t": t, "f": {"text": "", "finished": False, "request": f.get("request")}}
            self.events.append(cur)
        cur["f"]["text"] = (cur["f"]["text"] + text)[:TEXT_MOST]
        if cur["f"].get("request") is None:
            cur["f"]["request"] = f.get("request")
        if f.get("finished"):
            cur["f"]["finished"] = True
            self.open_line.pop(topic, None)
        else:
            self.open_line[topic] = cur

    def set_conn(self, state, error=None):
        with self.lock:
            self.conn = {"state": state, "error": error}

    # -- the session -----------------------------------------------------------------------------------------
    def run(self):
        if self.replay:
            return self.run_replay()
        if not self.ssh:
            self.set_conn("none", error="no lamp: serve.py plays recorded lines (--media-replay FILE for these panes)")
            return
        backoff = 2
        while self.wanted():
            lock = "free" if self.beside_lock or self.lock_state is None else self.lock_state(self.lamp)
            if lock == "held":
                self.set_conn("locked")
                self.sleep(30)
                continue
            self.set_conn("connecting")
            started, got, err = time.time(), 0, collections.deque(maxlen=4)
            try:
                with open(LOOP_PY, "rb") as f:
                    script = f.read()
                proc = self.proc = subprocess.Popen(self.ssh + [REMOTE], stdin=subprocess.PIPE,
                                                    stdout=subprocess.PIPE, stderr=subprocess.PIPE, bufsize=0)

                def read_err():
                    for b in iter(proc.stderr.readline, b""):
                        err.append(b.decode("utf-8", "replace").strip()[:200])
                threading.Thread(target=read_err, daemon=True).start()
                proc.stdin.write(b"%d\n" % len(script) + script)
                last = [time.time()]

                def guard():
                    while proc.poll() is None:
                        time.sleep(1)
                        if not self.wanted() or time.time() - last[0] > STALL_S:
                            proc.terminate()
                            return
                threading.Thread(target=guard, daemon=True).start()
                for b in iter(proc.stdout.readline, b""):
                    last[0] = time.time()
                    try:
                        raw = json.loads(b)
                    except ValueError:
                        continue
                    if not isinstance(raw, dict):
                        continue
                    if got == 0:
                        self.set_conn("live")
                        self.log("media: live")
                    got += 1
                    self.line(raw)
                    if raw.get("k") == "cam":
                        proc.stdin.write(b"\n")          # it came: the loop may send the next
                proc.wait(timeout=10)
                why = "the session ended (exit %s)" % proc.returncode
            except Exception as e:
                why = "%s: %s" % (type(e).__name__, e)
            finally:
                if self.proc and self.proc.poll() is None:
                    self.proc.kill()
                self.proc = None
                with self.lock:
                    self.let_go()               # no session hears a forget: nothing it could reach stays
                    self.status = {}            # and no word is kept until the next one says that it hears them
            if not self.wanted():
                break
            tail = " | ".join(x for x in err if x)
            why = why + (": " + tail if tail else "")
            self.log("media: down: %s" % why)
            self.set_conn("down", error=why)
            if got and time.time() - started > 60:
                backoff = 2
            self.sleep(backoff)
            backoff = min(60, backoff * 2)
        with self.lock:
            self.let_go()
            self.reset()
        self.set_conn("idle")
        self.log("media: nobody watching: no session")

    def run_replay(self):
        """--media-replay FILE: media_loop.py's lines played again in a loop, at their own pace."""
        self.set_conn("live")
        while self.wanted():
            prev = None
            with open(self.replay) as f:
                for text in f:
                    if not self.wanted():
                        break
                    try:
                        raw = json.loads(text)
                    except ValueError:
                        continue
                    t = raw.get("t") if isinstance(raw.get("t"), int) else None
                    if prev is not None and t is not None and 0 < t - prev < 5000:
                        time.sleep((t - prev) / 1000)
                    if t is not None:
                        prev = t
                    self.line(raw)
        with self.lock:
            self.reset()
        self.set_conn("idle")

    def sleep(self, s):
        end = time.time() + s
        while time.time() < end and self.wanted():
            time.sleep(0.25)

    def stop(self):
        self.stopping = True
        p = self.proc
        if p and p.poll() is None:
            p.terminate()

    # -- HTTP ------------------------------------------------------------------------------------------------
    def handle(self, handler, path):
        """Serve a /media/ path for serve.py's handler; False for any other path."""
        if path == "/media/state.json":
            self.asked()
            handler.send_body(200, "application/json", json.dumps(self.state(), separators=(",", ":")).encode())
            return True
        if path == "/media/frame.jpg":
            self.asked()
            asked = re.search(r"[?&]at=(\d{1,15})(?:&|$)", handler.path)
            data, at = self.frame_bytes(), None
            if asked:
                at, data = self.frame_at(int(asked.group(1))) or (None, None)
            if data is None:
                handler.send_response(204)
                handler.send_header("Content-Length", "0")
                handler.send_header("Cache-Control", "no-store")
                handler.end_headers()
            else:
                handler.send_body(200, "image/jpeg", data, {"X-Taken-At": str(at)} if at else None)
            return True
        return False
